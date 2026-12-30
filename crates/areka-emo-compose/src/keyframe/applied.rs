//! サーフェスが参照するキーフレームの行を 1 行ずつ読む。

use std::sync::Arc;

use areka_parsers::shell::OptionWord;

use super::definition::KeyframeDef;
use super::issue::{KeyframeFault, names_in_record};
use super::play::{PlayOptions, read_play_options, read_transform_origin};
use super::table::{KeyframeBody, KeyframeTable};
use super::values::Length;

/// シェル 1 つの参照を定義に解くときに、見てよい名前の数の合計。
const MAX_EXPANDED_NAMES: usize = 1 << 18;

/// シェル全部で見た名前の数。`MAX_EXPANDED_NAMES` を、それぞれの上限にする。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ExpandedNames {
    /// 使った行の分。
    accepted: usize,
    /// 断った行を断るまでの分。上限に届いたら、合成を参照する行を開かずに断る。
    refused: usize,
}

/// 参照 1 つ分。`option,shared` の定義では `options` は必ず空。
#[derive(Clone, Debug, PartialEq)]
pub struct AppliedKeyframe {
    def: Arc<KeyframeDef>,
    options: PlayOptions,
}

impl AppliedKeyframe {
    /// `def.shared` なら `options` を捨てる。
    pub fn new(def: Arc<KeyframeDef>, options: &PlayOptions) -> Self {
        let options = if def.shared {
            PlayOptions::default()
        } else {
            options.clone()
        };
        Self { def, options }
    }

    /// 当てる定義。
    pub fn def(&self) -> &Arc<KeyframeDef> {
        &self.def
    }

    /// 当てる側に書かれた再生のオプション。
    pub fn options(&self) -> &PlayOptions {
        &self.options
    }
}

/// 参照の行 1 つの中身。
#[derive(Debug, Default, PartialEq)]
struct ReadRow {
    /// 固有名。element の行だけが持つ。
    name: Option<Arc<str>>,
    /// 全部の組を書いた順につないだ物。違う組の同じ定義は、まだ 1 つにしていない。
    applied: Vec<AppliedKeyframe>,
    transform_origin: Option<[Length; 2]>,
}

/// 参照の行 1 つを読む。間違いは、行を付けずに理由だけを返す。
///
/// `takes_name` は `--name` を受ける element の行か。`expanded` は、
/// 今までに読んだ全部の行で見た名前の数。
fn read_row(
    words: &[OptionWord],
    takes_name: bool,
    table: &KeyframeTable,
    expanded: &mut ExpandedNames,
) -> (ReadRow, Vec<KeyframeFault>) {
    let mut row = ReadRow::default();
    let mut faults = Vec::new();
    let mut extra = false;
    let mut in_group = false;
    for (at, word) in words.iter().enumerate() {
        let written = || word.name.clone();
        let repeated = || {
            let mut later = words[at + 1..].iter();
            later.any(|later| later.name.eq_ignore_ascii_case(&word.name))
        };
        match word.name.to_ascii_lowercase().as_str() {
            "--keyframe" => in_group = true,
            "--name" if takes_name => {
                if repeated() {
                    faults.push(KeyframeFault::RepeatedOption(written()));
                    continue;
                }
                match word.values.first().map_or("", String::as_str) {
                    "" => faults.push(KeyframeFault::EmptyElementName),
                    "balloon" => faults.push(KeyframeFault::ReservedName),
                    name => {
                        row.name = Some(name.into());
                        extra |= word.values.len() > 1;
                    }
                }
            }
            "--transform-origin" => {
                if repeated() {
                    faults.push(KeyframeFault::RepeatedOption(written()));
                    continue;
                }
                match read_transform_origin(&word.values) {
                    Err(_) => faults.push(KeyframeFault::OptionUnreadable(written())),
                    Ok(origin) => {
                        row.transform_origin = Some(origin);
                        extra |= word.values.len() > 2;
                    }
                }
            }
            "--time" | "--rate" | "--delay" | "--iteration-count" | "--iteration-delay"
            | "--fill-mode" => {
                if !in_group {
                    faults.push(KeyframeFault::OptionBeforeKeyframe(written()));
                }
            }
            "--easing" | "--composition" | "--option" | "--target" => {
                faults.push(KeyframeFault::OptionNotOverridable(written()));
            }
            _ => faults.push(KeyframeFault::UnknownOption(written())),
        }
    }

    let is_keyframe = |word: &OptionWord| word.name.eq_ignore_ascii_case("--keyframe");
    let (mut empty_field, mut nameless) = (false, false);
    let mut groups = Vec::new();
    for group in words.chunk_by(|_, next| !is_keyframe(next)) {
        if !is_keyframe(&group[0]) {
            continue;
        }
        let mut names = group[0].values.clone();
        names.retain(|name| !name.is_empty());
        empty_field |= names.len() < group[0].values.len();
        if names.is_empty() {
            nameless = true;
            continue;
        }
        let (options, found) = read_play_options(group);
        for fault in found {
            match fault {
                KeyframeFault::ExtraFields => extra = true,
                fault => faults.push(fault),
            }
        }
        groups.push((names, options));
    }
    faults.extend(empty_field.then_some(KeyframeFault::EmptyNameField));
    faults.extend(nameless.then_some(KeyframeFault::NamelessKeyframe));
    faults.extend(extra.then_some(KeyframeFault::ExtraFields));
    match expand_groups(&groups, table, expanded) {
        Some((applied, found)) => {
            row.applied = applied;
            faults.extend(found);
        }
        None => faults.push(KeyframeFault::TooManyApplied),
    }
    (row, faults)
}

/// 組の名前を定義に解く。`None` は上限のために断った行。
fn expand_groups(
    groups: &[(Vec<String>, PlayOptions)],
    table: &KeyframeTable,
    expanded: &mut ExpandedNames,
) -> Option<(Vec<AppliedKeyframe>, Vec<KeyframeFault>)> {
    let is_composite = |name: &String| {
        let entry = table.get(name);
        entry.is_some_and(|entry| matches!(entry.body, KeyframeBody::Composite(_)))
    };
    if expanded.refused >= MAX_EXPANDED_NAMES
        && groups.iter().flat_map(|(names, _)| names).any(is_composite)
    {
        return None;
    }
    let mut used = expanded.accepted;
    let mut applied = Vec::new();
    let (mut missing, mut unusable, mut repeated) = (Vec::new(), Vec::new(), Vec::new());
    let mut shared = Vec::new();
    for (names, options) in groups {
        let (found, seen) = match table.expand_within(names, MAX_EXPANDED_NAMES - used) {
            Ok(found) => found,
            Err(seen) => {
                expanded.refused += used - expanded.accepted + seen;
                return None;
            }
        };
        used += seen;
        missing.extend(found.missing);
        unusable.extend(found.unusable);
        repeated.extend(found.repeated);
        if *options != PlayOptions::default() {
            let names = found.defs.iter().filter(|def| def.shared);
            shared.extend(names.map(|def| def.name.clone()));
        }
        let defs = found.defs.into_iter();
        applied.extend(defs.map(|def| AppliedKeyframe::new(def, options)));
    }
    expanded.accepted = used;
    let faults = [
        (
            names_in_record(&missing),
            KeyframeFault::MissingName as fn(_) -> _,
        ),
        (names_in_record(&unusable), KeyframeFault::UnusableName),
        (names_in_record(&repeated), KeyframeFault::AppliedTwice),
        (names_in_record(&shared), KeyframeFault::SharedPlayOptions),
    ]
    .into_iter()
    .filter(|(names, _)| !names.is_empty())
    .map(|(names, fault)| fault(names))
    .collect();
    Some((applied, faults))
}

#[cfg(test)]
#[path = "applied_tests.rs"]
mod tests;
