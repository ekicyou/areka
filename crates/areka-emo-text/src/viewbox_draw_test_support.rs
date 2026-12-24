use super::ViewboxExecutor;
use super::nodes::LineNodes;
use crate::actor::test_support::{
    ecs_world, make_dispatcher_and_compositor, physical, render_frame, spawn_region_owner,
    spawn_reserved_slot,
};
use crate::actor::{TextArea, TextSlotBinding};
use crate::bindings::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_MAP_OPTIONS_READ, D2D1_MAPPED_RECT,
    D2D1_PIXEL_FORMAT, DXGI_ADAPTER_DESC, ID2D1CommandList, ID2D1DeviceContext, ID2D1Image,
    IDXGIDevice4,
};
use crate::canvas::{ChoiceLineContent, ContentCanvas, GlyphRunContent, Resident, ResidentContent};
use crate::draw::test_support::PASTA_FONT_NAMES;
use crate::draw::{FontCatalog, ResolvedFont};
use crate::layout::{
    GlyphMetrics, LayoutEngine, PositionedGlyph, PositionedLine, VisibleWindow, WrapPlan,
};
use crate::look::{StyleId, StyleTable, TextLook};
use crate::region::{ScaleContract, TextRegion};
use crate::state::{TextItem, TextLayerState};
use crate::surface::TextSurface;
use crate::viewbox::test_support::layout_canvas;
use crate::viewbox::{GlyphPose, PxRect};
use crate::writing::WritingMode;
use areka_parsers::balloon::{
    BalloonModel, Font, FontColor, Origin, ValidRect, WindowPosition, WordWrapPoint,
};
use areka_sakura::cluster::{cluster_count, clusters};
use areka_sakura::contract::{ActorKey, CueCommand, TalkCue, TimePoint, TimeSpan};
use bevy_ecs::hierarchy::Children;
use bevy_ecs::prelude::{Entity, World};
use windows_numerics::Matrix3x2;
use wintf::com::shared::{D2D1CommandList, DispatcherQueueController};
use wintf::ecs::color::{ComposeMode, intermediate_format, pixel_bytes, rows_to_bgra8};
use wintf::ecs::world::EcsWorld;
use wintf::ecs::{GraphicsCore, VisualDrawContent};

/// 描画の検証リグ（dispatcher/compositor/core/World の寿命を束ねる・headless）。
///
/// 区画（[`Rig::attach`]・[`Rig::region`]）は、wintf の段を持つ木の世界（[`Rig::tree_world`]）に置き、
/// その世界の装置（[`Rig::core`]）で記録する（装置が違う命令の列は描けない）。
pub(crate) struct Rig {
    // 木の世界の WUC の資源を dispatcher より先に落とす。
    tree: Option<EcsWorld>,
    // 木の世界の命令の列を記録した実行部（記録の DC）は木の世界より後に落とす。
    kept: Vec<ViewboxExecutor>,
    pub(crate) _dq: DispatcherQueueController,
}

/// 区画の持ち主と、その送りの節の下の行の節の同期の部品。
pub(crate) struct Region {
    pub(crate) owner: Entity,
    pub(crate) nodes: LineNodes,
}

impl Rig {
    pub(crate) fn new() -> Rig {
        let (_dq, _compositor) = make_dispatcher_and_compositor();
        Rig {
            tree: None,
            kept: Vec::new(),
            _dq,
        }
    }

    /// 描画の木の世界（装置と WUC の資源を入れた wintf の世界・初めて引いたときに作る）。
    pub(crate) fn tree_world(&mut self) -> &mut World {
        self.tree.get_or_insert_with(ecs_world).world_mut()
    }

    /// 木の世界に、物理寸 ceil(image × k) の区画の持ち主 `name` と送りの節を置く。
    pub(crate) fn region(&mut self, name: &str, image_size: (u32, u32), k: f32) -> Region {
        let (_, owner, scroll) =
            spawn_region_owner(self.tree_world(), name, physical(image_size, k));
        Region {
            owner,
            nodes: LineNodes::new(scroll),
        }
    }

    /// 木の世界の装置。
    pub(crate) fn core(&mut self) -> &GraphicsCore {
        self.tree_world().resource::<GraphicsCore>()
    }

    /// 木の世界に窓と差し込み口を組み、image px 原寸と k から区画の TextSurface を付ける
    /// （物理寸＝ceil(image × k)・offset (0,0)）。
    pub(crate) fn attach(&mut self, image_size: (u32, u32), k: f32) -> TextSurface {
        let world = self.tree_world();
        let (window, slot) = spawn_reserved_slot(world);
        let physical = physical(image_size, k);
        let binding = TextSlotBinding::new(slot, window, k, physical, image_size);
        TextSurface::attach(world, &binding, &TextArea::flat(physical, (0.0, 0.0)))
            .expect("TextSurface::attach 失敗")
    }

    /// 木の世界の命令の列を記録した実行部を、木の世界が落ちるまで生かす。
    pub(crate) fn keep(&mut self, exec: ViewboxExecutor) {
        self.kept.push(exec);
    }

    /// 木の世界の描画の係を 1 回回し、区画の入れ物を読む（BGRA 密配列）。
    pub(crate) fn read(&mut self, surface: &TextSurface) -> Vec<u8> {
        let world = self.tree_world();
        render_frame(world);
        surface.read_back(world).expect("read_back 失敗")
    }
}

/// テスト用 BalloonModel（幾何のみ・origin (0,0)・font 高さ指定可・validrect 全域）。
pub(crate) fn geo_model(font_height: Option<u32>) -> BalloonModel {
    BalloonModel::new(
        WindowPosition::new(None, None),
        Origin::new(Some(0), Some(0)),
        WordWrapPoint::new(None, None),
        ValidRect::new(None, None, None, None),
        Font::new(None, font_height, FontColor::new(None, None, None)),
        None,
        None,
    )
}

/// フォント名＋高さを明示した live-diff 用 BalloonModel（**origin 未指定**・validrect 全域）。
/// validrect が面の全域（左上 (0,0) から右下まで）なので (0,0) は範囲内（両端を含む）。origin (0,0) を
/// 明示すると宣言がそのまま用いられて面の左上から書き始まり、vertical_rl は列送りが −x ゆえ列が面外
/// （負の x）へ描かれてしまう。そのため origin は None にして、未宣言時の縮退＝書字開始角
/// （horizontal_tb/vertical_lr＝validrect 左上・vertical_rl＝右上）へ委ねる。
/// 既定フォントは `name=None`＝ＭＳ ゴシック。
pub(super) fn live_diff_model_font(name: Option<&str>, font_height: Option<u32>) -> BalloonModel {
    BalloonModel::new(
        WindowPosition::new(None, None),
        Origin::new(None, None),
        WordWrapPoint::new(None, None),
        ValidRect::new(None, None, None, None),
        Font::new(
            name.map(str::to_owned),
            font_height,
            FontColor::new(None, None, None),
        ),
        None,
        None,
    )
}

/// 文字列→グリフ item 列（クラスタの定義点で切る＝本番の cue の適用と同じ切り方）。
pub(crate) fn glyph_items(s: &str) -> Vec<TextItem> {
    clusters(s).map(TextItem::glyph).collect()
}

/// items→(canvas, visible_window)（純粋レイアウト・FixedMetrics・visible は全量）。
pub(super) fn build(
    items: &[TextItem],
    region: &TextRegion,
    mode: WritingMode,
    font_height: f32,
) -> (ContentCanvas, VisibleWindow) {
    let (lines, canvas) = layout_canvas(items, region, mode, font_height);
    let window = LayoutEngine::visible_window(&lines, region, mode);
    (canvas, window)
}

/// 読み戻しの画素（BGRA の 4 成分ずつ）。
pub(crate) fn floats(bytes: &[u8]) -> Vec<[f32; 4]> {
    let pixels = bytes.as_chunks::<4>().0.iter();
    pixels.map(|p| p.map(f32::from)).collect()
}

/// `slack` 階調より離れた画素の数と、離れの最大。
pub(crate) fn apart(want: &[[f32; 4]], got: &[[f32; 4]], slack: f32) -> (usize, f32) {
    assert_eq!(want.len(), got.len(), "同じ寸の画素");
    let off = want.iter().zip(got).map(|(a, b)| {
        let each = a.iter().zip(b).map(|(a, b)| (a - b).abs());
        each.fold(0.0f32, f32::max)
    });
    off.fold((0, 0.0), |(n, most), d| {
        (n + usize::from(d > slack), most.max(d))
    })
}

/// 寸 `size` の定位置の字の絵 `home` を、的の物理ピクセルの姿 `pose` のとおり動かして `canvas` に重ねる
/// （ずれだけなら整数へ丸め、傾きがあれば中心のまわりに回して線形に補う。D2D を使わない期待の画素）。
pub(crate) fn lay_posed(
    canvas: &mut [[f32; 4]],
    home: &[[f32; 4]],
    size: (u32, u32),
    pose: &GlyphPose,
    opacity: f32,
) {
    let at = |x: i32, y: i32| {
        let inside = x >= 0 && y >= 0 && x < size.0 as i32 && y < size.1 as i32;
        if inside {
            home[(y as u32 * size.0 + x as u32) as usize]
        } else {
            [0.0; 4]
        }
    };
    let ((dx, dy), (cx, cy)) = (pose.offset, pose.center);
    let turn = (pose.tilt as f64).to_radians();
    // 回しても中心からの遠さは変わらないので、届きうる所だけを見る。
    let far = (0..).zip(home).filter(|(_, p)| p[3] > 0.0).map(|(i, _)| {
        let (x, y) = ((i % size.0) as f32, (i / size.0) as f32);
        (x + 0.5 - cx).hypot(y + 0.5 - cy) + 2.0
    });
    let far = far.fold(0.0, f32::max);
    let span = |middle: f32, end: u32| {
        (middle - far).max(0.0) as i32..((middle + far).ceil().max(0.0) as i32).min(end as i32)
    };
    for y in span(cy + dy, size.1) {
        for x in span(cx + dx, size.0) {
            let source = if pose.tilt == 0.0 {
                at(x - dx.round() as i32, y - dy.round() as i32)
            } else {
                let px = (x as f32 + 0.5 - cx - dx) as f64;
                let py = (y as f32 + 0.5 - cy - dy) as f64;
                let sx = px * turn.cos() + py * turn.sin() + cx as f64 - 0.5;
                let sy = py * turn.cos() - px * turn.sin() + cy as f64 - 0.5;
                let (left, top) = (sx.floor(), sy.floor());
                let (fx, fy) = ((sx - left) as f32, (sy - top) as f32);
                let (left, top) = (left as i32, top as i32);
                let corners = [
                    (at(left, top), (1.0 - fx) * (1.0 - fy)),
                    (at(left + 1, top), fx * (1.0 - fy)),
                    (at(left, top + 1), (1.0 - fx) * fy),
                    (at(left + 1, top + 1), fx * fy),
                ];
                std::array::from_fn(|c| corners.iter().map(|(p, w)| p[c] * w).sum())
            };
            let under = &mut canvas[(y as u32 * size.0 + x as u32) as usize];
            let cover = source[3] / 255.0 * opacity;
            for (u, s) in under.iter_mut().zip(source) {
                *u = s * opacity + *u * (1.0 - cover);
            }
        }
    }
}

/// 非透明ピクセル数（BGRA 密配列の α≠0）。
pub(crate) fn opaque_count(bytes: &[u8]) -> usize {
    bytes.chunks_exact(4).filter(|px| px[3] != 0).count()
}

/// 「文字色（黒）でも背景（透明）でもない色」の画素数: α≠0 かつ B/G/R のいずれか＞0
/// （premultiplied の黒は 0,0,0 なので、黒の文字の縁の半透明も数えない）。
pub(super) fn colored_count(bytes: &[u8]) -> usize {
    bytes
        .chunks_exact(4)
        .filter(|px| px[3] != 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0))
        .count()
}

/// Segoe UI Emoji が引けなければ理由を添えて失敗にする（飛ばして緑にしない）。
/// 色の判定は代替フォントの色つきの字形を前提にするので、色を判定するテストの先頭で呼ぶ。
pub(super) fn require_segoe_ui_emoji(fonts: &FontCatalog) {
    if fonts.family_for(&["Segoe UI Emoji".to_string()]).is_none() {
        panic!(
            "Segoe UI Emoji が見つからない——Windows 10/11 の同梱フォントなので、無いのは環境の異常か\
             家族名の綴りの誤り（調査 2026-09-29 では `Some(\"Segoe UI Emoji\")`）"
        );
    }
}

/// ブロック軸（行送り軸）方向のインク範囲 `(near, far)`（物理 px・両端含む・インクなしは `None`）。
/// horizontal_tb＝y（上端〜下端）・vertical_rl/lr＝x（左端〜右端）——スクロールで content が
/// 動く軸。k≠1.0 の許容差比較でインク位置差を測る。
pub(super) fn block_axis_ink_span(
    bytes: &[u8],
    w: u32,
    h: u32,
    mode: WritingMode,
) -> Option<(u32, u32)> {
    block_axis_ink_span_in(bytes, w, h, mode, 0..u32::MAX)
}

/// [`block_axis_ink_span`] をブロック軸の帯 `band`（物理 px・半開区間）の中の墨だけで測る。
pub(super) fn block_axis_ink_span_in(
    bytes: &[u8],
    w: u32,
    h: u32,
    mode: WritingMode,
    band: std::ops::Range<u32>,
) -> Option<(u32, u32)> {
    let mut lo: Option<u32> = None;
    let mut hi: u32 = 0;
    for y in 0..h {
        for x in 0..w {
            if bytes[((y * w + x) * 4 + 3) as usize] != 0 {
                let b = match mode {
                    WritingMode::HorizontalTb => y,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => x,
                };
                if !band.contains(&b) {
                    continue;
                }
                lo = Some(lo.map_or(b, |v| v.min(b)));
                hi = hi.max(b);
            }
        }
    }
    lo.map(|l| (l, hi))
}

/// example の共有の台本（行 1「おっはよー！」・行 2「めっちゃええ朝やん！」・行 3「今日もいくでー！」・
/// あふれを起こす短い行「ほな」9 本）を `state` へ積む。`at` は行 1・行 2・行 3・短い行の各 cue の
/// 時刻（行の前の改行も同じ時刻）。reveal は配送 duration 由来なので、
/// Text へ字数 × `interval` を焼き込むと 1 字ずつ `interval` の間隔で見える。
pub(super) fn apply_fixture_script(
    state: &mut TextLayerState,
    actor: &ActorKey,
    at: [TimeSpan; 4],
    interval: TimeSpan,
) {
    let cue = |at: TimeSpan, command: CueCommand| {
        let duration = match &command {
            CueCommand::Text(t) => interval.mul_div(cluster_count(t) as u64, 1),
            _ => TimeSpan::ZERO,
        };
        TalkCue::scheduled(TimePoint::ZERO, at, actor.clone(), command, duration)
    };
    let newline = || CueCommand::NewLine { ratio: 1.0 };
    state.apply_cue(&cue(at[0], CueCommand::Text("おっはよー！".into())));
    state.apply_cue(&cue(at[1], newline()));
    state.apply_cue(&cue(at[1], CueCommand::Text("めっちゃええ朝やん！".into())));
    state.apply_cue(&cue(at[2], newline()));
    state.apply_cue(&cue(at[2], CueCommand::Text("今日もいくでー！".into())));
    for _ in 0..9 {
        state.apply_cue(&cue(at[3], newline()));
        state.apply_cue(&cue(at[3], CueCommand::Text("ほな".into())));
    }
}

/// items の先頭 `visible` 字を配置し、(行, canvas, 可視窓) を返す（描画の檻の 1 フレームの組み立て）。
pub(crate) fn layout_frame(
    items: &[TextItem],
    visible: usize,
    region: &TextRegion,
    mode: WritingMode,
    font_height: f32,
    metrics: &dyn GlyphMetrics,
    wrap: WrapPlan<'_>,
) -> (Vec<PositionedLine>, ContentCanvas, VisibleWindow) {
    let lines = LayoutEngine::layout(items, visible, region, mode, font_height, metrics, wrap);
    let canvas = ContentCanvas::from_layout(&lines, region, mode);
    let window = LayoutEngine::visible_window(&lines, region, mode);
    (lines, canvas, window)
}

/// `state` の `actor` を時刻 `t` まで見せた 1 フレーム（文字単位の折返し）。
/// 返り値は (見せた字の数, 行, canvas, 可視窓)。
pub(super) fn state_frame(
    state: &TextLayerState,
    actor: &ActorKey,
    t: TimePoint,
    region: &TextRegion,
    mode: WritingMode,
    font_height: f32,
    metrics: &dyn GlyphMetrics,
) -> (usize, Vec<PositionedLine>, ContentCanvas, VisibleWindow) {
    let items: Vec<TextItem> = state
        .actor_state(actor)
        .map(|s| s.items().to_vec())
        .unwrap_or_default();
    let visible = state.visible_glyphs(actor, t);
    let (lines, canvas, window) = layout_frame(
        &items,
        visible,
        region,
        mode,
        font_height,
        metrics,
        WrapPlan::CharByChar,
    );
    (visible, lines, canvas, window)
}

/// 新しい区画と実行部へ 1 フレームだけ描いた画素（積み上げた区画の画素と比べる基準）。
pub(crate) fn fresh_pixels(
    rig: &mut Rig,
    image: (u32, u32),
    canvas: &ContentCanvas,
    window: &VisibleWindow,
    font: &ResolvedFont,
    mode: WritingMode,
    contract: &ScaleContract,
) -> Vec<u8> {
    let mut surface = rig.attach(image, contract.scale);
    let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
    exec.render(
        canvas,
        window,
        font,
        mode,
        contract,
        &mut surface,
        rig.tree_world(),
    )
    .expect("render 失敗");
    let pixels = rig.read(&surface);
    rig.keep(exec);
    pixels
}

/// 送りの節の子の 1 行（命令の列・描く範囲）。
#[derive(Clone)]
pub(crate) struct ShownRow {
    pub(crate) list: D2D1CommandList,
    pub(crate) area: PxRect,
}

/// 送りの節 `scroll` の子の行（並びの順）。
pub(crate) fn shown_rows(world: &World, scroll: Entity) -> Vec<ShownRow> {
    let rows = world.get::<Children>(scroll).expect("行の節");
    rows.iter()
        .filter_map(|row| world.get::<VisualDrawContent>(*row))
        .map(|content| {
            let at = content.local_aabb.0;
            ShownRow {
                list: content.command_list.clone(),
                area: PxRect {
                    left: at.left as i32,
                    top: at.top as i32,
                    right: at.right as i32,
                    bottom: at.bottom as i32,
                },
            }
        })
        .collect()
}

/// 行の命令の列を、物理ピクセルの `window` だけ透明な的へ再生した画素（8 ビットへ直さない）。
/// `dc` は、列を記録したのと同じ装置のもの。
pub(crate) fn replay<'a>(
    dc: &ID2D1DeviceContext,
    lists: impl IntoIterator<Item = &'a D2D1CommandList>,
    window: PxRect,
    compose: ComposeMode,
) -> Vec<u8> {
    let size = (
        (window.right - window.left) as u32,
        (window.bottom - window.top) as u32,
    );
    draw_offscreen_raw(dc, size, compose, || {
        let at = Matrix3x2::translation(-window.left as f32, -window.top as f32);
        for list in lists {
            // SAFETY: 同じ装置で記録して閉じた命令の列を、描いている最中に再生する。
            unsafe {
                dc.SetTransform(&at);
                dc.DrawImage(
                    list.as_interface::<ID2D1CommandList>(),
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
            }
        }
    })
}

/// 物理寸 `size` の D2D の的へ、透明に消してから `draw` で描き、密な BGRA（幅×4 バイトの行）で
/// 読み戻す。記録した命令の列の再生と、D2D の直描きとの対照に使う（区画も木も通さない）。
pub(crate) fn draw_offscreen(
    dc: &ID2D1DeviceContext,
    size: (u32, u32),
    draw: impl FnOnce(),
) -> Vec<u8> {
    draw_offscreen_in(dc, size, ComposeMode::U8, draw)
}

/// [`draw_offscreen`] の的を合成の色空間 `mode` の形式にし、読み戻しを 8 ビットの BGRA へ直す。
pub(crate) fn draw_offscreen_in(
    dc: &ID2D1DeviceContext,
    size: (u32, u32),
    mode: ComposeMode,
    draw: impl FnOnce(),
) -> Vec<u8> {
    let raw = draw_offscreen_raw(dc, size, mode, draw);
    rows_to_bgra8(&raw, size.0 * pixel_bytes(mode) as u32, size, mode)
}

/// [`draw_offscreen_in`] の、8 ビットへ直さない生の画素（行を詰める）。
pub(crate) fn draw_offscreen_raw(
    dc: &ID2D1DeviceContext,
    size: (u32, u32),
    mode: ComposeMode,
    draw: impl FnOnce(),
) -> Vec<u8> {
    let (w, h) = size;
    let props = |options| D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: intermediate_format(mode),
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    let extent = D2D_SIZE_U {
        width: w,
        height: h,
    };
    // SAFETY: 的の bitmap を作り、生きている DC の的にして 1 回の BeginDraw/EndDraw の間だけ描く。
    // `props` は各呼び出しの間だけ生きれば足りる。
    let target = unsafe {
        dc.CreateBitmap(extent, None, 0, &props(D2D1_BITMAP_OPTIONS_TARGET))
            .expect("target")
    };
    // SAFETY: 生きている DC に生きている的を設定して描き始め、`draw` の後で必ず EndDraw と的の解除を呼ぶ。
    unsafe {
        dc.SetTarget(&target);
        dc.BeginDraw();
        dc.Clear(None);
    }
    draw();
    // SAFETY: 直前の BeginDraw と対の EndDraw と、的の解除。
    let end = unsafe { dc.EndDraw(None, None) };
    unsafe { dc.SetTarget(None::<&ID2D1Image>) };
    end.ok().expect("EndDraw");

    // SAFETY: CPU 読み出し用の bitmap へ的を写し、`Map` が返す行の並び（pitch 以上の幅・最後の行は
    // 幅ぶんだけ）を読んで `Unmap` する。写像は `Unmap` まで有効。
    unsafe {
        let cpu = dc
            .CreateBitmap(
                extent,
                None,
                0,
                &props(D2D1_BITMAP_OPTIONS_CANNOT_DRAW | D2D1_BITMAP_OPTIONS_CPU_READ),
            )
            .expect("cpu bitmap");
        cpu.CopyFromBitmap(None, &target, None)
            .ok()
            .expect("CopyFromBitmap");
        let mut mapped = D2D1_MAPPED_RECT::default();
        cpu.Map(D2D1_MAP_OPTIONS_READ, &mut mapped)
            .ok()
            .expect("Map");
        let (pitch, wide) = (mapped.pitch as usize, w as usize * pixel_bytes(mode));
        let len = pitch * (h as usize).saturating_sub(1) + wide;
        let rows = std::slice::from_raw_parts(mapped.bits, len);
        let dense = rows.chunks(pitch).map(|row| &row[..wide]);
        let dense = dense.collect::<Vec<_>>().concat();
        cpu.Unmap().ok().expect("Unmap");
        dense
    }
}

/// 同じ寸（`w`×`h`）の 2 つの読み戻しで食い違う行の y の一覧。
pub(super) fn diff_rows(a: &[u8], b: &[u8], w: u32, h: u32) -> Vec<u32> {
    let row = |y: u32| ((y * w) * 4) as usize..(((y + 1) * w) * 4) as usize;
    (0..h).filter(|&y| a[row(y)] != b[row(y)]).collect()
}

/// canvas の GlyphRun 住人だけを `choice(run)` の Choice 住人へ写す（transform・effects と
/// ほかの住人はそのまま）。選択肢の帯の檻が GlyphRun の canvas から Choice の canvas を作る。
pub(super) fn choice_canvas_from(
    canvas: &ContentCanvas,
    choice: impl Fn(&GlyphRunContent) -> ChoiceLineContent,
) -> ContentCanvas {
    let residents = canvas
        .residents
        .iter()
        .map(|r| match &r.content {
            ResidentContent::GlyphRun(run) => Resident {
                content: ResidentContent::Choice(choice(run)),
                transform: r.transform,
                effects: r.effects,
            },
            _ => r.clone(),
        })
        .collect();
    ContentCanvas {
        residents,
        size: canvas.size,
    }
}

/// 塗りの色（premultiplied BGRA・α=255）＝ `SquareFill { fill: (105, 25, 25) }`。
pub(super) const FILL_BGRA: [u8; 4] = [25, 25, 105, 255];

/// 列 `x0..x1`（全 y）の画素のうち `pred` が真のものを数える（BGRA 密配列・幅 `w`）。
pub(super) fn count_in_x_band(
    bytes: &[u8],
    w: u32,
    x0: u32,
    x1: u32,
    pred: impl Fn(&[u8]) -> bool,
) -> usize {
    bytes
        .chunks_exact(4)
        .enumerate()
        .filter(|(i, px)| {
            let x = *i as u32 % w;
            x >= x0 && x < x1 && pred(px)
        })
        .count()
}

/// premultiplied BGRA 密配列の全域から、指定 BGRA を持つ画素の x 範囲（左端, 右端）を返す。
pub(super) fn bgra_x_span(bytes: &[u8], w: u32, h: u32, target: [u8; 4]) -> Option<(u32, u32)> {
    let mut span: Option<(u32, u32)> = None;
    for x in 0..w {
        let hit = (0..h).any(|y| {
            let o = ((y * w + x) * 4) as usize;
            bytes[o..o + 4] == target
        });
        if hit {
            span = Some(match span {
                None => (x, x),
                Some((l, _)) => (l, x),
            });
        }
    }
    span
}

/// premultiplied BGRA 密配列の全域から、指定 BGRA を持つ画素の y 範囲（上端, 下端）を返す。
pub(super) fn bgra_y_span(bytes: &[u8], w: u32, h: u32, target: [u8; 4]) -> Option<(u32, u32)> {
    let rows: Vec<u32> = (0..h)
        .filter(|&y| {
            (0..w).any(|x| {
                let o = ((y * w + x) * 4) as usize;
                bytes[o..o + 4] == target
            })
        })
        .collect();
    Some((*rows.first()?, *rows.last()?))
}

/// 帯の読み戻しの書体（本番と同じ解決に通す）と、引けるはずの書体の名前（違えば赤）。ぱすたの
/// `pasta_tategaki` の `font.name` は候補列のまま書き、`FontCatalog::pick` で先頭の「游ゴシック Medium」が
/// GDI の名前として引け、その家族名「Yu Gothic」になる。
pub(super) const R_FONTS: [(&str, &str); 2] = [
    ("Yu Gothic UI", "Yu Gothic UI"),
    (PASTA_FONT_NAMES, "Yu Gothic"),
];
/// ぱすたの測りと同じ 4 つの選択肢（列ごと）。
pub(super) const R_CHOICES: [&str; 4] = ["晴れてる", "雨だよ", "曇ってる", "ないしょ"];
/// 記録だけの横倒しの欧文の列（選択肢にしない・合否に入れない）。
pub(super) const R_LATIN: &str = "Ag";

/// 番号だけを与えたグリフ（位置と送りは区間の切り出しに効かないので 0）。
pub(super) fn glyph(text: &str, style: StyleId) -> PositionedGlyph {
    PositionedGlyph {
        text: text.into(),
        inline_pos: 0.0,
        advance: 0.0,
        style,
    }
}

/// 番号 1 に `look` を積んだ表を返す（`intern` 経由＝本番と同じ畳み込み規則）。
pub(super) fn table_with(look: &TextLook, default: &TextLook) -> (StyleTable, StyleId) {
    let mut table = StyleTable::default();
    let id = table.intern(look, default);
    assert_ne!(
        id,
        StyleId::DEFAULT,
        "検査用の見た目は既定と異なる（番号 0 に畳み込まれると檻が空振りする）"
    );
    (table, id)
}

/// 線の読み戻しの 3 枚: ⑴ 既定の見た目に `stroke` を当てたバルーンの飾りの無い行、
/// ⑵ 既定のままのバルーンで全部の字に同じ線つきの見た目を積んだ行、⑶ 既定のままの飾りの無い行。
/// 同じ寸の面へ `render_styled` で 1 フレーム描いて読み戻す（実 GPU）。⑴ と ⑵ は同じ線が出て
/// バイトで一致し、⑶ とは違う（線が出ている）はず。
pub(super) fn default_and_decorated_strokes(stroke: fn(&mut TextLook)) -> [Vec<u8>; 3] {
    let mut rig = Rig::new();
    let image = (60u32, 20u32);
    let mode = WritingMode::HorizontalTb;
    let plain_font = ResolvedFont::resolve(&geo_model(Some(10)));
    let region = TextRegion::resolve(&geo_model(Some(10)), image, mode);
    let contract = ScaleContract::new(1.0, None);
    let (plain, window) = build(&glyph_items("あい"), &region, mode, 10.0);

    let mut look = plain_font.looks.default.clone();
    stroke(&mut look);
    let mut stroked_font = plain_font.clone();
    stroked_font.looks.default = look.clone();
    let (styles, id) = table_with(&look, &plain_font.looks.default);
    let mut decorated = plain.clone();
    for r in &mut decorated.residents {
        if let ResidentContent::GlyphRun(run) = &mut r.content {
            std::sync::Arc::make_mut(&mut run.glyphs)
                .iter_mut()
                .for_each(|g| g.style = id);
        }
    }

    let mut shoot = |canvas: &ContentCanvas, font: &ResolvedFont, styles: &StyleTable| {
        let mut surface = rig.attach(image, 1.0);
        let mut exec = ViewboxExecutor::new(rig.core()).expect("ViewboxExecutor::new 失敗");
        exec.render_styled(
            canvas,
            &window,
            font,
            mode,
            &contract,
            &mut surface,
            rig.tree_world(),
            styles,
        )
        .expect("render_styled 失敗");
        rig.read(&surface)
    };
    [
        shoot(&plain, &stroked_font, &StyleTable::default()),
        shoot(&decorated, &plain_font, &styles),
        shoot(&plain, &plain_font, &StyleTable::default()),
    ]
}

/// `area` を不透明の赤で塗る命令の列。
pub(crate) fn filled(core: &GraphicsCore, area: PxRect) -> D2D1CommandList {
    let recording = core
        .d2d_device()
        .expect("d2d device")
        .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        .expect("記録の DC");
    let dc = recording.as_interface::<ID2D1DeviceContext>();
    // SAFETY: 記録用の DC で命令の列を 1 本記録して閉じる。DC は列より先に落ちるが、塗りだけの列は WARP でも安全。
    unsafe {
        let list = dc.CreateCommandList().expect("命令の列");
        dc.SetTarget(&list);
        dc.BeginDraw();
        let red = D2D1_COLOR_F {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let brush = dc.CreateSolidColorBrush(&red, None).expect("筆");
        let rect = D2D_RECT_F {
            left: area.left as f32,
            top: area.top as f32,
            right: area.right as f32,
            bottom: area.bottom as f32,
        };
        dc.FillRectangle(&rect, &brush);
        dc.EndDraw(None, None).ok().expect("EndDraw");
        list.Close().ok().expect("Close");
        D2D1CommandList::new(list)
    }
}

/// ソフトウェアの描画装置（WARP・Basic Render Driver）なら失敗する。
pub(crate) fn require_hardware(core: &GraphicsCore) {
    let device: &IDXGIDevice4 = core.dxgi().expect("DXGI の装置").as_interface();
    let mut desc = DXGI_ADAPTER_DESC::default();
    // SAFETY: 生きている装置から持ち主の GPU を引き、その説明を局所の値へ書かせるだけ。
    unsafe {
        let adapter = device.GetAdapter().expect("GetAdapter");
        adapter.GetDesc(&mut desc).ok().expect("GetDesc");
    }
    let software = (desc.VendorId, desc.DeviceId) == (0x1414, 0x8c);
    assert!(!software, "ソフトウェアの描画装置では比べない");
}

/// 寸 `size`・形式 `mode` の生の画素 2 枚で、1 バイトでも違う画素の数。
///
/// 8 ビットへ直した `F16` の画素（[`draw_offscreen_in`] の戻り）は、違いが隠れるので長さで断る。
fn pixels_apart(size: (u32, u32), mode: ComposeMode, a: &[u8], b: &[u8]) -> usize {
    let bytes = pixel_bytes(mode);
    let whole = size.0 as usize * size.1 as usize * bytes;
    assert_eq!([a.len(), b.len()], [whole; 2], "{mode:?} の生の画素の長さ");
    if a == b {
        return 0;
    }
    let pixels = |raw| <[u8]>::chunks_exact(raw, bytes);
    pixels(a).zip(pixels(b)).filter(|(a, b)| a != b).count()
}

/// 不透明で、青と赤が大きく離れた画素の数（`U8`。字の色には無い。効果の色は数えてしまう）。
pub(crate) fn colored(px: &[u8]) -> usize {
    let px = px.as_chunks::<4>().0.iter();
    px.filter(|p| p[3] == 255 && p[0].abs_diff(p[2]) > 60)
        .count()
}

/// 生の画素がバイトで一致する（1 回でも違えば、描き直さずに失敗する）。
pub(crate) fn same_pixels(
    what: &str,
    size: (u32, u32),
    mode: ComposeMode,
    want: &[u8],
    got: &[u8],
) {
    let n = pixels_apart(size, mode, want, got);
    assert_eq!(n, 0, "{what}: 違う画素 {n}");
}

/// 比べる回数の上限（[`same_colr_pixels`]・[`differs`]）。
const ATTEMPTS: usize = 3;

/// COLR の層の見本だけに使う [`same_pixels`]。同じ描きでもまれに画素が違うので、違えば `draw` で両方を
/// 始めから描き直し、3 回とも違ったときだけ失敗する。たまにしか出ない誤りは見逃しうる。
pub(crate) fn same_colr_pixels(
    what: &str,
    size: (u32, u32),
    mode: ComposeMode,
    mut draw: impl FnMut() -> [Vec<u8>; 2],
) {
    for attempt in 1..=ATTEMPTS {
        let [want, got] = draw();
        let n = pixels_apart(size, mode, &want, &got);
        if n == 0 {
            return;
        }
        eprintln!("{what}: {attempt} 回目に違う画素 {n}");
    }
    panic!("{what}: {ATTEMPTS} 回とも画素が違う");
}

/// 較正: `draw` の 2 枚が 3 回とも違う（まれな違いを合格に数えない）。
pub(crate) fn differs(
    what: &str,
    size: (u32, u32),
    mode: ComposeMode,
    mut draw: impl FnMut() -> [Vec<u8>; 2],
) {
    for attempt in 1..=ATTEMPTS {
        let [want, got] = draw();
        let n = pixels_apart(size, mode, &want, &got);
        assert!(n > 0, "{what}: {attempt} 回目に画素が違わない");
    }
}

/// `from` から `long` の間を 64 に刻み、`shot` の絵が切り替わる値（切り替わった後の最初の `f32`）を集める。
///
/// どの位置も 2 回描いて同じ絵になることを確かめる。違う・1 つの刻みに切り替わりが多すぎる・1 つも無い、は失敗。
pub(crate) fn switches(from: f32, long: f32, mut shot: impl FnMut(f32) -> Vec<u8>) -> Vec<f32> {
    const STEPS: usize = 64;
    const MOST_IN_A_STEP: usize = 8;
    let mut sure = |at: f32| {
        let picture = shot(at);
        assert!(picture == shot(at), "位置 {at:?}: 同じ描きの画素が違う");
        picture
    };
    let edge = |i: usize| from + long * i as f32 / STEPS as f32;
    let (mut low_picture, mut out) = (sure(from), Vec::new());
    for i in 0..STEPS {
        let (mut start, end) = (edge(i), edge(i + 1));
        let last = sure(end);
        let mut found = 0;
        // 刻みの終わりに着いたら、絵が `last` と違っても終える（まれな違いを拾った `last` では等しくならない）。
        while start < end && low_picture != last {
            assert!(
                found < MOST_IN_A_STEP,
                "位置 {start:?}: 1 つの刻みに切り替わりが {MOST_IN_A_STEP} 回より多い"
            );
            let (mut low, mut high) = (start, end);
            loop {
                let middle = low + (high - low) / 2.0;
                if middle <= low || middle >= high {
                    break;
                }
                if sure(middle) == low_picture {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            out.push(high);
            found += 1;
            (start, low_picture) = (high, sure(high));
        }
    }
    assert!(
        !out.is_empty(),
        "位置 {from:?} から {long:?} の間に絵の切り替わりが無い"
    );
    out
}
