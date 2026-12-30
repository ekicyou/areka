//! # draw — DirectWrite/D2D 描画実行（COM 層・ファサード）
//!
//! フォント解決・縦書きレシピの lift・書式生成を担う。役割ごとに 3 つの子モジュール（兄弟ファイル）へ分かれる:
//!
//! | ファイル | 担当 |
//! |---|---|
//! | `draw.rs`（本ファイル） | 既定値・[`ResolvedFont`]・[`DirectionRecipe`]・書式生成・TextLayout の唯一の生成口（[`create_line_layout`]・縦書きの列のレシピ） |
//! | `draw_metrics.rs` | [`DWriteMetrics`]（計測専用 probe layout・行ボックス比の実測） |
//! | `draw_line_store.rs` | [`LineLayoutStore`]（行 TextLayout の生成・キャッシュ・インクはみ出しの実測） |
//! | `draw_catalog.rs` | [`FontCatalog`]（フォント候補列→顔（家族・太さ・幅・斜体）の解決＝家族名、無ければ GDI の名前で引く・記憶・記録の 1 度化） |
//! | `draw_probe_cache.rs` | 字の幅の控えの型（測りの条件・番号・重みの定数・台詞の段の入れ物） |
//!
//! 子は `super::` でファサードの定数・型・ヘルパを辿り、ファサードが再輸出するので
//! crate 内から見た入口は `crate::draw::DWriteMetrics` 等の形になる。
//!
//! **層規律**: COM 層——UI スレッド専有。`windows`（DirectWrite/D2D）を触るのは
//! 本モジュール群と surface のみ。失敗は log-first（`tracing::error!`＋`Err`）で扱い panic しない。
//!
//! ## フォント解決＋方向レシピ
//!
//! - [`ResolvedFont`]: balloon 定義（[`BalloonModel`] の `Font`）から描画・レイアウト生成に
//!   必要な設定一式を解決する。欠落は ukadoc 既定へフォールバック
//!   （[`DEFAULT_FONT_NAME`]＝ＭＳ ゴシック／[`DEFAULT_FONT_HEIGHT`]＝12／色＝黒）。
//! - [`DirectionRecipe`]: `writing_mode` の解釈結果 [`WritingMode`] から DirectWrite の
//!   方向設定 4 点（Reading/Flow/Text/Paragraph）を一意に導出する。レシピは
//!   wintf `typewriter_layout.rs` 実証済みレシピの **lift（複製）**——wintf の
//!   テキスト widget system へは依存しない。
//! - [`create_text_format`]: 上記 2 つを実 `IDWriteTextFormat` へ焼き込む
//!   （生成失敗は `error!`＋`Device` エラー・既定の書体で作り直さない）。
//! - 無効表示の層（`disable.font.*`）は [`ResolvedFont::looks`] で**実体化済み**
//!   （`\f[disable]` の戻し先）。行単位の文字装飾（[`TextEffects`]）だけが
//!   **型シームのみ・実挙動なし**のまま残る（予約）。
//! - 縦書きの寄せと下線の写像は確定済み（`align` は `left`＝上寄せ／`right`＝下寄せ／`center`＝縦中央、
//!   `valign` は `top`＝右寄せ／`bottom`＝左寄せ、下線は列の右側）。正典 2 ページで
//!   `valign` の写像が逆である事実と areka が採る側の理由は `doc/compat-architecture.md` の
//!   該当行が正本。
//!
//! ## 計測専用 probe layout（probe 規約）
//!
//! [`DWriteMetrics`]: **未折返しの測定専用 probe TextLayout** の cluster metrics から
//! [`GlyphMetrics`] を実装し、純粋層 `LayoutEngine` へ実測送り幅を注入する:
//!
//! - probe は**折返し決定より前**に生成する（計測→折返しの一方向＝鶏卵の構造的切断）。
//! - probe の format は描画と**同一の [`create_text_format`] 経路**
//!   （フォント・サイズ・writing_mode 写像設定込み）で生成する。
//! - probe layout は折返し無効寸（[`PROBE_MAX_EXTENT`]）で組む＝未折返し。
//! - 計測結果は「計測鍵（[`FontKey`](crate::look::FontKey)）と文字」の組で覚える（同じ組なら同じ
//!   送り幅の決定論。字の列の中の位置に依らないので、字を足しても切っても古びない）。
//!   既定の鍵以外の表と、既定の鍵の測れなかった字・複数のスカラーの字（クラスタ）は台詞の切れ目で
//!   捨てる（[`DWriteMetrics`] の `sync_talk`）。
//!
//! ## probe/描画 一致 invariant
//!
//! probe（1 文字＝クラスタ 1 つごとの計測）と描画行 TextLayout の cluster advance の**同値** invariant は
//! 本モジュールの統合テスト（`probe_advances_match_drawn_line_advances_per_cluster`／
//! `advance_divergence_would_surface_as_wrap_position_drift`）が檻化する——乖離は
//! クリップに隠れず折返し位置のズレとして赤くなる。

use areka_parsers::balloon::BalloonModel;
use tracing::warn;
use windows_core::{HSTRING, Interface};
use wintf::com::shared::DWriteTextFormat;

use crate::TextLayerError;
use crate::bindings::{
    D2D1_DRAW_TEXT_OPTIONS, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
    DWRITE_FLOW_DIRECTION_LEFT_TO_RIGHT, DWRITE_FLOW_DIRECTION_RIGHT_TO_LEFT,
    DWRITE_FLOW_DIRECTION_TOP_TO_BOTTOM, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG,
    DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_READING_DIRECTION_LEFT_TO_RIGHT, DWRITE_READING_DIRECTION_TOP_TO_BOTTOM,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_RANGE, IDWriteFactory2, IDWriteFontCollection,
    IDWriteTextFormat, IDWriteTextLayout,
};
use crate::canvas::TextEffects;
use crate::choice::ResolvedChoiceStyle;
use crate::color::CursorText;
use crate::inline_marker::InlineMarkerLook;
use crate::look::LookLayers;
use crate::surface::device_err;
use crate::writing::WritingMode;

// ---------------------------------------------------------------------------
// 子モジュール（役割ごとの兄弟ファイル）と再輸出
// ---------------------------------------------------------------------------

#[path = "draw_metrics.rs"]
mod metrics;

#[path = "draw_line_store.rs"]
mod line_store;

#[path = "draw_catalog.rs"]
mod catalog;

#[path = "draw_probe_cache.rs"]
mod probe_cache;

pub use catalog::{FontCatalog, FontFace};
pub(crate) use line_store::LineLayoutStore;
pub use metrics::DWriteMetrics;
#[cfg(test)]
pub(crate) use metrics::{cluster_metrics, measure_font_metrics};
pub(crate) use probe_cache::ProbeCache;

/// SSP 既定フォント名（**全角表記** ＭＳ ゴシック・ukadoc 既定）。見た目の側の正典の別名（1 か所に書く）。
pub const DEFAULT_FONT_NAME: &str = crate::look::UKADOC_DEFAULT_FONT_NAME;

/// 既定フォント高さ 12（**image px**・「単位はピクセル：ポイントではない」・ukadoc 既定）。
/// 見た目の側の正典の別名。
pub const DEFAULT_FONT_HEIGHT: f32 = crate::look::UKADOC_DEFAULT_FONT_HEIGHT;

/// 文字を描くときの描画オプションの唯一の定義点（色つきの字形を出す）。
///
/// 指定フォントに無い絵文字は OS の代替
/// フォントの色つきの字形で出て、色つきの字形の版（COLR v0／v1）と、色つきの字形が無いときの
/// 単色は OS に任せる（フォントの差し替えの規則・代替の表・自前の描き手は持たない）。
/// 色つきの字形を持たない文字の画素はこのオプションで変わらない。
///
/// 影を描くときは、複製にこの定数を使わず単色の塗りで描く。
pub(crate) const TEXT_DRAW_OPTIONS: D2D1_DRAW_TEXT_OPTIONS =
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;

/// TextFormat のロケール（wintf typewriter レシピからの lift・日本語正準）。
const LOCALE_JA_JP: &str = "ja-JP";

/// probe layout と行 TextLayout の折返し無効寸（image px）。行内軸へ与え（行送り軸は
/// `block_extent`・[`create_line_layout`]）、DirectWrite に**折り返させない**（probe 規約）。
/// 字の大きさに上限は無い（`\f[height,N]`）ので 1e6 より長い行もありうるが、それでも
/// 折り返らない: 描画範囲（image px で高々数百）より長い行は純粋層の折返し（`layout_scan_glyph.rs`
/// の ③'）で字が 1 つだけになり、DirectWrite は 1 つのクラスタの中では折り返さない。
pub const PROBE_MAX_EXTENT: f32 = 1.0e6;

/// バルーン背景色の既定（白）——無効表示の混色の相手がまだ分からないときに使う。
/// 実の背景（バルーン画像の原点画素）を知っている呼び手は
/// [`ResolvedFont::resolve_with_background`] へそれを渡す。
pub const DEFAULT_BALLOON_BACKGROUND: (u8, u8, u8) = (255, 255, 255);

/// 解決済みフォント一式（`ViewboxExecutor::render_styled` の `font` 引数）。
///
/// balloon 定義の欠落成分を ukadoc 既定で埋めた「レイアウト生成に必要な設定一式」。
/// [`resolve`](Self::resolve) だけが生成口（テストを除く）で、`height` は常に正値。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedFont {
    /// `font.name` の先頭名 or [`DEFAULT_FONT_NAME`]。[`FontCatalog::pick`] が解いた後は、候補列の
    /// うち実在した顔の家族名（全滅なら [`DEFAULT_FONT_NAME`]）に差し替わる。
    pub name: String,
    /// カンマ区切り複数指定（SSP 拡張）の残余名。[`name`](Self::name) に続けて候補列
    /// （`looks.default.name`）に入り、[`FontCatalog::pick`] が記述順に試す。
    pub fallback_chain: Vec<String>,
    /// フォント高さ（image px・DirectWrite fontsize へ素通し・欠落/0 は [`DEFAULT_FONT_HEIGHT`]）。
    pub height: f32,
    /// フォント色 r/g/b（成分独立既定 0＝欠落は黒・ukadoc 既定）。
    pub color: (u8, u8, u8),
    /// 行単位の文字装飾の予約シーム（実挙動なし）。
    pub effects: TextEffects,
    /// 既定／無効表示の 2 層＋選択肢文字色。
    ///
    /// `\f[default]`／`\f[disable]` の戻し先で、本型が唯一の構築点。
    /// `looks.default` の `name`（＝[`name`](Self::name) ＋ [`fallback_chain`](Self::fallback_chain)）・
    /// `height`・`color` が同名のフィールドと一致することは、構築が
    /// [`resolve_with_background`](Self::resolve_with_background) の 1 か所だけであることが保証する。
    pub looks: LookLayers,
    /// 採用した顔（家族名・太さ・幅・斜体）。組み立ては [`name`](Self::name) の
    /// 未解決の Regular の顔で、[`FontCatalog::pick`] が解決した顔へ差し替える。
    pub face: FontFace,
    /// 行の中の印（`\![*]`・`%*`）の見た目。解決は既定の丸を入れ、runtime が
    /// アクターごとに覚えた印の絵を解いた直後に押す（`actor_decoration.rs` の `resolve_stamped`）。
    pub inline_marker: InlineMarkerLook,
}

impl ResolvedFont {
    /// balloon 定義からフォント設定一式を解決する。
    ///
    /// - `font.name` 欠落 → [`DEFAULT_FONT_NAME`]（ukadoc 既定＝正常系・ログなし）。
    ///   カンマ区切り複数指定は先頭名を `name`、残余を [`fallback_chain`](Self::fallback_chain)
    ///   に置き、全体を候補列にする（顔は [`FontCatalog::pick`] が記述順に解く）。宣言はあるが実質空（空文字/空白/カンマのみ）は縮退
    ///   （`warn!`＋既定フォント）。
    /// - `font.height` 欠落 → [`DEFAULT_FONT_HEIGHT`]（正常系・ログなし）。
    ///   `0` は DirectWrite fontsize の正値制約を満たせない縮退値（`warn!`＋既定値）。
    /// - `font.color.r/g/b` は成分独立既定 0（欠落＝黒・正常系・ログなし）。
    pub fn resolve(model: &BalloonModel) -> ResolvedFont {
        ResolvedFont::resolve_with_background(model, DEFAULT_BALLOON_BACKGROUND)
    }

    /// [`resolve`](Self::resolve) にバルーンの**背景色**を与えた形。
    ///
    /// 背景色は無効表示の色を導くためだけに使う（混色の式は
    /// [`crate::color::mix_disabled`] が唯一の実装点）。背景を知らない呼び手は
    /// [`resolve`](Self::resolve) を使い、[`DEFAULT_BALLOON_BACKGROUND`]（白）が採られる。
    ///
    /// バルーン定義の飾り 5 本（`font.bold` ほか）と `disable.font.*` は、
    /// [`crate::balloon_overrides::overrides`] がトークン列へ写し、
    /// [`LookLayers::from_balloon`] の 2 引数へ渡す。宣言が無ければ列は空になる。
    /// 影の 4 キー（`font.shadowcolor.*`／`font.shadowstyle`）はまだ渡さない。
    pub fn resolve_with_background(model: &BalloonModel, background: (u8, u8, u8)) -> ResolvedFont {
        let font = model.font();

        let (name, fallback_chain) = match font.name() {
            None => (DEFAULT_FONT_NAME.to_owned(), Vec::new()),
            Some(raw) => {
                let mut names = raw.split(',').map(str::trim).filter(|s| !s.is_empty());
                match names.next() {
                    Some(first) => (first.to_owned(), names.map(str::to_owned).collect()),
                    None => {
                        warn!(
                            value = raw,
                            "font.name が実質空のため既定フォント ＭＳ ゴシック へフォールバックする"
                        );
                        (DEFAULT_FONT_NAME.to_owned(), Vec::new())
                    }
                }
            }
        };

        let height = match font.height() {
            None => DEFAULT_FONT_HEIGHT,
            Some(0) => {
                warn!(
                    "font.height が 0（DirectWrite fontsize は正値必須）のため既定値 12 へフォールバックする"
                );
                DEFAULT_FONT_HEIGHT
            }
            Some(h) => h as f32,
        };

        let color = font.color();
        let color = (
            color.r().unwrap_or(0),
            color.g().unwrap_or(0),
            color.b().unwrap_or(0),
        );

        // 選択肢の既定文字色は既存の選択肢表示の解決結果から取る——マーカー無し
        // （`cursor.style,none`）は文字色を定めないので既定の文字色。
        let cursor_text = ResolvedChoiceStyle::resolve(Some(model.cursor()), color)
            .paint(color)
            .map_or(color, |(_fill, text)| text);
        let cursor_text = CursorText {
            selected: cursor_text,
            not_selected: cursor_text,
        };

        let mut candidates = Vec::with_capacity(1 + fallback_chain.len());
        candidates.push(name.clone());
        candidates.extend(fallback_chain.iter().cloned());

        let overrides = crate::balloon_overrides::overrides(model);

        ResolvedFont {
            face: FontFace::regular(&name),
            name,
            fallback_chain,
            height,
            color,
            effects: TextEffects::default(),
            looks: LookLayers::from_balloon(
                candidates,
                height,
                color,
                background,
                cursor_text,
                &overrides.font,
                &overrides.disable,
            ),
            inline_marker: InlineMarkerLook::default(),
        }
    }
}

/// DirectWrite 方向設定レシピ——`writing_mode` の解釈結果から**一意に導出**される 4 点セット。
///
/// wintf `typewriter_layout.rs` 実証済みレシピの lift（複製・wintf 非依存）。
/// 写像表:
///
/// | [`WritingMode`] | Reading | Flow |
/// |---|---|---|
/// | `HorizontalTb` | LEFT_TO_RIGHT | TOP_TO_BOTTOM |
/// | `VerticalRl` | TOP_TO_BOTTOM | RIGHT_TO_LEFT |
/// | `VerticalLr` | TOP_TO_BOTTOM | LEFT_TO_RIGHT |
///
/// いずれも Alignment LEADING＋Paragraph NEAR（書字開始角へ寄せる——軸読み替え正準表と整合）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectionRecipe {
    /// `SetReadingDirection` へ渡す行内方向。
    pub reading: i32,
    /// `SetFlowDirection` へ渡す行送り方向。
    pub flow: i32,
    /// `SetTextAlignment` へ渡す行内寄せ（全方向 LEADING）。
    pub text_alignment: i32,
    /// `SetParagraphAlignment` へ渡す行送り寄せ（全方向 NEAR）。
    pub paragraph_alignment: i32,
}

impl DirectionRecipe {
    /// [`WritingMode`] から方向レシピを一意に導出する（3 方向→3 レシピの単射）。
    pub fn for_mode(mode: WritingMode) -> DirectionRecipe {
        let (reading, flow) = match mode {
            WritingMode::HorizontalTb => (
                DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
                DWRITE_FLOW_DIRECTION_TOP_TO_BOTTOM,
            ),
            WritingMode::VerticalRl => (
                DWRITE_READING_DIRECTION_TOP_TO_BOTTOM,
                DWRITE_FLOW_DIRECTION_RIGHT_TO_LEFT,
            ),
            WritingMode::VerticalLr => (
                DWRITE_READING_DIRECTION_TOP_TO_BOTTOM,
                DWRITE_FLOW_DIRECTION_LEFT_TO_RIGHT,
            ),
        };
        DirectionRecipe {
            reading,
            flow,
            text_alignment: DWRITE_TEXT_ALIGNMENT_LEADING,
            paragraph_alignment: DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
        }
    }

    /// レシピを `IDWriteTextFormat` へ焼き込む（失敗は log-first: `error!`＋`Device` Err）。
    pub fn apply<T: Interface>(&self, format: &T) -> Result<(), TextLayerError> {
        let format = format.as_interface::<IDWriteTextFormat>();
        // SAFETY: Windows API 境界。生きている書式へ列挙の値を渡すだけ。
        unsafe {
            format
                .SetReadingDirection(self.reading)
                .ok()
                .map_err(device_err("SetReadingDirection"))?;
            format
                .SetFlowDirection(self.flow)
                .ok()
                .map_err(device_err("SetFlowDirection"))?;
            format
                .SetTextAlignment(self.text_alignment)
                .ok()
                .map_err(device_err("SetTextAlignment"))?;
            format
                .SetParagraphAlignment(self.paragraph_alignment)
                .ok()
                .map_err(device_err("SetParagraphAlignment"))?;
        }
        Ok(())
    }
}

/// 解決済みフォント＋方向レシピから描画/計測共用の `IDWriteTextFormat` を生成する。
///
/// 顔は `font.face`（[`FontCatalog::pick`] が解決した顔）、太字・斜体は既定の見た目
/// （バルーン定義の `font.bold`／`font.italic`）を [`FontFace`] の規則で重ねる。
///
/// フォント生成失敗（Error Categories）: `error!`＋[`TextLayerError::Device`] を 1 件（panic しない・
/// 既定の書体での作り直しはしない）。
/// 計測専用 probe layout（[`DWriteMetrics`]）も**同一のこの format 生成経路**を用いる前提
/// （probe 規約: 描画と同一 TextFormat）。
pub fn create_text_format<T: Interface>(
    factory: &T,
    font: &ResolvedFont,
    mode: WritingMode,
) -> Result<DWriteTextFormat, TextLayerError> {
    text_format(factory.as_interface(), font, mode).map(DWriteTextFormat::new)
}

/// [`create_text_format`] の中身（crate の中の呼び手は束縛の型のまま受け取る）。
pub(crate) fn text_format(
    factory: &IDWriteFactory2,
    font: &ResolvedFont,
    mode: WritingMode,
) -> Result<IDWriteTextFormat, TextLayerError> {
    let (bold, italic) = (font.looks.default.bold, font.looks.default.italic);
    // 作り直しはしない: CreateTextFormat は書体の在る無しを確かめず、顔は pick が
    // 解いてある。断られるのは大きさが不正なときだけで、同じ大きさで作り直しても断られる。
    let format =
        try_create_format(factory, &font.face, bold, italic, font.height).map_err(|e| {
            let hresult = e.code().0;
            tracing::error!(
                hresult,
                font_name = font.name.as_str(),
                font_height = font.height,
                "TextFormat 生成に失敗"
            );
            TextLayerError::Device {
                hresult,
                context: "CreateTextFormat",
            }
        })?;
    DirectionRecipe::for_mode(mode).apply(&format)?;
    Ok(format)
}

/// 顔と太字・斜体の指定から `CreateTextFormat` を 1 回試す（太さ・斜体は [`FontFace`] の規則・
/// 幅は顔のまま・コレクション既定・locale ja-JP＝wintf lift）。書式の設定の唯一の持ち主。
pub(super) fn try_create_format(
    factory: &IDWriteFactory2,
    face: &FontFace,
    bold: bool,
    italic: bool,
    font_size: f32,
) -> windows_core::Result<IDWriteTextFormat> {
    let family = HSTRING::from(face.family.as_str());
    let locale = HSTRING::from(LOCALE_JA_JP);
    // SAFETY: Windows API 境界。2 つの文字列は NUL で終わる UTF-16 で、`family`・`locale` が呼び出しの
    // 間生かす。作った書式は戻りの Result が持つ。
    unsafe {
        factory.CreateTextFormat(
            family.as_ptr(),
            None::<&IDWriteFontCollection>,
            face.weight_with(bold),
            face.style_with(italic),
            face.stretch,
            font_size,
            locale.as_ptr(),
        )
    }
}

/// 縦書きの TextLayout に明示する機能の組（DirectWrite の既定の組から `vpal` 相当を外したもの・
/// 既定と同じ結果になる 10 個を測りで選んだ）。`vert` は入れない
/// （DirectWrite が立てる並びにだけ自分で当てる＝明示すると横倒しの並びまで縦の字形になる）。
/// `vkrn` も入れない（手本 HarfBuzz の縦書きの既定に無い）。
const VERTICAL_FEATURES: [DWRITE_FONT_FEATURE_TAG; 10] = [
    feature_tag(b"ccmp"),
    feature_tag(b"locl"),
    feature_tag(b"mark"),
    feature_tag(b"mkmk"),
    feature_tag(b"rlig"),
    feature_tag(b"calt"),
    feature_tag(b"clig"),
    feature_tag(b"liga"),
    feature_tag(b"kern"),
    feature_tag(b"rclt"),
];

/// OpenType の 4 文字の機能名を DirectWrite の機能の札へ写す（札は名前の 4 バイトの little-endian）。
const fn feature_tag(name: &[u8; 4]) -> DWRITE_FONT_FEATURE_TAG {
    i32::from_le_bytes(*name)
}

/// TextLayout を作る唯一の口（縦書きは列のレシピを当てる）。失敗は `error!`＋[`TextLayerError::Device`]。
///
/// 箱の寸法は行内軸＝折返し無効寸（[`PROBE_MAX_EXTENT`]）・行送り軸＝`block_extent`
/// （横書き＝（`PROBE_MAX_EXTENT`, `block_extent`）・縦書き＝（`block_extent`, `PROBE_MAX_EXTENT`））。
/// 縦書きだけ列のレシピを当てる:
///
/// 1. 行間を UNIFORM・`block_extent`・その半分にする（列の箱の幅を行の箱の幅に揃え、列の基線を
///    その真ん中に置く＝em の箱が行の矩形の真ん中に来る）。
/// 2. [`VERTICAL_FEATURES`] を値 1 で全文字範囲に当てる（既定の組の `vpal` 相当の位置の調整を外す
///    ＝開き括弧類が em の下半分に来る）。
///
/// 横書きには何もしない。書式の言語・方向レシピは変えない。
/// 装飾の範囲指定は生成の後に焼くので、区間の家族名・大きさを変えても機能の組と行間は保たれる。
pub(crate) fn create_line_layout(
    factory: &IDWriteFactory2,
    text: &str,
    format: &IDWriteTextFormat,
    block_extent: f32,
    mode: WritingMode,
) -> Result<IDWriteTextLayout, TextLayerError> {
    let (max_width, max_height) = match mode {
        WritingMode::HorizontalTb => (PROBE_MAX_EXTENT, block_extent),
        WritingMode::VerticalRl | WritingMode::VerticalLr => (block_extent, PROBE_MAX_EXTENT),
    };
    let text = HSTRING::from(text);
    // SAFETY: Windows API 境界。`text` は呼び出しの間生きている UTF-16 の列で、長さはその要素の数。
    // 書式は生きている引数で、作ったレイアウトは戻りの Result が持つ。
    let layout = unsafe {
        factory.CreateTextLayout(
            text.as_ptr(),
            text.len() as u32,
            format,
            max_width,
            max_height,
        )
    }
    .map_err(device_err("CreateTextLayout(line)"))?;
    if mode == WritingMode::HorizontalTb {
        return Ok(layout);
    }
    // SAFETY: Windows API 境界。作ったばかりのレイアウトと組版の設定。値は呼び出しの間だけ借りる。
    unsafe {
        layout
            .SetLineSpacing(
                DWRITE_LINE_SPACING_METHOD_UNIFORM,
                block_extent,
                block_extent / 2.0,
            )
            .ok()
            .map_err(device_err("SetLineSpacing(column)"))?;
        let typography = factory
            .CreateTypography()
            .map_err(device_err("CreateTypography(column)"))?;
        for tag in VERTICAL_FEATURES {
            typography
                .AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: tag,
                    parameter: 1,
                })
                .ok()
                .map_err(device_err("AddFontFeature(column)"))?;
        }
        // 全文字範囲（長さ u32::MAX は DirectWrite が文字列の終わりで切る）。
        let all = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: u32::MAX,
        };
        layout
            .SetTypography(&typography, all)
            .ok()
            .map_err(device_err("SetTypography(column)"))?;
    }
    Ok(layout)
}

#[cfg(test)]
#[path = "draw_test_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "draw_format_metrics_tests.rs"]
mod format_metrics_tests;

#[cfg(test)]
#[path = "draw_probe_invariant_tests.rs"]
mod probe_invariant_tests;
