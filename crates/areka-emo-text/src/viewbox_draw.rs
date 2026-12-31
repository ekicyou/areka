//! # viewbox_draw — ViewboxExecutor（COM 層・行の命令の列の記録と節の同期）
//!
//! 文字の区画の 1 フレームを、行の命令の列の記録と送りの節・行の節の同期へ落とす [`ViewboxExecutor`]。
//! 写しと露出した帯の描きは wintf が行い、本モジュールは描画面へ直に描かない。
//!
//! **層規律**: COM 層——UI スレッド専有。失敗は log-first（`tracing::error!`＋`Err`・当該フレーム
//! skip＝送りの位置は未確定）で扱い panic しない。
//!
//! ## 1 フレームの実行
//!
//! 「書式の確保 → 全住人の行 TextLayout の確保と実測インクはみ出しの収集 → 送りの位置・行の範囲と
//! 集まり → 鍵の変わった行だけ命令の列へ記録 → 送りの節と行の節の同期」
//! （`viewbox_draw_render.rs`・`viewbox_draw_record.rs`）。
//!
//! ## 行の記録の正準列
//!
//! `scale(k)` の下で印の帯と枠 → 字 → 下線 → 行の中の印の順に記録する。行 TextLayout は
//! [`LineLayoutStore`] 経由で、確定行（内容不変）は再生成しない。format（[`create_text_format`]＋
//! 再利用規律）・専用 D2D DC（`D2D1_DEVICE_CONTEXT_OPTIONS_NONE`）は wintf の共有 DC の描画状態を
//! 汚さない。

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use areka_emo_present::balloon_marker::MarkerImage;

use wintf::com::shared::{D2D1DeviceContext, D2D1SolidColorBrush};
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::ComposeMode;
use wintf::ecs::types::ColorF;

use crate::TextLayerError;
use crate::bindings::{
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS, ID2D1Bitmap1, ID2D1DeviceContext,
    IDWriteFactory2, IDWriteTextFormat,
};
use crate::draw::{FontCatalog, LineLayoutStore, TEXT_DRAW_OPTIONS};
use crate::look::TextLook;
use crate::surface::{device_err, none_err};
use crate::viewbox::{ScrollPlanner, ScrollState};
use crate::writing::WritingMode;
// `render`（テストだけの入口）の引数の型。
use crate::draw::ResolvedFont;
#[cfg(test)]
use crate::{
    canvas::ContentCanvas, layout::VisibleWindow, look::StyleTable, region::ScaleContract,
    surface::TextSurface,
};

#[path = "viewbox_draw_decoration.rs"]
mod decoration;
#[path = "viewbox_draw_fade.rs"]
mod fade;
#[path = "viewbox_draw_glyphs.rs"]
mod glyphs;
#[path = "viewbox_draw_nodes.rs"]
pub(crate) mod nodes;
#[path = "viewbox_draw_pictures.rs"]
mod pictures;
#[cfg(any(test, feature = "test-support"))]
pub use pictures::drop_unused_pictures;
pub(crate) use pictures::{LayerPictures, pictures_in};
#[path = "viewbox_draw_pose.rs"]
mod pose;
#[path = "viewbox_draw_record.rs"]
mod record;
#[path = "viewbox_draw_scroll_fade.rs"]
mod scroll_fade;
pub(crate) use record::RecordScratch;
#[cfg(test)]
pub(crate) use record::{FAIL_ROW, REUSE_OFF};
#[path = "viewbox_draw_render.rs"]
mod render;
#[path = "viewbox_draw_underline.rs"]
mod underline;
#[cfg(test)]
pub(crate) use underline::FAIL_RECORDING;

use decoration::BrushCache;

/// 行 TextLayout format と行キャッシュの前提（既定の見た目の全項目と writing_mode）。書式を決める
/// 値（候補列・高さ・太字・斜体）に加え、行に焼く既定の打ち消し線・行の線のはみ出しを決める既定の
/// 下線・既定の文字色も入れる。どれかが変わると、キャッシュ済み行レイアウトと
/// 描いた面の前提が崩れるため format と行キャッシュを組み直し、そのフレームを全域で描き直す。
type FormatKey = (TextLook, WritingMode);

/// 決定論観測用の描画統計（常時コンパイル・u64 加算のみ）。
///
/// 行の記録の回数と行の節の足し消しを数える（[`ViewboxExecutor::stats`]）。
#[derive(Clone, Copy, Debug, Default)]
pub struct DrawStats {
    /// 行の命令の列の累計記録回数（送りだけのフレームでは増えない）。
    pub line_records: u64,
    /// 行の節の累計の足し数。
    pub line_spawns: u64,
    /// 行の節の累計の消し数。
    pub line_despawns: u64,
    /// 行 TextLayout の累計生成回数（[`LineLayoutStore`] 経由・確定行は再生成しないことの檻）。
    pub line_layout_creations: u64,
    /// 消去の要求が立っていたフレームの累計回数。
    pub full_clears: u64,
}

/// 行の命令の列の記録と節の同期の実行部。
///
/// `render_styled` が 1 フレーム（送りの位置の決定→行の記録→節の同期→位置の確定）を実行し、
/// 変化有無を返す。デバイス失敗フレームは位置が未確定のまま次フレームで全部の行を記録し直す
/// （再試行安全）。UI スレッド専有（COM 層規律）。
pub struct ViewboxExecutor {
    /// 送りの位置の計画者（純粋・committed 位置と消去の要求を内部保持）。
    planner: ScrollPlanner,
    /// 行 TextLayout の生成・キャッシュストア（確定行は再生成しない）。
    line_store: LineLayoutStore,
    /// 行 TextLayout 生成用 factory（format 組み直しに使い続けるため本体にも保持）。
    dwrite: IDWriteFactory2,
    /// 専用 D2D DC（`D2D1_DEVICE_CONTEXT_OPTIONS_NONE`・wintf の共有 DC の描画状態を汚さない）。
    dc: D2D1DeviceContext,
    /// 描画/計測共用 format（[`create_text_format`] 経路・`FormatKey` 不変なら再利用）。
    format: Option<(FormatKey, IDWriteTextFormat)>,
    /// フォント候補列の解決台帳（計測器と共有できる）。`ensure_format` はこの台帳が
    /// 解決した家族名で書式を組むので、バルーン定義のカンマ区切り候補列が描画の側でも効く。
    fonts: Rc<FontCatalog>,
    /// 装飾の色ごとの塗りブラシの記憶（同じ色を毎フレーム作り直さない）。
    brushes: BrushCache,
    /// 行の中の印の絵の D2D の絵（絵の `Arc` の同一性を鍵に 1 枚だけ覚える・毎フレーム作り直さない）。
    /// 作れなかった絵は `None` を覚える（同じ絵で作り直して `error!` を毎フレーム残さない）。
    marker_bitmap: Option<(Arc<MarkerImage>, Option<ID2D1Bitmap1>)>,
    /// 既定の文字色・選択肢の帯と字の色・印の丸の塗りブラシ（色の 4 成分のビットが鍵・毎フレーム
    /// 作り直さない）。[`BrushCache`] と別の欄なのは、それを通すと範囲の呼び出しの勘定に
    /// 入り、既定だけの行で 0 件の檻が鳴るため。台詞の切れ目で空になる。
    solid_brushes: HashMap<[u32; 4], D2D1SolidColorBrush>,
    /// 既定の丸の印の焼いた絵（k・中心の物理ピクセルの端数の位相・半径・色が鍵。
    /// 台詞をまたいで残り、[`record::DOTS_MAX`] 枚で空にしてから次を足す）。
    dots: HashMap<record::DotKey, ID2D1Bitmap1>,
    /// 文字の区画の行を記録した、行の鍵の外の入力（書体の解決と方向）。違えば覚えた鍵を忘れる。
    line_input: Option<(ResolvedFont, WritingMode)>,
    /// 行の文字列の作業用の入れ物（行ごとに作らず使い回す）。
    text_buf: String,
    /// 行のはみ出しの作業用の入れ物（フレームごとに作らず使い回す）。
    overhangs: Vec<crate::viewbox::LineOverhang>,
    /// 行の装飾の切り出しの作業用の入れ物（行ごとに作らず使い回す）。
    line_styles: decoration::LineStyles,
    /// 次の同期で、文字の区画の覚えた鍵を全部忘れる印（合成の色空間の替わりが立てる）。
    forget_lines: bool,
    /// 覚えた鍵の装飾の番号が指す見た目（番号は台詞ごとに振り直されるので、台詞の切れ目で比べる）。
    drawn_styles: record::DrawnStyles,
    /// 文字を焼く絵の形式と DC の精度を決める合成の色空間。
    compose: ComposeMode,
    /// このフレームの行ごとの途中の字（渡されなかったフレームは空）。
    line_fades: Vec<crate::viewbox::LineGlyphFade>,
    /// 途中の字のある行の焼いた絵の覚え。
    fade_pictures: fade::FadePictures,
    /// この文字の場所の絵の取っ手（文字の層の本体と分け合う）。
    pictures: Rc<LayerPictures>,
    /// テスト観測用: 塗りブラシを実際に作った回数。
    #[cfg(test)]
    created: usize,
    /// テスト観測用: 丸の絵を実際に焼いた回数。
    #[cfg(test)]
    dots_baked: usize,
    /// 決定論観測統計（常時コンパイル・[`Self::stats`] で読む）。
    stats: DrawStats,
    /// テスト専用: 文字を描く描画オプション（既定は [`TEXT_DRAW_OPTIONS`]）。非テストビルドには
    /// この欄が無く、本番は定数そのものを渡す（[`Self::text_draw_options`]）。
    #[cfg(test)]
    text_draw_options: D2D1_DRAW_TEXT_OPTIONS,
}

impl ViewboxExecutor {
    /// `GraphicsCore` から plan 実行部を生成する（DWrite factory＋専用 D2D DC＋
    /// [`LineLayoutStore`]＋[`ScrollPlanner`]）。
    ///
    /// デバイス未初期化（`GraphicsCore` 無効化後）は log-first で `Device` エラー。
    ///
    /// **本番は [`new_shared`](Self::new_shared) を使う**（`actor_decoration.rs::build_actor_render`
    /// が台帳を 1 つだけ作って計測器と共有する）。本関数の本番の呼び手は 0 で、
    /// 自前の台帳で足りる決定論テストが呼ぶ委譲の入口なので `#[cfg(test)]` で塞いである。
    #[cfg(test)]
    pub fn new(core: &GraphicsCore) -> Result<ViewboxExecutor, TextLayerError> {
        let dwrite = core
            .dwrite_factory()
            .ok_or_else(|| none_err("GraphicsCore::dwrite_factory"))?;
        let fonts = Rc::new(FontCatalog::new(dwrite.as_interface::<IDWriteFactory2>())?);
        let pictures = LayerPictures::new(&Default::default());
        ViewboxExecutor::new_shared(core, fonts, Rc::new(pictures))
    }

    /// フォント候補列の解決台帳を**共有して**plan 実行部を生成する。
    ///
    /// 計測器（[`DWriteMetrics::new_shared`](crate::draw::DWriteMetrics::new_shared)）と同じ台帳を
    /// 渡すと、同じ候補列の全滅の記録が計測側と描画側で二重に出ない（警告の源が 1 つ）。
    /// `pictures` は、描き手を作り直しても残る、その場所の絵の取っ手。
    pub(crate) fn new_shared(
        core: &GraphicsCore,
        fonts: Rc<FontCatalog>,
        pictures: Rc<LayerPictures>,
    ) -> Result<ViewboxExecutor, TextLayerError> {
        let dwrite = core
            .dwrite_factory()
            .ok_or_else(|| none_err("GraphicsCore::dwrite_factory"))?
            .as_interface::<IDWriteFactory2>()
            .clone();
        let d2d = core
            .d2d_device()
            .ok_or_else(|| none_err("GraphicsCore::d2d_device"))?;
        let dc = d2d
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .map_err(device_err("CreateDeviceContext(ViewboxExecutor)"))?;
        let line_store = LineLayoutStore::new(&dwrite);
        Ok(ViewboxExecutor {
            planner: ScrollPlanner::new(),
            line_store,
            dwrite,
            dc,
            format: None,
            fonts,
            brushes: BrushCache::default(),
            marker_bitmap: None,
            solid_brushes: HashMap::new(),
            dots: HashMap::new(),
            line_input: None,
            text_buf: String::new(),
            overhangs: Vec::new(),
            line_styles: Default::default(),
            forget_lines: false,
            drawn_styles: Default::default(),
            compose: ComposeMode::U8,
            line_fades: Vec::new(),
            fade_pictures: fade::FadePictures::default(),
            pictures,
            #[cfg(test)]
            created: 0,
            #[cfg(test)]
            dots_baked: 0,
            stats: DrawStats::default(),
            #[cfg(test)]
            text_draw_options: TEXT_DRAW_OPTIONS,
        })
    }

    /// 文字を描く描画オプション。本番ビルドは常に定数 [`TEXT_DRAW_OPTIONS`] へ戻り、
    /// テストビルドだけ欄の値（既定は同じ定数）を返す。
    #[cfg(not(test))]
    fn text_draw_options(&self) -> D2D1_DRAW_TEXT_OPTIONS {
        TEXT_DRAW_OPTIONS
    }

    #[cfg(test)]
    fn text_draw_options(&self) -> D2D1_DRAW_TEXT_OPTIONS {
        self.text_draw_options
    }

    /// テスト専用: 描画オプションだけを差し替える（色つきと単色の描き比べ）。
    ///
    /// **最初の描画の前に 1 度だけ呼ぶ**。描画オプションは行の指紋に入らないので、同じ executor で
    /// 描き直しても何も描かれず前の面が残る——対照は executor と面を別々に作って取る。
    /// 行のキャッシュ・planner・面には触れない。
    #[cfg(test)]
    pub(crate) fn set_text_draw_options_for_test(&mut self, options: D2D1_DRAW_TEXT_OPTIONS) {
        self.text_draw_options = options;
    }

    /// 文字を焼く合成の色空間を替える（変われば焼いた絵と筆を捨て、全部の行を焼き直す）。
    pub fn set_compose_mode(&mut self, mode: ComposeMode) {
        if self.compose != mode {
            self.compose = mode;
            self.dots.clear();
            self.marker_bitmap = None;
            self.solid_brushes.clear();
            self.brushes.set_mode(mode);
            self.forget_lines = true;
        }
    }

    /// 決定論観測口（テスト・example 双方が読む）。
    pub fn stats(&self) -> DrawStats {
        self.stats
    }

    /// 行と印の命令の列を記録する実行部の DC（印の面が借りる）。
    pub(crate) fn dc(&self) -> &ID2D1DeviceContext {
        self.dc.as_interface()
    }

    /// スクロール量子化状態の読み口（内部 [`ScrollPlanner`] へ委譲）。
    ///
    /// 面に反映済みの whole-pixel スクロール（[`ScrollState::committed`]）を提示フレーム同期で
    /// 読むための口。結線層（`actor_present.rs`）の照会スナップショット写像が
    /// `scroll_state.committed` を [`to_window_physical`](crate::choice::to_window_physical) の
    /// committed 引数へ渡す。UI スレッド専有（COM 層規律）。
    pub fn scroll_state(&self) -> ScrollState {
        self.planner.scroll_state()
    }

    /// 絵の取っ手。
    pub(crate) fn pictures(&self) -> &Rc<LayerPictures> {
        &self.pictures
    }

    /// 消去の要求が立っているか（覚えた行の鍵を忘れる印は含まない）。
    pub(crate) fn clear_requested(&self) -> bool {
        self.planner.clear_pending()
    }

    /// 消去の要求か、覚えた行の鍵を忘れる印が残っているか（次の同期が行の鍵を見直す）。
    pub(crate) fn clear_pending(&self) -> bool {
        self.planner.clear_pending() || self.forget_lines
    }

    /// Clear cue の適用点（planner 初期化＋行 TextLayout キャッシュ全破棄）。ほかに行
    /// TextLayout を捨てるのは、既定の見た目/方向の変更で書式を組み直すとき（`ensure_format`・全破棄）と、
    /// 下線を集め損ねた 1 行（`collect_underlines` が記録でも戻しでも `Err` を返した行・
    /// `LineLayoutStore::forget`）だけ。
    ///
    /// [`ScrollPlanner::request_clear`] と [`LineLayoutStore::clear`] を呼ぶ。次の同期は、同じ番号に同じ
    /// 見た目で出た行を残し、ほかの行を記録し直す（同期の成功が消去の要求を下ろし、`full_clears` を
    /// 1 増やす）。actor 結線（`actor.rs`）がこの口を Clear cue へ写像する。
    ///
    /// ここが台詞の切れ目（`\c` と台詞の頭の `ClearAll`）でもあるので、書体の台帳の台詞を進め
    /// （[`FontCatalog::forget_talk`]・台帳を共有する計測器も表を空にする）、ブラシの記憶を空にする
    /// （表の寿命を 1 つの台詞のあいだに揃える）。途中の字の絵の覚えも捨てる。丸の印の絵は鍵が中身だけで
    /// 決まるので残す。
    pub fn request_clear(&mut self) {
        self.planner.request_clear();
        self.line_store.clear();
        self.fonts.forget_talk();
        self.brushes.clear();
        self.solid_brushes.clear();
        self.forget_fade_pictures();
    }

    /// トークの終わり: トークの行の数と長さで伸びた作業の入れ物を待機の大きさ（空）へ戻す。
    /// 中身は使うたびに詰め直すので、描画の答えは変わらない。
    pub(crate) fn shrink_talk_work(&mut self) {
        self.text_buf = String::new();
        self.overhangs = Vec::new();
        self.line_styles = Default::default();
    }

    /// 作業の入れ物が待機の大きさ（容量 0）か（テストだけの読み口）。
    #[cfg(test)]
    pub(crate) fn talk_work_is_idle(&self) -> bool {
        self.text_buf.capacity() == 0
            && self.overhangs.capacity() == 0
            && self.line_styles.runs.capacity() == 0
            && self.line_styles.ids.capacity() == 0
            && self.line_styles.underlines.capacity() == 0
    }

    /// テストだけの入口: 空の [`StyleTable`] を添えて [`Self::render_styled`] へ流す。
    ///
    /// **本番は [`render_styled`](Self::render_styled) を使う**（`actor_present.rs` が唯一の本番
    /// 呼出点）。装飾の表を持たない決定論テストが呼ぶ委譲の入口で、本番の入口ではないことを
    /// 構造で示すため `#[cfg(test)]` で塞いである。
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        canvas: &ContentCanvas,
        window: &VisibleWindow,
        font: &ResolvedFont,
        mode: WritingMode,
        contract: &ScaleContract,
        surface: &mut TextSurface,
        world: &mut bevy_ecs::world::World,
    ) -> Result<bool, TextLayerError> {
        self.render_styled(
            canvas,
            window,
            font,
            mode,
            contract,
            surface,
            world,
            &StyleTable::default(),
        )
    }
}

/// RGB を不透明（α=1.0）の [`ColorF`] へ写す（0..255→0.0..1.0）。
fn color_f(rgb: (u8, u8, u8)) -> ColorF {
    let (r, g, b) = rgb;
    ColorF {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}

#[cfg(test)]
#[path = "viewbox_draw_choice_hover_tests.rs"]
mod choice_hover_tests;
#[cfg(test)]
#[path = "viewbox_draw_color_emoji_tests.rs"]
mod color_emoji_tests;
#[cfg(test)]
#[path = "viewbox_draw_decoration_face_tests.rs"]
mod decoration_face_tests;
#[cfg(test)]
#[path = "viewbox_draw_decoration_tests.rs"]
mod decoration_tests;
#[cfg(test)]
#[path = "viewbox_draw_frame_render_tests.rs"]
mod frame_render_tests;
#[cfg(test)]
#[path = "viewbox_draw_incremental_tests.rs"]
mod incremental_tests;

#[cfg(test)]
#[path = "viewbox_draw_fade_tests.rs"]
mod fade_tests;
#[cfg(test)]
#[path = "viewbox_draw_inline_marker_tests.rs"]
mod inline_marker_tests;
#[cfg(test)]
#[path = "viewbox_draw_line_gap_band_tests.rs"]
mod line_gap_band_tests;
#[cfg(test)]
#[path = "viewbox_draw_marker_underline_tests.rs"]
mod marker_underline_tests;
#[cfg(test)]
#[path = "viewbox_draw_nodes_tests.rs"]
mod nodes_tests;

#[cfg(test)]
#[path = "viewbox_draw_nodes_scroll_fade_tests.rs"]
mod nodes_scroll_fade_tests;

#[cfg(test)]
#[path = "viewbox_draw_pose_place_tests.rs"]
mod pose_place_tests;
#[cfg(test)]
#[path = "viewbox_draw_record_tests.rs"]
mod record_tests;
#[cfg(test)]
#[path = "viewbox_draw_reuse_pixels_tests.rs"]
mod reuse_pixels_tests;
#[cfg(test)]
#[path = "viewbox_draw_rig_tests.rs"]
mod rig_tests;
#[cfg(test)]
#[path = "viewbox_draw_scroll_fade_tests.rs"]
mod scroll_fade_tests;
#[cfg(test)]
#[path = "viewbox_draw_sync_tests.rs"]
mod sync_tests;
#[cfg(test)]
#[path = "viewbox_draw_test_support.rs"]
pub(crate) mod test_support;
#[cfg(test)]
#[path = "viewbox_draw_vertical_band_readback_tests.rs"]
mod vertical_band_readback_tests;
#[cfg(test)]
#[path = "viewbox_draw_vertical_band_scroll_tests.rs"]
mod vertical_band_scroll_tests;
