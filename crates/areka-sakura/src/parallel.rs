//! パラレルの流れの読み分け: 印の見分けと、流れで当てるタグの表、読み捨ての記録。

use crate::contract::{Cue, TimeSpan};
use areka_parsers::sakura::{Instruction, RAISE_TAG_CARRIER};
use areka_talk::PARALLEL_COMMAND;

/// 台本の命令 1 つの読み分け。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParallelRead {
    /// 主のトークの命令（区間の外）。
    Main,
    /// パラレルの 1 本の先頭の印。
    Head,
    /// 区間を開く印。
    Open,
    /// 区間を閉じる印。
    Close,
    /// 流れの命令として当てる。
    Apply,
    /// 読み捨てる。
    Discard(ParallelFault),
}

/// 読み捨てる理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParallelFault {
    /// 流れで効かないタグ。
    Tag,
    /// 効かない位置の印（先頭以外の引数なしの印・パラレルの 1 本の中の区間の印）。
    MarkMisplaced,
    /// 区間の中の開く印。
    NestedOpen,
    /// 区間の外の閉じる印。
    StrayClose,
    /// 引数が `1` でも `0` でもない印。
    MarkArgument,
}

/// 流れで当てる `\!` の、名前と引数の頭（後ろの引数は見ない）。
const APPLIED_COMMANDS: &[&[&str]] = &[
    &["bind"],
    &["bind-noevent"],
    &["anim"],
    &["move"],
    &["moveasync"],
    &["sound"],
    &[RAISE_TAG_CARRIER],
    &["set", "alignmenttodesktop"],
    &["set", "alignmentondesktop"],
    &["set", "sticky-window"],
    &["reset", "sticky-window"],
    &["execute", "resetwindowpos"],
    &["set", "zorder"],
    &["reset", "zorder"],
    &["set", "windowstate"],
    &["set", "scaling"],
    &["set", "alpha"],
    &["play", "pos"],
    &["play", "zorder"],
    &["play", "scale"],
    &["play", "alpha"],
    &["play", "crop"],
    &["play", "sound", "fade"],
    &["play", "fastforward"],
    &["play", "fastmode", "1"],
    &["play", "fastmode", "0"],
];

/// `\![parallel…]` の綴りの種類。
enum Mark {
    Bare,
    Open,
    Close,
    Unreadable,
}

/// 台本の全部の命令の読み分け（命令と同じ長さ・純粋）。`\e` の後ろも答える。
///
/// `parallel_script` は、台本がパラレルの 1 本として始まったか。偽なら、添字 0 の引数なしの
/// 印も位置の誤りとして読み捨てる。
pub fn read_all<'a>(
    instructions: impl Iterator<Item = &'a Instruction>,
    parallel_script: bool,
) -> Vec<ParallelRead> {
    let mut in_section = false;
    instructions
        .enumerate()
        .map(|(index, instruction)| match mark_of(instruction) {
            Some(Mark::Bare) if parallel_script && index == 0 => ParallelRead::Head,
            Some(Mark::Bare) => ParallelRead::Discard(ParallelFault::MarkMisplaced),
            Some(Mark::Unreadable) => ParallelRead::Discard(ParallelFault::MarkArgument),
            Some(Mark::Open | Mark::Close) if parallel_script => {
                ParallelRead::Discard(ParallelFault::MarkMisplaced)
            }
            Some(Mark::Open) if in_section => ParallelRead::Discard(ParallelFault::NestedOpen),
            Some(Mark::Open) => {
                in_section = true;
                ParallelRead::Open
            }
            Some(Mark::Close) if in_section => {
                in_section = false;
                ParallelRead::Close
            }
            Some(Mark::Close) => ParallelRead::Discard(ParallelFault::StrayClose),
            None if parallel_script || in_section => read_in_flow(instruction),
            None => ParallelRead::Main,
        })
        .collect()
}

fn mark_of(instruction: &Instruction) -> Option<Mark> {
    let Instruction::GenericCommand { name, raw_args } = instruction else {
        return None;
    };
    if name != PARALLEL_COMMAND {
        return None;
    }
    Some(match raw_args.as_slice() {
        [] => Mark::Bare,
        [arg] if arg == "1" => Mark::Open,
        [arg] if arg == "0" => Mark::Close,
        _ => Mark::Unreadable,
    })
}

/// 流れの命令（印を除く）を当てるか読み捨てるか。
fn read_in_flow(instruction: &Instruction) -> ParallelRead {
    let applied = match instruction {
        Instruction::Wait(_)
        | Instruction::SpeakerScope { .. }
        | Instruction::Surface(_)
        | Instruction::End
        // 腕の無いタグは合図にならず、読み捨てなくても `raw_ignored` の警告が 1 件残る。
        | Instruction::Raw(_) => true,
        Instruction::GenericCommand { name, raw_args } => is_applied_command(name, raw_args),
        Instruction::Text(_)
        | Instruction::SystemVar(_)
        | Instruction::NewLine(_)
        | Instruction::Clear
        | Instruction::Cursor { .. }
        | Instruction::BalloonSurface(_)
        | Instruction::Font { .. }
        | Instruction::Choice(_)
        | Instruction::Anchor(_)
        | Instruction::AnchorEnd
        | Instruction::Quit
        | Instruction::CharCodeDropped { .. }
        | Instruction::Append
        | Instruction::NoChoiceTimeout => false,
    };
    if applied {
        ParallelRead::Apply
    } else {
        ParallelRead::Discard(ParallelFault::Tag)
    }
}

fn is_applied_command(name: &str, raw_args: &[String]) -> bool {
    APPLIED_COMMANDS.iter().any(|head| {
        head[0] == name
            && raw_args.len() >= head.len() - 1
            && head[1..]
                .iter()
                .zip(raw_args)
                .all(|(want, arg)| want == arg)
    })
}

/// 合図を積む表 1 つの、走査の途中の状態。
pub(crate) struct SheetProgress {
    pub(crate) offset: TimeSpan,
    pub(crate) scope: u32,
    pub(crate) cues: Vec<Cue>,
    /// `cues` のうちの区切りの数。
    pub(crate) barriers: usize,
}

impl SheetProgress {
    /// ここまでに積んだ、受け手へ配られる合図の数。
    pub(crate) fn delivered(&self) -> usize {
        self.cues.len() - self.barriers
    }
}

/// 読み捨てた命令 1 つを警告に残す。
pub(crate) fn warn_discarded(fault: ParallelFault, instruction: &Instruction) {
    let reason = match fault {
        ParallelFault::Tag => {
            tracing::warn!(
                event = "parallel_tag_discarded",
                tag = %tag_name(instruction),
                "[compile] パラレルの流れで効かないタグを読み捨てる"
            );
            return;
        }
        ParallelFault::MarkMisplaced => "misplaced",
        ParallelFault::NestedOpen => "nested_open",
        ParallelFault::StrayClose => "stray_close",
        ParallelFault::MarkArgument => "argument",
    };
    tracing::warn!(
        event = "parallel_mark_discarded",
        reason,
        "[compile] パラレルの印の書き誤りを読み捨てる"
    );
}

/// 記録に載せるタグの名前（字は `text`・`\!` は名前と第 1 引数）。
fn tag_name(instruction: &Instruction) -> String {
    let name = match instruction {
        Instruction::Text(_) => "text",
        Instruction::SystemVar(name) => return format!("%{name}"),
        // `\!` でない綴りの運び手（`\j` ほか）は、名前がそのままタグの綴りである。
        Instruction::GenericCommand { name, .. } if name.starts_with('\\') => name,
        Instruction::GenericCommand { name, raw_args } => {
            return match raw_args.first() {
                Some(first) => format!(r"\![{name},{first}]"),
                None => format!(r"\![{name}]"),
            };
        }
        Instruction::CharCodeDropped { raw, .. } | Instruction::Raw(raw) => {
            raw.split('[').next().unwrap_or_default()
        }
        Instruction::NewLine(_) => r"\n",
        Instruction::Clear => r"\c",
        Instruction::Cursor { .. } => r"\_l",
        Instruction::BalloonSurface(_) => r"\b",
        Instruction::Font { .. } => r"\f",
        Instruction::Choice(_) => r"\q",
        Instruction::Anchor(_) | Instruction::AnchorEnd => r"\_a",
        Instruction::Quit => r"\-",
        Instruction::Append => r"\C",
        Instruction::NoChoiceTimeout => r"\*",
        Instruction::Wait(_) => r"\_w",
        Instruction::SpeakerScope { .. } => r"\p",
        Instruction::Surface(_) => r"\s",
        Instruction::End => r"\e",
    };
    name.to_string()
}

#[cfg(test)]
#[path = "parallel_tests.rs"]
mod tests;
