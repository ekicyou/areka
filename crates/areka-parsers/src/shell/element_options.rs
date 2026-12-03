//! element定義のオプションの並びから `--clipping` と使わない欄を読む。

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
}

pub(crate) struct OptionReading {
    pub(crate) clip: Option<ElementClip>,
    /// 崩れと、その崩れで名指す原文（`NotDrawn` は使わない欄、ほかはオプションの並び全体）。
    pub(crate) faults: Vec<(ElementOptionFault, String)>,
}

pub(crate) fn read_options(text: &str) -> OptionReading {
    let mut reading = OptionReading {
        clip: None,
        faults: Vec::new(),
    };
    if text.is_empty() {
        return reading;
    }
    let fields: Vec<&str> = text.split(',').collect();
    let is_name = |field: &str| field.starts_with("--");
    let mut unused = Vec::new();
    let (mut too_few, mut not_integer, mut complete) = (false, false, 0usize);
    let mut i = 0;
    while i < fields.len() {
        let field = fields[i];
        if !field.eq_ignore_ascii_case("--clipping") {
            unused.push(field);
            i += 1;
            continue;
        }
        let values: Vec<&str> = fields[i + 1..]
            .iter()
            .take(4)
            .take_while(|value| !is_name(value))
            .copied()
            .collect();
        i += 1 + values.len();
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
    if !unused.is_empty() {
        reading
            .faults
            .push((ElementOptionFault::NotDrawn, unused.join(",")));
    }
    reading
}
