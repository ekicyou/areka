//! balloon モデル型（I/O 契約の正本）。
//!
//! 集約ルート `BalloonModel` と幾何・フォント sub-struct
//! （`WindowPosition`/`Origin`/`WordWrapPoint`/`ValidRect`/`Font`/`FontColor`）を定義する。
//! これがクロスエンジン I/O 契約の正本であり、本パーサ（`balloon::parse`）が生成者、
//! 下流 `emo-text-layer`（バルーンテキスト）/`emo`（render）が消費者となる。
//!
//! 設計規律:
//! - 各モデル化スカラを `Option<T>` 直持ちとし「未指定（`None`）」を型で表す。
//!   座標成分（x/y・t/b/l/r）と色成分（r/g/b）を**個別に** `Option` 化し、
//!   部分欠落を欠落なく表現する。`None` は `Some(0)` と判別される。
//! - 内部数値型は座標＝`i32`（符号付き・負値＝反対辺オフセットを保持）、
//!   `font.height`＝`u32`（非負）、色成分＝`u8`（0–255）。
//! - フィールドは非公開とし read-only accessor のみ公開する（NewType/opaque 流儀）。
//! - 全公開 struct に `#[non_exhaustive]` を付し、将来のキー追加を後方互換にする。
//! - 派生は最小: 整数のみの型は `Clone, Copy, Debug, PartialEq, Eq`。
//!   `Font` は `Option<String>` を含むため `Copy` 不可（`Clone, Debug, PartialEq, Eq` のみ）。
//! - モデル化 subset は emo2 が使う幾何＋フォントから始め、後から選択肢の `cursor.*`・
//!   スクロールの `arrow*`・`marker*` を足した。ほかの choice/link 系キーはモデル化しない。
//! - `writing_mode`／`budoux_newline`（areka 拡張キー）は additive な生文字列転記フィールドとして
//!   持つ（値の解釈は下流 emo テキスト層）。
//! - `windowposition_raw`（[`WindowPositionRaw`]）も additive な生文字列転記フィールド。
//!   数値化済みの [`WindowPosition`] とは別枠であり、数値化できないキーワードや
//!   `windowposition.limit` の生値を解釈せず保持する。
//! - `vertical_raw` も additive な生文字列転記フィールド。上 2 者と異なり
//!   **areka 拡張キーではなく SSP 正典キー**（`vertical,0`/`1`）であるが、additive にする理由は
//!   同じ——`new` の署名を伸ばさずに追加でき、既存の解析結果を 1 つも変えないためである。
//!   値の解釈（`0`/`1` の判定・語彙外値の縮退・警告）は下流の書字方向の解決層
//!   （`areka-emo-text::writing`）の責務である。
//! - 同じく SSP 正典キーの書体 5 本（`font.bold` ほか・[`FontDecorationRaw`]）・影 4 本
//!   （`font.shadowcolor.*`／`font.shadowstyle`・[`FontShadowRaw`]）・無効表示層 14 本
//!   （`disable.font.*`・[`DisableFont`]）を additive に持つ。書体 5 本・影 4 本は生文字列転記で
//!   あり、`0`/`1`・`none` の判定・語彙外値の縮退・警告は下流の責務である。
//!
//! 構築は同クレートの `balloon::parse`（写像）とテストが公開/クレートパスで行う。
//! `new` コンストラクタ＋read-only accessor という不変値オブジェクト流儀（`sakura::SurfaceArg` 流儀）。

use super::marker::{ArrowKeys, KeyIssue};

/// バルーンの幾何＋フォント subset モデル（クロスエンジン I/O 契約の正本）。
///
/// 「1 バルーンの幾何＋フォント設定」を表す不変値オブジェクト（集約ルート）。
/// 各 sub-struct は独立に「未指定（`None`）」を取り得る。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BalloonModel {
    windowposition: WindowPosition,
    origin: Origin,
    wordwrappoint: WordWrapPoint,
    validrect: ValidRect,
    font: Font,
    writing_mode: Option<String>,
    budoux_newline: Option<String>,
    cursor: BalloonCursor,
    cursor_notselect: BalloonCursor,
    anchor: BalloonAnchor,
    windowposition_raw: WindowPositionRaw,
    vertical_raw: Option<String>,
    text_reveal_raw: Option<String>,
    text_scroll_out_raw: Option<String>,
    line_break_raw: Option<String>,
    hanging_punctuation_raw: Option<String>,
    font_decoration_raw: FontDecorationRaw,
    font_shadow_raw: FontShadowRaw,
    disable_font: DisableFont,
    arrow_keys: ArrowKeys,
    marker_filename: Option<String>,
    key_issues: Vec<KeyIssue>,
}

impl BalloonModel {
    /// 各 sub-struct を束ねて集約ルートを構築する（同クレート写像・テスト用）。
    ///
    /// 後から足した欄（`cursor`・`cursor_notselect`・`anchor`・`windowposition_raw`・`vertical_raw`・`text_reveal_raw`・`text_scroll_out_raw`・`line_break_raw`・`hanging_punctuation_raw`・書体・影・無効表示・矢印・
    /// 印の絵の名前・読めなかった鍵）はここでは未指定（各 `Default`・`None`・空）で初期化し、
    /// `balloon::parse` が `with_*` で重ねる。
    pub fn new(
        windowposition: WindowPosition,
        origin: Origin,
        wordwrappoint: WordWrapPoint,
        validrect: ValidRect,
        font: Font,
        writing_mode: Option<String>,
        budoux_newline: Option<String>,
    ) -> Self {
        BalloonModel {
            windowposition,
            origin,
            wordwrappoint,
            validrect,
            font,
            writing_mode,
            budoux_newline,
            cursor: BalloonCursor::default(),
            cursor_notselect: BalloonCursor::default(),
            anchor: BalloonAnchor::default(),
            windowposition_raw: WindowPositionRaw::default(),
            vertical_raw: None,
            text_reveal_raw: None,
            text_scroll_out_raw: None,
            line_break_raw: None,
            hanging_punctuation_raw: None,
            font_decoration_raw: FontDecorationRaw::default(),
            font_shadow_raw: FontShadowRaw::default(),
            disable_font: DisableFont::default(),
            arrow_keys: ArrowKeys::default(),
            marker_filename: None,
            key_issues: Vec::new(),
        }
    }

    /// cursor.* スタイルモデルを差し替えた値を返す additive ビルダ（不変値オブジェクト流儀）。
    ///
    /// `new` で基層を組んだ後、`balloon::parse` の KV 写像が cursor.* キー群を束ねた
    /// [`BalloonCursor`] を相乗りさせるために消費する（既存呼び出し側は `new` のまま不変）。
    pub fn with_cursor(mut self, cursor: BalloonCursor) -> Self {
        self.cursor = cursor;
        self
    }

    /// `cursor.notselect.*`（非選択中の印）のスタイルモデルを差し替えた値を返す。
    pub fn with_cursor_notselect(mut self, cursor_notselect: BalloonCursor) -> Self {
        self.cursor_notselect = cursor_notselect;
        self
    }

    /// `anchor.*`（アンカーの 3 状態の印）のスタイルモデルを差し替えた値を返す。
    pub fn with_anchor(mut self, anchor: BalloonAnchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// `windowposition.*` の生文字列を差し替えた値を返す additive ビルダ（`with_cursor` 流儀）。
    ///
    /// `new` で基層を組んだ後、`balloon::parse` の KV 写像が `windowposition.x`/`.limit` の
    /// マージ済み生値を相乗りさせるために消費する（既存呼び出し側は `new` のまま不変）。
    pub(crate) fn with_windowposition_raw(mut self, windowposition_raw: WindowPositionRaw) -> Self {
        self.windowposition_raw = windowposition_raw;
        self
    }

    /// SSP 正典キー `vertical` の生文字列を差し替えた値を返す additive ビルダ
    /// （`with_cursor`／`with_windowposition_raw` 流儀）。
    ///
    /// `new` で基層を組んだ後、`balloon::parse` の KV 写像が 2 層マージ済みの `vertical` 生値を
    /// 相乗りさせるために消費する（既存呼び出し側は `new` のまま不変）。未宣言は `None` を渡す。
    pub fn with_vertical_raw(mut self, vertical_raw: Option<String>) -> Self {
        self.vertical_raw = vertical_raw;
        self
    }

    /// areka 拡張キー `text_reveal` の生文字列を差し替えた値を返す additive ビルダ
    /// （`with_vertical_raw` 流儀）。未宣言は `None` を渡す。
    pub fn with_text_reveal_raw(mut self, text_reveal_raw: Option<String>) -> Self {
        self.text_reveal_raw = text_reveal_raw;
        self
    }

    /// areka 拡張キー `text_scroll_out` の生文字列を差し替えた値を返す additive ビルダ
    /// （`with_text_reveal_raw` 流儀）。未宣言は `None` を渡す。
    pub fn with_text_scroll_out_raw(mut self, text_scroll_out_raw: Option<String>) -> Self {
        self.text_scroll_out_raw = text_scroll_out_raw;
        self
    }

    /// areka 拡張キー `line_break` の生文字列を差し替えた値を返す additive ビルダ
    /// （`with_vertical_raw` 流儀）。未宣言は `None` を渡す。
    pub fn with_line_break_raw(mut self, line_break_raw: Option<String>) -> Self {
        self.line_break_raw = line_break_raw;
        self
    }

    /// areka 拡張キー `hanging_punctuation` の生文字列を差し替えた値を返す additive ビルダ
    /// （`with_vertical_raw` 流儀）。未宣言は `None` を渡す。
    pub fn with_hanging_punctuation_raw(mut self, hanging_punctuation_raw: Option<String>) -> Self {
        self.hanging_punctuation_raw = hanging_punctuation_raw;
        self
    }

    /// 書体 5 本（`font.bold`／`.italic`／`.outline`／`.strike`／`.underline`）の生文字列を
    /// 差し替えた値を返す additive ビルダ（`with_cursor` 流儀）。
    ///
    /// `new` で基層を組んだ後、`balloon::parse` の KV 写像が 2 層マージ済みの生値を相乗りさせる
    /// ために消費する（既存呼び出し側は `new` のまま不変）。
    pub(crate) fn with_font_decoration_raw(
        mut self,
        font_decoration_raw: FontDecorationRaw,
    ) -> Self {
        self.font_decoration_raw = font_decoration_raw;
        self
    }

    /// 影 4 本（`font.shadowcolor.r`／`.g`／`.b`／`font.shadowstyle`）の生文字列を差し替えた値を
    /// 返す additive ビルダ（`with_cursor` 流儀）。
    ///
    /// `new` で基層を組んだ後、`balloon::parse` の KV 写像が 2 層マージ済みの生値を相乗りさせる
    /// ために消費する（既存呼び出し側は `new` のまま不変）。
    pub(crate) fn with_font_shadow_raw(mut self, font_shadow_raw: FontShadowRaw) -> Self {
        self.font_shadow_raw = font_shadow_raw;
        self
    }

    /// 無効表示層 `disable.font.*`（14 本の束 [`DisableFont`]）を差し替えた値を返す additive ビルダ
    /// （`with_cursor` 流儀）。
    ///
    /// `new` で基層を組んだ後、`balloon::parse` の KV 写像が 2 層マージ済みの値を相乗りさせる
    /// ために消費する（既存呼び出し側は `new` のまま不変）。
    pub(crate) fn with_disable_font(mut self, disable_font: DisableFont) -> Self {
        self.disable_font = disable_font;
        self
    }

    /// 矢印の鍵 [`ArrowKeys`] を差し替えた値を返す additive ビルダ（`with_cursor` 流儀）。
    /// `new` では `ArrowKeys::default()`（全部無し）。
    pub fn with_arrow_keys(mut self, arrow_keys: ArrowKeys) -> Self {
        self.arrow_keys = arrow_keys;
        self
    }

    /// 印の絵の名前 `marker.filename` を差し替えた値を返す additive ビルダ（`with_arrow_keys` 流儀）。
    /// `new` では `None`（書いていない）。
    pub(crate) fn with_marker_filename(mut self, marker_filename: Option<String>) -> Self {
        self.marker_filename = marker_filename;
        self
    }

    /// 読めなかった数の鍵を差し替えた値を返す（`balloon::parse` が使う）。`new` では空。
    pub(crate) fn with_key_issues(mut self, key_issues: Vec<KeyIssue>) -> Self {
        self.key_issues = key_issues;
        self
    }

    /// バルーン配置調整値 `windowposition`（x, y）を読み取る。
    pub fn windowposition(&self) -> WindowPosition {
        self.windowposition
    }

    /// 文字描画原点 `origin`（x, y）を読み取る。
    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// 自動折返し点 `wordwrappoint`（x, 存在すれば y）を読み取る。
    pub fn wordwrappoint(&self) -> WordWrapPoint {
        self.wordwrappoint
    }

    /// テキスト描画有効矩形 `validrect`（top/bottom/left/right）を読み取る。
    pub fn validrect(&self) -> ValidRect {
        self.validrect
    }

    /// フォント設定 `font`（name/height/color）を参照で読み取る（`String` を含むため参照返し）。
    pub fn font(&self) -> &Font {
        &self.font
    }

    /// 縦書き/横書き宣言 `writing_mode` の生文字列を読み取る。
    ///
    /// 2 層マージ済みの生値をそのまま転記したもの（値の解釈・語彙判定・fallback は
    /// 下流 emo テキスト層の責務）。未指定は `None`。
    pub fn writing_mode(&self) -> Option<&str> {
        self.writing_mode.as_deref()
    }

    /// 分かち書きワードラップ opt-in 宣言 `budoux_newline` の生文字列を読み取る。
    ///
    /// 2 層マージ済みの生値をそのまま転記したもの（値の解釈・語彙判定・fallback は
    /// 下流 emo テキスト層の責務・parser は転記に徹する）。未指定は `None`。
    pub fn budoux_newline(&self) -> Option<&str> {
        self.budoux_newline.as_deref()
    }

    /// areka 拡張キー `line_break`（禁則の強さ）の生文字列を読み取る。
    ///
    /// 2 層マージ済みの生値をそのまま転記したもので、語彙の判定・既定・警告は下流の責務。
    /// 未宣言は `None`。
    pub fn line_break_raw(&self) -> Option<&str> {
        self.line_break_raw.as_deref()
    }

    /// areka 拡張キー `hanging_punctuation`（句読点のぶら下げ）の生文字列を読み取る。
    ///
    /// 2 層マージ済みの生値をそのまま転記したもので、語彙の判定・既定・警告は下流の責務。
    /// 未宣言は `None`。
    pub fn hanging_punctuation_raw(&self) -> Option<&str> {
        self.hanging_punctuation_raw.as_deref()
    }

    /// cursor.* 選択肢マーカースタイルモデル `cursor` を参照で読み取る。
    ///
    /// `Option<String>` を含むため参照返し（`font()` 流儀）。cursor.* 未記載バルーンでは
    /// 全フィールドが未指定（`BalloonCursor::default()`）となり、下流 `ResolvedChoiceStyle::resolve`
    /// が「未指定バルーン＝反転縮退」判定に用いる。
    pub fn cursor(&self) -> &BalloonCursor {
        &self.cursor
    }

    /// 非選択中の印の `cursor.notselect.*` スタイルモデルを参照で読み取る。
    ///
    /// 正典にブレンド方式のキーが無いため、`blendmethod` は常に `None`。
    pub fn cursor_notselect(&self) -> &BalloonCursor {
        &self.cursor_notselect
    }

    /// アンカーの 3 状態の印 `anchor.*` を参照で読み取る。
    pub fn anchor(&self) -> &BalloonAnchor {
        &self.anchor
    }

    /// `windowposition.x`/`.limit` の生文字列 [`WindowPositionRaw`] を参照で読み取る。
    ///
    /// `Option<String>` を含むため参照返し（`font()`/`cursor()` 流儀）。2 層マージ済みの生値を
    /// そのまま転記したものであり、0/1 検証・キーワード判別・警告縮退は下流（配置層の分類）の
    /// 責務（parser は転記に徹する）。既存の数値アクセサ [`BalloonModel::windowposition`] は
    /// 本フィールドの追加で一切変化しない。
    pub fn windowposition_raw(&self) -> &WindowPositionRaw {
        &self.windowposition_raw
    }

    /// SSP 正典キー `vertical` の生文字列を読み取る。
    ///
    /// 2 層マージ済みの生値をそのまま転記したもの（`writing_mode`／`budoux_newline` 流儀）。
    /// `0`/`1` の検証・語彙外値の縮退・警告は下流の書字方向の解決層の責務であり、ここでは
    /// 一切判定しない。未宣言は `None`、宣言は `Some(_)`（空文字列 `Some("")` を含む）であり、
    /// 両者は潰されずに区別される（共存規則の判定に宣言の有無が要るため）。
    pub fn vertical_raw(&self) -> Option<&str> {
        self.vertical_raw.as_deref()
    }

    /// areka 拡張キー `text_reveal` の生文字列（`fade,150` など）を読み取る。
    ///
    /// 2 層マージ済みの生値をそのまま転記したもので、語彙の判定・既定・警告は下流の責務。
    /// 未宣言は `None`。
    pub fn text_reveal_raw(&self) -> Option<&str> {
        self.text_reveal_raw.as_deref()
    }

    /// areka 拡張キー `text_scroll_out` の生文字列（`fade,300` など）を読み取る。
    ///
    /// 2 層マージ済みの生値をそのまま転記したもので、語彙の判定・既定・警告は下流の責務。
    /// 未宣言は `None`。
    pub fn text_scroll_out_raw(&self) -> Option<&str> {
        self.text_scroll_out_raw.as_deref()
    }

    /// 書体 5 本の生文字列 [`FontDecorationRaw`] を参照で読み取る。
    ///
    /// `Option<String>` を含むため参照返し（`cursor()` 流儀）。既存の [`BalloonModel::font`] は
    /// 本フィールドの追加で一切変化しない。
    pub fn font_decoration_raw(&self) -> &FontDecorationRaw {
        &self.font_decoration_raw
    }

    /// 影 4 本の生文字列 [`FontShadowRaw`] を参照で読み取る。
    ///
    /// `Option<String>` を含むため参照返し（`cursor()` 流儀）。
    pub fn font_shadow_raw(&self) -> &FontShadowRaw {
        &self.font_shadow_raw
    }

    /// 無効表示層 `disable.font.*` の束 [`DisableFont`] を参照で読み取る。
    ///
    /// `disable.font.*` が 1 本も無いバルーンでは `DisableFont::default()`（全キー未指定）となる。
    pub fn disable_font(&self) -> &DisableFont {
        &self.disable_font
    }

    /// 矢印の鍵 [`ArrowKeys`] を参照で読み取る。
    pub fn arrow_keys(&self) -> &ArrowKeys {
        &self.arrow_keys
    }

    /// 印の絵の名前 `marker.filename`（拡張子なし・生の値のまま・空は `None`）を読み取る。
    /// 面ごとの書き換えは 2 層の後勝ちで効いた後の値。
    pub fn marker_filename(&self) -> Option<&str> {
        self.marker_filename.as_deref()
    }

    /// 鍵が在って数として読めなかった値（空を含む）を読む順に返す。読み込む側が記録する
    /// （矢印の座標の鍵は [`ArrowKeys::issues`] の側）。
    pub fn key_issues(&self) -> &[KeyIssue] {
        &self.key_issues
    }
}

/// `windowposition`（x: シェル側+/離れる側-、y: 下+/上-）。未指定は `None`。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowPosition {
    x: Option<i32>,
    y: Option<i32>,
}

impl WindowPosition {
    /// x/y を個別に `Option` で保持して構築する（部分欠落を欠落なく表現）。
    pub fn new(x: Option<i32>, y: Option<i32>) -> Self {
        WindowPosition { x, y }
    }

    /// x 成分（未指定は `None`・`Some(0)` と判別）。
    pub fn x(&self) -> Option<i32> {
        self.x
    }

    /// y 成分（未指定は `None`・`Some(0)` と判別）。
    pub fn y(&self) -> Option<i32> {
        self.y
    }
}

/// `windowposition` の生文字列 2 項（`x` / `limit`）。未指定は `None`。
///
/// [`WindowPosition`]（数値化済み x/y）の sibling であり、数値化できない語彙
/// （`windowposition.x` の `center`/`top`/`bottom`）と数値化の対象外である
/// `windowposition.limit`（0/1）を、**解釈せず・警告せず**そのまま保持するための転記面。
///
/// 転記層契約: trim は上流 `kv::parse_kv` で済んでおり、本型は追加の整形を行わない。
/// 0/1 検証・キーワード判別・語彙外値の警告付き縮退は下流（配置層の分類純関数）の責務であり、
/// ここでは語彙外の値も素通しで保持する。
///
/// `#[derive(Default)]` は「両項未指定」の素直な表現であり、additive フィールドとして
/// 既存コンストラクタ互換を保つために [`BalloonModel::new`] が用いる（`BalloonCursor` 流儀）。
/// `Option<String>` を含むため `Copy` 不可。
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowPositionRaw {
    x_raw: Option<String>,
    limit_raw: Option<String>,
}

impl WindowPositionRaw {
    /// x/limit の生文字列を個別に `Option` で保持して構築する（部分欠落を欠落なく表現）。
    pub fn new(x_raw: Option<String>, limit_raw: Option<String>) -> Self {
        WindowPositionRaw { x_raw, limit_raw }
    }

    /// `windowposition.x` の生文字列（未指定は `None`・借用で読む）。
    ///
    /// 数値・キーワード・語彙外値のいずれも区別せずそのまま返す（判別は下流）。
    pub fn x_raw(&self) -> Option<&str> {
        self.x_raw.as_deref()
    }

    /// `windowposition.limit` の生文字列（未指定は `None`・借用で読む）。
    ///
    /// `0`/`1` の検証と既定値 1 への縮退は下流の責務であり、ここでは判定しない。
    pub fn limit_raw(&self) -> Option<&str> {
        self.limit_raw.as_deref()
    }
}

/// `origin`（文字描画原点）。未指定は `None`。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    x: Option<i32>,
    y: Option<i32>,
}

impl Origin {
    /// x/y を個別に `Option` で保持して構築する。
    pub fn new(x: Option<i32>, y: Option<i32>) -> Self {
        Origin { x, y }
    }

    /// x 成分（未指定は `None`）。
    pub fn x(&self) -> Option<i32> {
        self.x
    }

    /// y 成分（未指定は `None`）。
    pub fn y(&self) -> Option<i32> {
        self.y
    }
}

/// `wordwrappoint`（x、y は存在すれば）。負値＝反対辺基準。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordWrapPoint {
    x: Option<i32>,
    y: Option<i32>,
}

impl WordWrapPoint {
    /// x/y を個別に `Option` で保持して構築する（y 不在は `None`）。
    pub fn new(x: Option<i32>, y: Option<i32>) -> Self {
        WordWrapPoint { x, y }
    }

    /// x 成分（負値＝反対辺基準を符号付きで保持）。
    pub fn x(&self) -> Option<i32> {
        self.x
    }

    /// y 成分（存在しなければ `None`・`Some(0)` と判別）。
    pub fn y(&self) -> Option<i32> {
        self.y
    }
}

/// `validrect`（top/bottom/left/right）。負値＝反対辺基準。各成分独立 `None`。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidRect {
    top: Option<i32>,
    bottom: Option<i32>,
    left: Option<i32>,
    right: Option<i32>,
}

impl ValidRect {
    /// 4 辺を個別に `Option` で保持して構築する（部分欠落を欠落なく表現）。
    pub fn new(
        top: Option<i32>,
        bottom: Option<i32>,
        left: Option<i32>,
        right: Option<i32>,
    ) -> Self {
        ValidRect {
            top,
            bottom,
            left,
            right,
        }
    }

    /// top 辺（未指定は `None`・負値＝反対辺基準）。
    pub fn top(&self) -> Option<i32> {
        self.top
    }

    /// bottom 辺（未指定は `None`・負値＝反対辺基準）。
    pub fn bottom(&self) -> Option<i32> {
        self.bottom
    }

    /// left 辺（未指定は `None`・負値＝反対辺基準）。
    pub fn left(&self) -> Option<i32> {
        self.left
    }

    /// right 辺（未指定は `None`・負値＝反対辺基準）。
    pub fn right(&self) -> Option<i32> {
        self.right
    }
}

/// `font`（name/height/color）。各成分独立 `None`。`String` を含むため `Copy` 不可。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    name: Option<String>,
    height: Option<u32>,
    color: FontColor,
}

impl Font {
    /// name/height/color を保持して構築する（name/height は未指定なら `None`）。
    pub fn new(name: Option<String>, height: Option<u32>, color: FontColor) -> Self {
        Font {
            name,
            height,
            color,
        }
    }

    /// フォント名（未指定は `None`・借用で読む）。
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// フォント高さ（非負・未指定は `None`・`Some(0)` と判別）。
    pub fn height(&self) -> Option<u32> {
        self.height
    }

    /// フォント色（r/g/b・値返し）。
    pub fn color(&self) -> FontColor {
        self.color
    }
}

/// `font.color`（r/g/b それぞれ 0–255）。各成分独立 `None`（部分欠落を欠落なく表現）。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontColor {
    r: Option<u8>,
    g: Option<u8>,
    b: Option<u8>,
}

impl FontColor {
    /// r/g/b を個別に `Option` で保持して構築する（部分欠落を欠落なく表現）。
    pub fn new(r: Option<u8>, g: Option<u8>, b: Option<u8>) -> Self {
        FontColor { r, g, b }
    }

    /// 赤成分（0–255・未指定は `None`・`Some(0)` と判別）。
    pub fn r(&self) -> Option<u8> {
        self.r
    }

    /// 緑成分（0–255・未指定は `None`・`Some(0)` と判別）。
    pub fn g(&self) -> Option<u8> {
        self.g
    }

    /// 青成分（0–255・未指定は `None`・`Some(0)` と判別）。
    pub fn b(&self) -> Option<u8> {
        self.b
    }
}

/// `font.bold`／`font.italic`／`font.outline`／`font.strike`／`font.underline` の生文字列。
/// 未指定は `None`。
///
/// 転記層契約: 2 層マージ済みの値を**解釈せず・警告せず**そのまま保持する（[`WindowPositionRaw`]
/// 流儀）。`0`/`1` の判定・語彙外値の縮退・警告は下流の責務であり、ここでは語彙外の値も素通しで
/// 保持する。判定は `areka-emo-text` の `balloon_overrides` 経由で `look.rs` の受け口
/// （`\f` と同じ判定）が担う。
///
/// `#[derive(Default)]` は「全キー未指定」の素直な表現であり、[`BalloonModel::new`] が用いる。
/// `Option<String>` を含むため `Copy` 不可。
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontDecorationRaw {
    bold: Option<String>,
    italic: Option<String>,
    outline: Option<String>,
    strike: Option<String>,
    underline: Option<String>,
}

impl FontDecorationRaw {
    /// 5 本の生文字列を個別に `Option` で保持して構築する（部分欠落を欠落なく表現）。
    pub fn new(
        bold: Option<String>,
        italic: Option<String>,
        outline: Option<String>,
        strike: Option<String>,
        underline: Option<String>,
    ) -> Self {
        FontDecorationRaw {
            bold,
            italic,
            outline,
            strike,
            underline,
        }
    }

    /// `font.bold` の生文字列（未指定は `None`・判定は下流）。
    pub fn bold(&self) -> Option<&str> {
        self.bold.as_deref()
    }

    /// `font.italic` の生文字列（未指定は `None`・判定は下流）。
    pub fn italic(&self) -> Option<&str> {
        self.italic.as_deref()
    }

    /// `font.outline` の生文字列（未指定は `None`・判定は下流）。
    pub fn outline(&self) -> Option<&str> {
        self.outline.as_deref()
    }

    /// `font.strike` の生文字列（未指定は `None`・判定は下流）。
    pub fn strike(&self) -> Option<&str> {
        self.strike.as_deref()
    }

    /// `font.underline` の生文字列（未指定は `None`・判定は下流）。
    pub fn underline(&self) -> Option<&str> {
        self.underline.as_deref()
    }
}

/// `font.shadowcolor.r`／`.g`／`.b`／`font.shadowstyle` の生文字列。
/// 未指定は `None`。
///
/// 転記層契約: 2 層マージ済みの値を**解釈せず・警告せず**そのまま保持する。`none`／数値／未指定は
/// `Some("none")`／`Some("64")`／`None` として区別される。`none` の判定・色成分の数値化・
/// 語彙外値の縮退・警告は下流の責務である。
///
/// `#[derive(Default)]` は「全キー未指定」の素直な表現であり、[`BalloonModel::new`] が用いる。
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontShadowRaw {
    color_r: Option<String>,
    color_g: Option<String>,
    color_b: Option<String>,
    style: Option<String>,
}

impl FontShadowRaw {
    /// 4 本の生文字列を個別に `Option` で保持して構築する（部分欠落を欠落なく表現）。
    pub fn new(
        color_r: Option<String>,
        color_g: Option<String>,
        color_b: Option<String>,
        style: Option<String>,
    ) -> Self {
        FontShadowRaw {
            color_r,
            color_g,
            color_b,
            style,
        }
    }

    /// `font.shadowcolor.r` の生文字列（`none` を含め素通し・未指定は `None`）。
    pub fn color_r(&self) -> Option<&str> {
        self.color_r.as_deref()
    }

    /// `font.shadowcolor.g` の生文字列（`none` を含め素通し・未指定は `None`）。
    pub fn color_g(&self) -> Option<&str> {
        self.color_g.as_deref()
    }

    /// `font.shadowcolor.b` の生文字列（`none` を含め素通し・未指定は `None`）。
    pub fn color_b(&self) -> Option<&str> {
        self.color_b.as_deref()
    }

    /// `font.shadowstyle` の生文字列（語彙判定は下流・未指定は `None`）。
    pub fn style(&self) -> Option<&str> {
        self.style.as_deref()
    }
}

/// `disable.font.*`——無効表示の書体設定 14 本。基底の `font.*` とは別の層。
///
/// 書体名・大きさ・色は既存 [`Font`] を値で再利用し（数値化の縮退規則は基底と同じ）、書体 5 本・
/// 影 4 本は基底と同じ [`FontDecorationRaw`]／[`FontShadowRaw`] で持つ。束であって生文字列では
/// ないため `Raw` を付けない。値の解釈は下流の責務であり、書体は `look.rs` の受け口が受ける。
///
/// `Font` が `Default` を持たないため `Default` は手書き（全キー未指定）。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisableFont {
    font: Font,
    decoration: FontDecorationRaw,
    shadow: FontShadowRaw,
}

impl DisableFont {
    /// 書体名・大きさ・色／書体 5 本／影 4 本を束ねて構築する（同クレート写像・テスト用）。
    pub fn new(font: Font, decoration: FontDecorationRaw, shadow: FontShadowRaw) -> Self {
        DisableFont {
            font,
            decoration,
            shadow,
        }
    }

    /// `disable.font.name`／`.height`／`.color.*`（参照で読む）。
    pub fn font(&self) -> &Font {
        &self.font
    }

    /// `disable.font.bold` ほか書体 5 本の生文字列（参照で読む）。
    pub fn decoration_raw(&self) -> &FontDecorationRaw {
        &self.decoration
    }

    /// `disable.font.shadowcolor.*`／`.shadowstyle` の生文字列（参照で読む）。
    pub fn shadow_raw(&self) -> &FontShadowRaw {
        &self.shadow
    }
}

impl Default for DisableFont {
    /// 全キー未指定。
    fn default() -> Self {
        Self::new(
            Font::new(None, None, FontColor::new(None, None, None)),
            FontDecorationRaw::default(),
            FontShadowRaw::default(),
        )
    }
}

/// balloon descript の `cursor.*` スタイルキー群（選択肢マーカー・アンカーの各状態も同じ型・忠実転写）。
///
/// 「`cursor,ファイル名`」（マウスカーソル画像キー）は別キーであり本モデルの対象外。
/// 各成分は `Option`（`None` と `Some(0)` を判別・既存パーサ規約）で保持し、値の解釈・
/// スタイル解決は下流（`ResolvedChoiceStyle::resolve`）に委ねる（parser は転記に徹する）。
/// 全キー未指定（`Default`）＝「未指定バルーン」判定の素材となる。
///
/// `#[derive(Default)]` は「全キー未指定」の素直な表現であり、additive フィールドとして
/// 既存コンストラクタ互換を保つために [`BalloonModel::new`] が用いる。`Eq` は集約ルート
/// `BalloonModel` の `Eq` 派生（全フィールド `Eq` 要求）を満たすため付与する。
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BalloonCursor {
    style: Option<String>,
    brush_color: CursorColor,
    pen_color: CursorColor,
    font_color: CursorColor,
    blendmethod: Option<String>,
}

impl BalloonCursor {
    /// style/brush/pen/font/blendmethod を束ねて構築する（同クレート写像・テスト用）。
    ///
    /// `style`（square/underline/square+underline/none）と `blendmethod`（none/notmaskpen/…）は
    /// 数値化せず生文字列で保持し、語彙判定・fallback は下流（`resolve`）の責務とする。
    pub fn new(
        style: Option<String>,
        brush_color: CursorColor,
        pen_color: CursorColor,
        font_color: CursorColor,
        blendmethod: Option<String>,
    ) -> Self {
        BalloonCursor {
            style,
            brush_color,
            pen_color,
            font_color,
            blendmethod,
        }
    }

    /// 選択肢マーカースタイル `cursor.style`（square / underline / square+underline / none・
    /// 未指定は `None`・生文字列転記）。
    pub fn style(&self) -> Option<&str> {
        self.style.as_deref()
    }

    /// 矩形内塗り色 `cursor.brush.color.{r,g,b}`（hover 塗り色）。
    pub fn brush_color(&self) -> CursorColor {
        self.brush_color
    }

    /// 枠/下線色 `cursor.pen.color.{r,g,b}`。
    pub fn pen_color(&self) -> CursorColor {
        self.pen_color
    }

    /// hover 文字色 `cursor.font.color.{r,g,b}`。
    ///
    /// 既存 `font.color.*`（非 hover 文字色）とは別キー系であり、完全一致引きゆえ相互に
    /// 汚染しない（「cursor キーを font へ巻き込まない」既存不変条件の分離側）。
    pub fn font_color(&self) -> CursorColor {
        self.font_color
    }

    /// ブレンド方式 `cursor.blendmethod`（none / notmaskpen / …・不透明転写・未指定は `None`）。
    pub fn blendmethod(&self) -> Option<&str> {
        self.blendmethod.as_deref()
    }
}

/// `cursor.*.color`（`brush`/`pen`/`font` の r/g/b それぞれ 0–255）。各成分独立 `None`。
///
/// `FontColor` と同一表現を意図的にミラーする（r/g/b を個別に `Option<u8>` 化し、部分欠落を
/// 欠落なく表現・`None` と `Some(0)` を判別）。`FontColor` を再利用せず別 NewType
/// とするのは、`cursor.*` と `font.*` の意味論を分けるため。
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CursorColor {
    r: Option<u8>,
    g: Option<u8>,
    b: Option<u8>,
}

impl CursorColor {
    /// r/g/b を個別に `Option` で保持して構築する（部分欠落を欠落なく表現）。
    pub fn new(r: Option<u8>, g: Option<u8>, b: Option<u8>) -> Self {
        CursorColor { r, g, b }
    }

    /// 赤成分（0–255・未指定は `None`・`Some(0)` と判別）。
    pub fn r(&self) -> Option<u8> {
        self.r
    }

    /// 緑成分（0–255・未指定は `None`・`Some(0)` と判別）。
    pub fn g(&self) -> Option<u8> {
        self.g
    }

    /// 青成分（0–255・未指定は `None`・`Some(0)` と判別）。
    pub fn b(&self) -> Option<u8> {
        self.b
    }
}

/// アンカーの 3 つの状態の印（`blendmethod` は `selected` にだけ入る）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BalloonAnchor {
    /// 選択中の `anchor.*`。
    pub selected: BalloonCursor,
    /// 非選択中の `anchor.notselect.*`。
    pub not_selected: BalloonCursor,
    /// 訪問済みの `anchor.visited.*`。
    pub visited: BalloonCursor,
}
