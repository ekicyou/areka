//! element定義のオプションの並びから `--clipping`・`--alpha`・`--scaling` と使わない欄を読む。

use std::cmp::Ordering;
use std::ops::Range;

use super::keyframe_options::element_keyframe_spans;
use super::model::{ElementOptionFault, ElementOptions};

/// element定義の `--clipping` の 4 つの値（画像の座標・左上を含み右下を含まない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementClip {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

impl ElementClip {
    /// 幅か高さが 0 以下。
    pub fn is_empty(&self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }
}

impl ElementOptions {
    /// 使う `--clipping`（4 つそろった最後のもの）。無ければ `None`。
    pub fn clipping(&self) -> Option<ElementClip> {
        read_options(self.as_str()).clip
    }

    /// 使う `--alpha`（読めた最後のもの）。無ければ `None`。
    pub fn alpha(&self) -> Option<u8> {
        read_options(self.as_str()).alpha
    }

    /// 使う `--scaling` で、大きさ `original` の絵を描く大きさと、（左右, 上下）に裏返すか。
    /// 読める `--scaling` が無いか、辺が 0 の絵なら `None`。
    pub fn scaled_size(&self, original: (u32, u32)) -> Option<((u32, u32), (bool, bool))> {
        let (width, height) = original;
        if width == 0 || height == 0 {
            return None;
        }
        read_options(self.as_str())
            .scaling
            .map(|scaling| scaling.apply(original))
    }
}

const MAX_SIDE: u64 = 4096;

/// 横か縦の 1 つの値。
struct AxisScale {
    value: i64,
    percent: bool,
}

impl AxisScale {
    fn read(field: &str) -> Option<Self> {
        Some(Self {
            value: leading_integer(field)?,
            percent: field.ends_with('%'),
        })
    }

    fn side(&self, original: u64) -> u64 {
        let value = self.value.unsigned_abs();
        let side = if self.percent {
            original.saturating_mul(value) / 100
        } else {
            value
        };
        side.clamp(1, MAX_SIDE)
    }
}

/// 読めた `--scaling`。
enum Scaling {
    /// 横・縦（片方だけは 0 でもよい）。
    Axes(AxisScale, AxisScale),
    /// 基準辺（0 でない）。
    BaseSide {
        size: i64,
        long: bool,
        /// 基準の辺から見たサイズの大小がこれのときだけ効く。`None` はいつも効く。
        only_when: Option<Ordering>,
    },
}

impl Scaling {
    fn read(first: &str, second: &str) -> Option<Self> {
        let (long, only_when) = match second.to_ascii_lowercase().as_str() {
            "long" => (true, None),
            "short" => (false, None),
            "max" | "longmax" => (true, Some(Ordering::Less)),
            "min" | "longmin" => (true, Some(Ordering::Greater)),
            "shortmax" => (false, Some(Ordering::Less)),
            "shortmin" => (false, Some(Ordering::Greater)),
            _ => {
                let (x, y) = (AxisScale::read(first)?, AxisScale::read(second)?);
                return (x.value != 0 || y.value != 0).then_some(Self::Axes(x, y));
            }
        };
        let size = leading_integer(first).filter(|&size| size != 0 && !first.ends_with('%'))?;
        Some(Self::BaseSide {
            size,
            long,
            only_when,
        })
    }

    /// 辺が 0 でない `original` を描く大きさと、（左右, 上下）に裏返すか。
    fn apply(&self, original: (u32, u32)) -> ((u32, u32), (bool, bool)) {
        let (width, height) = (u64::from(original.0), u64::from(original.1));
        let by_width = |side: u64| (side, height * side / width);
        let by_height = |side: u64| (width * side / height, side);
        let (size, flip) = match self {
            Self::Axes(x, y) => {
                let size = if y.value == 0 {
                    by_width(x.side(width))
                } else if x.value == 0 {
                    by_height(y.side(height))
                } else {
                    (x.side(width), y.side(height))
                };
                (size, (x.value < 0, y.value < 0))
            }
            Self::BaseSide {
                size,
                long,
                only_when,
            } => {
                let side = size.unsigned_abs().clamp(1, MAX_SIDE);
                let width_is_base = (width >= height) == *long;
                let base = if width_is_base { width } else { height };
                let scaled = if only_when.is_some_and(|when| side.cmp(&base) != when) {
                    (width, height)
                } else if width_is_base {
                    by_width(side)
                } else {
                    by_height(side)
                };
                (scaled, (*size < 0, *size < 0))
            }
        };
        let limit = |side: u64| side.clamp(1, MAX_SIDE) as u32;
        ((limit(size.0), limit(size.1)), flip)
    }
}

pub(crate) struct OptionReading {
    pub(crate) clip: Option<ElementClip>,
    pub(crate) alpha: Option<u8>,
    scaling: Option<Scaling>,
    /// 崩れと、その崩れで名指す原文（`NotDrawn` は使わない欄、ほかはオプションの並び全体）。
    pub(crate) faults: Vec<(ElementOptionFault, String)>,
}

/// 頭の整数（符号を含む）。後ろの字は捨て、`i64` に収まらない数は端の値にする。
fn leading_integer(field: &str) -> Option<i64> {
    let digits = field.strip_prefix(['+', '-']).unwrap_or(field);
    let rest = digits.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == digits.len() {
        return None;
    }
    let number = &field[..field.len() - rest.len()];
    let edge = if field.starts_with('-') {
        i64::MIN
    } else {
        i64::MAX
    };
    Some(number.parse().unwrap_or(edge))
}

/// 前の勝ちの欄の印を外し、`span` の欄に付ける。
fn mark_winner(used: &mut [bool], winner: &mut Range<usize>, span: Range<usize>) {
    used[winner.clone()].fill(false);
    used[span.clone()].fill(true);
    *winner = span;
}

pub(crate) fn read_options(text: &str) -> OptionReading {
    let mut reading = OptionReading {
        clip: None,
        alpha: None,
        scaling: None,
        faults: Vec::new(),
    };
    if text.is_empty() {
        return reading;
    }
    let fields: Vec<&str> = text.split(',').collect();
    let is_name = |field: &str| field.starts_with("--");
    let mut used = vec![false; fields.len()];
    let values_from = |start: usize, count: usize| -> Vec<&str> {
        fields[start..]
            .iter()
            .take(count)
            .take_while(|value| !is_name(value))
            .copied()
            .collect()
    };
    let (mut alpha_at, mut scaling_at) = (0..0, 0..0);
    let (mut too_few, mut not_integer, mut complete) = (false, false, 0usize);
    let mut i = 0;
    while i < fields.len() {
        let name_at = i;
        i += 1;
        if fields[name_at].eq_ignore_ascii_case("--alpha") {
            let value = fields.get(i).filter(|value| !is_name(value));
            if let Some(alpha) = value
                .and_then(|value| leading_integer(value))
                .and_then(|number| u8::try_from(number).ok())
            {
                reading.alpha = Some(alpha);
                i += 1;
                mark_winner(&mut used, &mut alpha_at, name_at..i);
            }
            continue;
        }
        if fields[name_at].eq_ignore_ascii_case("--scaling") {
            if let [first, second] = values_from(i, 2)[..]
                && let Some(scaling) = Scaling::read(first, second)
            {
                reading.scaling = Some(scaling);
                i += 2;
                mark_winner(&mut used, &mut scaling_at, name_at..i);
            }
            continue;
        }
        if !fields[name_at].eq_ignore_ascii_case("--clipping") {
            continue;
        }
        let values = values_from(i, 4);
        i += values.len();
        used[name_at..i].fill(true);
        let [left, top, right, bottom] = values[..] else {
            too_few = true;
            continue;
        };
        let mut number = |value: &str| {
            value.parse::<i64>().unwrap_or_else(|_| {
                not_integer = true;
                0
            })
        };
        reading.clip = Some(ElementClip {
            left: number(left),
            top: number(top),
            right: number(right),
            bottom: number(bottom),
        });
        complete += 1;
    }
    for span in element_keyframe_spans(&fields) {
        used[span].fill(true);
    }

    let mut fault = |kind| reading.faults.push((kind, text.to_string()));
    if too_few {
        fault(ElementOptionFault::ClipTooFew);
    }
    if not_integer {
        fault(ElementOptionFault::ClipNotInteger);
    }
    if complete > 1 {
        fault(ElementOptionFault::ClipRepeated);
    }
    if reading.clip.is_some_and(|clip| clip.is_empty()) {
        fault(ElementOptionFault::ClipEmpty);
    }
    let unused: Vec<&str> = fields
        .iter()
        .zip(&used)
        .filter_map(|(field, used)| (!used).then_some(*field))
        .collect();
    if !unused.is_empty() {
        reading
            .faults
            .push((ElementOptionFault::NotDrawn, unused.join(",")));
    }
    reading
}
