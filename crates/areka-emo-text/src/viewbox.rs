//! # viewbox — スクロール位置の内部表現・軸写像・量子化（純粋層）
//!
//! 可視窓（[`crate::layout::VisibleWindow`]）の `block_offset` を、真位置（f32 連続量・物理 px）と
//! 確定位置（whole-pixel 整数）に分けて保持する [`ScrollState`]／[`ScrollPlanner`]／
//! [`block_axis_vector`] を提供する。確定は文字の区画の同期が成功した後にだけ反映する
//! （失敗フレーム再試行安全）。
//!
//! 純粋層: `windows` 系 crate に依存しない。失敗経路のない純関数中心ゆえログ/panic を用いない。
//!
//! ## 軸割当（layout.rs `VisibleWindow` と 1:1）
//!
//! | writing_mode | ブロック軸 | `block_offset` の符号（[`VisibleWindow::block_offset`](crate::layout::VisibleWindow::block_offset)） |
//! |---|---|---|
//! | horizontal_tb | y（横書き＝縦スクロール） | 負（内容が上へ） |
//! | vertical_rl | x（縦書き＝横スクロール） | 正（内容が右へ） |
//! | vertical_lr | x | 負（内容が左へ） |
//!
//! 符号は可視窓決定側が確定した `block_offset` を素通しする。
//!
//! ## 真位置と量子化
//!
//! - 真位置: `pos = block_offset × k`（[`ScaleContract::to_physical`] 経由の一点適用）。
//! - 量子化: `committed = round(pos)`——真位置からの直接丸め（増分丸めを累積しないのでドリフトしない）。
//!   丸めは `f32::round`（round half away from zero）→ `as i32`。
//! - 不変条件 `|committed − pos| ≤ 0.5`（`|pos| ≤ i32::MAX` の間・越えると `as i32` が飽和する）。
//!   k=1.0 では行 pitch が整数（`ceil` 由来）ゆえ行単位 `block_offset` が整数で `committed == pos`。
//!   最下行のインクの寄せ（[`LayoutEngine::visible_window_scaled`](crate::layout::LayoutEngine::visible_window_scaled)）は
//!   寄せた位置を装置の画素の境に置くので、この丸めで寄せが戻ることはない。
//!
//! ## 座標契約点／補間シーム
//!
//! canvas（image px・validrect-local）→区画の描画面（物理 px）の写像は
//! `p_surface_block = (p_canvas_block + block_offset) × k`（行内軸は `× k` のみ）。量子化状態
//! （committed）は [`ScrollPlanner::scroll_state`] で読める。後で補間を足すときは `pos` の生成器だけを
//! 差し替える。

use crate::region::{ImagePx, ScaleContract};
use crate::writing::WritingMode;

/// スクロール位置の内部表現（choice-render と後で足す補間が読む契約点）。
///
/// 真位置（f32 連続量）と確定位置（whole-pixel 整数）を分けて保持する。`committed = round(pos)`
/// ゆえ `|committed − pos| ≤ 0.5`（`|pos| ≤ i32::MAX` の間・越えると飽和する）。補間は `pos` の
/// 生成器だけを差し替える。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollState {
    /// 真位置（物理 px・f32 連続量）＝ `block_offset × k`（ブロック軸スカラ・符号は素通し）。
    pub pos: f32,
    /// 面に反映済みの whole-pixel 位置（`round(pos)`）。
    pub committed: i32,
}

/// ブロック軸（行送り軸）スカラ `v` を writing_mode 追随の 2D ベクトル `(x, y)` へ写す。
///
/// 横書き＝`(0, v)`（y 軸）・縦書き（vertical_rl／vertical_lr）＝`(v, 0)`（x 軸）。符号は `v` を
/// 素通しする。送りの位置を区画の座標へ写す軸切替の共通口。
pub fn block_axis_vector(mode: WritingMode, v: i32) -> (i32, i32) {
    match mode {
        WritingMode::HorizontalTb => (0, v),
        WritingMode::VerticalRl | WritingMode::VerticalLr => (v, 0),
    }
}

/// スクロール位置の計画者（純粋・決定論）。
///
/// 真位置／確定位置の量子化と消去の要求を担う。確定は [`Self::commit_position`]（`&mut self`）でのみ
/// 反映する（失敗フレーム再試行安全）。初期状態は committed=0・pos=0・clear_requested=false。
/// `windows` 非依存は `lib.rs` の `pure_layer_modules_have_no_windows_imports` が見張る。
#[derive(Clone, Debug, Default)]
pub struct ScrollPlanner {
    /// 面に反映済みの whole-pixel 位置（`commit_position` で更新・初期 0）。
    committed: i32,
    /// 直近の真位置（f32 連続量・初期 0）。
    pos: f32,
    /// Clear cue 受領フラグ——`commit_position` が下ろす（未確定の失敗フレームは保持＝再試行安全）。
    clear_requested: bool,
}

impl ScrollPlanner {
    /// 初期状態（真位置・確定位置ともに 0）の計画者を作る。
    pub fn new() -> ScrollPlanner {
        ScrollPlanner::default()
    }

    /// スクロール位置契約点。現在保持している真位置／確定位置を返す（状態不変）。
    pub fn scroll_state(&self) -> ScrollState {
        ScrollState {
            pos: self.pos,
            committed: self.committed,
        }
    }

    /// 可視窓の `block_offset` から真位置／確定位置を算出する（状態不変）。
    ///
    /// `pos = block_offset × k`（[`ScaleContract::to_physical`] 経由）・`committed = round(pos)`。
    /// どちらもブロック軸スカラゆえ writing_mode 非依存（軸割当は [`block_axis_vector`]）。
    pub fn resolve_position(&self, block_offset: f32, contract: &ScaleContract) -> ScrollState {
        let pos = contract.to_physical(ImagePx(block_offset)).0;
        ScrollState {
            pos,
            committed: pos.round() as i32,
        }
    }

    /// 文字の区画の同期が成功した後に、送りの位置だけを確定する（消去の要求も下ろす）。
    pub(crate) fn commit_position(&mut self, target: ScrollState) {
        self.committed = target.committed;
        self.pos = target.pos;
        self.clear_requested = false;
    }

    /// 消去の要求が立っているか（描き手が `full_clears` を数えるため・純粋）。
    pub(crate) fn clear_pending(&self) -> bool {
        self.clear_requested
    }

    /// Clear cue の適用点（`&mut self`）。消去の要求を立て、確定位置をその場で初期化する
    /// （committed=0・pos=0）。次の同期の成功がフラグを落とす。
    pub fn request_clear(&mut self) {
        self.clear_requested = true;
        self.committed = 0;
        self.pos = 0.0;
    }
}

/// 行の **インクはみ出し量**（em ボックス各辺から外側へ何 image px はみ出すか・全成分 ≥ 0）。
///
/// レイアウトの行矩形は em ボックスだが、DirectWrite の実描画はフォントによって em ボックス各辺より
/// 外へインクがはみ出す（Yu Gothic UI 28px は descent 側へ実測 3px・アクセント/合字/イタリック右
/// 張り出しも同様）。行の範囲が em ボックス丈だと、はみ出しインクが切り落とされる。
///
/// 値は各行の `IDWriteTextLayout` を [`GetOverhangMetrics`] で実測したもの（COM 層
/// `LineLayoutStore` が測定・キャッシュして数値で渡す）。行ボックスのブロック軸寸は行の丈
/// （既定だけの行は `font_height`・装飾のある行は行内最大の em。`viewbox_draw_decoration.rs` の
/// `block_extent`）に設定済みなので、その軸の
/// overhang（横書き＝`top`/`bottom`・縦書き＝`left`/`right`）がそのまま箱からのはみ出しになる。
/// 行内軸は、行の頭の側（横書き＝`left`・縦書き＝`top`）を箱の辺から、行の終わりの側（横書き＝
/// `right`・縦書き＝`bottom`）を行の長さ（字の送りの和）から測る。
///
/// 行間は 2px しかなく、はみ出しが行と行の隙間に収まるとは限らない。隣の行へ届いた分の重なりは
/// wintf の写しの決まりが扱う。
/// [`GetOverhangMetrics`]: https://learn.microsoft.com/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-getoverhangmetrics
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineOverhang {
    /// 上辺より上（image px・横書きの ascent 側はみ出し・アクセント等）。
    pub top: f32,
    /// 下辺より下（image px・横書きの descent 側はみ出し）。
    pub bottom: f32,
    /// 左辺より左（image px・縦書き列のブロック軸はみ出し・横書きの行頭側）。
    pub left: f32,
    /// 右辺より右（image px・縦書き列のブロック軸はみ出し・イタリック右張り出し等）。
    pub right: f32,
}

#[path = "viewbox_diff.rs"]
mod diff;
#[cfg_attr(not(test), expect(unused_imports))]
pub(crate) use diff::{LineKey, LineSpec, PxRect, collect_lines, line_range};

#[cfg(test)]
#[path = "viewbox_axis_tests.rs"]
mod axis_tests;
#[path = "viewbox_fade.rs"]
mod fade;
pub(crate) use fade::{GlyphPose, LineFade, LineGlyphFade, PosedGlyph, glyph_text_range};
#[cfg(test)]
#[path = "viewbox_fade_tests.rs"]
mod fade_tests;
#[cfg(test)]
#[path = "viewbox_line_range_tests.rs"]
mod line_range_tests;
#[cfg(test)]
#[path = "viewbox_plan_commit_tests.rs"]
mod plan_commit_tests;
#[cfg(test)]
#[path = "viewbox_test_support.rs"]
pub(crate) mod test_support;
