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
use super::values::{KeyframeTarget, KeyframeValue, TargetFault, read_target, read_value};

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

    let mut easing = ease();
    if let Some(line) = last.get("easing") {
        let fault = if target == Ok(KeyframeTarget::Image) {
            Some(KeyframeFault::EasingUnused)
        } else {
            match read_easing(line.rest) {
                Ok(read) => {
                    easing = read;
                    None
                }
                Err(Unreadable) => Some(unreadable("ease")),
            }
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

    let read = target.and_then(|target| {
        let points = read_points(&target, points, &easing, faults);
        if points.is_empty() {
            let reason = UnusableReason::NoPoints;
            faults.push((heading.clone(), KeyframeFault::Unusable(reason)));
            return Err(reason);
        }
        Ok((target, points))
    });

    let mut shared = false;
    if let Some(line) = last.get("option") {
        let (text, extra) = line.field();
        let fault = if !text.eq_ignore_ascii_case("shared") {
            Some(KeyframeFault::UnreadableLine { fallback: None })
        } else if iteration_count != IterationCount::Infinite {
            Some(KeyframeFault::SharedNotInfinite)
        } else {
            shared = true;
            extra.then_some(KeyframeFault::ExtraFields)
        };
        faults.extend(fault.map(|fault| (line.row.clone(), fault)));
    }

    let (target, points) = read?;
    Ok(KeyframeDef {
        shell,
        name,
        target,
        composition,
        time,
        rate,
        delay,
        iteration_count,
        iteration_delay,
        fill_mode,
        shared,
        points,
    })
}

/// 読めた点 1 つ。
struct RawPoint<'a> {
    row: &'a Arc<KeyframeRow>,
    offset: f64,
    value: KeyframeValue,
    easing: Option<&'a str>,
}

/// `frame` の行を、時刻の順の点にする。使える点が無ければ空。`easing` は点に形が無い区間の形。
fn read_points(
    target: &KeyframeTarget,
    lines: Vec<Line>,
    easing: &CssEasing,
    faults: &mut Vec<RowFault>,
) -> Vec<KeyframePoint> {
    let mut raw = Vec::new();
    for line in lines {
        match read_point(target, &line) {
            Ok(point) => raw.push(point),
            Err(Unreadable) => faults.push((line.row.clone(), KeyframeFault::PointUnreadable)),
        }
    }
    raw.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    raw.dedup_by(|later, kept| {
        let same = later.offset == kept.offset;
        if same {
            faults.push((kept.row.clone(), KeyframeFault::PointRepeated));
            std::mem::swap(later, kept);
        }
        same
    });
    let (Some(first), Some(last)) = (raw.first(), raw.last()) else {
        return Vec::new();
    };

    let segment = (*target != KeyframeTarget::Image).then_some(easing);
    let start = (first.offset > 0.0).then(|| KeyframePoint {
        offset: 0.0,
        value: KeyframeValue::Default,
        easing: segment.cloned(),
    });
    let end = (last.offset < 1.0).then_some(KeyframePoint {
        offset: 1.0,
        value: KeyframeValue::Default,
        easing: None,
    });
    let written = raw.into_iter().map(|point| {
        let segment = segment.filter(|_| point.offset < 1.0);
        let easing = segment.map(|line| match point.easing.map(read_easing) {
            None => line.clone(),
            Some(Ok(easing)) => easing,
            Some(Err(Unreadable)) => {
                faults.push((point.row.clone(), KeyframeFault::PointEasingUnreadable));
                ease()
            }
        });
        KeyframePoint {
            offset: point.offset,
            value: point.value,
            easing,
        }
    });
    start.into_iter().chain(written).chain(end).collect()
}

fn read_point<'a>(target: &KeyframeTarget, line: &Line<'a>) -> Result<RawPoint<'a>, Unreadable> {
    let (offset, rest) = line.rest.split_once(',').ok_or(Unreadable)?;
    let number = read_number(offset.trim_end())?;
    // −0 を 0 に直す。
    let offset = number.value(-2)? + 0.0;
    if number.unit != "%" || !(0.0..=1.0).contains(&offset) {
        return Err(Unreadable);
    }
    let (value, easing) = match rest.split_once(',') {
        Some((value, easing)) if *target != KeyframeTarget::Image => (value, Some(easing.trim())),
        _ => (rest, None),
    };
    Ok(RawPoint {
        row: line.row,
        offset,
        value: read_value(target, value.trim())?,
        easing,
    })
}

fn ease() -> CssEasing {
    read_easing("ease").expect("`ease` は CSS の形の名前")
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
