//! 装置ごとのアトラスの頁の GPU の絵と、絵ごとの葉の命令の列の控え（`GpuAtlas`）。

use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::sync::Arc;

use areka_emo_atlas::{AtlasTable, ElementId, Placement};
use areka_emo_compose::{
    AssetColorSpace, ComposeMode, DrawPlan, EmoWorld, Fit, IRect, Mix, PlanItem, Transform,
};

use windows_core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

use wintf::com::shared::{D2D1Bitmap1, D2D1CommandList, D2D1Device, D2D1DeviceContext, D2D1Image};
use wintf::ecs::color_effects::{degamma_image, regamma_image};
use wintf::ecs::types::ColorF;
use wintf::numerics::RectF;

use crate::bindings::{
    CLSID_D2D1Border, CLSID_D2D1Crop, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_BORDER_MODE, D2D1_BORDER_MODE_HARD,
    D2D1_BORDER_MODE_SOFT, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_CROP_PROP_BORDER_MODE,
    D2D1_CROP_PROP_RECT, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_INTERPOLATION_MODE,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_PIXEL_FORMAT,
    D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_VECTOR4, D2D1_RECT_F, DXGI_FORMAT_B8G8R8A8_UNORM,
    E_INVALIDARG, E_POINTER, ID2D1Bitmap1, ID2D1ColorContext, ID2D1CommandList, ID2D1DeviceContext,
    ID2D1Image,
};

use crate::command::{PresentError, device_err};
use crate::display::{DisplayFault, fault_point};

/// 前に記録した同じ対象の装置の失敗の原因（`device_err` へそのまま渡す）。
type Repeat = Option<(&'static str, i32)>;

/// 葉を合成の色空間へ入れる直し方（素材の色空間と合成の色空間の組から決まる）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LeafTone {
    #[default]
    AsIs,
    Degamma,
    Regamma,
}

impl LeafTone {
    /// [`LeafTone::of`] の、描画面の根の値を受ける口。
    pub fn of_root(asset: AssetColorSpace, mode: wintf::ecs::color::ComposeMode) -> Self {
        use wintf::ecs::color::ComposeMode as Root;
        Self::of(
            asset,
            match mode {
                Root::U8 => ComposeMode::U8,
                Root::F16 => ComposeMode::F16,
            },
        )
    }

    /// `image` をこの直し方の効果に通した絵（`AsIs` は同じ絵）。
    pub fn image<T: Interface, U: Interface>(
        self,
        dc: &T,
        image: &U,
    ) -> windows_core::Result<D2D1Image> {
        match self {
            Self::AsIs => Ok(D2D1Image::from_ref(image).clone()),
            Self::Degamma => degamma_image(dc, image),
            Self::Regamma => regamma_image(dc, image),
        }
    }

    /// 素材の色空間 `asset` の頁を合成の色空間 `mode` の入れ物へ描く直し方。
    pub(crate) fn of(asset: AssetColorSpace, mode: ComposeMode) -> Self {
        match (asset, mode) {
            (AssetColorSpace::Srgb, ComposeMode::U8)
            | (AssetColorSpace::Linear, ComposeMode::F16) => Self::AsIs,
            (AssetColorSpace::Srgb, ComposeMode::F16) => Self::Degamma,
            (AssetColorSpace::Linear, ComposeMode::U8) => Self::Regamma,
        }
    }
}

/// 絵の組ごとの葉の直し方。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LeafTones {
    /// 表に無い組の直し方（シェル自身と同じ）。
    own: LeafTone,
    by_set: Arc<[LeafTone]>,
}

impl LeafTones {
    pub(crate) fn of(world: &EmoWorld) -> Self {
        let tone = |asset| LeafTone::of(asset, world.compose_mode());
        Self {
            own: tone(world.asset_space()),
            by_set: world.asset_spaces().into_iter().map(tone).collect(),
        }
    }

    /// 絵 `element` の組の直し方。
    pub(crate) fn tone(&self, atlas: &AtlasTable, element: ElementId) -> LeafTone {
        let set = atlas.key(element).set.0 as usize;
        self.by_set.get(set).copied().unwrap_or(self.own)
    }
}

/// どの組にも同じ直し方。
#[cfg(test)]
impl From<LeafTone> for LeafTones {
    fn from(own: LeafTone) -> Self {
        Self {
            own,
            ..Self::default()
        }
    }
}

/// 絵 1 枚の葉の描き方。大きさや角度は受けないので、同じ絵の葉は直し方ごとに多くて 3 つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum LeafDraw {
    /// 行列を持たない節に載せる葉。
    Plain,
    /// 行列を持つ節に載せる、縁の薄れない葉（線形の補間）。
    Matrix,
    /// [`LeafDraw::Matrix`] の、縮めるときに元の画素を平均する形。
    MatrixAverage,
}

impl LeafDraw {
    /// 計画の絵の項の欄から決まる描き方。不透明度が 1 未満の絵は、行列がまとめの 1 枚に掛かるので `Plain`。
    pub(crate) fn of(fit: Option<Fit>, transform: Transform, opacity: f32) -> Self {
        if opacity < 1.0 || (fit.is_none() && transform.is_translation()) {
            Self::Plain
        } else if fit.is_some_and(|f| f.shrinks()) {
            Self::MatrixAverage
        } else {
            Self::Matrix
        }
    }

    /// 行列を持つまとめの 1 枚（絵 1 枚のまとめも）を描く補間。行列を持たなければ `None`。
    pub(crate) fn sheet_sampling(
        fit: Option<Fit>,
        transform: Transform,
    ) -> Option<D2D1_INTERPOLATION_MODE> {
        match Self::of(fit, transform, 1.0) {
            Self::Plain => None,
            draw => Some(draw.interpolation()),
        }
    }

    pub(crate) fn interpolation(self) -> D2D1_INTERPOLATION_MODE {
        match self {
            Self::Plain | Self::Matrix => D2D1_INTERPOLATION_MODE_LINEAR,
            Self::MatrixAverage => D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
        }
    }
}

/// 描く項が中に 1 つも無い（空のまとめだけも含む）、`SOURCE_OVER` でないまとめの番号を、後ろから順に。
///
/// この項は、節へ写すと何も塗らない葉 `fill((0, 0))` を持つ。
pub(crate) fn hollow_groups(plan: &DrawPlan) -> impl Iterator<Item = usize> + '_ {
    // 後ろから見て中に居るまとめの数と、そのうち描く項を持つと分かった外側の数。
    let (mut depth, mut filled) = (0_usize, 0);
    let items = plan.items.iter().enumerate().rev();
    items.filter_map(move |(i, item)| match *item {
        PlanItem::GroupEnd => {
            depth += 1;
            None
        }
        PlanItem::Image { .. } | PlanItem::Fill { .. } => {
            filled = depth;
            None
        }
        PlanItem::GroupBegin { mix, .. } => {
            let empty = depth > filled;
            depth = depth.saturating_sub(1);
            filled = filled.min(depth);
            (empty && mix != Mix::SOURCE_OVER).then_some(i)
        }
    })
}

/// 装置ごとのアトラスの頁の GPU の絵と、絵ごとの葉の命令の列。
///
/// 頁は作るときに 1 度だけ上げ、葉は初めて引かれたときに 1 度だけ記録する。直した葉は、その直し方で
/// 初めて引かれたときだけ記録する（頁は 8 ビットのまま）。装置が替わったら捨てて作り直す。
pub(crate) struct GpuAtlas {
    device: D2D1Device,
    dc: D2D1DeviceContext,
    atlas: AtlasTable,
    pages: Vec<ID2D1Bitmap1>,
    leaves: Vec<Option<D2D1CommandList>>,
    fills: Vec<((u32, u32), D2D1CommandList)>,
    /// `[Degamma, Regamma]` の葉。
    toned: Vec<[Option<D2D1CommandList>; 2]>,
    /// 行列を持つ節に載せる葉（使う絵の分だけ）。
    matrix: HashMap<(ElementId, LeafDraw, LeafTone), D2D1CommandList>,
    #[cfg(test)]
    uploads: u32,
    #[cfg(test)]
    recordings: u32,
}

impl GpuAtlas {
    /// `device` の上に `atlas` の頁を全部上げる。失敗は `error!` を残して `Err`。
    pub(crate) fn new(device: &D2D1Device, atlas: &AtlasTable) -> Result<Self, PresentError> {
        Self::new_with(device, atlas, None)
    }

    /// [`Self::new`] の、同じ原因の続きなら失敗の行を `debug!` にする形。
    pub(crate) fn new_with(
        device: &D2D1Device,
        atlas: &AtlasTable,
        repeat: Repeat,
    ) -> Result<Self, PresentError> {
        let dc = device
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .map_err(device_err("CreateDeviceContext(atlas)", repeat))?;
        // 頁の絵と葉の座標を画素のまま扱うため、DC も頁も 96 にそろえる。
        // SAFETY: Windows API 境界。作ったばかりの専有の DC の設定。
        unsafe { dc.as_interface::<ID2D1DeviceContext>().SetDpi(96.0, 96.0) };
        let pages = atlas
            .pages()
            .iter()
            .map(|page| upload_page(dc.as_interface(), page, repeat))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            device: device.clone(),
            dc,
            atlas: atlas.clone(),
            #[cfg(test)]
            uploads: pages.len() as u32,
            pages,
            leaves: vec![None; atlas.len()],
            fills: Vec::new(),
            toned: vec![[None, None]; atlas.len()],
            matrix: HashMap::new(),
            #[cfg(test)]
            recordings: 0,
        })
    }

    /// 絵 `element` を、頁の絵の区画から縁の位置・原寸へ描く閉じた命令の列。
    #[cfg(test)]
    pub(crate) fn leaf(&mut self, element: ElementId) -> Result<&D2D1CommandList, PresentError> {
        self.leaf_with(element, None)
    }

    /// 絵 `element` を描き方 `draw` で描き、`tones` のその絵の組の直し方で直した列。
    pub(crate) fn toned_leaf(
        &mut self,
        element: ElementId,
        draw: LeafDraw,
        tones: &LeafTones,
    ) -> Result<&D2D1CommandList, PresentError> {
        self.drawn_leaf_with(element, draw, tones, None)
    }

    /// 計画の絵と黒の塗りの葉を前もって全部記録する（節を触る前に、失敗し得る記録を済ませる）。
    pub(crate) fn prepare(
        &mut self,
        plan: &DrawPlan,
        tones: &LeafTones,
        repeat: Repeat,
    ) -> Result<(), PresentError> {
        for item in &plan.items {
            match *item {
                PlanItem::Image {
                    element,
                    fit,
                    transform,
                    opacity,
                    ..
                } => {
                    let draw = LeafDraw::of(fit, transform, opacity);
                    self.drawn_leaf_with(element, draw, tones, repeat)?;
                }
                PlanItem::Fill { rect } => {
                    self.fill_with((rect.w, rect.h), repeat)?;
                }
                _ => {}
            }
        }
        if hollow_groups(plan).next().is_some() {
            self.fill_with((0, 0), repeat)?;
        }
        Ok(())
    }

    /// 原点から `size` の矩形を黒の不透明で塗る葉（大きさごとに 1 度だけ記録する）。
    pub(crate) fn fill(&mut self, size: (u32, u32)) -> Result<&D2D1CommandList, PresentError> {
        self.fill_with(size, None)
    }

    fn drawn_leaf_with(
        &mut self,
        element: ElementId,
        draw: LeafDraw,
        tones: &LeafTones,
        repeat: Repeat,
    ) -> Result<&D2D1CommandList, PresentError> {
        let tone = tones.tone(&self.atlas, element);
        if draw == LeafDraw::Plain {
            return self.toned_leaf_with(element, tone, repeat);
        }
        let key = (element, draw, tone);
        if !self.matrix.contains_key(&key) {
            let list = self.matrix_leaf(element, draw, tone, repeat)?;
            #[cfg(test)]
            {
                self.recordings += 1;
            }
            self.matrix.insert(key, list);
        }
        Ok(&self.matrix[&key])
    }

    /// 行列を掛けて再生しても縁が薄れず、頁の隣の絵が混ざらない葉を記録する。
    ///
    /// 直しは縁を延ばす前に掛ける（葉の外で掛けると、広げた縁が薄れ、縮める平均も効かない）。
    fn matrix_leaf(
        &self,
        element: ElementId,
        draw: LeafDraw,
        tone: LeafTone,
        repeat: Repeat,
    ) -> Result<D2D1CommandList, PresentError> {
        let placement = self.placement(element);
        let original = self.original(element);
        self.record(repeat, |dc| {
            let Some(p) = placement else {
                return Ok(());
            };
            let uv = p.uv_rect;
            let [left, top, right, bottom] =
                [uv.x, uv.y, uv.x + uv.w, uv.y + uv.h].map(|v| v as f32);
            // 元画像の左上が頁のどこに当たるか（切り詰めた絵では uv の外）。
            let (x, y) = (left - p.trim_offset.x as f32, top - p.trim_offset.y as f32);
            let whole = D2D1_RECT_F {
                left: x,
                top: y,
                right: x + original.w as f32,
                bottom: y + original.h as f32,
            };
            // 切り詰めた辺は、頁の透明な余白 1 画素まで含めて、延ばす画素を透明にする。
            let margin = |trimmed: bool| if trimmed { 1.0 } else { 0.0 };
            let kept = RectF {
                left: left - margin(whole.left < left),
                top: top - margin(whole.top < top),
                right: right + margin(right < whole.right),
                bottom: bottom + margin(bottom < whole.bottom),
            };
            let page = &self.pages[p.page as usize];
            let cut = crop(dc, page, &kept, D2D1_BORDER_MODE_HARD)
                .map_err(device_err("CreateEffect(crop)", repeat))?;
            let toned = self.toned_image(&cut, tone, repeat)?;
            let image = extend_edges(dc, toned.as_interface())
                .map_err(device_err("CreateEffect(border)", repeat))?;
            // SAFETY: Windows API 境界。`record` の `BeginDraw` の中で、生きている効果の出力を描く。矩形は呼び出しの間だけ借りる。
            unsafe {
                dc.as_interface::<ID2D1DeviceContext>().DrawImage(
                    &image,
                    None,
                    Some(&whole),
                    draw.interpolation(),
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
            }
            Ok(())
        })
    }

    fn toned_leaf_with(
        &mut self,
        element: ElementId,
        tone: LeafTone,
        repeat: Repeat,
    ) -> Result<&D2D1CommandList, PresentError> {
        let k = match tone {
            LeafTone::AsIs => return self.leaf_with(element, repeat),
            LeafTone::Degamma => 0,
            LeafTone::Regamma => 1,
        };
        let slot = element.0 as usize;
        if self.toned[slot][k].is_none() {
            let leaf = self.leaf_with(element, repeat)?.clone();
            let list = self.retone(&leaf, tone, repeat)?;
            self.toned[slot][k] = Some(list);
        }
        Ok(self.toned[slot][k].as_ref().expect("直前に控えた"))
    }

    /// `list` を `tone` の効果に通して等倍で記録した列。
    fn retone(
        &self,
        list: &D2D1CommandList,
        tone: LeafTone,
        repeat: Repeat,
    ) -> Result<D2D1CommandList, PresentError> {
        let toned = self.toned_image(list.as_interface::<ID2D1CommandList>(), tone, repeat)?;
        self.record(repeat, |dc| {
            // SAFETY: Windows API 境界。`record` の `BeginDraw` の中で、生きている効果の出力を描く。
            unsafe {
                dc.as_interface::<ID2D1DeviceContext>().DrawImage(
                    toned.as_interface::<ID2D1Image>(),
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
            }
            Ok(())
        })
    }

    /// `image` を `tone` の効果に通した絵。
    fn toned_image(
        &self,
        image: &ID2D1Image,
        tone: LeafTone,
        repeat: Repeat,
    ) -> Result<D2D1Image, PresentError> {
        let context = match tone {
            LeafTone::Regamma => "regamma_image(atlas)",
            _ => "degamma_image(atlas)",
        };
        tone.image(self.dc.as_interface::<ID2D1DeviceContext>(), image)
            .map_err(device_err(context, repeat))
    }

    fn fill_with(
        &mut self,
        size: (u32, u32),
        repeat: Repeat,
    ) -> Result<&D2D1CommandList, PresentError> {
        let i = match self.fills.iter().position(|(s, _)| *s == size) {
            Some(i) => i,
            None => {
                let rect = IRect {
                    x: 0,
                    y: 0,
                    w: size.0,
                    h: size.1,
                };
                let list = self.black_fill_with(rect, repeat)?;
                self.fills.push((size, list));
                self.fills.len() - 1
            }
        };
        Ok(&self.fills[i].1)
    }

    fn leaf_with(
        &mut self,
        element: ElementId,
        repeat: Repeat,
    ) -> Result<&D2D1CommandList, PresentError> {
        let slot = element.0 as usize;
        if self.leaves[slot].is_none() {
            let placement = self.placement(element);
            let clipped = self.atlas.is_clipped_view(element);
            let list = self.record(repeat, |dc| {
                let Some(p) = placement else {
                    return Ok(());
                };
                let uv = p.uv_rect;
                let src = RectF {
                    left: uv.x as f32,
                    top: uv.y as f32,
                    right: (uv.x + uv.w) as f32,
                    bottom: (uv.y + uv.h) as f32,
                };
                let (x, y) = (p.trim_offset.x as f32, p.trim_offset.y as f32);
                let page = &self.pages[p.page as usize];
                if clipped {
                    // `DrawBitmap` の元の矩形は拡大の下で矩形の外の隣の画素も補間に混ぜる。柔らかい縁の Crop は外を透明として補間する。
                    let image = crop(dc, page, &src, D2D1_BORDER_MODE_SOFT)
                        .map_err(device_err("CreateEffect(crop)", repeat))?;
                    let at = Vector2 {
                        x: x - src.left,
                        y: y - src.top,
                    };
                    // SAFETY: Windows API 境界。`record` の `BeginDraw` の中で、生きている効果の出力を描く。
                    unsafe {
                        dc.as_interface::<ID2D1DeviceContext>().DrawImage(
                            &image,
                            Some(&at),
                            None,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                    }
                    return Ok(());
                }
                let dest = RectF {
                    left: x,
                    top: y,
                    right: x + uv.w as f32,
                    bottom: y + uv.h as f32,
                };
                dc.draw_bitmap(
                    D2D1Bitmap1::from_ref(page),
                    Some(&dest),
                    1.0,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    Some(&src),
                );
                Ok(())
            })?;
            #[cfg(test)]
            {
                self.recordings += 1;
            }
            self.leaves[slot] = Some(list);
        }
        Ok(self.leaves[slot].as_ref().expect("直前に控えた"))
    }

    /// `rect` を黒の不透明で塗る閉じた命令の列。
    #[cfg(test)]
    pub(crate) fn black_fill(&mut self, rect: IRect) -> Result<D2D1CommandList, PresentError> {
        self.black_fill_with(rect, None)
    }

    fn black_fill_with(
        &mut self,
        rect: IRect,
        repeat: Repeat,
    ) -> Result<D2D1CommandList, PresentError> {
        self.record(repeat, |dc| {
            let brush = dc
                .create_solid_color_brush(&ColorF {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                })
                .map_err(device_err("CreateSolidColorBrush(black fill)", repeat))?;
            let (x, y) = (rect.x as f32, rect.y as f32);
            dc.fill_rectangle(
                &RectF {
                    left: x,
                    top: y,
                    right: x + rect.w as f32,
                    bottom: y + rect.h as f32,
                },
                &brush,
            );
            Ok(())
        })
    }

    /// 絵 `element` の置き場。全部が透明な絵と、頁に収まらない絵は `None`。
    fn placement(&self, element: ElementId) -> Option<Placement> {
        let placement = self.atlas.entry(element).placement.clone();
        placement.filter(|p| self.page_holds(element, p))
    }

    /// 絵 `element` の原寸（葉が描く局所の範囲）。
    pub(crate) fn original(&self, element: ElementId) -> areka_emo_atlas::Size {
        self.atlas.entry(element).original
    }

    /// `atlas` がこの控えを作った表（またはその写し）か。
    pub(crate) fn is_for(&self, atlas: &AtlasTable) -> bool {
        std::ptr::eq(self.atlas.pages(), atlas.pages())
    }

    /// 頁と葉を作った装置。
    pub(crate) fn device(&self) -> &D2D1Device {
        &self.device
    }

    /// 置き場 `p` の頁が在り、uv がその頁に収まるか。収まらなければ `warn!` を残す（その絵は描かない）。
    /// 表（`AtlasTable::new`）は uv と頁を照らさないので、葉を記録する手前で信じずに確かめる。
    fn page_holds(&self, element: ElementId, p: &Placement) -> bool {
        let Some(page) = self.atlas.page(p.page) else {
            tracing::warn!(
                element = element.0,
                page = p.page,
                "アトラスの頁が存在しない: 絵を描かない"
            );
            return false;
        };
        let uv = &p.uv_rect;
        let fits = uv.x as u64 + uv.w as u64 <= page.width as u64
            && uv.y as u64 + uv.h as u64 <= page.height as u64;
        if !fits {
            tracing::warn!(
                element = element.0,
                page = p.page,
                uv = ?uv,
                "uv が頁に収まらない: 絵を描かない"
            );
        }
        fits
    }

    #[cfg(test)]
    pub(crate) fn uploads(&self) -> u32 {
        self.uploads
    }

    #[cfg(test)]
    pub(crate) fn recordings(&self) -> u32 {
        self.recordings
    }

    fn record(
        &self,
        repeat: Repeat,
        draw: impl FnOnce(&D2D1DeviceContext) -> Result<(), PresentError>,
    ) -> Result<D2D1CommandList, PresentError> {
        let dc = &self.dc;
        let raw = dc.as_interface::<ID2D1DeviceContext>();
        fault_point(DisplayFault::CreateCommandList, repeat)?;
        // SAFETY: Windows API 境界。専有の DC への COM 呼び出し。
        let list = unsafe { raw.CreateCommandList() }
            .map_err(device_err("CreateCommandList(atlas)", repeat))?;
        // SAFETY: Windows API 境界。的の差し替えと記録。`BeginDraw`／`EndDraw` は本関数の中で対になる。
        unsafe {
            raw.SetTarget(&list);
            raw.BeginDraw();
        }
        dc.set_transform(&Matrix3x2::identity());
        let drawn = draw(dc);
        // SAFETY: Windows API 境界。直前の `BeginDraw` を閉じ、的を外す。
        let ended = unsafe {
            let ended = raw.EndDraw(None, None).ok();
            raw.SetTarget(None);
            ended
        };
        let list = D2D1CommandList::new(list);
        drawn?;
        ended.map_err(device_err("EndDraw(atlas)", repeat))?;
        // 注入点は実呼び出しの後（前に置くと DC が `BeginDraw` のまま残る）。
        fault_point(DisplayFault::EndDraw, repeat)?;
        list.close()
            .map_err(device_err("CommandList::Close(atlas)", repeat))?;
        fault_point(DisplayFault::Close, repeat)?;
        Ok(list)
    }
}

/// 頁の絵 `page` の `rect` の外を透明とした Crop 効果の出力（座標は頁のまま）。
fn crop(
    dc: &D2D1DeviceContext,
    page: &ID2D1Bitmap1,
    rect: &RectF,
    border: D2D1_BORDER_MODE,
) -> windows_core::Result<ID2D1Image> {
    let dc = dc.as_interface::<ID2D1DeviceContext>();
    let rect: Vec<u8> = [rect.left, rect.top, rect.right, rect.bottom]
        .iter()
        .flat_map(|v| v.to_ne_bytes())
        .collect();
    let border = (border as u32).to_ne_bytes();
    let mut output = None;
    // SAFETY: Windows API 境界。dc と page は生きていて、値は呼び出しの間だけ借りる。出の場所は生きている `Option` 1 つ。
    unsafe {
        let effect = dc.CreateEffect(&CLSID_D2D1Crop)?;
        effect.SetInput(0, page, false);
        effect
            .SetValue(
                D2D1_CROP_PROP_RECT as u32,
                D2D1_PROPERTY_TYPE_VECTOR4,
                rect.as_ptr(),
                rect.len() as u32,
            )
            .ok()?;
        effect
            .SetValue(
                D2D1_CROP_PROP_BORDER_MODE as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                border.as_ptr(),
                border.len() as u32,
            )
            .ok()?;
        effect.GetOutput(&mut output);
    }
    output.ok_or_else(|| windows_core::Error::from_hresult(E_POINTER))
}

/// `image` の縁の画素を外へ限りなく延ばした絵（Border 効果の既定の延ばし方）。
fn extend_edges(dc: &D2D1DeviceContext, image: &ID2D1Image) -> windows_core::Result<ID2D1Image> {
    let mut output = None;
    // SAFETY: Windows API 境界。dc と image は生きていて、出の場所は生きている `Option` 1 つ。
    unsafe {
        let effect = dc
            .as_interface::<ID2D1DeviceContext>()
            .CreateEffect(&CLSID_D2D1Border)?;
        effect.SetInput(0, image, false);
        effect.GetOutput(&mut output);
    }
    output.ok_or_else(|| windows_core::Error::from_hresult(E_POINTER))
}

fn upload_page(
    dc: &ID2D1DeviceContext,
    page: &areka_emo_atlas::AtlasPage,
    repeat: Repeat,
) -> Result<ID2D1Bitmap1, PresentError> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        colorContext: ManuallyDrop::new(None::<ID2D1ColorContext>),
    };
    let short = (page.stride as usize) < page.width as usize * 4
        || page.bytes.len() < page.stride as usize * page.height as usize;
    if short {
        let e = windows_core::Error::from(E_INVALIDARG);
        return Err(device_err("CreateBitmap(atlas page: short bytes)", repeat)(
            e,
        ));
    }
    fault_point(DisplayFault::CreateBitmap, repeat)?;
    // SAFETY: Windows API 境界。`bytes` は本呼び出しの間だけ読まれ（D2D が中身を写す）、長さが
    // `stride * height` 以上で `stride` が 1 行に足りることを直前で確かめた。
    unsafe {
        dc.CreateBitmap(
            D2D_SIZE_U {
                width: page.width,
                height: page.height,
            },
            Some(page.bytes.as_ptr() as *const _),
            page.stride,
            &props,
        )
    }
    .map_err(device_err("CreateBitmap(atlas page)", repeat))
}

#[cfg(test)]
#[path = "gpu_atlas_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "gpu_atlas_matrix_tests.rs"]
mod matrix_tests;
