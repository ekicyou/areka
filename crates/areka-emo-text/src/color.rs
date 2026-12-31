//! 「色指定」の解析・無効表示の混色・選択肢マーカーの値（純粋層）。
//!
//! ukadoc は `\f[color,色指定]` の値の書式を `\f` 直下の注（※）で 1 度だけ定め、影の色・
//! 選択肢マーカーの色・アンカーの色はいずれも「指定方法については※下記参照」と同じ注を指す。
//! したがって書式の解析も 1 か所であるべきで、本モジュールがその唯一の解析点である。
//!
//! ## 正典（2026-09-11 取得・ukadoc「色指定（※）」）
//!
//! - 「基本は HTML・CSS の色の表現と似ています。」
//! - 「赤・緑・青の三原色の明度をそれぞれ 0〜255 の 10 進数値で表現し、カンマで区切る。」
//! - 「…0〜100% の百分率で表現し、カンマで区切る。」
//! - 「『#』に続けて 16 進数で表現し、つなげる」（3 桁形と 6 桁形）
//! - 「red、white、black というような色名を表すキーワード(全て小文字)で指定可能」
//! - `default`「指定した文字をその文字のデフォルト色に戻す」／`disable`「無効表示用の色に
//!   設定できる」／`default.plain`・`default.cursor`・`default.cursornotselect`・
//!   `default.anchor`・`default.anchornotselect`・`default.anchorvisited`
//!
//! <https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcolor_2c_8272_6307_5b9a_5d:1>
//!
//! 無効表示の色の式は shell 側 `menu.disable.font.color.r` の逐語「(background 画像の 0,0 の
//! 色 + menu.background.font.color * 2 ) / 3」を輸入したもの（[`mix_disabled`]・
//! areka の裁量として `doc/compat-architecture.md` に登記する）。
//! <https://ssp.shillest.net/ukadoc/manual/descript_shell.html#menu.disable.font.color.r:1>
//!
//! ## 本モジュールが知らないこと
//!
//! - **語が指す色**——`default`／`disable`／`default.cursor` 等が実際にどの色かは
//!   2 層（既定・無効表示・選択肢とアンカーの文字色）を持つ側の領分で、[`ColorSpec::resolve`] は
//!   渡された [`ColorWords`] から引くだけ。
//! - **記録**——解析の失敗は理由として返すだけで、`warn!` を出すのは
//!   キーと値を知っている呼び手（`\f` の状態機械）の担当。
//!   本モジュールは全入力で値を返す全域関数で、panic も `error!` も持たない。

/// 「色指定」の解析結果。実際の色（[`ColorSpec::Rgb`]）か、戻し先を表す語彙かのいずれか。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpec {
    /// 具体的な色（10 進 3 成分・百分率 3 成分・16 進・色名のいずれかから解決済み）。
    Rgb(u8, u8, u8),
    /// `default`——その文字の既定の色へ戻す。
    Default,
    /// `default.plain`——素の既定の色へ戻す。
    DefaultPlain,
    /// `disable`——無効表示の色にする。
    Disable,
    /// `default.cursor`——選択中の選択肢の既定文字色。
    DefaultCursor,
    /// `default.cursornotselect`——非選択の選択肢の既定文字色。
    DefaultCursorNotSelect,
    /// `default.anchor`——選択中のアンカーの既定文字色。
    DefaultAnchor,
    /// `default.anchornotselect`——非選択中のアンカーの既定文字色。
    DefaultAnchorNotSelect,
    /// `default.anchorvisited`——訪問済みのアンカーの既定文字色。
    DefaultAnchorVisited,
}

/// 解析の失敗。呼び手が `warn!(key, value, reason)` に載せるための理由だけを持つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorParseError {
    /// 何が受け付けられなかったか（記録用の短い日本語）。
    pub reason: &'static str,
}

/// 成分数が 1（単一トークン）でも 3（三原色）でもない。
pub(crate) const REASON_COMPONENT_COUNT: &str = "色指定の成分数が 1 でも 3 でもない";
/// 三原色の成分が 10 進数（または百分率）として読めない。
pub(crate) const REASON_NOT_A_NUMBER: &str = "色指定の成分が 10 進数でない";
/// 三原色の成分が 0〜255（百分率は 0〜100）の外。
pub(crate) const REASON_OUT_OF_RANGE: &str = "色指定の成分が範囲外";
/// 三原色の 3 成分で 10 進数と百分率が混ざっている（正典はどちらかに揃った形だけを定める）。
pub(crate) const REASON_MIXED_NOTATION: &str = "色指定の 3 成分で 10 進と百分率が混在";
/// `#` 表記の桁数が 3 でも 6 でもない、または 16 進数字でない字を含む。
pub(crate) const REASON_BAD_HEX: &str = "色指定が 3 桁か 6 桁の 16 進でない";
/// 色名表にも戻し先の語彙にも無い単一トークン（色名は小文字の完全一致のみ）。
pub(crate) const REASON_UNKNOWN_TOKEN: &str = "未知の色指定（色名は小文字のみ）";

const fn err(reason: &'static str) -> ColorParseError {
    ColorParseError { reason }
}

/// `\f[color,…]` の値の列（キーを除く）を色指定へ解析する。
///
/// 受ける形は 1 成分（`#RGB`／`#RRGGBB`／小文字の色名／戻し先の語彙）と
/// 3 成分（`R,G,B` の 10 進 0〜255／`R%,G%,B%` の百分率 0〜100）。
/// **3 成分は 10 進か百分率のどちらかに揃っていること**——正典が定めるのは
/// 2 形だけで、`100,50%,200` のような混ざった形はどちらでもないので [`Err`]。
/// 先頭の符号も受けない（`+3` は `\f[height,+3]` の「相対指定」という別の意味を
/// 持つ語で、色指定が黙って吸収する根拠が無い）。先頭ゼロ（`0255`）は 10 進数値として読む。
/// 百分率は `round(v * 255 / 100)` で 0〜255 へ写し、16 進 3 桁は各桁を 2 倍にする
/// （`#f0a` → `#ff00aa`）。成分数不足・範囲外・非数・大文字の色名は [`Err`]。
pub fn parse_color(args: &[&str]) -> Result<ColorSpec, ColorParseError> {
    match args {
        [single] => parse_single(single),
        [r, g, b] => {
            // 書式は先頭の成分が決め、残る 2 成分は同じ書式であることを要求する。
            let percent = r.ends_with('%');
            if g.ends_with('%') != percent || b.ends_with('%') != percent {
                return Err(err(REASON_MIXED_NOTATION));
            }
            Ok(ColorSpec::Rgb(
                parse_component(r, percent)?,
                parse_component(g, percent)?,
                parse_component(b, percent)?,
            ))
        }
        _ => Err(err(REASON_COMPONENT_COUNT)),
    }
}

/// 単一トークン——`#` 表記・戻し先の語彙・小文字の色名の順に見る。
fn parse_single(token: &str) -> Result<ColorSpec, ColorParseError> {
    if let Some(hex) = token.strip_prefix('#') {
        return parse_hex(hex);
    }
    // 戻し先の語彙は小文字の完全一致のみ（6 値の語と同じ規律）。
    let vocabulary = match token {
        "default" => Some(ColorSpec::Default),
        "default.plain" => Some(ColorSpec::DefaultPlain),
        "disable" => Some(ColorSpec::Disable),
        "default.cursor" => Some(ColorSpec::DefaultCursor),
        "default.cursornotselect" => Some(ColorSpec::DefaultCursorNotSelect),
        "default.anchor" => Some(ColorSpec::DefaultAnchor),
        "default.anchornotselect" => Some(ColorSpec::DefaultAnchorNotSelect),
        "default.anchorvisited" => Some(ColorSpec::DefaultAnchorVisited),
        _ => None,
    };
    if let Some(spec) = vocabulary {
        return Ok(spec);
    }
    lookup_color_name(token)
        .map(|(r, g, b)| ColorSpec::Rgb(r, g, b))
        .ok_or(err(REASON_UNKNOWN_TOKEN))
}

/// `#` の後ろ——3 桁は各桁を 2 倍、6 桁は 2 桁ずつ 1 成分。
fn parse_hex(body: &str) -> Result<ColorSpec, ColorParseError> {
    // 長さを先に見る——台本の長い字列を桁の列へ集めてから捨てない。16 進の字は 1 バイトなので
    // バイト数で足りる（多バイトの字は長さか桁のどちらで落ちても理由は同じ）。
    if !matches!(body.len(), 3 | 6) {
        return Err(err(REASON_BAD_HEX));
    }
    let digits: Vec<u8> = body
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<Vec<u8>>>()
        .ok_or(err(REASON_BAD_HEX))?;
    match digits.as_slice() {
        // 3 桁形: 各桁を 2 倍（`#f0a` → `ff 00 aa`＝`d * 17`）。
        [r, g, b] => Ok(ColorSpec::Rgb(r * 17, g * 17, b * 17)),
        [r0, r1, g0, g1, b0, b1] => Ok(ColorSpec::Rgb(r0 * 16 + r1, g0 * 16 + g1, b0 * 16 + b1)),
        // 長さは上で 3 か 6 に絞ってあるのでここへは来ない。
        _ => Err(err(REASON_BAD_HEX)),
    }
}

/// 三原色の 1 成分——書式は呼び手（[`parse_color`]）が 3 成分まとめて決める。
/// `percent` が真なら `N%` を 0〜100 から 0〜255 へ写し、偽なら `N` を 0〜255 のまま読む。
///
/// 成分は `u64` で読む——`u32` だと `4294967296` が桁あふれで「数でない」になり、`256` と同じ
/// 「範囲外」にならない。u64 も越える桁数は「数でない」のまま。
///
/// 先頭の符号は受けない。整数の解析は `+5` を 5 として受けてしまうが、`-1` が落ちるのに
/// `+1` が通る非対称は正典にも根拠が無い（`+N` は相対指定の意味を持つ）。
fn parse_component(token: &str, percent: bool) -> Result<u8, ColorParseError> {
    if token.starts_with('+') {
        return Err(err(REASON_NOT_A_NUMBER));
    }
    if percent {
        let body = token
            .strip_suffix('%')
            .ok_or_else(|| err(REASON_MIXED_NOTATION))?;
        let value: u64 = body.parse().map_err(|_| err(REASON_NOT_A_NUMBER))?;
        if value > 100 {
            return Err(err(REASON_OUT_OF_RANGE));
        }
        // round(value * 255 / 100)（四捨五入・50% → 128）。
        Ok(((value * 255 + 50) / 100) as u8)
    } else {
        let value: u64 = token.parse().map_err(|_| err(REASON_NOT_A_NUMBER))?;
        if value > 255 {
            return Err(err(REASON_OUT_OF_RANGE));
        }
        Ok(value as u8)
    }
}

/// 色名表の引き当て（小文字の完全一致・[`CSS_COLOR_NAMES`] は名前の昇順なので二分探索）。
fn lookup_color_name(name: &str) -> Option<(u8, u8, u8)> {
    CSS_COLOR_NAMES
        .binary_search_by(|(candidate, _)| (*candidate).cmp(name))
        .ok()
        .map(|index| CSS_COLOR_NAMES[index].1)
}

/// 無効表示の色——成分ごとに `(背景 + 文字色 × 2) / 3`（整数除算）。
///
/// 式はここ 1 か所にしか置かない（2 層を組む側も、この関数を呼ぶ）。
pub fn mix_disabled(text: (u8, u8, u8), background: (u8, u8, u8)) -> (u8, u8, u8) {
    fn component(text: u8, background: u8) -> u8 {
        ((u16::from(background) + u16::from(text) * 2) / 3) as u8
    }
    (
        component(text.0, background.0),
        component(text.1, background.1),
        component(text.2, background.2),
    )
}

/// 色（赤・緑・青）。
pub type Rgb = (u8, u8, u8);

/// 選択肢マーカーの形状。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerShape {
    /// `square`——矩形。
    Square,
    /// `underline`——下線。
    Underline,
    /// `square+underline`——矩形と下線。
    SquareUnderline,
    /// `none`——印を出さない。
    None,
}

impl MarkerShape {
    /// 形状の語を読む（小文字の完全一致。descript の側は小文字に直してから渡す）。
    pub fn parse(word: &str) -> Option<MarkerShape> {
        match word {
            "square" => Some(MarkerShape::Square),
            "underline" => Some(MarkerShape::Underline),
            "square+underline" => Some(MarkerShape::SquareUnderline),
            "none" => Some(MarkerShape::None),
            _ => None,
        }
    }

    /// 矩形を持つ形か。
    pub fn has_rect(self) -> bool {
        matches!(self, MarkerShape::Square | MarkerShape::SquareUnderline)
    }

    /// 下線を持つ形か。
    pub fn has_underline(self) -> bool {
        matches!(self, MarkerShape::Underline | MarkerShape::SquareUnderline)
    }
}

/// 選択肢マーカーの矩形の中の塗り方（描画方法）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerMethod {
    /// `none`・`copypen`——塗りの色のまま。
    Plain,
    /// `black`——黒。
    Black,
    /// `white`——白。
    White,
    /// `notcopypen`——塗りの色の各成分を反転した色。
    Inverted,
    /// `nop`——塗らない。
    Nop,
    /// 計算に背景の色が要る 11 個——[`MarkerMethod::Plain`] と同じに塗り、呼び手が記録する。
    Fallback,
}

impl MarkerMethod {
    /// 描画方法の名前を読む（`SetROP2` の 16 個と `none`・小文字の完全一致）。
    pub fn parse(word: &str) -> Option<MarkerMethod> {
        match word {
            "none" | "copypen" => Some(MarkerMethod::Plain),
            "black" => Some(MarkerMethod::Black),
            "white" => Some(MarkerMethod::White),
            "notcopypen" => Some(MarkerMethod::Inverted),
            "nop" => Some(MarkerMethod::Nop),
            "notmergepen" | "masknotpen" | "maskpennot" | "not" | "xorpen" | "notmaskpen"
            | "maskpen" | "notxorpen" | "mergenotpen" | "mergepennot" | "mergepen" => {
                Some(MarkerMethod::Fallback)
            }
            _ => None,
        }
    }

    /// 矩形の中を塗る色（`None` は塗らない）。
    pub fn fill(self, brush: Rgb) -> Option<Rgb> {
        match self {
            MarkerMethod::Plain | MarkerMethod::Fallback => Some(brush),
            MarkerMethod::Black => Some((0, 0, 0)),
            MarkerMethod::White => Some((255, 255, 255)),
            MarkerMethod::Inverted => Some((!brush.0, !brush.1, !brush.2)),
            MarkerMethod::Nop => None,
        }
    }
}

/// 選択肢の文字の色の語が引く色（既定は黒）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CursorText {
    /// `default.cursor`——選択中の色。
    pub selected: Rgb,
    /// `default.cursornotselect`——非選択中の色。
    pub not_selected: Rgb,
}

/// アンカーの色の語が引く色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchorText {
    /// `default.anchor`——選択中の色。
    pub selected: Rgb,
    /// `default.anchornotselect`——非選択中の色。
    pub not_selected: Rgb,
    /// `default.anchorvisited`——訪問済みの色。
    pub visited: Rgb,
}

impl AnchorText {
    /// 3 つの状態とも同じ色。
    pub fn uniform(color: Rgb) -> AnchorText {
        AnchorText {
            selected: color,
            not_selected: color,
            visited: color,
        }
    }
}

/// 色の語が引く色の一式。
#[derive(Clone, Copy, Debug)]
pub struct ColorWords {
    /// `default`・`default.plain` の色。
    pub default: Rgb,
    /// `disable` の色。
    pub disable: Rgb,
    /// 選択肢の語の色。
    pub cursor: CursorText,
    /// アンカーの語の色。
    pub anchor: AnchorText,
}

impl ColorSpec {
    /// 語を色に決める。
    pub fn resolve(self, words: &ColorWords) -> Rgb {
        match self {
            ColorSpec::Rgb(r, g, b) => (r, g, b),
            ColorSpec::Default | ColorSpec::DefaultPlain => words.default,
            ColorSpec::Disable => words.disable,
            ColorSpec::DefaultCursor => words.cursor.selected,
            ColorSpec::DefaultCursorNotSelect => words.cursor.not_selected,
            ColorSpec::DefaultAnchor => words.anchor.selected,
            ColorSpec::DefaultAnchorNotSelect => words.anchor.not_selected,
            ColorSpec::DefaultAnchorVisited => words.anchor.visited,
        }
    }
}

/// 値がちょうど 1 つでない——値なし（`\f[bold]`・`\f[height]`）と値が 2 つ以上
/// （`\f[bold,1,0]`・`\f[height,15,20]`）の両方。
pub(crate) const REASON_VALUE_COUNT: &str = "値がちょうど 1 つでない";
/// 選択肢マーカーの形状の 4 語にも `default` にも無い値。
pub(crate) const REASON_UNKNOWN_SHAPE: &str = "未知の形状（語は小文字のみ）";
/// 描画方法の 17 個の名前にも `default` にも無い値。
pub(crate) const REASON_UNKNOWN_METHOD: &str = "未知の描画方法（名前は小文字のみ）";
/// 描画方法の名前は正しいが、計算に背景の色が要るので `none` と同じに塗る。
pub(crate) const REASON_METHOD_NEEDS_BACKGROUND: &str = "計算に背景の色が要る描画方法は再現しない";
/// 塗りか線の色に、文字の色だけに使える 3 語が書かれた。
pub(crate) const REASON_TEXT_COLOR_WORD: &str = "文字の色だけに使える語";

/// 選択肢マーカーの 5 項目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerItem {
    /// 形状。
    Shape,
    /// 塗りの色。
    Brush,
    /// 文字の色。
    Font,
    /// 線の色。
    Pen,
    /// 描画方法。
    Method,
}

impl MarkerItem {
    /// `\f` のキーから状態の接頭辞を除いた残りを項目へ引く（`color` と `brushcolor` は別名）。
    pub fn of_suffix(suffix: &str) -> Option<MarkerItem> {
        match suffix {
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcursornotselectstyle_2c_5f62_72b6_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcursorstyle_2c_5f62_72b6_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchornotselectstyle_2c_5f62_72b6_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchorstyle_2c_5f62_72b6_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchorvisitedstyle_2c_5f62_72b6_5d:1
            "style" => Some(MarkerItem::Shape),
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcursorcolor_2c_8272_6307_5b9a_5d_3082_3057_304f_306f_5cf_5bcursorbrushcolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcursornotselectcolor_2c_8272_6307_5b9a_5d_3082_3057_304f_306f_5cf_5bcursornotselectbrushcolor_2c_8272_6307_5b9a_5:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchorcolor_2c_8272_6307_5b9a_5d_3082_3057_304f_306f_5cf_5banchorbrushcolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchornotselectcolor_2c_8272_6307_5b9a_5d_3082_3057_304f_306f_5cf_5banchornotselectbrushcolor_2c_8272_6307_5b9a_5:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchorvisitedcolor_2c_8272_6307_5b9a_5d_3082_3057_304f_306f_5cf_5banchorvisitedbrushcolor_2c_8272_6307_5b9a_5d:1
            "color" | "brushcolor" => Some(MarkerItem::Brush),
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcursorfontcolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcursornotselectfontcolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchorfontcolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchornotselectfontcolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchorvisitedfontcolor_2c_8272_6307_5b9a_5d:1
            "fontcolor" => Some(MarkerItem::Font),
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcursornotselectpencolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcursorpencolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchornotselectpencolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchorpencolor_2c_8272_6307_5b9a_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5banchorvisitedpencolor_2c_8272_6307_5b9a_5d:1
            "pencolor" => Some(MarkerItem::Pen),
            "method" => Some(MarkerItem::Method),
            _ => None,
        }
    }
}

/// 上書きを入れた結果のうち、呼び手の記録が要るもの。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerSet {
    /// 記録は要らない。
    Done,
    /// 描画方法を `none` と同じ塗りへ縮退させた。
    MethodFallback,
}

/// 1 つの状態の印の上書き（`None` の項目は定義の値に従う）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkerOverride {
    /// 形状。
    pub shape: Option<MarkerShape>,
    /// 塗りの色。
    pub brush: Option<Rgb>,
    /// 文字の色。
    pub font: Option<Rgb>,
    /// 線の色。
    pub pen: Option<Rgb>,
    /// 描画方法。
    pub method: Option<MarkerMethod>,
}

impl MarkerOverride {
    /// 1 項目を入れる（値が `default` 1 つなら消す）。`Err` は理由で、そのとき自分は変わらない。
    pub fn set(
        &mut self,
        item: MarkerItem,
        values: &[&str],
        words: &ColorWords,
    ) -> Result<MarkerSet, &'static str> {
        let reset = matches!(values, ["default"]);
        let slot = match item {
            MarkerItem::Shape => {
                self.shape = if reset {
                    None
                } else {
                    Some(MarkerShape::parse(single_word(values)?).ok_or(REASON_UNKNOWN_SHAPE)?)
                };
                return Ok(MarkerSet::Done);
            }
            MarkerItem::Method => {
                self.method = if reset {
                    None
                } else {
                    Some(MarkerMethod::parse(single_word(values)?).ok_or(REASON_UNKNOWN_METHOD)?)
                };
                return Ok(if self.method == Some(MarkerMethod::Fallback) {
                    MarkerSet::MethodFallback
                } else {
                    MarkerSet::Done
                });
            }
            MarkerItem::Brush => &mut self.brush,
            MarkerItem::Font => &mut self.font,
            MarkerItem::Pen => &mut self.pen,
        };
        if reset {
            *slot = None;
            return Ok(MarkerSet::Done);
        }
        let spec = parse_color(values).map_err(|error| error.reason)?;
        let text_only = matches!(
            spec,
            ColorSpec::DefaultPlain | ColorSpec::DefaultCursor | ColorSpec::DefaultCursorNotSelect
        );
        if text_only && item != MarkerItem::Font {
            return Err(REASON_TEXT_COLOR_WORD);
        }
        *slot = Some(spec.resolve(words));
        Ok(MarkerSet::Done)
    }
}

fn single_word<'a>(values: &[&'a str]) -> Result<&'a str, &'static str> {
    match values {
        [one] => Ok(one),
        _ => Err(REASON_VALUE_COUNT),
    }
}

/// 選択肢の 2 つの状態の印の上書き（空が既定）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChoiceMarkerOverride {
    /// 選択中（`cursor…`）。
    pub selected: MarkerOverride,
    /// 非選択中（`cursornotselect…`）。
    pub not_selected: MarkerOverride,
}

impl ChoiceMarkerOverride {
    /// `\f` の 1 件を入れる。選択肢マーカーの 12 個のキーでなければ `None`。
    pub fn apply(
        &mut self,
        key: &str,
        values: &[&str],
        words: &ColorWords,
    ) -> Option<Result<MarkerSet, &'static str>> {
        let (state, suffix) = match key.strip_prefix("cursornotselect") {
            Some(suffix) => (&mut self.not_selected, suffix),
            None => (&mut self.selected, key.strip_prefix("cursor")?),
        };
        let item = MarkerItem::of_suffix(suffix)?;
        Some(state.set(item, values, words))
    }
}

/// 補色（成分ごとに 255 から引いた色）。
pub(crate) fn complement((r, g, b): Rgb) -> Rgb {
    (255 - r, 255 - g, 255 - b)
}

/// 印の文字の色の決まり方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerFont {
    /// その文字の元の色のまま。
    Original,
    /// いつもこの色。
    Fixed(Rgb),
    /// 矩形を塗るときだけこの色（反転の印）。塗らないときは元の色のまま。
    OnFill(Rgb),
}

/// 1 つの状態の印の定義の値（書かれていない項目を埋めた後）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkerDef {
    /// 形状。
    pub shape: MarkerShape,
    /// 塗りの色。
    pub brush: Rgb,
    /// 文字の色。
    pub font: MarkerFont,
    /// 線の色。
    pub pen: Rgb,
    /// 描画方法。
    pub method: MarkerMethod,
}

/// 印の下線の色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerPen {
    /// いつもこの色。
    Fixed(Rgb),
    /// 字に差した色（作者の下線と同じ決め方）。
    Glyph,
}

/// 1 つの選択肢の印を描く結果（全部 `None` なら素の行と同じ描きになる）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChoicePaint {
    /// 矩形の中を塗る色。
    pub fill: Option<Rgb>,
    /// 矩形の枠の色。
    pub frame: Option<Rgb>,
    /// 下線の色。
    pub underline: Option<MarkerPen>,
    /// 文字の色（`None` は文字の元の色のまま）。
    pub text: Option<Rgb>,
}

impl MarkerDef {
    /// 定義の値に上書きを重ねて、印を描く結果を決める。
    pub fn paint(&self, over: &MarkerOverride) -> ChoicePaint {
        let shape = over.shape.unwrap_or(self.shape);
        let brush = over.brush.unwrap_or(self.brush);
        let pen = Some(over.pen.unwrap_or(self.pen));
        let method = over.method.unwrap_or(self.method);
        let fill = method.fill(brush).filter(|_| shape.has_rect());
        ChoicePaint {
            fill,
            frame: pen.filter(|_| shape.has_rect() && fill != pen),
            underline: pen.filter(|_| shape.has_underline()).map(MarkerPen::Fixed),
            text: over.font.or(match self.font {
                MarkerFont::Original => None,
                MarkerFont::Fixed(color) => Some(color),
                MarkerFont::OnFill(color) => fill.map(|_| color),
            }),
        }
    }

    /// 定義の値だけで描いたときの文字の色（元の色のままなら `plain`）。
    pub fn text_or(&self, plain: Rgb) -> Rgb {
        self.paint(&MarkerOverride::default()).text.unwrap_or(plain)
    }
}

/// HTML/CSS の拡張色名キーワード 147 語（SVG 1.1／CSS Color 3 の色名全体・すべて小文字）。
///
/// ukadoc は色名を列挙せず「基本は HTML・CSS の色の表現と似ています」とだけ定めるので、
/// 表そのものは CSS の正典から採る。CSS Color 4 で追加された `rebeccapurple` は
/// この 147 語に含めない（HTML/CSS 側で後から足された 148 番目であり、
/// SSP 互換の側に足す根拠が正典に無い）。
///
/// **名前の昇順で並べること**——[`lookup_color_name`] が二分探索する
/// （並びは `color_tests.rs::color_name_table_is_strictly_sorted` が守る）。
pub const CSS_COLOR_NAMES: &[(&str, (u8, u8, u8))] = &[
    ("aliceblue", (0xf0, 0xf8, 0xff)),
    ("antiquewhite", (0xfa, 0xeb, 0xd7)),
    ("aqua", (0x00, 0xff, 0xff)),
    ("aquamarine", (0x7f, 0xff, 0xd4)),
    ("azure", (0xf0, 0xff, 0xff)),
    ("beige", (0xf5, 0xf5, 0xdc)),
    ("bisque", (0xff, 0xe4, 0xc4)),
    ("black", (0x00, 0x00, 0x00)),
    ("blanchedalmond", (0xff, 0xeb, 0xcd)),
    ("blue", (0x00, 0x00, 0xff)),
    ("blueviolet", (0x8a, 0x2b, 0xe2)),
    ("brown", (0xa5, 0x2a, 0x2a)),
    ("burlywood", (0xde, 0xb8, 0x87)),
    ("cadetblue", (0x5f, 0x9e, 0xa0)),
    ("chartreuse", (0x7f, 0xff, 0x00)),
    ("chocolate", (0xd2, 0x69, 0x1e)),
    ("coral", (0xff, 0x7f, 0x50)),
    ("cornflowerblue", (0x64, 0x95, 0xed)),
    ("cornsilk", (0xff, 0xf8, 0xdc)),
    ("crimson", (0xdc, 0x14, 0x3c)),
    ("cyan", (0x00, 0xff, 0xff)),
    ("darkblue", (0x00, 0x00, 0x8b)),
    ("darkcyan", (0x00, 0x8b, 0x8b)),
    ("darkgoldenrod", (0xb8, 0x86, 0x0b)),
    ("darkgray", (0xa9, 0xa9, 0xa9)),
    ("darkgreen", (0x00, 0x64, 0x00)),
    ("darkgrey", (0xa9, 0xa9, 0xa9)),
    ("darkkhaki", (0xbd, 0xb7, 0x6b)),
    ("darkmagenta", (0x8b, 0x00, 0x8b)),
    ("darkolivegreen", (0x55, 0x6b, 0x2f)),
    ("darkorange", (0xff, 0x8c, 0x00)),
    ("darkorchid", (0x99, 0x32, 0xcc)),
    ("darkred", (0x8b, 0x00, 0x00)),
    ("darksalmon", (0xe9, 0x96, 0x7a)),
    ("darkseagreen", (0x8f, 0xbc, 0x8f)),
    ("darkslateblue", (0x48, 0x3d, 0x8b)),
    ("darkslategray", (0x2f, 0x4f, 0x4f)),
    ("darkslategrey", (0x2f, 0x4f, 0x4f)),
    ("darkturquoise", (0x00, 0xce, 0xd1)),
    ("darkviolet", (0x94, 0x00, 0xd3)),
    ("deeppink", (0xff, 0x14, 0x93)),
    ("deepskyblue", (0x00, 0xbf, 0xff)),
    ("dimgray", (0x69, 0x69, 0x69)),
    ("dimgrey", (0x69, 0x69, 0x69)),
    ("dodgerblue", (0x1e, 0x90, 0xff)),
    ("firebrick", (0xb2, 0x22, 0x22)),
    ("floralwhite", (0xff, 0xfa, 0xf0)),
    ("forestgreen", (0x22, 0x8b, 0x22)),
    ("fuchsia", (0xff, 0x00, 0xff)),
    ("gainsboro", (0xdc, 0xdc, 0xdc)),
    ("ghostwhite", (0xf8, 0xf8, 0xff)),
    ("gold", (0xff, 0xd7, 0x00)),
    ("goldenrod", (0xda, 0xa5, 0x20)),
    ("gray", (0x80, 0x80, 0x80)),
    ("green", (0x00, 0x80, 0x00)),
    ("greenyellow", (0xad, 0xff, 0x2f)),
    ("grey", (0x80, 0x80, 0x80)),
    ("honeydew", (0xf0, 0xff, 0xf0)),
    ("hotpink", (0xff, 0x69, 0xb4)),
    ("indianred", (0xcd, 0x5c, 0x5c)),
    ("indigo", (0x4b, 0x00, 0x82)),
    ("ivory", (0xff, 0xff, 0xf0)),
    ("khaki", (0xf0, 0xe6, 0x8c)),
    ("lavender", (0xe6, 0xe6, 0xfa)),
    ("lavenderblush", (0xff, 0xf0, 0xf5)),
    ("lawngreen", (0x7c, 0xfc, 0x00)),
    ("lemonchiffon", (0xff, 0xfa, 0xcd)),
    ("lightblue", (0xad, 0xd8, 0xe6)),
    ("lightcoral", (0xf0, 0x80, 0x80)),
    ("lightcyan", (0xe0, 0xff, 0xff)),
    ("lightgoldenrodyellow", (0xfa, 0xfa, 0xd2)),
    ("lightgray", (0xd3, 0xd3, 0xd3)),
    ("lightgreen", (0x90, 0xee, 0x90)),
    ("lightgrey", (0xd3, 0xd3, 0xd3)),
    ("lightpink", (0xff, 0xb6, 0xc1)),
    ("lightsalmon", (0xff, 0xa0, 0x7a)),
    ("lightseagreen", (0x20, 0xb2, 0xaa)),
    ("lightskyblue", (0x87, 0xce, 0xfa)),
    ("lightslategray", (0x77, 0x88, 0x99)),
    ("lightslategrey", (0x77, 0x88, 0x99)),
    ("lightsteelblue", (0xb0, 0xc4, 0xde)),
    ("lightyellow", (0xff, 0xff, 0xe0)),
    ("lime", (0x00, 0xff, 0x00)),
    ("limegreen", (0x32, 0xcd, 0x32)),
    ("linen", (0xfa, 0xf0, 0xe6)),
    ("magenta", (0xff, 0x00, 0xff)),
    ("maroon", (0x80, 0x00, 0x00)),
    ("mediumaquamarine", (0x66, 0xcd, 0xaa)),
    ("mediumblue", (0x00, 0x00, 0xcd)),
    ("mediumorchid", (0xba, 0x55, 0xd3)),
    ("mediumpurple", (0x93, 0x70, 0xdb)),
    ("mediumseagreen", (0x3c, 0xb3, 0x71)),
    ("mediumslateblue", (0x7b, 0x68, 0xee)),
    ("mediumspringgreen", (0x00, 0xfa, 0x9a)),
    ("mediumturquoise", (0x48, 0xd1, 0xcc)),
    ("mediumvioletred", (0xc7, 0x15, 0x85)),
    ("midnightblue", (0x19, 0x19, 0x70)),
    ("mintcream", (0xf5, 0xff, 0xfa)),
    ("mistyrose", (0xff, 0xe4, 0xe1)),
    ("moccasin", (0xff, 0xe4, 0xb5)),
    ("navajowhite", (0xff, 0xde, 0xad)),
    ("navy", (0x00, 0x00, 0x80)),
    ("oldlace", (0xfd, 0xf5, 0xe6)),
    ("olive", (0x80, 0x80, 0x00)),
    ("olivedrab", (0x6b, 0x8e, 0x23)),
    ("orange", (0xff, 0xa5, 0x00)),
    ("orangered", (0xff, 0x45, 0x00)),
    ("orchid", (0xda, 0x70, 0xd6)),
    ("palegoldenrod", (0xee, 0xe8, 0xaa)),
    ("palegreen", (0x98, 0xfb, 0x98)),
    ("paleturquoise", (0xaf, 0xee, 0xee)),
    ("palevioletred", (0xdb, 0x70, 0x93)),
    ("papayawhip", (0xff, 0xef, 0xd5)),
    ("peachpuff", (0xff, 0xda, 0xb9)),
    ("peru", (0xcd, 0x85, 0x3f)),
    ("pink", (0xff, 0xc0, 0xcb)),
    ("plum", (0xdd, 0xa0, 0xdd)),
    ("powderblue", (0xb0, 0xe0, 0xe6)),
    ("purple", (0x80, 0x00, 0x80)),
    ("red", (0xff, 0x00, 0x00)),
    ("rosybrown", (0xbc, 0x8f, 0x8f)),
    ("royalblue", (0x41, 0x69, 0xe1)),
    ("saddlebrown", (0x8b, 0x45, 0x13)),
    ("salmon", (0xfa, 0x80, 0x72)),
    ("sandybrown", (0xf4, 0xa4, 0x60)),
    ("seagreen", (0x2e, 0x8b, 0x57)),
    ("seashell", (0xff, 0xf5, 0xee)),
    ("sienna", (0xa0, 0x52, 0x2d)),
    ("silver", (0xc0, 0xc0, 0xc0)),
    ("skyblue", (0x87, 0xce, 0xeb)),
    ("slateblue", (0x6a, 0x5a, 0xcd)),
    ("slategray", (0x70, 0x80, 0x90)),
    ("slategrey", (0x70, 0x80, 0x90)),
    ("snow", (0xff, 0xfa, 0xfa)),
    ("springgreen", (0x00, 0xff, 0x7f)),
    ("steelblue", (0x46, 0x82, 0xb4)),
    ("tan", (0xd2, 0xb4, 0x8c)),
    ("teal", (0x00, 0x80, 0x80)),
    ("thistle", (0xd8, 0xbf, 0xd8)),
    ("tomato", (0xff, 0x63, 0x47)),
    ("turquoise", (0x40, 0xe0, 0xd0)),
    ("violet", (0xee, 0x82, 0xee)),
    ("wheat", (0xf5, 0xde, 0xb3)),
    ("white", (0xff, 0xff, 0xff)),
    ("whitesmoke", (0xf5, 0xf5, 0xf5)),
    ("yellow", (0xff, 0xff, 0x00)),
    ("yellowgreen", (0x9a, 0xcd, 0x32)),
];

#[cfg(test)]
#[path = "color_tests.rs"]
mod tests;
