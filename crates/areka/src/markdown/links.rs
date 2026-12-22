//! 説明書のリンクの行き先を分け、文の中のそのままの URL を探す。

use std::ops::Range;

use areka_session::readme::is_openable_link;
use pulldown_cmark::LinkType;

/// リンクの行き先の分け方。
#[cfg_attr(not(test), expect(dead_code, reason = "リンクを塊に置く所がまだ無い"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Destination {
    /// 押せるリンク。
    Open(String),
    /// 「文字（行き先）」の、押せない字。
    Shown(String),
    /// 文字だけ。
    TextOnly,
}

/// 書かれた行き先を分ける。
#[cfg_attr(not(test), expect(dead_code, reason = "リンクを塊に置く所がまだ無い"))]
pub(super) fn sort(kind: LinkType, written: &str) -> Destination {
    let url = match kind {
        LinkType::Email => format!("mailto:{written}"),
        _ => written.to_owned(),
    };
    if is_pressable(&url) {
        return Destination::Open(url);
    }
    let shown = visible(&url);
    let shown = shown.trim();
    if shown.is_empty() || shown.starts_with('#') || shown.contains(':') {
        Destination::TextOnly
    } else {
        Destination::Shown(shown.to_owned())
    }
}

/// 押せるリンクにしてよい行き先か。スキームだけの字と、見えない字を含む字は断る。
fn is_pressable(url: &str) -> bool {
    let has_rest = |(_, rest): (&str, &str)| !rest.trim_start_matches('/').is_empty();
    is_openable_link(url)
        && url.split_once(':').is_some_and(has_rest)
        && !url.contains(is_invisible)
}

/// 「文字（行き先）」の綴り。文字が空か行き先と同じなら、行き先だけ。
#[cfg_attr(not(test), expect(dead_code, reason = "リンクを塊に置く所がまだ無い"))]
pub(super) fn label(text: &str, destination: &str) -> String {
    let text = visible(text);
    let text = text.trim();
    if text.is_empty() || text == destination {
        destination.to_owned()
    } else {
        format!("{text}（{destination}）")
    }
}

/// 見えない字を落とす。語の切れ目が残るように、全角の空白は残し、ほかの空白と改行は普通の空白にする。
fn visible(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            '\u{3000}' => Some(c),
            _ if c.is_whitespace() => Some(' '),
            _ => (!is_invisible(c)).then_some(c),
        })
        .collect()
}

/// 空白・制御文字・向きを変える字・幅の無い字か。
fn is_invisible(c: char) -> bool {
    // Unicode's Default_Ignorable_Code_Point, plus the interlinear annotation marks.
    c.is_whitespace()
        || c.is_control()
        || matches!(c,
            '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}'..='\u{1160}' | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'
            | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}' | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}')
}

/// 文の中にそのまま書かれた `http://`・`https://` の URL の範囲を、現れた順に返す。
#[cfg_attr(not(test), expect(dead_code, reason = "リンクを塊に置く所がまだ無い"))]
pub(super) fn bare_urls(text: &str) -> Vec<Range<usize>> {
    let mut urls = Vec::new();
    let mut from = 0;
    while let Some(colon) = text[from..].find("://").map(|at| from + at) {
        let start = ["https", "http"].iter().find_map(|scheme| {
            let start = colon.checked_sub(scheme.len()).filter(|&at| at >= from)?;
            let written = text.get(start..colon)?;
            written.eq_ignore_ascii_case(scheme).then_some(start)
        });
        from = colon + 3;
        let Some(start) = start else { continue };
        let run = &text[from..];
        let run = &run[..run.find(ends_url).unwrap_or(run.len())];
        from += run.trim_end_matches(['.', ',', ':', ';', '!', '?']).len();
        if is_pressable(&text[start..from]) {
            urls.push(start..from);
        }
    }
    urls
}

/// URL に使わない字か。
fn ends_url(c: char) -> bool {
    !c.is_ascii_graphic() || r#"<>"\^{|}`)]"#.contains(c)
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
