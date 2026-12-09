//! # draw_metrics — 計測専用 probe layout（COM 層・draw ファサードの子）
//!
//! [`DWriteMetrics`]（測定専用 probe TextLayout 由来の [`GlyphMetrics`] 実装）と、
//! 実 font face metrics からの行ボックス比の実測を担う。
//!
//! 計測は**見た目込み**。送り幅に効く見た目（候補列・大きさ・太字・斜体＝[`FontKey`]）ごとに
//! 試験用書式（probe format）を**鍵ごとに 1 度だけ**焼き、計測値は「計測鍵と文字」の組で覚える。
//! 既定の見た目は束縛書式の経路をそのまま通る（既定の鍵では試験用書式を作らない）ので、装飾を
//! 使わない台本の計測値は束縛書式で測った値（測れなければ同じ縮退値）そのもの。
//!
//! **層規律**: COM 層——UI スレッド専有。失敗は log-first（`tracing::error!`＋`Err`）で
//! 扱い panic しない。probe 規約の本文は親ファサードのモジュール doc が正本。
//!
//! 親から `pub use` で再輸出されるため、crate 内から見た入口は `crate::draw::DWriteMetrics`。

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use tracing::warn;
use windows_core::{BOOL, HSTRING, Interface};

use super::probe_cache::{CondId, GlyphProbe, ProbeCache, ProbeCond, TalkId};
use super::{
    DirectionRecipe, FontCatalog, FontFace, ResolvedFont, create_line_layout, device_err,
    text_format, try_create_format,
};
use crate::TextLayerError;
use crate::bindings::{
    DWRITE_CLUSTER_METRICS, DWRITE_FONT_METRICS, DWRITE_LINE_METRICS, DWRITE_OVERHANG_METRICS,
    DWRITE_TEXT_METRICS, E_NOT_SUFFICIENT_BUFFER, IDWriteFactory, IDWriteFactory2,
    IDWriteFontCollection, IDWriteTextFormat, IDWriteTextLayout,
};
use crate::layout::{FixedMetrics, GlyphInk, GlyphMetrics, column_centred_em_box_left};
use crate::look::{FontKey, TextLook};
use crate::state::TextLayerConfig;
use crate::writing::WritingMode;

/// 計測専用 probe TextLayout 由来の実測 [`GlyphMetrics`]（probe 規約）。
///
/// 純粋層 `LayoutEngine` の外部注入点（`&dyn GlyphMetrics`）へ、DirectWrite の実測
/// 送り幅を提供する。probe 規約（モジュール doc）:
///
/// - format は描画と同一の [`create_text_format`] 経路（解決済みフォント＋
///   writing_mode 方向レシピ込み）で**生成時に一度だけ**焼く。
/// - 既定でない見た目は、その計測鍵（[`FontKey`]）ごとの試験用書式を
///   [`probe_format_for`](Self::probe_format_for) が**鍵ごとに 1 度だけ**焼く
///   （顔は鍵の候補列の顔か、全滅なら束縛の顔のみ）。
/// - `advance` は対象文字（書記素クラスタ 1 つ）全体の**未折返し probe layout**
///   （行と同じ生成口 [`create_line_layout`]・行内軸 [`PROBE_MAX_EXTENT`](super::PROBE_MAX_EXTENT) 寸）を生成し
///   cluster metrics の width 合計を返す（折返し決定より
///   前の計測＝鶏卵なし。DirectWrite が 2 つに整形するクラスタ＝国旗などは合計が行の中で
///   占める幅になる）。
/// - 計測値は共有の控え（[`ProbeCache`]）に覚える。既定の見た目の 1 スカラーの成功は測りの条件
///   （[`ProbeCond`]）と字の組で台詞をまたいで残し、それ以外は「計測鍵 → 文字」で台詞のあいだ
///   だけ覚える（書式が鍵で定まる＝同じ組は同じ送り幅の決定論）。引くときは割り当てない。
///
/// UI スレッド専有（COM 層規律）。`line_pitch` は正典式
/// `font_height + 行間`（正本 [`TextLayerConfig::line_pitch`]・`FixedMetrics` と同一式）
/// に従う——足し算は自分で持たず config へ委譲する。
pub struct DWriteMetrics {
    /// probe layout 生成用 factory（描画と同じ `IDWriteFactory2`）。
    factory: IDWriteFactory2,
    /// 描画と同一経路で生成済みの計測用 format（フォント・サイズ・方向レシピ込み）。
    format: IDWriteTextFormat,
    /// 束縛フォント高さ（`ResolvedFont::height`・format へ焼き込み済みの正本）。
    font_height: f32,
    /// 行送りの調整値（行間の正本 [`TextLayerConfig`]・`line_pitch` の委譲先）。
    config: TextLayerConfig,
    /// 実 font face metrics 由来の行ボックス比 `(ascent + descent) ÷ designUnitsPerEm`
    /// （生成時に一度だけ実測・文字列非依存＝フォント固有の設計値）。
    line_box_ratio: f32,
    /// 縦書きの em の箱の左の比（`(left + baseline − h/2) ÷ h`・生成時に一度だけ実測）。
    /// 横書きに束縛した物は `None`（既定の実装）。縦書きで測れなかった物は 0（行の矩形の真ん中）。
    vertical_em_box_left_ratio: Option<f32>,
    /// 横書きの字の箱の上端の比（`(基線 − ascent) ÷ h`・生成時に 1 度だけ実測）。
    /// 縦書きに束縛した物と、測れなかった物は 0（字の箱の上端＝行矩形の上端）。
    horizontal_char_box_top_ratio: f32,
    /// 全部の文字の場所で共有する字の幅の控え（重みの上限は控えが 1 つで持つ）。
    probes: Rc<ProbeCache>,
    /// 束縛書式の測りの条件の番号（台詞をまたいで残す字の鍵）。
    cond: CondId,
    /// 控えの中の自分の台詞の段の席。
    talk: TalkId,
    /// 候補列の解決台帳（共有・警告の源を 1 つに保つ）。
    fonts: Rc<FontCatalog>,
    /// 束縛書式の顔（`fonts.pick(font)` の解決）——全滅の計測鍵はこの顔で測る。
    bound_face: FontFace,
    /// 束縛書式に焼いた見た目の計測鍵——この鍵の計測は束縛書式の経路をそのまま通る
    /// （装飾を使わない台本の計測値が束縛書式で測った値と 1 ビットも違わない構造的保証）。
    default_key: FontKey,
    /// 書字方向（鍵ごとの試験用書式へ束縛書式と同じ方向レシピを焼くため）。
    mode: WritingMode,
    /// 計測鍵ごとの試験用書式（台詞のあいだ鍵ごとに 1 度だけ生成して持ち回す・`None`＝作れなかった
    /// （`error!` は 1 回）・[`sync_talk`](Self::sync_talk) で空になる）。
    probe_formats: RefCell<HashMap<FontKey, Option<IDWriteTextFormat>>>,
    /// 試験用書式を実際に**生成した回数**（記憶に無くて作った回数）。保持庫の要素数ではなく
    /// 生成回数を数える——同じ鍵で作り直しても要素数は増えないので、要素数では
    /// 「鍵ごとに 1 度だけ」を見張れない（実測 2026-09-12）。
    probe_format_creations: Cell<usize>,
    /// 表を最後に揃えた台詞の番号（[`FontCatalog::talk_epoch`]）。違えば台詞の寿命の表を空にする
    /// （[`sync_talk`](Self::sync_talk)）。
    seen_epoch: Cell<u64>,
}

impl DWriteMetrics {
    /// 解決済みフォント＋writing_mode から計測用 metrics を生成する。
    ///
    /// format は描画と同一の [`create_text_format`] 経路——probe 規約「描画に使うのと同一のフォント設定・writing_mode 設定」の
    /// 構造的保証。生成失敗は当該経路の log-first（`error!`＋`Err`）に従う。
    ///
    /// 候補列の解決台帳を作るために `GetSystemFontCollection` を通すので、同 API の失敗は
    /// **計測の縮退ではなく装着そのものの失敗**（`Err(TextLayerError::Device)`）になる。失敗は
    /// `FontCatalog::new` が `error!` で記録するので記録なしの失敗経路ではない。
    ///
    /// **本番は [`new_shared`](Self::new_shared) を使う**（`actor_decoration.rs::build_actor_render`
    /// が台帳を 1 つだけ作って描画器と共有し、控えはランタイムの 1 つを渡す）。本関数は自前の
    /// 控えを作る。本番の呼び手は 0 で、
    /// 自前の台帳で足りる決定論テスト（`src/` の `*_tests.rs` と `tests/` の統合試験）と
    /// example `examples/emo-text-layer/drive.rs` が呼ぶ委譲の入口である。
    pub fn new<T: Interface>(
        factory: &T,
        font: &ResolvedFont,
        mode: WritingMode,
        config: &TextLayerConfig,
    ) -> Result<DWriteMetrics, TextLayerError> {
        let factory = factory.as_interface::<IDWriteFactory2>();
        let fonts = Rc::new(FontCatalog::new(factory)?);
        DWriteMetrics::new_shared(
            factory,
            font,
            mode,
            config,
            fonts,
            Rc::new(ProbeCache::new()),
        )
    }

    /// 候補列の解決台帳を**共有して**計測用 metrics を生成する。
    ///
    /// 束縛書式は `fonts.pick(font)` の複製——バルーン定義のカンマ区切り候補列も
    /// 「記述順に最初の実在フォント」で解決される。台帳を共有するのは、同じ候補列の
    /// 全滅の記録が計測側と描画側で二重に出ないようにするため（警告の源が 1 つ）。
    /// 字の幅の控え `probes` は全部の文字の場所で 1 つを共有する（上限が 1 つ）。
    pub(crate) fn new_shared(
        factory: &IDWriteFactory2,
        font: &ResolvedFont,
        mode: WritingMode,
        config: &TextLayerConfig,
        fonts: Rc<FontCatalog>,
        probes: Rc<ProbeCache>,
    ) -> Result<DWriteMetrics, TextLayerError> {
        let picked = fonts.pick(font);
        let fonts_epoch = fonts.talk_epoch();
        let format = text_format(factory, &picked, mode)?;
        // 行ボックス比は **format が実際に束縛したフォント**の face metrics から実測する
        // （format 側から辿るため取り違えが起きない）。取得失敗は
        // warn＋行送りピッチと同丈の比（`line_pitch(h) / h`）へ縮退する（帯はピッチで
        // 頭打ちゆえ縮退値でも隣接行を侵さない）。
        let font_metrics = measure_font_metrics(factory, &format);
        let line_box_ratio = font_metrics
            .map(|m| (m.ascent as f32 + m.descent as f32) / m.designUnitsPerEm as f32)
            .unwrap_or_else(|| {
                let fallback_ratio = if font.height > 0.0 {
                    config.line_pitch(font.height) / font.height
                } else {
                    1.0
                };
                warn!(
                    font = %font.name,
                    line_gap = config.line_gap,
                    fallback = fallback_ratio,
                    "font face metrics を取得できない——行ボックス比を行送りピッチ相当へ縮退する"
                );
                fallback_ratio
            });
        // 縦書きの em の箱の置き場も、行ボックス比と同じく生成時に 1 度だけ測る（書体の寸法は不変）。
        // 測れないときは 0（行の矩形の真ん中＝列のレシピが em の箱を置く場所）へ縮退する。
        let vertical_em_box_left_ratio = match mode {
            WritingMode::HorizontalTb => None,
            WritingMode::VerticalRl | WritingMode::VerticalLr => Some(
                measure_vertical_em_box_left_ratio(factory, &format, font.height, mode)
                    .unwrap_or_else(|step| {
                        warn!(
                            font = %picked.name,
                            ?mode,
                            step,
                            "縦書きの列の基線を測れない——em の箱を行の矩形の真ん中へ縮退する"
                        );
                        0.0
                    }),
            ),
        };
        // 横書きの字の箱の上端も生成時に 1 度だけ測る。書体の寸法そのものが測れないときは
        // 上の warn! 1 件で足りる（同じ失敗に 2 件目を出さない）ので黙って 0。
        let horizontal_char_box_top_ratio = match (mode, font_metrics) {
            (WritingMode::HorizontalTb, Some(m)) => measure_horizontal_char_box_top_ratio(
                factory,
                &format,
                font.height,
                m.ascent as f32 / m.designUnitsPerEm as f32,
            )
            .unwrap_or_else(|step| {
                warn!(
                    font = %picked.name,
                    step,
                    "横書きの字の箱の上端を測れない——行矩形の上端へ縮退する"
                );
                0.0
            }),
            _ => 0.0,
        };
        let default = &picked.looks.default;
        let cond = probes.enter(ProbeCond::new(
            &picked.face,
            default.bold,
            default.italic,
            picked.height,
            mode,
        ));
        let talk = probes.join_talk(Rc::clone(&fonts));
        Ok(DWriteMetrics {
            factory: factory.clone(),
            format,
            font_height: font.height,
            config: *config,
            line_box_ratio,
            vertical_em_box_left_ratio,
            horizontal_char_box_top_ratio,
            probes,
            cond,
            talk,
            fonts,
            bound_face: picked.face,
            default_key: font.looks.default.font_key(),
            mode,
            probe_formats: RefCell::new(HashMap::new()),
            probe_format_creations: Cell::new(0),
            seen_epoch: Cell::new(fonts_epoch),
        })
    }

    /// 受け取った解決台帳の**観測口**（テスト専用・本番の共有経路ではない）。
    ///
    /// 描画側との共有はこの読み口を経由しない——`actor_decoration.rs::build_actor_render` が
    /// [`FontCatalog`] を 1 つだけ作り、[`DWriteMetrics::new_shared`] と
    /// [`ViewboxExecutor::new_shared`](crate::viewbox_draw::ViewboxExecutor::new_shared) の
    /// **両方へ引数で渡す**形で共有が成立する。ゆえに本関数の本番の呼び手は 0 で、
    /// テストの観測と操作の口である——「渡した台帳がそのまま使われている」（`Rc` の同一性・
    /// `the_shared_catalog_constructor_measures_the_same_as_the_owning_one`）、実フォントの前提
    /// （`require_yu_gothic`）、台詞の境目（`forget_talk`）を確かめる檻が呼ぶ。
    /// 本番の入口ではないことを構造で示すため [`probe_format_creations`](Self::probe_format_creations)
    /// と同じく `#[cfg(test)]` で塞いである。
    #[cfg(test)]
    pub(super) fn fonts(&self) -> &FontCatalog {
        &self.fonts
    }

    /// `look.font_key() == self.default_key` と同じ答えを、字ごとに鍵（名前の列の複製）を作らずに欄で比べて出す。
    fn is_default_look(&self, look: &TextLook) -> bool {
        // 欄を全部ほどく: FontKey に欄が増えたらここが通らず、比べの漏れを防ぐ。
        let FontKey {
            name,
            height_bits,
            bold,
            italic,
        } = &self.default_key;
        look.height.to_bits() == *height_bits
            && look.bold == *bold
            && look.italic == *italic
            && look.name == *name
    }

    /// 台帳の台詞の番号が進んでいたら、表の寿命を「1 つの台詞のあいだ」に揃える。
    ///
    /// 試験用書式と自分の台詞の段（既定でない見た目・クラスタ・覚えた失敗）を捨てる（覚えた失敗は
    /// ここで試し直しになる）。台詞をまたいで残す段（既定の見た目の 1 スカラーの成功）には触らない。
    fn sync_talk(&self) {
        let epoch = self.fonts.talk_epoch();
        if epoch == self.seen_epoch.get() {
            return;
        }
        self.probe_formats.borrow_mut().clear();
        self.probes.reset_talk(self.talk);
        self.seen_epoch.set(epoch);
    }

    /// 計測鍵ごとの試験用書式（**鍵ごとに 1 度だけ**生成して持ち回す）。
    ///
    /// 顔は「鍵の候補列の顔、全滅なら束縛の顔」（[`FontCatalog::face_or`]）——描画の範囲指定
    /// （`apply_font_ranges`）と同じ規則なので、全滅の区間も描画と同じ顔で測る。書式は束縛書式と共用の
    /// `draw.rs::try_create_format` に顔と鍵の太字／斜体／大きさを渡して作り、最後に同じ
    /// [`DirectionRecipe`] を焼く（設定の写しを持たない）。
    /// 計測鍵が顔を一意に決めるので、記憶の鍵は計測鍵のまま。作れなかった鍵も `None` で覚え
    /// （`error!` は作れなかったときの 1 回だけ）、台詞の切れ目まで試し直さない。
    fn probe_format_for(&self, key: &FontKey) -> Option<IDWriteTextFormat> {
        if let Some(format) = self.probe_formats.borrow().get(key) {
            return format.clone();
        }
        let face = self.fonts.face_or(&key.name, &self.bound_face);
        let format = try_create_format(
            &self.factory,
            &face,
            key.bold,
            key.italic,
            f32::from_bits(key.height_bits),
        )
        .map_err(device_err("CreateTextFormat(probe)"))
        .and_then(|format| {
            self.probe_format_creations
                .set(self.probe_format_creations.get() + 1);
            DirectionRecipe::for_mode(self.mode).apply(&format)?;
            Ok(format)
        })
        .ok();
        self.probe_formats
            .borrow_mut()
            .insert(key.clone(), format.clone());
        format
    }

    /// 試験用書式を実際に生成した回数（テスト観測用: 同じ鍵の 2 度目が生成を起こさない檻）。
    #[cfg(test)]
    pub(super) fn probe_format_creations(&self) -> usize {
        self.probe_format_creations.get()
    }

    /// 既定の見た目で 1 文字（クラスタ 1 つ）を測る。1 スカラーの成功は台詞をまたいで残す段へ、
    /// それ以外は台詞の段へ入れる。
    fn measure_default(&self, text: &str) -> Option<GlyphProbe> {
        let mut chars = text.chars();
        let scalar = chars.next().filter(|_| chars.next().is_none());
        if let Some(kept) = scalar.and_then(|ch| self.probes.kept(self.cond, ch)) {
            return Some(kept);
        }
        let probe = self.measure(text, &self.default_key, &self.format, scalar.is_some())?;
        if let Some(ch) = scalar {
            self.probes.keep(self.cond, ch, probe, self.talk);
        }
        Some(probe)
    }

    /// 台詞の段で引きながら、指定の書式で 1 文字（クラスタ 1 つ）を測る。
    ///
    /// 記憶に無く、この台詞のあいだ測らない見た目でもなければ probe layout を作って測る（失敗は
    /// [`probe`](Self::probe) 内で `error!` 済みで `None` を覚える——縮退値は呼び手が決め、台詞の
    /// 切れ目まで試し直さない）。`keep_success` なら成功は台詞の段へ入れず呼び手に任せる。
    fn measure(
        &self,
        text: &str,
        key: &FontKey,
        format: &IDWriteTextFormat,
        keep_success: bool,
    ) -> Option<GlyphProbe> {
        if let Some(cached) = self.probes.talk_get(self.talk, key, text) {
            return cached;
        }
        if self.probes.talk_suppressed(self.talk, key) {
            return None;
        }
        let probe = self.probe(text, format).ok();
        self.probes.note_probe();
        if !(keep_success && probe.is_some()) {
            self.probes.talk_insert(self.talk, key, text, probe);
        }
        probe
    }

    /// 1 文字（クラスタ 1 つ）全体の未折返し probe layout を指定の書式で、行と同じ生成口
    /// （[`create_line_layout`]・縦書きは列のレシピ）で生成し、cluster metrics の width 合計と、
    /// 横書きなら同じ layout から読んだインクを返す（計測と行は同じ設定）。行送り軸の箱は書式の大きさ。
    fn probe(&self, text: &str, format: &IDWriteTextFormat) -> Result<GlyphProbe, TextLayerError> {
        // SAFETY: Windows API 境界。生きている書式の値を読むだけ。
        let block_extent = unsafe { format.GetFontSize() };
        let layout = create_line_layout(&self.factory, text, format, block_extent, self.mode)?;
        let clusters = cluster_metrics(&layout).map_err(device_err("GetClusterMetrics(probe)"))?;
        let ink = match self.mode {
            WritingMode::HorizontalTb => probe_ink(&layout, block_extent)?,
            WritingMode::VerticalRl | WritingMode::VerticalLr => {
                FixedMetrics.horizontal_ink(text, block_extent)
            }
        };
        Ok(GlyphProbe {
            advance: clusters.iter().map(|c| c.width).sum(),
            ink,
        })
    }

    /// キャッシュ済みの成功した計測数（失敗の `None` は数えない。テスト観測用: 同じ「計測鍵と文字」の
    /// 再計測が probe を増やさない檻・鍵が文字だけへ戻れば見た目違いが同じ組に潰れて赤くなる）。
    ///
    /// `pub(super)`: ファサード配下の兄弟テスト（`draw_format_metrics_tests.rs`＝
    /// `crate::draw` の子）から見える最小の可視性。crate 外へは出さない。
    #[cfg(test)]
    pub(super) fn cached_probe_count(&self) -> usize {
        self.probes.cached_successes(self.cond, self.talk)
    }
}

impl Drop for DWriteMetrics {
    fn drop(&mut self) {
        self.probes.leave_talk(self.talk);
        self.probes.leave(self.cond);
    }
}

impl GlyphMetrics for DWriteMetrics {
    /// 実測送り幅（image px＝format の DIP そのまま・writing_mode の行内軸方向の寸）。
    ///
    /// `font_height` は束縛フォント（format へ焼き込み済み）と一致していることが契約。
    /// 不一致は `warn!`＋縮退継続（値は束縛 format の実測のまま——probe は描画と同一
    /// format が正準のため引数側へ寄せない）。probe 失敗は `error!`（[`device_err`]）
    /// 済みで、決定論の縮退値（`FixedMetrics` と同式: ASCII だけのクラスタ＝height/2・
    /// それ以外＝height）を返して継続する（trait は失敗経路を持たない・log-first でログ無し
    /// 失敗にしない）。
    fn advance(&self, text: &str, font_height: f32) -> f32 {
        if font_height != self.font_height {
            warn!(
                requested = font_height,
                bound = self.font_height,
                "advance へ束縛フォントと異なる font_height が渡された——束縛 format の実測を返す"
            );
        }
        self.sync_talk();
        // 失敗は probe 内で error! 済みで覚えてある（台詞の切れ目まで試し直さない）。
        self.measure_default(text)
            .map_or_else(|| degraded_advance(text, self.font_height), |p| p.advance)
    }

    /// 見た目込みの実測送り幅。
    ///
    /// 既定の見た目（束縛書式に焼いた鍵と同値）は [`advance`](Self::advance) の
    /// **同じ経路**をそのまま通る——装飾を使わない台本の計測値は `advance` と同じ。
    /// それ以外は鍵ごとの試験用書式で測り「計測鍵と文字」の組で記憶する。
    /// 書式の生成に失敗したときは `error!` 済みの縮退値（`FixedMetrics` と同式・
    /// 基準は**その見た目の**大きさ）を返して継続する。
    fn advance_styled(&self, text: &str, look: &TextLook) -> f32 {
        self.sync_talk();
        if self.is_default_look(look) {
            return self.advance(text, look.height);
        }
        let key = look.font_key();
        self.probe_format_for(&key)
            .and_then(|format| self.measure(text, &key, &format, false))
            .map_or_else(|| degraded_advance(text, look.height), |p| p.advance)
    }

    /// 送り幅と同じ probe layout から読んだ字の基線とインクの上端・下端（横書きに束縛した物だけ）。
    ///
    /// 縦書きに束縛した物・測れなかった字は既定の実装の答え（インク 0）。下線は計測鍵に入らない。
    fn horizontal_ink(&self, text: &str, font_height: f32) -> GlyphInk {
        self.sync_talk();
        self.measure_default(text)
            .map_or_else(|| FixedMetrics.horizontal_ink(text, font_height), |p| p.ink)
    }

    /// 見た目込みの字の基線とインクの上端・下端（経路は [`advance_styled`](Self::advance_styled) と同じ）。
    fn horizontal_ink_styled(&self, text: &str, look: &TextLook) -> GlyphInk {
        self.sync_talk();
        if self.is_default_look(look) {
            return self.horizontal_ink(text, look.height);
        }
        let key = look.font_key();
        self.probe_format_for(&key)
            .and_then(|format| self.measure(text, &key, &format, false))
            .map_or_else(|| FixedMetrics.horizontal_ink(text, look.height), |p| p.ink)
    }

    /// 行送りピッチ＝正典式 `font_height + 行間`。式は [`TextLayerConfig::line_pitch`]
    /// が唯一の定義点で、ここは委譲するだけ（自前の足し算を持たない）。
    fn line_pitch(&self, font_height: f32) -> f32 {
        self.config.line_pitch(font_height)
    }

    /// 実レンダリング行ボックス丈＝`font_height × (ascent + descent) ÷ designUnitsPerEm`
    /// （生成時に実測した [`line_box_ratio`](Self::line_box_ratio) を掛けるだけ・文字列非依存）。
    ///
    /// 実測例: Yu Gothic UI ＝ upem 2048・ascent 2210・descent 514 → 比 1.3301
    /// （28px で 37.24px＝em ボックス 28px より 9.24px 高い）／ＭＳ ゴシック ＝ upem 256・
    /// ascent 220・descent 36 → 比ちょうど 1.0（既定フォントでは em ボックスと一致するため
    /// **既定フォントだけを見ていると descent はみ出しが観測されない**）。
    fn line_box_height(&self, font_height: f32) -> f32 {
        font_height * self.line_box_ratio
    }

    /// 縦書きの em の箱の左＝生成時に実測した比 × `font_height`（問われた向きが束縛した縦書きと
    /// 同じとき）。縦書きに束縛した物へ別の向き（横書きを含む）を問うたときは 0（列のレシピは
    /// どちらの向きでも em の箱を行の矩形の真ん中に置く）。横書きに束縛した物は既定の実装。
    ///
    /// 列のレシピ（行間 UNIFORM・基線は箱の幅の半分）の下の実測は Yu Gothic UI・ＭＳ ゴシック・
    /// 列のレシピの前の値は Yu Gothic UI ∓0.1650・游ゴシック −0.3013。
    ///
    /// `None` の枝（横書きに束縛した物へ縦書きを問う）は**本番では通らない**: 本番の呼び手は
    /// `choice.rs::line_bands` だけで、`actor_present.rs` は計測器を作ったのと同じ `resolved.mode` を
    /// 渡し、向きが変われば描画資源ごと計測器を作り直す（箱も同じ）。値は今の式のまま残す。
    fn vertical_em_box_left(&self, font_height: f32, mode: WritingMode) -> f32 {
        match self.vertical_em_box_left_ratio {
            Some(ratio) if mode == self.mode => ratio * font_height,
            Some(_) => 0.0,
            None => {
                column_centred_em_box_left(self.line_box_height(font_height), font_height, mode)
            }
        }
    }

    /// 横書きの字の箱の上端＝生成時に実測した比 × `font_height`（縦書きに束縛した物・測れなかった物は 0）。
    fn horizontal_char_box_top(&self, font_height: f32) -> f32 {
        self.horizontal_char_box_top_ratio * font_height
    }
}

/// 横書きの probe layout（行送りの軸の箱＝`box_height`）の 1 行目の基線と、はみ出しから出すインクの上端・下端。
/// インクの無い字（DirectWrite ははみ出しの上 0・下 −箱の丈＝空の箱を返す）は上端も下端も基線に置く。
fn probe_ink(layout: &IDWriteTextLayout, box_height: f32) -> Result<GlyphInk, TextLayerError> {
    let mut lines = [DWRITE_LINE_METRICS::default(); 4];
    let mut count = 0;
    // SAFETY: lines は 4 要素の有効な書き込み先で、DirectWrite は count と渡した長さの内側だけに書く。
    unsafe { layout.GetLineMetrics(Some(lines.as_mut_ptr()), lines.len() as u32, &mut count) }
        .ok()
        .map_err(device_err("GetLineMetrics(probe)"))?;
    let baseline = lines[0].baseline;
    let overhang = overhang_metrics(layout).map_err(device_err("GetOverhangMetrics(probe)"))?;
    let (ink_top, ink_bottom) = (-overhang.top, box_height + overhang.bottom);
    Ok(if ink_bottom > ink_top {
        GlyphInk {
            baseline,
            ink_top,
            ink_bottom,
        }
    } else {
        GlyphInk {
            baseline,
            ink_top: baseline,
            ink_bottom: baseline,
        }
    })
}

/// 実測できないときの決定論の縮退送り幅（式は [`FixedMetrics`] の送り幅の 1 か所: ASCII だけの
/// クラスタ＝高さ半分・それ以外＝高さ 1 つ分）。
fn degraded_advance(text: &str, height: f32) -> f32 {
    FixedMetrics.advance(text, height)
}

/// format が束縛したフォントの face metrics（`DWRITE_FONT_METRICS`・upem ＞ 0 を確かめた物）を返す。
/// 行ボックス比 `(ascent + descent) ÷ upem` などの比は呼び手が作る。
///
/// format 自身が持つ family 名・フォント コレクション・weight/style/stretch を辿るため、
/// 書式に焼いた**実際に描画されるフォント**を測る。
/// 取得経路のいずれかが失敗・不在（family 未発見・upem 0 等）なら `None`（呼び手が縮退）。
pub(crate) fn measure_font_metrics(
    factory: &IDWriteFactory2,
    format: &IDWriteTextFormat,
) -> Option<DWRITE_FONT_METRICS> {
    // family 名（format 焼込値）。
    // SAFETY: Windows API 境界。生きている書式の値を読むだけ。
    let len = unsafe { format.GetFontFamilyNameLength() } as usize;
    let mut name = vec![0u16; len + 1];
    // SAFETY: Windows API 境界。`name` は `name.len()` 要素の書き込み先で、その長さを渡す。
    unsafe { format.GetFontFamilyName(name.as_mut_ptr(), name.len() as u32) }
        .ok()
        .ok()?;
    let name = HSTRING::from_wide(&name[..len]);
    // フォント コレクション（format が持たなければシステム コレクション）。
    // SAFETY: Windows API 境界。生きている書式への問い合わせ。
    let collection: IDWriteFontCollection = match unsafe { format.GetFontCollection() } {
        Ok(c) => c,
        Err(_) => {
            let base: &IDWriteFactory = factory;
            let mut system: Option<IDWriteFontCollection> = None;
            // SAFETY: Windows API 境界。出の場所は生きている `Option` 1 つ。
            unsafe { base.GetSystemFontCollection(&mut system, false) }
                .ok()
                .ok()?;
            system?
        }
    };
    let mut index = 0u32;
    let mut exists = BOOL(0);
    // SAFETY: Windows API 境界。`name` は呼び出しの間生きている NUL で終わる UTF-16 で、
    // 出の場所は生きている局所の 2 つ。
    unsafe { collection.FindFamilyName(name.as_ptr(), &mut index, &mut exists) }
        .ok()
        .ok()?;
    if !exists.as_bool() {
        return None;
    }
    // SAFETY: Windows API 境界。`index` は直前の FindFamilyName が在ると答えた家族の番号。
    let family = unsafe { collection.GetFontFamily(index) }.ok()?;
    // SAFETY: Windows API 境界。生きている家族と書式への問い合わせ。
    let font = unsafe {
        family.GetFirstMatchingFont(
            format.GetFontWeight(),
            format.GetFontStretch(),
            format.GetFontStyle(),
        )
    }
    .ok()?;
    // SAFETY: Windows API 境界。生きている書体への問い合わせ。
    let face = unsafe { font.CreateFontFace() }.ok()?;
    let mut metrics = DWRITE_FONT_METRICS::default();
    // SAFETY: Windows API 境界。出の場所は生きている局所の構造体 1 つ。
    unsafe { face.GetMetrics(&mut metrics) };
    if metrics.designUnitsPerEm == 0 {
        return None;
    }
    Some(metrics)
}

/// 束縛した書式で、縦書きの em の箱の左の比 `(x − h/2) ÷ h` を測る。
///
/// x は列の基線の行矩形の左辺からの位置で、本番の行と同じ書式・同じ生成口（[`create_line_layout`]・
/// 列のレシピ）・同じ幅 h の仮名 1 字（「あ」）の TextLayout の
/// `GetMetrics().left + GetLineMetrics()[0].baseline`（式 A）。列のレシピは基線を箱の幅の半分に
/// 置くので、実測は書体によらず 0。
/// 失敗は失敗した所の名前を `Err` で返す（生成口の失敗は `error!` 済み・呼び手が `warn!` に載せて縮退）。
fn measure_vertical_em_box_left_ratio(
    factory: &IDWriteFactory2,
    format: &IDWriteTextFormat,
    font_height: f32,
    mode: WritingMode,
) -> Result<f32, &'static str> {
    if font_height <= 0.0 {
        return Err("font_height <= 0");
    }
    let layout = create_line_layout(factory, "あ", format, font_height, mode)
        .map_err(|_| "create_line_layout")?;
    let mut text = DWRITE_TEXT_METRICS::default();
    // SAFETY: Windows API 境界。出の場所は生きている局所の構造体 1 つ。
    unsafe { layout.GetMetrics(&mut text) }
        .ok()
        .map_err(|_| "GetMetrics")?;
    let mut lines = [DWRITE_LINE_METRICS::default(); 4];
    let mut count = 0;
    // SAFETY: lines は 4 要素の有効な書き込み先で、DirectWrite は count と渡した長さの内側だけに書く。
    unsafe { layout.GetLineMetrics(Some(lines.as_mut_ptr()), lines.len() as u32, &mut count) }
        .ok()
        .map_err(|_| "GetLineMetrics")?;
    if count == 0 {
        return Err("GetLineMetrics: 行が 0 本");
    }
    let ratio = (text.left + lines[0].baseline - font_height / 2.0) / font_height;
    if ratio.is_finite() {
        Ok(ratio)
    } else {
        Err("値が有限でない")
    }
}

/// 束縛した書式で、横書きの字の箱の上端の比 `(基線 − ascent_ratio × h) ÷ h` を測る。
///
/// 基線は本番の行と同じ書式・同じ生成口（[`create_line_layout`]・横書き）・同じ箱の高さ h の
/// 仮名 1 字（「あ」）の TextLayout の `GetLineMetrics()[0].baseline`。書体の行間を DirectWrite が
/// 行の上に置く分だけ正になる（游ゴシック 20 で 6.2988・行間 0 の書体は 0）。
/// 失敗は失敗した所の名前を `Err` で返す（生成口の失敗は `error!` 済み・呼び手が `warn!` に載せて縮退）。
fn measure_horizontal_char_box_top_ratio(
    factory: &IDWriteFactory2,
    format: &IDWriteTextFormat,
    font_height: f32,
    ascent_ratio: f32,
) -> Result<f32, &'static str> {
    if font_height <= 0.0 {
        return Err("font_height <= 0");
    }
    let layout = create_line_layout(
        factory,
        "あ",
        format,
        font_height,
        WritingMode::HorizontalTb,
    )
    .map_err(|_| "create_line_layout")?;
    let mut lines = [DWRITE_LINE_METRICS::default(); 4];
    let mut count = 0;
    // SAFETY: lines は 4 要素の有効な書き込み先で、DirectWrite は count と渡した長さの内側だけに書く。
    unsafe { layout.GetLineMetrics(Some(lines.as_mut_ptr()), lines.len() as u32, &mut count) }
        .ok()
        .map_err(|_| "GetLineMetrics")?;
    if count == 0 {
        return Err("GetLineMetrics: 行が 0 本");
    }
    let ratio = (lines[0].baseline - ascent_ratio * font_height) / font_height;
    if ratio.is_finite() {
        Ok(ratio)
    } else {
        Err("値が有限でない")
    }
}

/// レイアウトの全部のクラスタの測り（大きさを聞いてから取る GetClusterMetrics の 2 回呼びの唯一の場所）。
///
/// 大きさの問い合わせが「入れ物が足りない」以外で失敗したら `error!` を 1 行残して `Err`。
pub(crate) fn cluster_metrics(
    layout: &IDWriteTextLayout,
) -> windows_core::Result<Vec<DWRITE_CLUSTER_METRICS>> {
    let mut actual_count = 0u32;
    // SAFETY: Windows API 境界。入れ物なし・最大 0 で数だけを `actual_count` へ書かせる。
    match unsafe { layout.GetClusterMetrics(None, 0, &mut actual_count) }.ok() {
        Ok(()) => return Ok(Vec::new()),
        Err(e) if e.code() == E_NOT_SUFFICIENT_BUFFER => {}
        Err(e) => {
            tracing::error!(error = %e, "GetClusterMetrics の大きさの問い合わせが失敗した");
            return Err(e);
        }
    }
    if actual_count == 0 {
        return Ok(Vec::new());
    }
    let mut metrics = vec![DWRITE_CLUSTER_METRICS::default(); actual_count as usize];
    // SAFETY: Windows API 境界。`metrics` は `metrics.len()` 個の要素を持ち、その数を最大として渡す。
    unsafe {
        layout.GetClusterMetrics(
            Some(metrics.as_mut_ptr()),
            metrics.len() as u32,
            &mut actual_count,
        )
    }
    .ok()?;
    metrics.truncate(actual_count as usize);
    Ok(metrics)
}

/// レイアウトの箱の各辺からのインクのはみ出し（正＝外へはみ出す量・負＝内側の余り）。
pub(crate) fn overhang_metrics(
    layout: &IDWriteTextLayout,
) -> windows_core::Result<DWRITE_OVERHANG_METRICS> {
    let mut overhangs = DWRITE_OVERHANG_METRICS::default();
    // SAFETY: Windows API 境界。出の場所は生きている局所の構造体 1 つ。
    unsafe { layout.GetOverhangMetrics(&mut overhangs) }.ok()?;
    Ok(overhangs)
}

#[cfg(test)]
#[path = "draw_metrics_styled_tests.rs"]
mod styled_tests;
