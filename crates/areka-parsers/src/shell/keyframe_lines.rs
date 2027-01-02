//! キーフレームのブレスと、サーフェスのブレスの参照・名前の行の転記 — 見出し・行の番号・原文つきで並べる。
//!
//! 転記だけを行い、検証も記録もしない（失敗しない）。見出しの良し悪しと行の意味は下流が決める。

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use super::decode::{field_string, image_element_number, is_box_element_method};
use super::keyframe_options::{OptionWord, element_keyframe_spans, is_trigger, option_words};
use super::lexer::{BraceLines, heading_text, is_keyframe_name};

/// 記録で名指す行。`file` と `line` の組が、1 つのシェルの中の行の身元になる。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyframeRow {
    /// ブレスの見出し（64 字で切る）。
    pub heading: Arc<str>,
    /// 行が在った文面の番号（渡した順・0 始まり）。
    pub file: usize,
    /// その文面の中の行の番号（1 始まり）。
    pub line: usize,
    /// 行の原文（前後の空白だけを除く）。
    pub text: Arc<str>,
}

/// 見出しが `keyframe.` で始まる（英字の大小は問わない）か、`keyframe` だけのブレス 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeBrace {
    pub head: Arc<KeyframeRow>,
    pub rows: Vec<Arc<KeyframeRow>>,
}

/// キーフレームのオプションが在る、画像の element定義の行 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct ElementKeyframeRow {
    pub number: u32,
    /// このブレスの中の、同じ番号の画像の element定義の行の何行目か（0 始まり）。
    /// キーフレームのオプションが無い行と、描けない語の行も数える。
    pub nth: u32,
    pub method: String,
    /// 座標より後ろのオプション。`in_coordinates` が真の行では空のことがある。
    pub words: Vec<OptionWord>,
    /// 座標の欄に `--name`・`--keyframe`・`--transform-origin` のどれかが在る（`words` には入らない）。
    pub in_coordinates: bool,
    pub row: Arc<KeyframeRow>,
}

/// `animation*.name` か `animation*.keyframe` の行 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct AnimationKeyframeRow {
    pub animation: u32,
    pub kind: AnimationRowKind,
    pub row: Arc<KeyframeRow>,
}

/// アニメーションの行の中身。
#[derive(Clone, Debug, PartialEq)]
pub enum AnimationRowKind {
    /// 書かれていた名前（空もそのまま）。
    Name(String),
    /// 頭の `keyframe` は `--keyframe` に直してある。
    Keyframe(Vec<OptionWord>),
}

/// `surface*` か `surface.append*` のブレス 1 つの、キーフレームに関わる行（書いた順）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyframeBlock {
    pub elements: Vec<ElementKeyframeRow>,
    /// `keyframe,名前…` の行。頭の `keyframe` は `--keyframe` に直してある。
    pub own: Vec<(Vec<OptionWord>, Arc<KeyframeRow>)>,
    pub animations: Vec<AnimationKeyframeRow>,
}

impl KeyframeBlock {
    /// 同じブレスの `elements` から外した element の行 1 つを、転記からも除き、同じ番号の後の行の `nth` を詰める。
    ///
    /// `nth` は外す直前の位置。続けて外すときは、先に外した行を数えない。
    /// オプションが無くて転記に無い行を外したときも呼ぶ。
    pub fn drop_element(&mut self, number: u32, nth: u32) {
        self.elements
            .retain(|row| (row.number, row.nth) != (number, nth));
        for row in &mut self.elements {
            if row.number == number && row.nth > nth {
                row.nth -= 1;
            }
        }
    }
}

/// キーフレームに関わる行の転記（登場順）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyframeText {
    pub braces: Vec<KeyframeBrace>,
    /// 鍵は `Shell.surfaces` の位置。関わる行の無いブレスは載せない。
    pub surfaces: BTreeMap<usize, KeyframeBlock>,
    /// 鍵は `Shell.appends` の位置。
    pub appends: BTreeMap<usize, KeyframeBlock>,
    /// バルーンを置く element定義の行のうち、キーフレームのオプションが在る物。
    pub balloon_rows: Vec<Arc<KeyframeRow>>,
    /// 頭が `keyframe` か `animation<番号>.keyframe` と、英字の大小だけ違う行。
    pub miscased_rows: Vec<Arc<KeyframeRow>>,
}

/// 閉じたブレス 1 つがキーフレームのブレスなら転記する（`parse_all` が呼ぶ）。
pub(crate) fn keyframe_brace(
    header: &[String],
    lines: &BraceLines,
    file: usize,
) -> Option<KeyframeBrace> {
    let head = header.first()?;
    if !(is_keyframe_name(head) || head.eq_ignore_ascii_case("keyframe")) {
        return None;
    }
    let heading: Arc<str> = heading_text(header).into();
    Some(KeyframeBrace {
        head: keyframe_row(&heading, file, &lines.heading),
        rows: lines
            .body
            .iter()
            .map(|line| keyframe_row(&heading, file, line))
            .collect(),
    })
}

fn keyframe_row(
    heading: &Arc<str>,
    file: usize,
    &(line, text): &(usize, &str),
) -> Arc<KeyframeRow> {
    Arc::new(KeyframeRow {
        heading: heading.clone(),
        file,
        line,
        text: text.into(),
    })
}

/// `surface*` か `surface.append*` のブレス 1 つから、キーフレームに関わる行を転記する。
/// バルーンの行と、英字の大小だけが違う行は `text` の別の列へ積む（`parse_all` が呼ぶ）。
pub(crate) fn keyframe_block(
    header: &[String],
    body: &[Vec<String>],
    lines: &BraceLines,
    file: usize,
    text: &mut KeyframeText,
) -> KeyframeBlock {
    let heading: Arc<str> = heading_text(header).into();
    let mut block = KeyframeBlock::default();
    let mut counts: HashMap<u32, u32> = HashMap::new();
    for (fields, line) in body.iter().zip(&lines.body) {
        let row = || keyframe_row(&heading, file, line);
        if let Some(Ok(number)) = image_element_number(fields) {
            let count = counts.entry(number).or_default();
            let nth = *count;
            *count += 1;
            let words = element_words(fields);
            let in_coordinates = option_in_coordinates(fields);
            if in_coordinates || !words.is_empty() {
                block.elements.push(ElementKeyframeRow {
                    number,
                    nth,
                    method: field_string(fields, 1),
                    words,
                    in_coordinates,
                    row: row(),
                });
            }
            continue;
        }
        let key = fields.first().map_or("", String::as_str);
        if let Some(number) = key.strip_prefix("element") {
            // 番号の読めないバルーンの行は、置く側が既に記録する。
            if is_box_element_method(&field_string(fields, 1))
                && number.parse::<u32>().is_ok()
                && (option_in_coordinates(fields) || !element_words(fields).is_empty())
            {
                text.balloon_rows.push(row());
            }
        } else if key == KEYFRAME {
            block.own.push((keyframe_words(fields), row()));
        } else if key.eq_ignore_ascii_case(KEYFRAME) {
            text.miscased_rows.push(row());
        } else if let Some((number, suffix, lowercase)) = animation_key(key) {
            let (animation, kind) = match (number, suffix) {
                (Some(number), KEYFRAME) if lowercase => {
                    (number, AnimationRowKind::Keyframe(keyframe_words(fields)))
                }
                (Some(number), "name") if lowercase => (
                    number,
                    AnimationRowKind::Name(field_string(&split_again(&fields[1..]), 0)),
                ),
                _ => {
                    if suffix.eq_ignore_ascii_case(KEYFRAME) {
                        text.miscased_rows.push(row());
                    }
                    continue;
                }
            };
            block.animations.push(AnimationKeyframeRow {
                animation,
                kind,
                row: row(),
            });
        }
    }
    block
}

const KEYFRAME: &str = "keyframe";

/// `animation<番号>.<後ろ>` の番号と後ろと、`animation` が小文字で書かれているか。
/// 桁あふれの番号は、大文字を含む行だけ番号なしで返す（小文字の行は `decode_animations` が記録する）。
fn animation_key(key: &str) -> Option<(Option<u32>, &str, bool)> {
    const PREFIX: &str = "animation";
    let (head, suffix) = key.split_once('.')?;
    let (prefix, number) = head.split_at_checked(PREFIX.len())?;
    let lowercase = prefix == PREFIX;
    let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    let number = number.parse().ok();
    let known = number.is_some() || (digits && !lowercase);
    (known && prefix.eq_ignore_ascii_case(PREFIX)).then_some((number, suffix, lowercase))
}

/// 字句の段は `[ ]` の中のカンマで分けないので、element定義のオプションの読み手と同じ区切りに割り直す。
fn split_again(fields: &[String]) -> Vec<String> {
    fields.join(",").split(',').map(str::to_string).collect()
}

/// element定義の行の座標の 2 つの欄に、キーフレームのオプションの始まりが在るか。
fn option_in_coordinates(fields: &[String]) -> bool {
    fields.iter().skip(3).take(2).any(|field| is_trigger(field))
}

/// element定義の行の、キーフレームのオプションだけの並び。
fn element_words(fields: &[String]) -> Vec<OptionWord> {
    let options = split_again(fields.get(5..).unwrap_or_default());
    element_keyframe_spans(&options)
        .into_iter()
        .flat_map(|span| option_words(&options[span]))
        .collect()
}

/// 頭が `keyframe` の行を、`--keyframe` で始まるオプションの並びにする。
fn keyframe_words(fields: &[String]) -> Vec<OptionWord> {
    let mut options = split_again(fields);
    options[0] = format!("--{KEYFRAME}");
    option_words(&options)
}

#[cfg(test)]
#[path = "keyframe_lines_tests.rs"]
mod tests;
