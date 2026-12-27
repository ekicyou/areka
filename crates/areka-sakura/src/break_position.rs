//! 中断位置（止めた台本の先頭から、最後に達した字かタグの終わりまで）の計算。

use std::collections::BTreeMap;

use areka_parsers::sakura::{Instruction, MARKER_COMMAND, Read, text_char_ends};
use dola::{TimeDelta, TimeSpan};

use crate::cluster::{cluster_count, clusters};
use crate::reveal::chunk_reveal_offsets;
use crate::timed::timed_directive_of;

/// 命令 1 つに「達した」と言える条件。何も起きない命令には作らない。
#[derive(Debug)]
pub(crate) struct ReachMark {
    /// 命令の番号（`parse_noted` の列の添字）。
    pub(crate) read: usize,
    /// 済んでいるはずの項目の数。
    pub(crate) items: usize,
    /// 命令が始まる台本の時刻。
    pub(crate) start: TimeSpan,
    /// 命令が使う長さ。
    pub(crate) duration: TimeSpan,
    /// 命令の字が出る話者（話者の切り替えなら替わった後）。
    pub(crate) scope: u32,
    /// `%名前` が置き換わった字の数（ほかは 0）。
    pub(crate) word_glyphs: usize,
}

/// 1 つのトークの中断位置を計算する材料。
pub(crate) struct BreakTrail {
    script: String,
    reads: Vec<Read>,
    marks: Vec<ReachMark>,
    items: usize,
}

impl BreakTrail {
    /// `reads` は `script` の `parse_noted`、`items` は合図の表の項目の総数（区切りを含む）。
    pub(crate) fn new(
        script: String,
        reads: Vec<Read>,
        marks: Vec<ReachMark>,
        items: usize,
    ) -> Self {
        Self {
            script,
            reads,
            marks,
            items,
        }
    }

    /// 台本の全文。
    pub(crate) fn script(&self) -> &str {
        &self.script
    }

    /// 中断位置を UTF-16 の単位の数で返す。
    ///
    /// `unfinished` は済んでいない項目の数、`elapsed` は台本の時刻（最後の刻み − 今の起点）。
    pub(crate) fn position(&self, unfinished: usize, elapsed: TimeDelta) -> usize {
        let end = self.byte_position(unfinished, elapsed);
        self.script[..end].encode_utf16().count()
    }

    fn byte_position(&self, unfinished: usize, elapsed: TimeDelta) -> usize {
        let done = self.items.saturating_sub(unfinished);
        let reached = self.marks.partition_point(|mark| {
            mark.items < done || (mark.items == done && TimeDelta::from(mark.start) <= elapsed)
        });
        let Some((mark, before)) = self.marks[..reached].split_last() else {
            return 0;
        };
        let read = &self.reads[mark.read];
        let glyphs = self.glyphs_of(mark);
        if glyphs == 0 || mark.items < done {
            return read.span.end;
        }
        let since_start = elapsed - TimeDelta::from(mark.start);
        let shown = chunk_reveal_offsets(self.prev_glyph(before, mark), mark.duration, glyphs)
            .take_while(|offset| TimeDelta::from(*offset) <= since_start)
            .count();
        if shown == 0 {
            return before
                .last()
                .map_or(0, |prev| self.reads[prev.read].span.end);
        }
        let Instruction::Text(text) = &read.instruction else {
            return read.span.end;
        };
        let scalars: usize = clusters(text).take(shown).map(|c| c.chars().count()).sum();
        text_char_ends(&self.script[read.span.clone()])
            .get(scalars - 1)
            .map_or(read.span.end, |end| read.span.start + end)
    }

    /// `mark` と同じ話者の、前の字の現れる時刻 − `mark` の始まり。
    fn prev_glyph(&self, before: &[ReachMark], mark: &ReachMark) -> Option<TimeDelta> {
        let mut last: BTreeMap<u32, TimeDelta> = BTreeMap::new();
        for earlier in before {
            match &self.reads[earlier.read].instruction {
                Instruction::Clear => {
                    last.remove(&earlier.scope);
                }
                Instruction::GenericCommand { name, raw_args }
                    if timed_directive_of(name, raw_args)
                        .is_some_and(|timed| timed.holds_for_release()) =>
                {
                    last.clear();
                }
                _ => {
                    let start = TimeDelta::from(earlier.start);
                    let prev = last.get(&earlier.scope).map(|at| *at - start);
                    if let Some(offset) =
                        chunk_reveal_offsets(prev, earlier.duration, self.glyphs_of(earlier)).last()
                    {
                        last.insert(earlier.scope, start + TimeDelta::from(offset));
                    }
                }
            }
        }
        last.get(&mark.scope)
            .map(|at| *at - TimeDelta::from(mark.start))
    }

    /// 命令が出す字の数。種類を全部並べ、字を出す命令が増えたら組み立てを止める。
    fn glyphs_of(&self, mark: &ReachMark) -> usize {
        match &self.reads[mark.read].instruction {
            Instruction::Text(text) => cluster_count(text),
            Instruction::Choice(choice) => cluster_count(&choice.disp),
            Instruction::SystemVar(_) => mark.word_glyphs,
            Instruction::GenericCommand { name, .. } => usize::from(name == MARKER_COMMAND),
            Instruction::SpeakerScope { .. }
            | Instruction::Surface(_)
            | Instruction::BalloonSurface(_)
            | Instruction::Wait(_)
            | Instruction::NewLine(_)
            | Instruction::Cursor { .. }
            | Instruction::End
            | Instruction::Clear
            | Instruction::Append
            | Instruction::NoChoiceTimeout
            | Instruction::Quit
            | Instruction::Font { .. }
            | Instruction::Anchor(_)
            | Instruction::AnchorEnd
            | Instruction::Raw(_)
            | Instruction::CharCodeDropped { .. } => 0,
        }
    }
}

#[cfg(test)]
#[path = "break_position_tests.rs"]
mod tests;
