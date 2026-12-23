//! 字ごとの現れ方の列・台本の指示・フェードさせない入切・途中の字の列。

use std::ops::Range;

use areka_sakura::contract::{ActorKey, CueCommand, TimePoint, TimeSpan};

use super::{RevealSchedule, TextLayerState};
use crate::reveal_fade::{REVEAL_ARG, RevealMode, TEXT_COMMAND, fade_opacity, parse_reveal};
use crate::reveal_motion::Motion;

/// 字ごとの現れ方（足された時点の台本の指示）の列と不透明の境目（`RevealSchedule` と同じ寿命）。
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct GlyphFades {
    /// 現れ方が変わった序数と値の並び（序数の昇順）。`None` は場所の既定に従う。
    runs: Vec<(usize, Option<RevealMode>)>,
    /// この序数より前の字は、現れた時点で不透明。
    pub(super) opaque_until: usize,
}

/// フェードか動きの途中の字 1 つ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadingGlyph {
    /// グリフ序数。
    pub ordinal: usize,
    /// 不透明度（フェードが無いか終わっていれば 1）。
    pub opacity: f32,
    /// 動き（無いか終わっていれば `None`）。
    pub motion: Option<Motion>,
    /// 現れてからの経過。
    pub elapsed: TimeSpan,
}

impl GlyphFades {
    /// 序数 `start` から先の字の指示を積む（前と同じ値なら並びを伸ばさない）。
    fn push(&mut self, start: usize, directive: Option<RevealMode>) {
        if self.directive_at(start) != directive {
            self.runs.push((start, directive));
        }
    }

    /// 序数 `keep` から先の字の指示を捨てる。
    pub(super) fn truncate(&mut self, keep: usize) {
        self.runs.retain(|&(start, _)| start < keep);
        self.opaque_until = self.opaque_until.min(keep);
    }

    pub(super) fn directive_at(&self, ordinal: usize) -> Option<RevealMode> {
        let run = self.runs.partition_point(|&(start, _)| start <= ordinal);
        run.checked_sub(1).and_then(|i| self.runs[i].1)
    }
}

impl RevealSchedule {
    /// 字 `ordinal` の現れ方。台本の指示の無い字は `default`（その場所の既定）に従う。
    pub(crate) fn mode_of(&self, ordinal: usize, default: RevealMode) -> RevealMode {
        if ordinal < self.fades.opaque_until {
            return RevealMode::default();
        }
        self.fades.directive_at(ordinal).unwrap_or(default)
    }

    /// 途中の字（経過がフェードか動きの長さより短い字）を序数の昇順で返す。`default` はその場所の既定。
    pub fn fading(
        &self,
        frame_now: TimePoint,
        default: RevealMode,
    ) -> impl Iterator<Item = FadingGlyph> + '_ {
        self.fade_window(frame_now, default)
            .filter_map(move |ordinal| {
                let mode = self.mode_of(ordinal, default);
                let reveal_at = self.times[ordinal];
                let elapsed = frame_now.span_since(reveal_at)?;
                let motion = mode.motion.filter(|motion| elapsed < motion.length);
                if motion.is_none() && mode.fade.is_none_or(|length| elapsed >= length) {
                    return None;
                }
                Some(FadingGlyph {
                    ordinal,
                    opacity: fade_opacity(frame_now, reveal_at, mode)?,
                    motion,
                    elapsed,
                })
            })
    }

    /// 途中でありうる序数の範囲（見えている字の末尾から、場所の既定と台本の指示のいちばん長い長さだけ前まで）。
    pub(super) fn fade_window(&self, frame_now: TimePoint, default: RevealMode) -> Range<usize> {
        let longest = std::iter::once(default)
            .chain(self.fades.runs.iter().map(|&(_, d)| d.unwrap_or(default)))
            .filter_map(|mode| mode.fade.max(mode.motion.map(|motion| motion.length)))
            .max();
        // どの字もいきなりなら時刻の列を読まずに空を返す。
        let Some(longest) = longest else {
            return 0..0;
        };
        let visible = self.visible(frame_now);
        let settled = self.times[..visible].partition_point(|&r| r + longest <= frame_now);
        settled.max(self.fades.opaque_until)..visible
    }

    /// 途中の字が 1 つでもあるか。
    pub fn has_fading(&self, frame_now: TimePoint, default: RevealMode) -> bool {
        self.fading(frame_now, default).next().is_some()
    }

    /// 届いている字（まだ現れていない字と動き終わった字を含む）のどれかに動きが在るか。
    pub(crate) fn has_motion(&self, default: RevealMode) -> bool {
        let first = self.fades.opaque_until;
        let later_runs = self.fades.runs.iter().filter(|&&(start, _)| start > first);
        first < self.times.len()
            && std::iter::once(self.mode_of(first, default))
                .chain(later_runs.map(|&(_, d)| d.unwrap_or(default)))
                .any(|mode| mode.motion.is_some())
    }

    /// 字 `ordinal` の不透明度（まだ現れていなければ `None`）。ルビなど、親の字に従う描きが読む。
    pub fn opacity_of(
        &self,
        ordinal: usize,
        frame_now: TimePoint,
        default: RevealMode,
    ) -> Option<f32> {
        let reveal_at = *self.times.get(ordinal)?;
        fade_opacity(frame_now, reveal_at, self.mode_of(ordinal, default))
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
            Some(RevealMode::default())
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
                    "\\![text,reveal,…] の引数を読めないため、今の現れ方を保つ（受け付ける形: none / fade[,ミリ秒] / hop[,ミリ秒] / swing[,ミリ秒] / fade[,ミリ秒] の後に hop か swing[,ミリ秒]）"
                );
            }
            Err(_) => {}
        }
    }

    /// 今までに届いた全部の場所の字を、現れた時点で完全に不透明で動かない字にする（進める働きの口）。
    pub fn finish_fades(&mut self) {
        for state in self.actors.values_mut() {
            state.reveal.fades.opaque_until = state.reveal.times.len();
        }
    }

    /// 立っている間に足す字をフェードさせない（`\_q` の区間の口）。`ClearAll` で下りる。
    pub fn set_instant_section(&mut self, on: bool) {
        self.instant_section = on;
    }

    /// 台本の先頭の戻し（台本の指示とフェードさせない入切）。
    pub(super) fn reset_reveal(&mut self) {
        self.reveal_override = None;
        self.instant_section = false;
    }
}
