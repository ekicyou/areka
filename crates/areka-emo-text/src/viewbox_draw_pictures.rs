//! 字の絵の覚えと絵の控えの置き場（COM 層）。

use std::cell::{Cell, RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use bevy_ecs::world::World;
use windows_core::Interface;
use wintf::ecs::color::{ComposeMode, intermediate_format, pixel_bytes};

use super::record::target_props;
use crate::bindings::{D2D_SIZE_U, DXGI_FORMAT, ID2D1Bitmap1, ID2D1DeviceContext, IDWriteFontFace};
use crate::viewbox::PxRect;

/// 字の絵の覚えの上限（全部の場所の合計）: 絵の量（バイト）と件数。
const GLYPH_LIMIT: (u64, usize) = (8 * 1024 * 1024, 256);
/// 控えの、使っていない絵の上限（全部の場所の合計）: 絵の量（バイト）と枚数。
const POOL_LIMIT: (u64, usize) = (16 * 1024 * 1024, 256);
/// 控えの絵の寸の刻み（伸びていく行でも当たるように、切り上げて作る）。
const SIDE_STEP: u32 = 32;
/// 字形の種類の表の上限（場所ごとの件数）。
const CLASS_LIMIT: usize = 4096;

/// 字形の種類（描く場所・拡大率・筆に依らない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GlyphClass {
    /// 色つきで、塗りの木 1 つだけで描く。
    PaintTree,
    /// ほかの色つきで、どの部分も、覚えた絵の画素の一致を確かめた形式。
    Color,
    /// 色つきだが、確かめていない形式を含む（か聞けない）。
    Unproven,
    /// 色の形式の部分が無い。
    Plain,
}

/// 文字の場所 1 つの番号（使い回さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct LayerId(u64);

/// 字の絵の鍵（小数は、どれも `to_bits()` のまま比べる）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct GlyphKey {
    /// 覚える場所（[`LayerPictures::layer`]）。
    pub layer: LayerId,
    /// 書体の顔の番地（[`face_address`]）。
    pub face: usize,
    pub glyphs: Box<[u16]>,
    /// 送り（単位が字形 1 つなら空）。
    pub advances: Box<[u32]>,
    pub offsets: Box<[(u32, u32)]>,
    pub em: u32,
    pub sideways: bool,
    pub bidi: u32,
    pub measuring: i32,
    /// 描くときの変換の全部。
    pub transform: [u32; 6],
    /// 単位の原点（変換を掛ける前）。
    pub origin: (u32, u32),
    /// 焼くときの筆の色。
    pub brush: [u32; 4],
    /// `F16` か。
    pub art: bool,
    pub paint_tree: bool,
}

/// 鍵に入れる、書体の顔の番地。
pub(super) fn face_address(face: &IDWriteFontFace) -> usize {
    face.as_raw() as usize
}

/// 単位 1 つについて覚えること。
#[derive(Clone, Debug, PartialEq)]
pub(super) enum GlyphKind {
    /// 使い回せる。`cut` は、行の絵の画素の座標でのインクの矩形。
    /// `bitmap` が無いのは、インクだけを覚えたもの（いつも前の手順で描く）。
    Color {
        cut: PxRect,
        bitmap: Option<ID2D1Bitmap1>,
    },
    /// 的の中にインクが無い。
    Blank,
}

/// 覚え 1 件。
pub(super) struct GlyphEntry {
    /// 鍵の番地を使い回させないために持つ。
    face: IDWriteFontFace,
    kind: GlyphKind,
    bytes: u64,
    used: u64,
}

impl GlyphEntry {
    pub(super) fn new(face: &IDWriteFontFace, kind: GlyphKind) -> GlyphEntry {
        let bytes = match &kind {
            GlyphKind::Color {
                bitmap: Some(bitmap),
                ..
            } => {
                // SAFETY: 生きている絵の寸を読むだけ。
                let size = unsafe { bitmap.GetPixelSize() };
                // 字の絵は、色空間に依らず 1 画素 4 バイト。
                u64::from(size.width) * u64::from(size.height) * 4
            }
            _ => 0,
        };
        GlyphEntry {
            face: face.clone(),
            kind,
            bytes,
            used: 0,
        }
    }
}

/// 札。写しが残る間、その絵は使用中。
#[derive(Clone)]
pub(crate) struct PictureHold(Arc<()>);

/// 控えから借りた絵。`bitmap` は頼んだ寸以上（寸ちょうどと頼んだときは同じ寸）で、中身は不定。
#[derive(Clone)]
pub(crate) struct Picture {
    pub bitmap: ID2D1Bitmap1,
    pub hold: PictureHold,
}

/// 絵を使う所（貸し方は変えず、戻す時期と、数えるときの分け方を決める）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PictureUse {
    /// 行の絵。
    Row,
    /// 残りの絵と、印の矩形と枠の絵。
    Rest,
    /// 字の絵。
    Group,
    /// 動いている字の絵（傾けて置くと 1 画素大きいだけでも画素が違うので、いつも寸ちょうどで頼む）。
    Moving,
    /// 色つきの字形の続きの絵。
    Art,
    /// 焼く下敷き。
    Bake,
}

/// 控えの 1 枚。
struct RowPicture {
    bitmap: ID2D1Bitmap1,
    hold: PictureHold,
    layer: LayerId,
    format: DXGI_FORMAT,
    size: (u32, u32),
    bytes: u64,
    /// 最後に貸した使い道（作ったときの使い道とは限らない）。
    of: PictureUse,
    /// 寸を切り上げずに作ったか。
    exact: bool,
    /// 貸せるか。札が落ちても、その場所の次のフレームが始まるまでは偽（描画の木に、
    /// この絵を参照する前の命令の列が残りうる。[`LayerPictures::finish_art`] の絵は例外）。
    idle: bool,
    used: u64,
}

impl RowPicture {
    /// 札が置き場のほかに残っているか。
    fn held(&self) -> bool {
        Arc::strong_count(&self.hold.0) > 1
    }

    fn fits(&self, size: (u32, u32), exact: bool) -> bool {
        if exact {
            self.size == size
        } else {
            self.size.0 >= size.0 && self.size.1 >= size.1
        }
    }
}

/// 控えのために作る寸（装置の上限 `most` までで切り上げる。頼まれた寸より小さくはしない）。
fn roomy(side: u32, most: u32) -> u32 {
    let up = side.div_ceil(SIDE_STEP).saturating_mul(SIDE_STEP);
    up.min(most).max(side)
}

/// 的にできる絵を、控えに入れずに作る。
pub(super) fn new_picture(
    dc: &ID2D1DeviceContext,
    (width, height): (u32, u32),
    format: DXGI_FORMAT,
) -> windows_core::Result<Picture> {
    let mut props = target_props(ComposeMode::U8);
    props.pixelFormat.format = format;
    // SAFETY: 中身を渡さない（null）で作る。性質は呼び出しの間だけ生きる。
    let bitmap = unsafe { dc.CreateBitmap(D2D_SIZE_U { width, height }, None, 0, &props)? };
    Ok(Picture {
        bitmap,
        hold: PictureHold(Arc::default()),
    })
}

/// 全部の文字の場所が分け合う置き場。
pub(crate) type SharedPictures = Rc<RefCell<PictureStore>>;

/// World の置き場（無ければ入れる）。
pub(crate) fn pictures_in(world: &mut World) -> SharedPictures {
    if let Some(store) = world.get_non_send::<SharedPictures>() {
        return Rc::clone(store);
    }
    let store = SharedPictures::default();
    world.insert_non_send(Rc::clone(&store));
    store
}

/// World の置き場の、使っていない控えの絵を全部手放す（確保を数えるテストが、上限まで育つ控えを数から除く）。
#[cfg(any(test, feature = "test-support"))]
pub fn drop_unused_pictures(world: &mut World) {
    let store = pictures_in(world);
    let pool = &mut store.borrow_mut().pool;
    pool.retain(RowPicture::held);
    pool.shrink_to_fit();
}

/// 字の絵の覚えと絵の控えを持ち、それぞれに全部の場所の合計の上限を守る。
pub(crate) struct PictureStore {
    glyphs: HashMap<GlyphKey, GlyphEntry>,
    glyph_limit: (u64, usize),
    pool: Vec<RowPicture>,
    pool_limit: (u64, usize),
    /// 使った順を比べる数。
    clock: u64,
    /// 較正のための壊し方。
    #[cfg(test)]
    pub(super) fault: Fault,
    /// 描いた色つきの字形の数（焼くときの描きを含む。インクを測るための描きは数えない）。
    #[cfg(test)]
    pub(super) glyphs_drawn: u64,
    /// 覚えた絵を置いた回数。
    #[cfg(test)]
    pub(super) glyphs_placed: u64,
    /// 前の手順で描いた走りの写しのインクを測った回数（焼くときの測りは数えない）。
    #[cfg(test)]
    pub(super) inks_measured: u64,
    /// 控えのために作った絵の数（[`PictureUse`] の並び）。
    #[cfg(test)]
    pub(super) made: [u32; 6],
    /// 貸した絵の数（作って渡した絵を含む。[`PictureUse`] の並び）。
    #[cfg(test)]
    pub(super) lent: [u32; 6],
    /// 次のフレームを待たずに控えへ戻した絵の数。
    #[cfg(test)]
    pub(super) given_back: u32,
}

/// 較正のための壊し方の種類。
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Fault {
    #[default]
    None,
    /// 描く場所（変換の平行移動と原点）を鍵に入れない。
    DropPlace,
    /// 先に在るインクと重なっても置く（走りの中の字形どうしの重なりは見る）。
    IgnoreInk,
    /// 札の残る絵も貸す。
    LendHeld,
    /// 貸せる絵が在っても、1 回だけ新しく作る。
    MakeOne,
}

impl Default for PictureStore {
    fn default() -> PictureStore {
        PictureStore {
            glyphs: HashMap::new(),
            glyph_limit: GLYPH_LIMIT,
            pool: Vec::new(),
            pool_limit: POOL_LIMIT,
            clock: 0,
            #[cfg(test)]
            fault: Fault::None,
            #[cfg(test)]
            glyphs_drawn: 0,
            #[cfg(test)]
            glyphs_placed: 0,
            #[cfg(test)]
            inks_measured: 0,
            #[cfg(test)]
            made: [0; 6],
            #[cfg(test)]
            lent: [0; 6],
            #[cfg(test)]
            given_back: 0,
        }
    }
}

impl PictureStore {
    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    fn glyph_bytes(&self) -> u64 {
        self.glyphs.values().map(|entry| entry.bytes).sum()
    }

    /// 上限に収まるまで、使っていない時間の長い順に手放す。
    fn trim_glyphs(&mut self) {
        let (bytes, count) = self.glyph_limit;
        while self.glyphs.len() > count || self.glyph_bytes() > bytes {
            let oldest = self.glyphs.iter().min_by_key(|(_, entry)| entry.used);
            let Some(oldest) = oldest.map(|(key, _)| key.clone()) else {
                return;
            };
            self.glyphs.remove(&oldest);
        }
    }

    #[cfg(test)]
    pub(super) fn count(&mut self, of: PictureUse, made: bool) {
        self.made[of as usize] += u32::from(made);
        self.lent[of as usize] += 1;
    }

    /// 控えの貸せる絵のうち、面積が最小の物を貸す（寸ちょうどに作った絵は、寸ちょうどの頼みのほかには後に回す）。
    fn lend(
        &mut self,
        layer: LayerId,
        size: (u32, u32),
        format: DXGI_FORMAT,
        of: PictureUse,
        exact: bool,
    ) -> Option<Picture> {
        #[cfg(not(test))]
        let lend_held = false;
        #[cfg(test)]
        let lend_held = self.fault == Fault::LendHeld;
        let free = self.pool.iter_mut().filter(|p| {
            (lend_held || p.idle) && p.layer == layer && p.format == format && p.fits(size, exact)
        });
        // 寸ちょうどの絵をほかの所が先に取ると、寸ちょうどの頼みが、毎回作り直しになる。
        let best = free.min_by_key(|p| {
            let area = u64::from(p.size.0) * u64::from(p.size.1);
            (p.exact != exact, area)
        })?;
        #[cfg(test)]
        if self.fault == Fault::MakeOne {
            self.fault = Fault::None;
            return None;
        }
        self.clock += 1;
        best.used = self.clock;
        best.idle = false;
        best.of = of;
        Some(Picture {
            bitmap: best.bitmap.clone(),
            hold: best.hold.clone(),
        })
    }

    /// 使っていない絵を、上限に収まるまで、借りられていない時間の長い順に手放す。
    fn trim_pool(&mut self) {
        let (most_bytes, most_count) = self.pool_limit;
        let unused = self.pool.iter().filter(|p| !p.held());
        let (mut bytes, mut count) = unused.fold((0, 0), |(b, n), p| (b + p.bytes, n + 1));
        while bytes > most_bytes || count > most_count {
            let unused = self.pool.iter().enumerate().filter(|(_, p)| !p.held());
            let Some((oldest, _)) = unused.min_by_key(|(_, p)| p.used) else {
                return;
            };
            bytes -= self.pool.swap_remove(oldest).bytes;
            count -= 1;
        }
    }

    #[cfg(test)]
    pub(super) fn limit_pool(&mut self, bytes: u64, count: usize) {
        self.pool_limit = (bytes, count);
    }

    /// 上限（量・件数）を替え、すぐに収める。
    #[cfg(test)]
    pub(super) fn limit_glyphs(&mut self, bytes: u64, count: usize) {
        self.glyph_limit = (bytes, count);
        self.trim_glyphs();
    }

    /// 持っている量と件数（全部の場所の合計）。
    #[cfg(test)]
    pub(super) fn glyphs_held(&self) -> (u64, usize) {
        (self.glyph_bytes(), self.glyphs.len())
    }
}

/// 種類の表の鍵: 顔の番地・字形の番号・塗りの木を使うか。
type ClassKey = (usize, u16, bool);

/// 文字の場所 1 つの取っ手。落ちると、この場所の覚えと控えを全部手放す。
pub(crate) struct LayerPictures {
    store: SharedPictures,
    layer: LayerId,
    /// 顔は、鍵の番地を使い回させないために持つ。
    classes: RefCell<HashMap<ClassKey, (IDWriteFontFace, GlyphClass)>>,
    /// 最後に始めたフレームの、拡大率と合成の色空間。
    look: Cell<Option<(f32, ComposeMode)>>,
}

impl LayerPictures {
    pub(crate) fn new(store: &SharedPictures) -> LayerPictures {
        // 置き場を借りずに番号を振る（借りられない回でも、番号が重ならない）。
        static NEXT: AtomicU64 = AtomicU64::new(0);
        LayerPictures {
            store: Rc::clone(store),
            layer: LayerId(NEXT.fetch_add(1, Ordering::Relaxed)),
            classes: RefCell::default(),
            look: Cell::new(None),
        }
    }

    /// この場所のフレームの始まり。札の落ちた絵を貸せるようにし、拡大率か合成の色空間が
    /// 前と違えば、この場所の控えを全部捨てる。
    pub(super) fn begin_frame(&self, scale: f32, compose: ComposeMode) {
        let Some(mut store) = self.open() else {
            return;
        };
        let look = Some((scale, compose));
        if self.look.replace(look) != look {
            store.pool.retain(|p| p.layer != self.layer);
        }
        for picture in &mut store.pool {
            picture.idle |= picture.layer == self.layer && !picture.held();
        }
    }

    /// 描けたフレームの終わりか、描き手の片付け。控えを上限に収める。
    pub(crate) fn end_frame(&self) {
        if let Some(mut store) = self.open() {
            store.trim_pool();
        }
    }

    /// 縦横 `size` の描き先を控えから借りる。貸せる絵が無ければ作る。
    ///
    /// 絵の寸で画素が変わる使い方なら `exact` を真にする（同じ寸の絵だけを貸し、切り上げずに作る）。
    /// 中身は不定なので、呼び手は描く前に全面を消す。失敗の記録は呼び手が残す。
    pub(super) fn take(
        &self,
        dc: &ID2D1DeviceContext,
        size: (u32, u32),
        format: DXGI_FORMAT,
        of: PictureUse,
        exact: bool,
    ) -> windows_core::Result<Picture> {
        debug_assert!(exact || of != PictureUse::Moving);
        #[cfg(test)]
        if super::record::REUSE_OFF.get() {
            let picture = new_picture(dc, size, format)?;
            self.tally(|store| store.count(of, true));
            return Ok(picture);
        }
        let Some(lent) = self
            .open()
            .map(|mut store| store.lend(self.layer, size, format, of, exact))
        else {
            return new_picture(dc, size, format);
        };
        if let Some(picture) = lent {
            #[cfg(test)]
            self.tally(|store| store.count(of, false));
            return Ok(picture);
        }
        let size = if exact {
            size
        } else {
            // SAFETY: 生きている DC の値を読むだけ。
            let most = unsafe { dc.GetMaximumBitmapSize() };
            (roomy(size.0, most), roomy(size.1, most))
        };
        // 絵を作る間は、置き場を借りたままにしない。
        let picture = new_picture(dc, size, format)?;
        if let Some(mut store) = self.open() {
            let mode = if format == intermediate_format(ComposeMode::F16) {
                ComposeMode::F16
            } else {
                ComposeMode::U8
            };
            let used = store.tick();
            store.pool.push(RowPicture {
                bitmap: picture.bitmap.clone(),
                hold: picture.hold.clone(),
                layer: self.layer,
                format,
                size,
                bytes: u64::from(size.0) * u64::from(size.1) * pixel_bytes(mode) as u64,
                of,
                exact,
                idle: false,
                used,
            });
            #[cfg(test)]
            store.count(of, true);
        }
        Ok(picture)
    }

    /// 使い終わった続きの絵と焼く下敷きを、すぐに貸せるようにする（どの命令の列もこの 2 つを参照しない）。
    ///
    /// 呼んでよいのは、描いた `EndDraw` が通った後だけ。
    pub(super) fn finish_art(&self) {
        let Some(mut store) = self.open() else {
            return;
        };
        let work = |p: &&mut RowPicture| {
            let used = matches!(p.of, PictureUse::Art | PictureUse::Bake) && !p.idle;
            used && p.layer == self.layer && !p.held()
        };
        #[cfg(test)]
        let mut given_back = 0;
        for picture in store.pool.iter_mut().filter(work) {
            picture.idle = true;
            #[cfg(test)]
            {
                given_back += 1;
            }
        }
        #[cfg(test)]
        {
            store.given_back += given_back;
        }
    }

    /// 置き場を借りる。もう借りているなら `error!` を残して `None`。
    fn open(&self) -> Option<RefMut<'_, PictureStore>> {
        let store = self.store.try_borrow_mut();
        if store.is_err() {
            tracing::error!(layer = self.layer.0, "字の絵の置き場をもう借りている");
        }
        store.ok()
    }

    fn release(&self) {
        if let Some(mut store) = self.open() {
            store.glyphs.retain(|key, _| key.layer != self.layer);
            store.pool.retain(|picture| picture.layer != self.layer);
        }
    }

    /// 鍵に入れる、この場所の番号。
    pub(super) fn layer(&self) -> LayerId {
        self.layer
    }

    #[cfg(test)]
    pub(super) fn tally(&self, add: impl FnOnce(&mut PictureStore)) {
        add(&mut self.store.borrow_mut());
    }

    #[cfg(test)]
    pub(super) fn fault(&self) -> Fault {
        self.store.borrow().fault
    }

    /// 較正の壊し方を当てた鍵。
    #[cfg(test)]
    pub(super) fn faulted(&self, mut key: GlyphKey) -> GlyphKey {
        if self.fault() == Fault::DropPlace {
            key.transform[4..].fill(0);
            key.origin = (0, 0);
        }
        key
    }

    /// 覚えた字の絵（使った順が新しくなる）。
    pub(super) fn glyph(&self, key: &GlyphKey) -> Option<GlyphKind> {
        debug_assert_eq!(key.layer, self.layer);
        let mut store = self.open()?;
        let now = store.tick();
        let entry = store.glyphs.get_mut(key)?;
        entry.used = now;
        Some(entry.kind.clone())
    }

    /// 覚える。1 件で上限を越えるなら絵を捨て、インクだけを覚えて `false`。
    pub(super) fn remember(&self, key: GlyphKey, mut entry: GlyphEntry) -> bool {
        debug_assert_eq!(key.layer, self.layer);
        debug_assert_eq!(key.face, face_address(&entry.face));
        let Some(mut store) = self.open() else {
            return false;
        };
        let fits = entry.bytes <= store.glyph_limit.0;
        if !fits && let GlyphKind::Color { bitmap, .. } = &mut entry.kind {
            *bitmap = None;
            entry.bytes = 0;
        }
        entry.used = store.tick();
        store.glyphs.insert(key, entry);
        store.trim_glyphs();
        fits
    }

    /// 表に在る種類。無ければ `ask` で聞いて覚える。
    pub(super) fn class(
        &self,
        face: &IDWriteFontFace,
        glyph: u16,
        paint_tree: bool,
        ask: impl FnOnce() -> GlyphClass,
    ) -> GlyphClass {
        let key = (face_address(face), glyph, paint_tree);
        let known = self.classes.borrow().get(&key).map(|(_, class)| *class);
        known.unwrap_or_else(|| {
            let class = ask();
            let mut classes = self.classes.borrow_mut();
            if classes.len() >= CLASS_LIMIT {
                classes.clear();
            }
            classes.insert(key, (face.clone(), class));
            class
        })
    }

    /// この場所の覚えと控えと種類の表を全部捨てる（フレームの失敗か、場所の片付け）。
    pub(crate) fn fail(&self) {
        self.release();
        self.classes.borrow_mut().clear();
    }
}

impl Drop for LayerPictures {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
#[path = "viewbox_draw_pictures_tests.rs"]
mod tests;
