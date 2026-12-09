//! 字ごとの現れ方の列・台本の指示・フェードさせない入切・薄れている字の列。

use areka_sakura::contract::{ActorKey, CueCommand};

use super::{RevealSchedule, TextLayerState};
use crate::reveal_fade::{REVEAL_ARG, RevealMode, TEXT_COMMAND, parse_reveal};

/// 字ごとの現れ方（足された時点の台本の指示）の列と不透明の境目（`RevealSchedule` と同じ寿命）。
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct GlyphFades {
    /// 現れ方が変わった序数と値の並び（序数の昇順）。`None` は場所の既定に従う。
    runs: Vec<(usize, Option<RevealMode>)>,
    /// この序数より前の字は、現れた時点で不透明。
    opaque_until: usize,
}

impl GlyphFades {
    /// 序数 `start` から先の字の指示を積む（前と同じ値なら並びを伸ばさない）。
    fn push(&mut self, start: usize, directive: Option<RevealMode>) {
        if self.directive_at(start) != directive {
            self.runs.push((start, directive));
        }
    }

    fn directive_at(&self, ordinal: usize) -> Option<RevealMode> {
        let run = self.runs.partition_point(|&(start, _)| start <= ordinal);
        run.checked_sub(1).and_then(|i| self.runs[i].1)
    }
}

impl RevealSchedule {
    /// 字 `ordinal` の現れ方。台本の指示の無い字は `default`（その場所の既定）に従う。
    pub fn mode_of(&self, ordinal: usize, default: RevealMode) -> RevealMode {
        if ordinal < self.fades.opaque_until {
            return RevealMode::Instant;
        }
        self.fades.directive_at(ordinal).unwrap_or(default)
    }

    /// 足す字の時刻と同じ序数から、その字の指示を積む。
    pub(super) fn push_directive(&mut self, glyph_count: usize, directive: Option<RevealMode>) {
        if glyph_count > 0 {
            self.fades.push(self.times.len(), directive);
        }
    }
}

/// `\![text,reveal,…]` の合図か（名前と第 1 引数で選ぶ）。
pub(super) fn is_reveal_carrier(command: &CueCommand) -> bool {
    reveal_args(command).is_some()
}

fn reveal_args(command: &CueCommand) -> Option<Vec<&str>> {
    match command.as_command_carrier() {
        Some((TEXT_COMMAND, tokens)) if tokens.first() == Some(&REVEAL_ARG) => {
            Some(tokens[1..].to_vec())
        }
        _ => None,
    }
}

impl TextLayerState {
    /// 今から足す字に積む指示（フェードさせない入切が立っていればいきなり）。
    pub(super) fn glyph_directive(&self) -> Option<RevealMode> {
        if self.instant_section {
            Some(RevealMode::Instant)
        } else {
            self.reveal_override
        }
    }

    /// `\![text,reveal,…]` で台本の指示を替える。読めない引数は今の指示を保つ。
    pub(super) fn apply_reveal_tag(&mut self, actor: &ActorKey, command: &CueCommand) {
        let Some(args) = reveal_args(command) else {
            return;
        };
        match parse_reveal(&args) {
            Ok(mode) => {
                tracing::debug!(actor = %actor, ?mode, "台本の現れ方の指示を替える（以降に足す字へ効く）");
                self.reveal_override = Some(mode);
            }
            Err(reason) if !self.rehearsal => {
                tracing::warn!(
                    actor = %actor,
                    ?args,
                    ?reason,
                    "\\![text,reveal,…] の引数を読めないため、今の現れ方を保つ（受け付ける形: fade / fade,ミリ秒 / none）"
                );
            }
            Err(_) => {}
        }
    }

    /// 台本の先頭の戻し（台本の指示とフェードさせない入切）。
    pub(super) fn reset_reveal(&mut self) {
        self.reveal_override = None;
        self.instant_section = false;
    }
}
