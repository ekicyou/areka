//! ブレス 1 つを、キーフレームの定義・合成・使えない定義のどれかにする。

use std::collections::BTreeMap;
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::shell::{KeyframeBrace, KeyframeRow};
use dola::runtime::{FillMode, IterationCount, IterationDelay};
use dola::{CssEasing, TimeDelta, TimeScale, TimeSpan};

use super::issue::{KeyframeFault, UnusableReason};
use super::number::{
    Unreadable, read_delay, read_easing, read_fill_mode, read_iteration_count,
    read_iteration_delay, read_number, read_rate, read_time,
};
use super::values::{KeyframeTarget, KeyframeValue, TargetFault, read_target};

/// 今の値への重ね方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Composition {
    Add,
    Replace,
}

/// 定義の点 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframePoint {
    /// 0〜1。
    pub offset: f64,
    pub value: KeyframeValue,
    /// この点から次の点までの形。`None` は形を使わない点（`100%` の点と `image`）。
    pub easing: Option<CssEasing>,
}

/// 合成でないキーフレームの定義 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeDef {
    /// 定義を書いたシェル（0 は自前）。最初から使える定義は `None`。
    pub shell: Option<SetId>,
    /// 定義の身元は `shell` と `name` の組。
    pub name: Arc<str>,
    pub target: KeyframeTarget,
    pub composition: Composition,
    pub time: TimeSpan,
    pub rate: TimeScale,
    pub delay: TimeDelta,
    pub iteration_count: IterationCount,
    pub iteration_delay: IterationDelay,
    pub fill_mode: FillMode,
    pub shared: bool,
    /// 時刻の昇順。最初は 0、最後は 1。同じ時刻は無い。
    pub points: Vec<KeyframePoint>,
}

/// ブレス 1 つの中身。
#[derive(Debug, PartialEq)]
pub(super) enum BraceBody {
    Motion(KeyframeDef),
    /// `keyframe` の行ごとの名前（書いた順）。
    Composite(Vec<(Arc<KeyframeRow>, Vec<String>)>),
    Unusable(UnusableReason),
}

/// 間違いと、その行。
pub(super) type RowFault = (Arc<KeyframeRow>, KeyframeFault);

/// 行を頭で分けた残り。
struct Line<'a> {
    row: &'a Arc<KeyframeRow>,
    /// 最初のカンマから後ろ。
    rest: &'a str,
}

impl<'a> Line<'a> {
    /// 1 つ目の欄と、余った欄が在るか。
    fn field(&self) -> (&'a str, bool) {
        match self.rest.split_once(',') {
            Some((first, _)) => (first.trim_end(), true),
            None => (self.rest, false),
        }
    }
}

/// 頭（小文字にした物）と残り。
fn split_row(row: &Arc<KeyframeRow>) -> (String, Line<'_>) {
    let (head, rest) = row.text.split_once(',').unwrap_or((&row.text, ""));
    let rest = rest.trim();
    (head.trim().to_ascii_lowercase(), Line { row, rest })
}

/// ブレス 1 つを読む。`name` は見出しから取った定義の名前。
pub(super) fn read_brace(
    shell: Option<SetId>,
    name: Arc<str>,
    brace: &KeyframeBrace,
) -> (BraceBody, Vec<RowFault>) {
    let mut faults = Vec::new();
    let lines: Vec<_> = brace.rows.iter().map(split_row).collect();
    let body = if lines.iter().any(|(head, _)| head == "keyframe") {
        BraceBody::Composite(read_composite(lines, &mut faults))
    } else {
        match read_motion(shell, name, &brace.head, lines, &mut faults) {
            Ok(def) => BraceBody::Motion(def),
            Err(reason) => BraceBody::Unusable(reason),
        }
    };
    (body, faults)
}

fn read_composite(
    lines: Vec<(String, Line)>,
    faults: &mut Vec<RowFault>,
) -> Vec<(Arc<KeyframeRow>, Vec<String>)> {
    let mut composite = Vec::new();
    for (head, Line { row, rest }) in lines {
        if head != "keyframe" {
            faults.push((row.clone(), KeyframeFault::LineInComposite));
            continue;
        }
        let fields = rest.split(',').map(str::trim);
        if fields.clone().any(str::is_empty) {
            faults.push((row.clone(), KeyframeFault::EmptyNameField));
        }
        let names = fields
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect();
        composite.push((row.clone(), names));
    }
    composite
}

fn read_motion(
    shell: Option<SetId>,
    name: Arc<str>,
    heading: &Arc<KeyframeRow>,
    lines: Vec<(String, Line)>,
    faults: &mut Vec<RowFault>,
) -> Result<KeyframeDef, UnusableReason> {
    let mut points = Vec::new();
    let mut offset_paths = Vec::new();
    let mut last = BTreeMap::new();
    for (head, line) in lines {
        match head.as_str() {
            "frame" => points.push(line),
            "offset-path" => offset_paths.push(line),
            "target" | "composition" | "time" | "rate" | "delay" | "iteration-count"
            | "iteration-delay" | "fill-mode" | "easing" | "option" => {
                if let Some(earlier) = last.insert(head, line) {
                    faults.push((earlier.row.clone(), KeyframeFault::RepeatedLine));
                }
            }
            _ => {
                let fault = match read_number(&head) {
                    Ok(number) if number.unit == "%" => KeyframeFault::PointWithoutHead,
                    _ => KeyframeFault::UnknownLine,
                };
                faults.push((line.row.clone(), fault));
            }
        }
    }

    let target = match last.get("target") {
        None => Err(UnusableReason::NoTarget),
        Some(line) => {
            let fields: Vec<_> = line.rest.split(',').map(str::trim).collect();
            match read_target(&fields) {
                Ok((target, extra)) => {
                    if extra {
                        faults.push((line.row.clone(), KeyframeFault::ExtraFields));
                    }
                    Ok(target)
                }
                Err(TargetFault::NotYetUsable) => Err(UnusableReason::NotYetUsable),
                Err(TargetFault::Unknown) => Err(UnusableReason::UnknownTarget),
            }
        }
    };
    if let Err(reason) = target {
        faults.push((heading.clone(), KeyframeFault::Unusable(reason)));
        if reason == UnusableReason::NotYetUsable {
            return Err(reason);
        }
    }
    for line in offset_paths {
        faults.push((line.row.clone(), KeyframeFault::UnknownLine));
    }

    if !last.contains_key("time") {
        faults.push((heading.clone(), KeyframeFault::TimeMissing));
    }
    let time = read_line(&last, "time", read_time, (TimeSpan::ZERO, "0"), faults);
    let rate = read_line(&last, "rate", read_rate, (TimeScale::ONE, "100%"), faults);
    let delay = read_line(&last, "delay", read_delay, (TimeDelta::ZERO, "0"), faults);
    let iteration_count = read_line(
        &last,
        "iteration-count",
        read_iteration_count,
        (IterationCount::default(), "1"),
        faults,
    );
    let iteration_delay = read_line(
        &last,
        "iteration-delay",
        read_iteration_delay,
        (IterationDelay::None, "0"),
        faults,
    );
    let fill_mode = read_line(
        &last,
        "fill-mode",
        read_fill_mode,
        (FillMode::None, "none"),
        faults,
    );

    if let Some(line) = last.get("easing") {
        let fault = if target == Ok(KeyframeTarget::Image) {
            Some(KeyframeFault::EasingUnused)
        } else {
            read_easing(line.rest).err().map(|_| unreadable("ease"))
        };
        faults.extend(fault.map(|fault| (line.row.clone(), fault)));
    }

    let replaces = matches!(target, Ok(KeyframeTarget::Image | KeyframeTarget::Clipping));
    let composition = match last.get("composition") {
        Some(line) if replaces && read_composition(line.field().0) == Ok(Composition::Add) => {
            faults.push((line.row.clone(), KeyframeFault::CompositionUnused));
            Composition::Replace
        }
        _ => {
            let default = if replaces {
                (Composition::Replace, "replace")
            } else {
                (Composition::Add, "add")
            };
            read_line(&last, "composition", read_composition, default, faults)
        }
    };

    Ok(KeyframeDef {
        shell,
        name,
        target: target?,
        composition,
        time,
        rate,
        delay,
        iteration_count,
        iteration_delay,
        fill_mode,
        shared: false,
        points: Vec::new(),
    })
}

/// 欄 1 つの行を読む。`default` は「書かないとき」の値と、その綴り。
fn read_line<T>(
    lines: &BTreeMap<String, Line>,
    head: &str,
    read: impl Fn(&str) -> Result<T, Unreadable>,
    default: (T, &'static str),
    faults: &mut Vec<RowFault>,
) -> T {
    let Some(line) = lines.get(head) else {
        return default.0;
    };
    let (text, extra) = line.field();
    let (value, fault) = match read(text) {
        Ok(value) => (value, extra.then_some(KeyframeFault::ExtraFields)),
        Err(Unreadable) => (default.0, Some(unreadable(default.1))),
    };
    faults.extend(fault.map(|fault| (line.row.clone(), fault)));
    value
}

fn unreadable(fallback: &'static str) -> KeyframeFault {
    KeyframeFault::UnreadableLine {
        fallback: Some(fallback),
    }
}

fn read_composition(text: &str) -> Result<Composition, Unreadable> {
    match text.to_ascii_lowercase().as_str() {
        "add" => Ok(Composition::Add),
        "replace" => Ok(Composition::Replace),
        _ => Err(Unreadable),
    }
}

#[cfg(test)]
#[path = "definition_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "definition_unusable_tests.rs"]
mod unusable_tests;
