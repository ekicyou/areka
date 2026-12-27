//! kinsoku — 禁則の字の分類と、隣り合う字の間が切れ目かの判定（純粋層）。

use crate::wrap::LineBreakRule;

/// 禁則の表の行。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    /// ア: 閉じ括弧類。
    Close,
    /// イ: 句読点。
    Stop,
    /// ウ: 半角の区切り記号。
    HalfPunct,
    /// エ: 開き括弧類。
    Open,
    /// オ: `—`。
    EmDash,
    /// オ: `―`。
    HorizontalBar,
    /// カ: 改行しない空白と単語結合子。
    Glue,
    /// キ: 小書きの仮名・長音符・単独の濁点と半濁点。
    Small,
    /// ク: 繰り返し記号。
    Iteration,
    /// ケ: 中点類と全角の感嘆符・疑問符。
    Middle,
    /// コ・サ: リーダー。
    Leader,
    /// シ: 後置の単位。
    Postfix,
    /// シ: 前置の記号。
    Prefix,
    /// ス: ハイフン。
    Hyphen,
    /// セ: 波ダッシュ類。
    Wave,
    /// 半角の空白。
    Space,
    /// 表に無い普通の字。
    Ordinary,
}

/// 英数字の並びでの役目。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RunKind {
    /// 欧文の字母。
    Letter,
    /// 半角の数字。
    Digit,
    /// 半角の引用符。
    Quote,
    /// 半角の `-`。
    Hyphen,
    /// 半角の `/`。
    Slash,
    /// そのほかの半角の記号。
    Symbol,
    /// `’`。並びに入るのは両隣が字母のときだけ。
    Apostrophe,
    /// 半角の記号でない通貨と符号。並びの字ではない。
    Currency,
    /// 役目なし。
    None,
}

/// 1 つの見た目の字の分類。
#[derive(Clone, Copy, Debug)]
pub(crate) struct CharTraits {
    row: Row,
    kind: RunKind,
    full_width: bool,
}

impl CharTraits {
    /// 英数字の並びの字か（字母に挟まれた `’` は、両隣の字母で並びと分かるので含めない）。
    pub(crate) fn in_run(self) -> bool {
        use RunKind::*;
        matches!(self.kind, Letter | Digit | Quote | Hyphen | Slash | Symbol)
    }

    /// 半角の空白か。
    pub(crate) fn is_space(self) -> bool {
        self.row == Row::Space
    }

    /// リーダーか。
    pub(crate) fn is_leader(self) -> bool {
        self.row == Row::Leader
    }

    /// 行末に置けない字（開き括弧類と前置の記号）か。
    pub(crate) fn clings_to_next(self) -> bool {
        matches!(self.row, Row::Open | Row::Prefix)
    }
}

/// 見た目の字 1 つを、先頭の符号で分類する。
pub(crate) fn traits_of(cluster: &str) -> CharTraits {
    let first = cluster.chars().next();
    // `1️⃣` のような組は、半角の字でなく絵文字である。
    let emoji_form = matches!(first, Some('!'..='~')) && cluster.contains(['\u{FE0F}', '\u{20E3}']);
    let (row, kind) = match first {
        Some(c) if !emoji_form => (row_of(c), run_kind_of(c)),
        _ => (Row::Ordinary, RunKind::None),
    };
    let full_width = matches!(row, Row::Small | Row::Ordinary)
        && matches!(
            first,
            Some(
                '\u{2E80}'..='\u{A4CF}'
                | '\u{AC00}'..='\u{D7A3}'
                | '\u{F900}'..='\u{FAFF}'
                | '\u{FF01}'..='\u{FF9F}'
                | '\u{1F300}'..='\u{1FAFF}'
                | '\u{20000}'..='\u{3FFFF}',
            )
        );
    CharTraits {
        row,
        kind,
        full_width,
    }
}

fn run_kind_of(c: char) -> RunKind {
    match c {
        'A'..='Z' | 'a'..='z' => RunKind::Letter,
        '\u{00D7}' | '\u{00F7}' => RunKind::None,
        '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}' => RunKind::Letter,
        '0'..='9' => RunKind::Digit,
        '"' | '\'' => RunKind::Quote,
        '-' => RunKind::Hyphen,
        '/' => RunKind::Slash,
        '!'..='~' => RunKind::Symbol,
        '\u{2019}' => RunKind::Apostrophe,
        '\u{00A3}' | '\u{00A5}' | '\u{00B1}' | '\u{20AC}' => RunKind::Currency,
        _ => RunKind::None,
    }
}

fn row_of(c: char) -> Row {
    match c {
        ')' | ']' | '}' | '\u{00BB}' | '\u{2019}' | '\u{201D}' | '\u{232A}' | '\u{2986}'
        | '\u{3009}' | '\u{300B}' | '\u{300D}' | '\u{300F}' | '\u{3011}' | '\u{3015}'
        | '\u{3017}' | '\u{3019}' | '\u{301B}' | '\u{301E}' | '\u{301F}' | '\u{FF09}'
        | '\u{FF3D}' | '\u{FF5D}' | '\u{FF60}' | '\u{FF63}' | '\u{FE11}' | '\u{FE12}'
        | '\u{FE18}' | '\u{FE36}' | '\u{FE38}' | '\u{FE3A}' | '\u{FE3C}' | '\u{FE3E}'
        | '\u{FE40}' | '\u{FE42}' | '\u{FE44}' | '\u{FE48}' | '\u{FE5A}' | '\u{FE5C}'
        | '\u{FE5E}' => Row::Close,
        ',' | '.' | '\u{3001}' | '\u{3002}' | '\u{FF0C}' | '\u{FF0E}' | '\u{FF61}' | '\u{FF64}'
        | '\u{060C}' | '\u{06D4}' | '\u{FE50}' | '\u{FE51}' | '\u{FE52}' | '\u{FE10}' => Row::Stop,
        '!' | '/' | ':' | ';' | '?' | '\u{FE13}' | '\u{FE14}' => Row::HalfPunct,
        '(' | '[' | '{' | '\u{00AB}' | '\u{2018}' | '\u{201C}' | '\u{2329}' | '\u{2985}'
        | '\u{3008}' | '\u{300A}' | '\u{300C}' | '\u{300E}' | '\u{3010}' | '\u{3014}'
        | '\u{3016}' | '\u{3018}' | '\u{301A}' | '\u{301D}' | '\u{FF08}' | '\u{FF3B}'
        | '\u{FF5B}' | '\u{FF5F}' | '\u{FF62}' | '\u{FE17}' | '\u{FE35}' | '\u{FE37}'
        | '\u{FE39}' | '\u{FE3B}' | '\u{FE3D}' | '\u{FE3F}' | '\u{FE41}' | '\u{FE43}'
        | '\u{FE47}' | '\u{FE59}' | '\u{FE5B}' | '\u{FE5D}' => Row::Open,
        '\u{2014}' => Row::EmDash,
        '\u{2015}' => Row::HorizontalBar,
        '\u{00A0}' | '\u{2060}' => Row::Glue,
        '\u{3041}'
        | '\u{3043}'
        | '\u{3045}'
        | '\u{3047}'
        | '\u{3049}'
        | '\u{3063}'
        | '\u{3083}'
        | '\u{3085}'
        | '\u{3087}'
        | '\u{308E}'
        | '\u{3095}'
        | '\u{3096}'
        | '\u{30A1}'
        | '\u{30A3}'
        | '\u{30A5}'
        | '\u{30A7}'
        | '\u{30A9}'
        | '\u{30C3}'
        | '\u{30E3}'
        | '\u{30E5}'
        | '\u{30E7}'
        | '\u{30EE}'
        | '\u{30F5}'
        | '\u{30F6}'
        | '\u{30FC}'
        | '\u{31F0}'..='\u{31FF}'
        | '\u{FF67}'..='\u{FF70}'
        | '\u{1B132}'
        | '\u{1B150}'..='\u{1B152}'
        | '\u{1B155}'
        | '\u{1B164}'..='\u{1B167}'
        | '\u{309B}'
        | '\u{309C}'
        | '\u{FF9E}'
        | '\u{FF9F}' => Row::Small,
        '\u{3005}' | '\u{303B}' | '\u{309D}' | '\u{309E}' | '\u{30FD}' | '\u{30FE}' => {
            Row::Iteration
        }
        '\u{203C}' | '\u{2047}' | '\u{2048}' | '\u{2049}' | '\u{30FB}' | '\u{FF01}'
        | '\u{FF1A}' | '\u{FF1B}' | '\u{FF1F}' | '\u{FF65}' => Row::Middle,
        '\u{2025}' | '\u{2026}' => Row::Leader,
        '\u{00B0}' | '\u{2030}' | '\u{2032}' | '\u{2033}' | '\u{2035}' | '\u{2103}'
        | '\u{2109}' | '\u{FE6A}' | '\u{FF05}' | '\u{FFE0}' => Row::Postfix,
        '\u{00A4}' | '\u{00B1}' | '\u{20AC}' | '\u{2116}' | '\u{FE69}' | '\u{FF04}'
        | '\u{FFE1}' | '\u{FFE5}' | '\u{FFE6}' => Row::Prefix,
        '\u{2010}' | '\u{2013}' => Row::Hyphen,
        '\u{301C}' | '\u{30A0}' | '\u{FF5E}' => Row::Wave,
        ' ' => Row::Space,
        _ => Row::Ordinary,
    }
}

/// 半角の空白をはさんでも切れ目にしない対か。
fn holds_across_spaces(a: Row, b: Row) -> bool {
    a == Row::Open || matches!(b, Row::Close | Row::Stop | Row::HalfPunct)
}

/// `at` 番目の字の手前が切れ目か（`at` は 1..traits.len()・`rule` は `Anywhere` でないこと）。
pub(crate) fn may_break(traits: &[CharTraits], at: usize, rule: LineBreakRule) -> bool {
    let (a, b) = (traits[at - 1], traits[at]);
    if b.row == Row::Space {
        return false;
    }
    if a.row == Row::Space {
        let before = traits[..at - 1].iter().rfind(|t| t.row != Row::Space);
        return b.row != Row::Glue && !before.is_some_and(|t| holds_across_spaces(t.row, b.row));
    }
    if a.row == Row::Glue || b.row == Row::Glue || holds_across_spaces(a.row, b.row) {
        return false;
    }
    let follows = |kind| at >= 2 && traits[at - 2].kind == kind;
    match (a.kind, b.kind) {
        (RunKind::Quote, _) | (_, RunKind::Quote) => return false,
        (RunKind::Apostrophe, RunKind::Letter) if follows(RunKind::Letter) => return false,
        (RunKind::Hyphen, RunKind::Letter) => return follows(RunKind::Letter),
        (RunKind::Slash, RunKind::Digit) => return !follows(RunKind::Digit),
        (RunKind::Slash, _) if b.in_run() => return true,
        _ if a.in_run() && b.in_run() => return false,
        (RunKind::Currency, RunKind::Digit) => return false,
        _ => {}
    }
    may_break_by_row(a, b, rule)
}

fn may_break_by_row(a: CharTraits, b: CharTraits, rule: LineBreakRule) -> bool {
    use Row::*;
    let loose = rule == LineBreakRule::Loose;
    match (a.row, b.row) {
        (EmDash, EmDash) | (HorizontalBar, HorizontalBar) => false,
        (before, Leader) => loose && before == Leader,
        (_, Hyphen) => loose && a.full_width,
        (_, Postfix | Small | Iteration | Middle) | (Prefix, _) => loose,
        (_, Wave) => rule != LineBreakRule::Strict,
        _ => true,
    }
}

/// ぶら下げの対象の句読点か。
pub(crate) fn is_hanging_mark(cluster: &str) -> bool {
    // U+FE10 は行頭に置かないが、ぶら下げない。
    traits_of(cluster).row == Row::Stop && !cluster.starts_with('\u{FE10}')
}

#[cfg(test)]
#[path = "kinsoku_tests.rs"]
mod tests;
