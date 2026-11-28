//! # viewbox_draw — ViewboxExecutor（COM 層・plan 実行パイプライン）
//!
//! [`ScrollPlanner`](crate::viewbox::ScrollPlanner)（純粋・計画）が返す
//! [`FramePlan`](crate::viewbox::FramePlan) を 1 フレームの COM 実行へ落とす
//! [`ViewboxExecutor`]。比較専用オラクル [`DrawExecutor`](crate::draw::DrawExecutor)（全域再描画）と
//! 同じ画素を「保持ピクセルの面内 blit ＋ ダーティ矩形限定の D2D 描画」で出す本番の実行部である
//! （viewbox 方式＝ダーティ矩形スクロール・`WM_PAINT` 規律の写し）。
//!
//! **層規律**: COM 層——UI スレッド専有。失敗は log-first（`tracing::error!`＋`Err`・当該フレーム
//! skip＝**plan 未 commit**）で扱い panic しない。
//!
//! ## 1 フレームの実行
//!
//! 文字の区画（差し込み口）は「書式の確保 → 全住人の行 TextLayout の確保と実測インクはみ出しの収集 →
//! 送りの位置・行の範囲と集まり → 鍵の変わった行だけ命令の列へ記録 → 送りの節と行の節の同期」
//! （`viewbox_draw_record.rs`）で描き、写しと露出した帯の描きは wintf が行う。以下は比べの古いテストの面
//! （自前の供給面）の道。
//!
//! `render_styled`（`viewbox_draw_render.rs`）は「書式の確保 → 全住人の行 TextLayout の確保と実測
//! インクはみ出しの収集 → 計画取得（[`ScrollPlanner::plan_with_overhangs`]）→ 縮退の判定（書式の
//! 組み直し・想定外不整合なら全域）→ 保持ピクセルの面内 blit
//! （[`SwapChainSurface::copy_front_to_back_shifted`](crate::surface::SwapChainSurface::copy_front_to_back_shifted)）→
//! ダーティ矩形ごとの限定描画 → 面の役割交換
//! （[`SwapChainSurface::flip`](crate::surface::SwapChainSurface::flip)）→ 計画の確定（[`ScrollPlanner::commit`]）」の
//! 順で行い、変化有無（present 要否）を返す。[`FramePlan::NoChange`] は blit も描画も present も行わない
//! （`Ok(false)`・全カウンタ増分 0）。
//!
//! ## ダーティ描画の正準列（byte 等価の要）
//!
//! ダーティ矩形ごとに ①`SetTransform(identity)` → ②`PushAxisAlignedClip`（物理整数矩形・
//! `ALIASED`）→ ③`Clear(None)`（透明・クリップ内のみ）→ ④`SetTransform(scale(k))`（この一点
//! のみ）→ ⑤その矩形と交差する行だけを `DrawTextLayout`（origin は [`DrawExecutor`] と**同一式**）→
//! ⑥`PopAxisAlignedClip`。恒等変換下で物理整数矩形へ描画範囲を限定してから透明化・合成スケール
//! 適用・描画・範囲解除の順を守る（ダーティ限定は Direct2D の矩形範囲限定機構を直接用い、wintf の
//! クリップ機構（`ClipShape`/`clip_sync_system`）には依存しない）。
//!
//! ## 保持機構は「描画面ピクセル＋blit」のみ
//!
//! 確定済み content 用に別途のビットマップキャッシュや描画コマンド列キャッシュ（グリフ bitmap／
//! `ID2D1CommandList`）を設けない。行 TextLayout は [`LineLayoutStore`]（[`DrawExecutor`] と共有）を
//! 経由し、確定行（内容不変）は再生成しない。
//!
//! ## 共有経路（byte 等価の構造前提）
//!
//! format（[`create_text_format`]＋再利用規律）・行 TextLayout（[`LineLayoutStore`]）・
//! D2D ターゲット bitmap（[`create_d2d_target_bitmap`]・同一 props）・専用 D2D DC
//! （`D2D1_DEVICE_CONTEXT_OPTIONS_NONE`）を [`DrawExecutor`] と同一生成経路で用いる。origin 式・
//! スケール一点適用・描画状態は既定のまま両者同一——比較専用オラクル（[`DrawExecutor`]）との
//! byte 等価はこの構造共有に載る。

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use areka_emo_present::balloon_marker::MarkerImage;

use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS, ID2D1Bitmap1, ID2D1DeviceContext,
    ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::DirectWrite::{IDWriteFactory2, IDWriteTextFormat};
use wintf::com::d2d::D2D1DeviceExt;
use wintf::ecs::GraphicsCore;

use crate::TextLayerError;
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
#[path = "viewbox_draw_nodes.rs"]
pub(crate) mod nodes;
#[path = "viewbox_draw_plan.rs"]
mod plan;
#[path = "viewbox_draw_record.rs"]
mod record;
#[path = "viewbox_draw_render.rs"]
mod render;
#[path = "viewbox_draw_underline.rs"]
mod underline;

use decoration::BrushCache;

/// 行 TextLayout format と行キャッシュの前提（既定の見た目の全項目と writing_mode）。書式を決める
/// 値（候補列・高さ・太字・斜体）に加え、行に焼く既定の打ち消し線・行の線のはみ出しを決める既定の
/// 下線・既定の文字色も入れる。どれかが変わると、キャッシュ済み行レイアウトと
/// 描いた面の前提が崩れるため format と行キャッシュを組み直し、そのフレームを全域で描き直す。
type FormatKey = (TextLook, WritingMode);

/// 決定論観測用の描画統計（常時コンパイル・u64 加算のみ）。
///
/// 文字の区画は行の記録の回数と行の節の足し消しを、比べの古いテストの面（自前の供給面）は
/// blit／`DrawTextLayout`／FullClear を数える（[`ViewboxExecutor::stats`]）。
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
    /// `DrawTextLayout` の累計実行回数（**矩形ごとの交差行数の和**に限られることの檻——
    /// 矩形の枚数 × 描画対象行数の積ではない）。
    pub draw_text_layout_calls: u64,
    /// 面内 blit（`copy_front_to_back_shifted` の blit≠0）の累計回数。
    pub blits: u64,
    /// 消去の要求が立っていたフレームの累計回数（FullClear と、消去と同じフレームで字を描く全域の
    /// Update のどちらも 1 と数える）。
    pub full_clears: u64,
}

/// [`FramePlan`] の COM 実行——blit 指示・ダーティ矩形限定の D2D 描画・FullClear・統計。
///
/// `render_styled` が 1 フレーム（plan→blit→ダーティ描画→flip→commit）を実行し present 要否を返す。
/// plan/commit の二相により、デバイス失敗フレームは未 commit のまま次フレームで再計画される
/// （再試行安全）。UI スレッド専有（COM 層規律）。
pub struct ViewboxExecutor {
    /// スクロール計画者（純粋・計画/commit 二相・committed 位置と行指紋を内部保持）。
    planner: ScrollPlanner,
    /// 行 TextLayout の生成・キャッシュストア（[`DrawExecutor`](crate::draw::DrawExecutor) と
    /// 同一型・確定行は再生成しない）。
    line_store: LineLayoutStore,
    /// 行 TextLayout 生成用 factory（format 組み直しに使い続けるため本体にも保持）。
    dwrite: IDWriteFactory2,
    /// 専用 D2D DC（`DrawExecutor` と同一生成経路・`D2D1_DEVICE_CONTEXT_OPTIONS_NONE`・
    /// wintf の共有 DC の描画状態を汚さない・ターゲットは render 中のみ設定）。
    dc: ID2D1DeviceContext,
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
    solid_brushes: HashMap<[u32; 4], ID2D1SolidColorBrush>,
    /// 描き先の bitmap（面のテクスチャごと・front/back の 2 枚まで・毎フレーム作り直さない）。
    /// テクスチャを握るので同じポインタが別の面に使い回されることは無い。面が作り直されると古い組は押し出される。
    targets: Vec<(ID3D11Texture2D, ID2D1Bitmap1)>,
    /// 既定の丸の印の焼いた絵（k・中心の物理ピクセルの端数の位相・半径・色が鍵・台詞の切れ目で空になる）。
    dots: HashMap<record::DotKey, ID2D1Bitmap1>,
    /// 文字の区画の行を記録した、行の鍵の外の入力（書体の解決と方向）。違えば覚えた鍵を忘れる。
    line_input: Option<(ResolvedFont, WritingMode)>,
    /// 台詞の切れ目の後、文字の区画の覚えた鍵を忘れる印（装飾の表の番号が台詞ごとに振り直されるため）。
    forget_lines: bool,
    /// テスト観測用: 塗りブラシと描き先の bitmap を実際に作った回数。
    #[cfg(test)]
    created: (usize, usize),
    /// テスト観測用: 丸の絵を実際に焼いた回数。
    #[cfg(test)]
    dots_baked: usize,
    /// 決定論観測統計（常時コンパイル・[`Self::stats`] で読む）。
    stats: DrawStats,
    /// Image/Surface 住人シームの warn 抑制フラグ（executor ごと初回のみ・planner の
    /// `draw_lines` は GlyphRun と Choice だけを返すため通常不発の防御的経路）。
    seam_warned: bool,
    /// テスト専用 fault-injection: true の間、次の Update フレームの EndDraw 後に
    /// デバイス失敗を注入する（実 COM 失敗は決定論的に再現できないため）。flip/commit の
    /// **前**に `Err` を返し、失敗フレームの再試行安全（front 不変・planner 未 commit）を檻化する。
    #[cfg(test)]
    fail_next_render: bool,
    /// テスト専用: 文字を描く描画オプション（既定は [`TEXT_DRAW_OPTIONS`]）。非テストビルドには
    /// この欄が無く、本番は定数そのものを渡す（[`Self::text_draw_options`]）。
    #[cfg(test)]
    text_draw_options: D2D1_DRAW_TEXT_OPTIONS,
}

impl ViewboxExecutor {
    /// `GraphicsCore` から plan 実行部を生成する（DWrite factory＋専用 D2D DC＋
    /// [`LineLayoutStore`]＋[`ScrollPlanner`]）。
    ///
    /// デバイス未初期化（`GraphicsCore` 無効化後）は log-first で `Device` エラー
    /// （`DrawExecutor::new` と同一経路）。
    ///
    /// **本番は [`new_shared`](Self::new_shared) を使う**（`actor_decoration.rs::build_actor_render`
    /// が台帳を 1 つだけ作って計測器と共有する）。本関数の本番の呼び手は 0 で、
    /// 自前の台帳で足りる決定論テストが呼ぶ委譲の入口なので `#[cfg(test)]` で塞いである。
    #[cfg(test)]
    pub fn new(core: &GraphicsCore) -> Result<ViewboxExecutor, TextLayerError> {
        let dwrite = core
            .dwrite_factory()
            .ok_or_else(|| none_err("GraphicsCore::dwrite_factory"))?
            .clone();
        let fonts = Rc::new(FontCatalog::new(&dwrite)?);
        ViewboxExecutor::new_shared(core, fonts)
    }

    /// フォント候補列の解決台帳を**共有して**plan 実行部を生成する。
    ///
    /// 計測器（[`DWriteMetrics::new_shared`](crate::draw::DWriteMetrics::new_shared)）と同じ台帳を
    /// 渡すと、同じ候補列の全滅の記録が計測側と描画側で二重に出ない（警告の源が 1 つ）。
    pub fn new_shared(
        core: &GraphicsCore,
        fonts: Rc<FontCatalog>,
    ) -> Result<ViewboxExecutor, TextLayerError> {
        let dwrite = core
            .dwrite_factory()
            .ok_or_else(|| none_err("GraphicsCore::dwrite_factory"))?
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
            targets: Vec::new(),
            dots: HashMap::new(),
            line_input: None,
            forget_lines: false,
            #[cfg(test)]
            created: (0, 0),
            #[cfg(test)]
            dots_baked: 0,
            stats: DrawStats::default(),
            seam_warned: false,
            #[cfg(test)]
            fail_next_render: false,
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

    /// テスト専用: 次の Update フレームの EndDraw 後にデバイス失敗を 1 回注入する。
    /// 次フレームで消費され自動解除される。
    #[cfg(test)]
    fn inject_render_failure(&mut self) {
        self.fail_next_render = true;
    }

    /// 決定論観測口（テスト・example 双方が読む）。
    pub fn stats(&self) -> DrawStats {
        self.stats
    }

    /// 行と印の命令の列を記録する実行部の DC（印の面が借りる）。
    pub(crate) fn dc(&self) -> &ID2D1DeviceContext {
        &self.dc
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

    /// Clear cue の適用点（planner 初期化＋行 TextLayout キャッシュ全破棄）。ほかに行
    /// TextLayout を捨てるのは、既定の見た目/方向の変更で書式を組み直すとき（`ensure_format`・全破棄）と、
    /// 下線を集め損ねた 1 行（`collect_underlines` が記録でも戻しでも `Err` を返した行・
    /// `LineLayoutStore::forget`）だけ。
    ///
    /// [`ScrollPlanner::request_clear`]（`clear_requested`＋committed/pos/prev_lines 初期化）と
    /// [`LineLayoutStore::clear`] を呼ぶ。次フレームの [`Self::render_styled`] は、見える行が無ければ
    /// [`FramePlan::FullClear`]（back を全域透明 Clear）、あれば全域の [`FramePlan::Update`]
    /// （全面を消してから見える行を描く）で、消去と同じフレームで見える字も描く（透明のフラッシュを
    /// 挟まない）。どちらも `full_clears` を 1 増やし、commit が要求を下ろす。actor 結線
    /// （`actor.rs`）がこの口を Clear cue へ写像する。
    ///
    /// ここが台詞の切れ目（`\c` と台詞の頭の `ClearAll`）でもあるので、書体の台帳の台詞を進め
    /// （[`FontCatalog::forget_talk`]・台帳を共有する計測器も表を空にする）、ブラシと丸の印の絵の記憶を空にする
    /// （表の寿命を 1 つの台詞のあいだに揃える）。
    pub fn request_clear(&mut self) {
        self.planner.request_clear();
        self.line_store.clear();
        self.fonts.forget_talk();
        self.brushes.clear();
        self.solid_brushes.clear();
        self.dots.clear();
        self.forget_lines = true;
    }

    /// 1 フレームの実行。戻り値＝変化有無（`true` なら呼び手が present する）。
    ///
    /// - format 確保（`ensure_format`——フォント/方向不変なら再利用）。
    /// - 全住人の行 TextLayout を確保して実測インクはみ出しを集め、`plan`
    ///   （[`ScrollPlanner::plan_with_overhangs`]・状態不変・純粋）。
    /// - [`FramePlan::NoChange`]: blit も描画も present も行わない（`Ok(false)`・stats 増分なし・
    ///   commit 不要）。
    /// - [`FramePlan::FullClear`]: back を全域透明 Clear（描画 0 件）→ flip → commit → `Ok(true)`
    ///   （消去の要求中に見える行が無いときだけ・あれば全域の `Update` になる）。
    /// - [`FramePlan::Update`]: 保持ピクセルの面内 blit → ダーティ矩形ごとの正準列（①〜⑥）で
    ///   限定描画（各矩形は**その矩形と交差する行だけ**を描く）→ flip → commit → `Ok(true)`。
    ///
    /// **エラー縮退規律**: フォント/方向変更（`ensure_format` が format/行キャッシュを
    /// 組み直したフレーム・計画者に前の行を忘れさせるので commit の成功まで続く）または `plan` の
    /// 想定外不整合（[`plan::plan_inconsistency`]）を検知した場合、当該フレームを**全域ダーティ
    /// Update**（`blit=(0,0)`・dirty=面全域・draw_lines=**可視窓の**
    /// GlyphRun／Choice 住人のうち、はみ出し込みで面と重なる行）で描画する
    /// （正しさ優先・1 フレームで全域再描画のオラクル `DrawExecutor::render` と同じ結果になる・
    /// 透明フラッシュを起こす FullClear ではない）。フォント/方向変更は `debug!`・想定外不整合は
    /// `warn!` を残す（記録の無い縮退を作らない）。縮退後の commit が prev_lines を張り直すため
    /// 次フレームは正常導出へ復帰する。
    ///
    /// 失敗は log-first（`error!`＋`Err`・当該フレーム skip＝**plan 未 commit**・front 不変ゆえ
    /// 表示は前フレームを保持・次フレーム再計画）。
    ///
    /// **本番は [`render_styled`](Self::render_styled) を使う**（`actor_present.rs` が唯一の本番
    /// 呼出点）。本関数は、装飾の表を持たない決定論テスト（`viewbox_draw_*_tests.rs`）が呼ぶ委譲の
    /// 入口で、空の [`StyleTable`] を添えて `render_styled` へ流すだけなので、装飾なしの呼出列の
    /// 照合面にもなっている。本番の入口ではないことを構造で示すため `#[cfg(test)]` で塞いである。
    /// `draw_oracle_tests.rs` の `.render(...)` は同名のオラクル `draw.rs::DrawExecutor` のもので、本関数ではない。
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

/// RGB を不透明（α=1.0）の [`D2D1_COLOR_F`] へ写す（0..255→0.0..1.0）。
fn color_f(rgb: (u8, u8, u8)) -> D2D1_COLOR_F {
    let (r, g, b) = rgb;
    D2D1_COLOR_F {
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
#[path = "viewbox_draw_inline_marker_tests.rs"]
mod inline_marker_tests;
#[cfg(test)]
#[path = "viewbox_draw_line_gap_band_tests.rs"]
mod line_gap_band_tests;
#[cfg(test)]
#[path = "viewbox_draw_live_diff_tests.rs"]
mod live_diff_tests;
#[cfg(test)]
#[path = "viewbox_draw_nodes_tests.rs"]
mod nodes_tests;
#[cfg(test)]
#[path = "viewbox_draw_oracle_regression_tests.rs"]
mod oracle_regression_tests;
#[cfg(test)]
#[path = "viewbox_draw_png_dump_tests.rs"]
mod png_dump_tests;
#[cfg(test)]
#[path = "viewbox_draw_record_tests.rs"]
mod record_tests;
#[cfg(test)]
#[path = "viewbox_draw_rig_tests.rs"]
mod rig_tests;
#[cfg(test)]
#[path = "viewbox_draw_scroll_retain_tests.rs"]
mod scroll_retain_tests;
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
