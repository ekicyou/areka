//! 追記の台本の頭の読み（append）— 前のトークの選択肢の待ちを引き継ぐかを、再生の前に決める材料。

use crate::compile::{end_reason_of, starts_with_append, written_choice_timeout};
use crate::contract::{AppendHead, TalkEndReason};
use crate::parallel::{ParallelRead, read_all};
use areka_parsers::sakura::{Instruction, parse};

/// 待ちを引き継ぐ追記の台本なら頭の中身を返す。追記でない台本と、`\-` で終わる追記の台本は `None`
/// （純粋・記録を出さない）。
///
/// `\c` は読まないので、台本の中で消える選択肢の ID も含む。再生が読み捨てる命令（区間の中の
/// `\-`・`\q`・待ち時間の指定など）は読まない。
pub fn read_append(script: &str) -> Option<AppendHead> {
    let instructions = parse(script);
    if !starts_with_append(instructions.iter()) {
        return None;
    }
    let mut head = AppendHead::default();
    let reads = read_all(instructions.iter(), false);
    for (instruction, read) in instructions.iter().zip(reads) {
        if let ParallelRead::Discard(_) = read {
            continue;
        }
        match end_reason_of(instruction) {
            Some(TalkEndReason::Quit) => return None,
            Some(_) => break,
            None => {}
        }
        if let Some(directive) = written_choice_timeout(instruction) {
            head.choice_timeout = Some(directive.value());
        }
        if let Instruction::Choice(choice) = instruction {
            head.choice_ids.push(choice.target.clone());
        }
    }
    Some(head)
}

#[cfg(test)]
#[path = "append_tests.rs"]
mod tests;
