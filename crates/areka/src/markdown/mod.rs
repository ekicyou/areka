//! Markdown の説明書を、文章の窓に出す塊の列へ直す。

mod builder;
mod html;
mod images;
mod links;

use std::path::Path;

use areka_reactor::{Block, BlockBody, TextRun};

const MAX_TEXT_BYTES: usize = 1024 * 1024;
const MAX_BLOCKS: usize = 2_000;
const MAX_BREAKS: usize = 20_000;
const MAX_DEPTH: u8 = 16;
/// 行の頭に続く空白と入れ子の記号の幅。超える行が在れば Markdown として読まない。
const MAX_LINE_PREFIX: usize = 256;
/// 読む前に見積もる、表の空のマスの数。超える行の手前で文を切る。
const MAX_PADDED_CELLS: usize = 65_536;
const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_IMAGE_PIXELS: u64 = 32_000_000;
const MAX_TAB_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TAB_IMAGE_PIXELS: u64 = 64_000_000;
// The upstream panics at 65,536 objects per window; one block draws at most nine, in three tabs.
const _: () = assert!(MAX_BLOCKS * 9 * 3 < 65_536);

/// 大きさで切るときに、空白を探して戻る幅。
const CUT_SEARCH_BYTES: usize = 4 * 1024;

/// かっこや句読点の隣の `**` に挟む印。文字として使われない番号で、読んだ後に取り除く。
const MARK: char = '\u{FDD0}';

/// 途中で終えた塊の列の、先頭と終わりに足す文。
const CUT_NOTICE: &str = "（長いため、途中までを表示しています）";

/// 文を塊の列へ直した結果。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "段数と落とした数を記録に残す所がまだ無い")
)]
pub(crate) struct Converted {
    pub blocks: Vec<Block>,
    /// 途中で終えた理由（`bytes`・`blocks`・`breaks`・`unclosed_html`）。空なら全部を出した。
    pub cut: Vec<&'static str>,
    /// 入れ子が上限の段数を超えたか。
    pub too_deep: bool,
    /// 落とした HTML のタグとコメントの数。
    pub html_dropped: usize,
}

/// 大きさの上限で、文をどう切ったか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextEnd {
    Whole,
    AtBlank,
    /// 空白でない所で切った。終わりの URL は途中で切れているかもしれない。
    MidWord,
}

/// Markdown の文を塊の列へ直す。`folder` は画像の相対パスの基準。
/// 行の頭の幅が上限を超える行が在れば、読まずに None。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "説明書の読み込みがまだ呼ばない")
)]
pub(crate) fn convert(text: &str, folder: &Path) -> Option<Converted> {
    let (text, end, mut cut) = prepare(text)?;
    let mut converted = builder::build(&text, folder, end);
    cut.append(&mut converted.cut);
    // Both the table estimate and the builder may have stopped at the block limit.
    cut.dedup();
    if !cut.is_empty() {
        converted.blocks.insert(0, cut_notice());
        converted.blocks.push(cut_notice());
    }
    converted.cut = cut;
    Some(converted)
}

fn cut_notice() -> Block {
    Block {
        depth: 0,
        quoted: false,
        heading: 0,
        marker: String::new(),
        body: BlockBody::Text(vec![TextRun {
            text: CUT_NOTICE.to_owned(),
            bold: false,
            italic: false,
        }]),
    }
}

/// 読む前の支度をした文と、その終わり方と、切った理由を返す。行の頭の幅が上限を超える行が在れば None。
fn prepare(text: &str) -> Option<(String, TextEnd, Vec<&'static str>)> {
    let (text, mut end) = cut_to_limit(text);
    let mut cut = Vec::new();
    if end != TextEnd::Whole {
        cut.push("bytes");
    }
    // Drop the mark before measuring: one at the head of a line would hide the nesting behind it.
    let mut text = text.replace(MARK, "");
    if text
        .split(['\n', '\r'])
        .any(|line| prefix_width(line) > MAX_LINE_PREFIX)
    {
        return None;
    }
    if let Some(at) = padding_limit(&text) {
        text.truncate(at);
        end = TextEnd::AtBlank;
        cut.push("blocks");
    }
    Some((mark_bold(&text), end, cut))
}

fn cut_to_limit(text: &str) -> (&str, TextEnd) {
    if text.len() <= MAX_TEXT_BYTES {
        return (text, TextEnd::Whole);
    }
    let limit = text.floor_char_boundary(MAX_TEXT_BYTES);
    let from = text.ceil_char_boundary(MAX_TEXT_BYTES - CUT_SEARCH_BYTES);
    match text[from..limit].rfind(char::is_whitespace) {
        Some(at) => (&text[..from + at], TextEnd::AtBlank),
        None => (&text[..limit], TextEnd::MidWord),
    }
}

/// 短い表の行を埋める空のマスの見積もりが、上限を超える行の始まり。
///
/// 区切りの行の後は、空の行まで表が続くと見るので、多めに数える。少なく数えるのは、
/// 行の終わりの `|` と `\|` の数までなので、見落としは文の長さを超えない。
fn padding_limit(text: &str) -> Option<usize> {
    let (mut next, mut columns, mut padded) = (0, 0, 0);
    for line in text.split_inclusive(['\n', '\r']) {
        let start = next;
        next += line.len();
        // The second half of `\r\n` is not an empty line.
        if line == "\n" && text[..start].ends_with('\r') {
            continue;
        }
        let row = line
            .trim_end_matches(['\n', '\r'])
            .trim_start_matches([' ', '\t', '>']);
        if row.is_empty() {
            columns = 0;
            continue;
        }
        if row.contains('-') && row.bytes().all(|b| b"|:- ".contains(&b)) {
            let cells = row.trim_end_matches(' ').trim_matches('|');
            columns = columns.max(cells.split('|').count());
        }
        padded += columns.saturating_sub(row.matches('|').count());
        if padded > MAX_PADDED_CELLS {
            return Some(start);
        }
    }
    None
}

/// 行の頭に続く空白と入れ子の記号の幅。
fn prefix_width(line: &str) -> usize {
    let bytes = line.as_bytes();
    let ends_marker = |at: usize| matches!(bytes.get(at), None | Some(b' ' | b'\t'));
    let (mut at, mut width) = (0, 0);
    while let Some(&byte) = bytes.get(at) {
        let (len, wide) = match byte {
            b' ' | b'>' | b'\x0b' | b'\x0c' => (1, 1),
            b'\t' => (1, 4),
            b'-' | b'+' | b'*' if ends_marker(at + 1) => (1, 1),
            b'0'..=b'9' => {
                let rest = bytes[at..].iter();
                let digits = rest.take(10).take_while(|b| b.is_ascii_digit()).count();
                let closed = matches!(bytes.get(at + digits), Some(b'.' | b')'));
                if digits > 9 || !closed || !ends_marker(at + digits + 1) {
                    break;
                }
                (digits + 1, digits + 1)
            }
            // The parser also nests what follows a footnote name, on the same line.
            b'[' => match footnote_name_len(&bytes[at..]) {
                Some(len) => (len, 1),
                None => break,
            },
            _ => break,
        };
        at += len;
        width += wide;
    }
    width
}

/// 脚注の中身の始まり `[^名前]:` の長さ。その形でなければ None。
fn footnote_name_len(bytes: &[u8]) -> Option<usize> {
    if !bytes.starts_with(b"[^") {
        return None;
    }
    let mut at = 2;
    loop {
        match bytes.get(at)? {
            b'\\' => at += 2,
            b']' => break,
            _ => at += 1,
        }
    }
    (bytes.get(at + 1) == Some(&b':')).then_some(at + 2)
}

/// かっこや句読点の隣で太字にならない `**` に、印を挟む。
fn mark_bold(text: &str) -> String {
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let is_symbol = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace() && !c.is_alphanumeric());
    let mut marked = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('*') {
        let (head, stars) = rest.split_at(start);
        let tail = stars.trim_start_matches('*');
        let stars = &stars[..stars.len() - tail.len()];
        let (before, after) = (head.chars().next_back(), tail.chars().next());
        let pair = stars.len() == 2 && before != Some('\\');
        marked.push_str(head);
        if pair && is_symbol(before) && is_word(after) {
            marked.push(MARK);
        }
        marked.push_str(stars);
        if pair && is_word(before) && is_symbol(after) {
            marked.push(MARK);
        }
        rest = tail;
    }
    marked + rest
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
