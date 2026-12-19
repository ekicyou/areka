//! animation の option の行（`exclusive`・`background`・`shared-index`）の値と読み手。

use super::decode::pattern_target;
use super::model::SourceLine;
use super::pattern_word::split_targets;

/// animation の option の語の集合。既定は「option なし」。
#[derive(Clone, Debug, PartialEq, Default)]
pub struct AnimationOptions {
    pub exclusive: Option<Exclusive>,
    pub background: bool,
    pub shared_index: bool,
}

/// `exclusive` の相手の並びと、記録に添える行。
///
/// 等しさは `targets` だけで決める（新旧の書式で原文が違っても同じ値にするため）。
#[derive(Clone, Debug)]
pub struct Exclusive {
    /// 相手の ID の並び。`None` は並びなし。`Some` は空でない。
    pub targets: Option<Box<[u32]>>,
    /// 記録に添えるブレスの見出しと行の原文。
    pub line: SourceLine,
}

impl PartialEq for Exclusive {
    fn eq(&self, other: &Self) -> bool {
        self.targets == other.targets
    }
}

/// option の行のうち働かせなかった所の理由。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnimationOptionFault {
    UnknownWord(Box<str>),
    EmptyWord,
    UnclosedList,
    EmptyList,
    ListWithoutExclusive,
    UnreadableTarget(Box<str>),
    ExclusiveOnBind,
    ExtraFields,
}

pub(crate) struct OptionLine {
    pub(crate) options: AnimationOptions,
    pub(crate) faults: Vec<AnimationOptionFault>,
}

/// `fields[0]` は鍵（`animationN.option` か `Noption`）。2 つ目からを読む。記録は出さない。
pub(crate) fn read_option_line(fields: &[String], line: SourceLine) -> OptionLine {
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#animation_2a.option_2c_30aa_30d7_30b7_30e7_30f3:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#animation_2a.option_2cbackground:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#animation_2a.option_2cexclusive:1
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#animation_2a.option_2cshared-index:1
    let mut options = AnimationOptions::default();
    let mut faults = Vec::new();
    let mut has_exclusive = false;
    for word in fields.get(1).map_or("", String::as_str).split('+') {
        match word {
            "exclusive" => has_exclusive = true,
            "background" => options.background = true,
            "shared-index" => options.shared_index = true,
            "" => faults.push(AnimationOptionFault::EmptyWord),
            _ => faults.push(AnimationOptionFault::UnknownWord(word.into())),
        }
    }

    let mut targets = None;
    if fields.len() > 2 {
        let (list, next) = pattern_target(fields, 2);
        if !has_exclusive {
            faults.push(AnimationOptionFault::ListWithoutExclusive);
        } else if (list.starts_with('(') && !list.ends_with(')'))
            || (list.starts_with('[') && !list.ends_with(']'))
        {
            faults.push(AnimationOptionFault::UnclosedList);
            has_exclusive = false;
        } else {
            let mut ids = Vec::new();
            let elements: Vec<&str> = split_targets(&list).map(str::trim).collect();
            let blank = elements == [""];
            for element in elements.into_iter().filter(|_| !blank) {
                match element.parse::<u32>() {
                    Ok(id) if element.bytes().all(|b| b.is_ascii_digit()) => ids.push(id),
                    _ => faults.push(AnimationOptionFault::UnreadableTarget(element.into())),
                }
            }
            if ids.is_empty() {
                faults.push(AnimationOptionFault::EmptyList);
                has_exclusive = false;
            }
            targets = Some(ids.into_boxed_slice());
        }
        if next < fields.len() {
            faults.push(AnimationOptionFault::ExtraFields);
        }
    }
    if has_exclusive {
        options.exclusive = Some(Exclusive { targets, line });
    }
    OptionLine { options, faults }
}
