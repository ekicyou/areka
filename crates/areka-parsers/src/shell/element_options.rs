//! element定義のオプションの並びから `--clipping`・`--alpha` と使わない欄を読む。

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
}

pub(crate) struct OptionReading {
    pub(crate) clip: Option<ElementClip>,
    pub(crate) alpha: Option<u8>,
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

pub(crate) fn read_options(text: &str) -> OptionReading {
    let mut reading = OptionReading {
        clip: None,
        alpha: None,
        faults: Vec::new(),
    };
    if text.is_empty() {
        return reading;
    }
    let fields: Vec<&str> = text.split(',').collect();
    let is_name = |field: &str| field.starts_with("--");
    let mut used = vec![false; fields.len()];
    let mut alpha_at = 0..0;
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
                used[alpha_at].fill(false);
                alpha_at = name_at..i;
                used[alpha_at.clone()].fill(true);
            }
            continue;
        }
        if !fields[name_at].eq_ignore_ascii_case("--clipping") {
            continue;
        }
        let values: Vec<&str> = fields[i..]
            .iter()
            .take(4)
            .take_while(|value| !is_name(value))
            .copied()
            .collect();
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
