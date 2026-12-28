//! 再生の置き場。主のトーク 1 本とパラレルの流れの列を持ち、全部の合図を時刻の順に 1 件ずつ配る。

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use areka_talk::{
    ChoiceWaiting, FlowId, ParallelDone, ParallelEndReason, ParallelId, StartTalk, TalkDone,
    TalkId, is_parallel_script,
};
use dola::cue::{CueSink, PendingChoice, StepOutcome};

use crate::compile::{compile_parallel, compile_parallel_strict};
use crate::contract::SystemVarSnapshot;
use crate::drive::TalkDriver;
use crate::parallel_flow::{FlowStrict, ParallelFlow};
use crate::strict::StrictHooks;
use crate::strict_tap::StrictLedger;
use dola::TimePoint;

/// 区間の流れの受け手を作る口（主のトークの開始ごとに 1 つ）。
pub type SectionSinks = Box<dyn FnMut(ParallelId) -> Vec<Box<dyn CueSink + Send>>>;

/// 主のトークの開始に渡す物。
pub struct MainStart {
    /// 台本と番号。
    pub start: StartTalk,
    /// 主のトークの受け手（登録の順）。
    pub sinks: Vec<Box<dyn CueSink + Send>>,
    /// このトークが始める区間の受け手を作る口。
    pub section_sinks: SectionSinks,
    /// 変数の値の写し。
    pub system_vars: SystemVarSnapshot,
    /// strict の台本の記録に使うゴースト名と判定。
    pub strict: Option<StrictHooks>,
}

/// パラレルの 1 本の開始に渡す物。
pub struct ParallelStart {
    /// 台本と番号。
    pub start: StartTalk,
    /// この 1 本の受け手（登録の順）。
    pub sinks: Vec<Box<dyn CueSink + Send>>,
    /// strict の台本の記録に使うゴースト名と判定。
    pub strict: Option<StrictHooks>,
}

/// 再生の置き場。合図を受け手へ送るのは、これを呼んだスレッドだけである。
pub struct Playback<D> {
    done: Sender<D>,
    parallel_done: Box<dyn FnMut(ParallelDone)>,
    main: Option<Main<D>>,
    /// 走っている流れと、最初の刻みを待つ流れ。数に上限は無い。
    flows: Vec<Entry>,
    /// 次の流れに付ける通し番号。
    next_seq: u64,
    /// 受けた刻みの時刻の最大値（区切りを解いた後、次の刻みを待たずに進めるのに使う）。
    last_tick: Option<TimePoint>,
}

struct Main<D> {
    driver: TalkDriver<D>,
    talk: TalkId,
    section_sinks: SectionSinks,
    /// 始めた区間の数。
    sections: u32,
}

struct Entry {
    flow: ParallelFlow,
    /// 始まった時刻（最初の刻みを待つ間は `None`）。
    started: Option<TimePoint>,
    /// 1 本は届いた順、区間は始まった順に取る通し番号。
    seq: u64,
    /// この刻みでは、時刻が来ているのに何も配らなかった。
    stuck: bool,
}

/// 次に進める物。
enum Pick {
    Main,
    Flow(usize),
}

impl<D> Playback<D>
where
    D: From<TalkDone> + From<ChoiceWaiting>,
{
    /// `done` は主のトークの完了の口、`parallel_done` はパラレルの 1 本の終わりの口。
    pub fn new(done: Sender<D>, parallel_done: Box<dyn FnMut(ParallelDone)>) -> Self {
        Self {
            done,
            parallel_done,
            main: None,
            flows: Vec::new(),
            next_seq: 0,
            last_tick: None,
        }
    }

    /// 主のトークを始める。台本を読んで組み、次の刻みで起点を押す。
    ///
    /// 前の主のトークは呼び手が閉じておく。残っていれば `error!` を残し、閉じてから始める。
    pub fn start_main(&mut self, start: MainStart) {
        let MainStart {
            start,
            sinks,
            section_sinks,
            system_vars,
            strict,
        } = start;
        let talk = start.talk_id;
        if let Some(left) = &self.main {
            tracing::error!(
                event = "main_talk_left_open",
                talk_id = left.talk.0,
                next_talk_id = talk.0,
                "previous main talk was not closed; closing it before the next one starts"
            );
            self.close_main();
        }
        let mut driver = TalkDriver::new(sinks, system_vars, self.done.clone(), strict);
        let began = Instant::now();
        let flow = driver.on_start(start);
        note_compile(began.elapsed(), driver.armed_cues());
        self.main = flow.is_continue().then_some(Main {
            driver,
            talk,
            section_sinks,
            sections: 0,
        });
    }

    /// パラレルの 1 本を始める。台本を読んで組み、次の刻みで起点を押す。
    ///
    /// 当てる物が無ければ、何も配らずに終わりを知らせる。
    pub fn start_parallel(&mut self, start: ParallelStart) {
        let ParallelStart {
            start,
            sinks,
            strict,
        } = start;
        let (talk, script) = (start.talk_id, start.script);
        if !is_parallel_script(&script) {
            tracing::error!(
                event = "parallel_head_missing",
                talk_id = talk.0,
                "script without the head mark arrived as a parallel script; not played"
            );
            drop(sinks);
            self.send_parallel_done(talk, ParallelEndReason::Stopped);
            return;
        }
        let began = Instant::now();
        let (sheet, strict) = match strict.filter(|_| start.strict) {
            Some(hooks) => {
                let reads = areka_parsers::sakura::parse_noted(&script);
                let (sheet, trace) = compile_parallel_strict(&reads, hooks.judges.as_ref());
                (sheet, Some((hooks.ghost, trace)))
            }
            None => (
                compile_parallel(&areka_parsers::sakura::parse(&script)),
                None,
            ),
        };
        note_compile(began.elapsed(), sheet.cues().len());
        if sheet.is_empty() {
            if let Some((ghost, trace)) = strict {
                StrictLedger::new(ghost, &script, trace.pending).finish();
            }
            drop(sinks);
            self.send_parallel_done(talk, ParallelEndReason::Ended);
            return;
        }
        let strict = strict.map(|(ghost, trace)| FlowStrict {
            ghost,
            script: &script,
            trace,
        });
        let flow = ParallelFlow::armed(ParallelId::Script(talk), sheet, sinks, strict);
        self.push_flow(flow, None);
    }

    /// 刻み。始まっていない物の起点を `now` に押し、`now` までの合図を時刻の順に全部配る。
    pub fn tick(&mut self, now: TimePoint) {
        self.last_tick = self.last_tick.max(Some(now));
        self.begin(now);
        self.advance(now);
    }

    /// 主のトークの選択肢の待ちを `id` で解き、続きを最後の刻みの時刻まで配る。次の刻みを待たない。
    pub fn resolve_choice(&mut self, id: &str) {
        let Some(main) = &mut self.main else {
            // 自分で終わったトークの完了が呼び手へ届く前に着いた選択で、誤りではない。
            tracing::debug!(
                choice_id = %id,
                "ResolveChoice received with no active talk (Idle); ignoring"
            );
            return;
        };
        main.driver.resolve_choice(id);
        self.settle_main();
        self.advance_to_last_tick();
    }

    /// `flow` が知らせの処理を待つ区切りだけを `at` に解き、続きを最後の刻みの時刻まで配る。
    /// 次の刻みを待たない。相手が居なければ記録して捨てる。
    pub fn release(&mut self, flow: FlowId, at: TimePoint) {
        match (flow, &mut self.main) {
            (FlowId::Main(talk), Some(main)) => main.driver.release_wait(talk, at),
            _ => {
                let entry = flow
                    .parallel()
                    .and_then(|id| self.flows.iter_mut().find(|entry| entry.flow.id() == id));
                let Some(entry) = entry else {
                    tracing::debug!(
                        event = "release_wait_stale",
                        talk_id = flow.main_talk().map(|talk| talk.0),
                        flow = flow.parallel().map(tracing::field::debug),
                        "stale ReleaseWait discarded ({})",
                        if flow.parallel().is_some() {
                            "no such parallel flow"
                        } else {
                            "no active talk"
                        }
                    );
                    return;
                };
                entry.flow.release(at);
            }
        }
        self.advance_to_last_tick();
    }

    /// 主のトークだけを閉じる（`TalkDone{Interrupted}` を 1 回送る）。流れは残る。
    pub fn close_main(&mut self) {
        match self.main.take() {
            Some(main) => main.driver.close(self.last_tick),
            None => {
                tracing::debug!("Close received without active playback state; no ACK sent");
            }
        }
    }

    /// 選択肢の待ちを次のトークへ残して主のトークを閉じ、残っている選択肢を返す。流れは残る。
    ///
    /// 主のトークがもう終わっていれば `None`。
    pub fn close_main_keeping_choices(&mut self) -> Option<Vec<PendingChoice>> {
        let choices = self.keep_choices()?;
        self.close_main();
        Some(choices)
    }

    /// 走っている流れと、最初の刻みを待つ流れを全部止める。もう配った合図の結果は取り消さない。
    ///
    /// パラレルの 1 本ごとに `ParallelDone{Stopped}` を送る。
    pub fn stop_parallel(&mut self) {
        while !self.flows.is_empty() {
            self.end_flow(0, ParallelEndReason::Stopped);
        }
    }

    /// 走っているパラレルの流れと、最初の刻みを待つパラレルの 1 本の数。
    pub fn parallel_count(&self) -> usize {
        self.flows.len()
    }

    /// 主のトークが在るか。
    pub(crate) fn has_main(&self) -> bool {
        self.main.is_some()
    }

    /// 主のトークの受け手へ選択肢の待ちを残すと知らせ、残っている選択肢を返す。待ちの状態は変えない。
    pub(crate) fn keep_choices(&mut self) -> Option<Vec<PendingChoice>> {
        Some(self.main.as_mut()?.driver.keep_choices())
    }

    #[cfg(test)]
    pub(crate) fn main_driver(&mut self) -> &mut TalkDriver<D> {
        &mut self.main.as_mut().expect("主のトークが在る").driver
    }

    /// 最初の刻みを待つ主のトークと流れ（届いた順）の起点を `now` に押す。合図はまだ配らない。
    fn begin(&mut self, now: TimePoint) {
        if let Some(main) = &mut self.main
            && main.driver.begin(now).is_break()
        {
            self.main = None;
        }
        let mut index = 0;
        while let Some(entry) = self.flows.get_mut(index) {
            if entry.started.is_some() {
                index += 1;
            } else if entry.flow.arm(now).is_ok() {
                entry.started = Some(now);
                self.note_started(index);
                index += 1;
            } else {
                self.end_flow(index, ParallelEndReason::Stopped);
            }
        }
    }

    /// 区切りを解いた続きを、最後の刻みの時刻まで進める。
    fn advance_to_last_tick(&mut self) {
        if let Some(now) = self.last_tick {
            self.advance(now);
        }
    }

    /// `now` までに時刻の来た物を、時刻の早い順に 1 件ずつ進める。同じ時刻は主のトークが先、
    /// 流れどうしは先に始まった方が先。
    fn advance(&mut self, now: TimePoint) {
        let mut main_stuck = false;
        self.flows.iter_mut().for_each(|entry| entry.stuck = false);
        while let Some(pick) = self.pick(now, main_stuck) {
            match pick {
                Pick::Main => main_stuck = self.step_main(now),
                Pick::Flow(index) => {
                    let entry = &mut self.flows[index];
                    entry.stuck = entry.flow.step(now) == StepOutcome::Idle;
                    if entry.flow.is_completed() {
                        self.end_flow(index, ParallelEndReason::Ended);
                    }
                }
            }
        }
    }

    fn pick(&self, now: TimePoint, main_stuck: bool) -> Option<Pick> {
        let main = self.main.as_ref().filter(|_| !main_stuck);
        let main = main
            .and_then(|main| main.driver.next_due())
            .filter(|due| *due <= now);
        let flow = self
            .flows
            .iter()
            .enumerate()
            .filter(|(_, entry)| !entry.stuck)
            .filter_map(|(index, entry)| {
                let due = entry.flow.next_due().filter(|due| *due <= now)?;
                Some(((due, entry.started, entry.seq), index))
            })
            .min();
        match (main, flow) {
            (Some(main), Some(((due, ..), _))) if main <= due => Some(Pick::Main),
            (_, Some((_, index))) => Some(Pick::Flow(index)),
            (Some(_), None) => Some(Pick::Main),
            (None, None) => None,
        }
    }

    /// 主のトークを 1 件進め、その場で後始末と区間の開始を行う。何も配らなかったら `true`。
    fn step_main(&mut self, now: TimePoint) -> bool {
        let Some(main) = &mut self.main else {
            return true;
        };
        match main.driver.step(now) {
            StepOutcome::Delivered | StepOutcome::Passed => self.start_section(now),
            StepOutcome::Barrier | StepOutcome::Completed => self.settle_main(),
            StepOutcome::Idle => return true,
        }
        false
    }

    /// 主のトークの後始末をし、終わっていれば駆動ごと落とす。
    fn settle_main(&mut self) {
        if let Some(main) = &mut self.main
            && main.driver.settle().is_break()
        {
            self.main = None;
        }
    }

    /// 主のトークが区間を始める合図を配っていれば、その発火時刻を起点に区間の流れを始め、
    /// 頭の合図（起点と同じ時刻の物）を続けて配る。
    fn start_section(&mut self, now: TimePoint) {
        let Some(main) = &mut self.main else {
            return;
        };
        let Some((origin, sheet, strict)) = main.driver.take_section() else {
            return;
        };
        main.sections += 1;
        let id = ParallelId::Section {
            talk: main.talk,
            index: main.sections,
        };
        let sinks = (main.section_sinks)(id);
        let Ok(flow) = ParallelFlow::driving(id, sheet, origin, sinks, strict) else {
            return;
        };
        let index = self.push_flow(flow, Some(origin));
        self.note_started(index);
        let flow = &mut self.flows[index].flow;
        while flow.next_due() == Some(origin) && flow.step(now) != StepOutcome::Idle {}
        if flow.is_completed() {
            self.end_flow(index, ParallelEndReason::Ended);
        }
    }

    fn push_flow(&mut self, flow: ParallelFlow, started: Option<TimePoint>) -> usize {
        self.flows.push(Entry {
            flow,
            started,
            seq: self.next_seq,
            stuck: false,
        });
        self.next_seq += 1;
        self.flows.len() - 1
    }

    /// 流れを列から外して落とし、パラレルの 1 本なら終わりを知らせる。
    fn end_flow(&mut self, index: usize, reason: ParallelEndReason) {
        let id = self.flows.remove(index).flow.id();
        tracing::debug!(
            event = "parallel_ended",
            flow = ?id,
            ?reason,
            remaining = self.flows.len(),
            "parallel flow ended"
        );
        if let ParallelId::Script(talk) = id {
            self.send_parallel_done(talk, reason);
        }
    }

    fn note_started(&self, index: usize) {
        tracing::debug!(
            event = "parallel_started",
            flow = ?self.flows[index].flow.id(),
            remaining = self.flows.len(),
            "parallel flow started"
        );
    }

    fn send_parallel_done(&mut self, talk_id: TalkId, reason: ParallelEndReason) {
        (self.parallel_done)(ParallelDone { talk_id, reason });
    }
}

/// 台本の読みと組み立ての所要が、既定の刻み 1 回（50 ミリ秒）以上なら記録する。
fn note_compile(elapsed: Duration, cues: usize) {
    if elapsed >= Duration::from_millis(50) {
        tracing::info!(
            event = "talk_compile_slow",
            elapsed_ms = elapsed.as_millis(),
            cues,
            "reading and compiling the script took one default tick or longer"
        );
    }
}

#[cfg(test)]
#[path = "playback_release_tests.rs"]
mod release_tests;
#[cfg(test)]
#[path = "playback_tests.rs"]
mod tests;
