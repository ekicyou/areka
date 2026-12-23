//! パラレルの流れ 1 本の駆動。1 つの合図の表を自分の再生機で 1 件ずつ進める。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use areka_talk::ParallelId;
use dola::cue::{CueError, CuePlayer, StepOutcome};

use crate::contract::{CueSheet, CueSink, TimePoint};
use crate::strict_tap::{StrictLedger, StrictTap, StrictTrace};

/// strict の流れの記録の材料（ゴースト名・台本の全文・この流れの表の控え）。
pub(crate) struct FlowStrict<'a> {
    pub(crate) ghost: Arc<str>,
    pub(crate) script: &'a str,
    pub(crate) trace: StrictTrace,
}

/// パラレルの流れ 1 本。落とすと、残りの合図は配られず、残りの控えも記録しない。
pub(crate) struct ParallelFlow {
    id: ParallelId,
    phase: FlowPhase,
    /// strict の流れの残りの控え（覆いと分け持つ）。
    ledger: Option<Rc<RefCell<StrictLedger>>>,
    /// 起点を押しても再生機を作れない流れにする（試験だけ）。
    #[cfg(test)]
    pub(crate) unbuildable: bool,
}

enum FlowPhase {
    /// 最初の刻みを待つ。
    Armed {
        sheet: CueSheet,
        sinks: Vec<Box<dyn CueSink>>,
    },
    /// 再生中か、再生を終えた。
    Driving(CuePlayer),
}

impl ParallelFlow {
    /// 最初の刻みを待つ流れを作る。strict なら受け手を全部 1 つの覆いへ入れる。
    pub(crate) fn armed(
        id: ParallelId,
        sheet: CueSheet,
        sinks: Vec<Box<dyn CueSink + Send>>,
        strict: Option<FlowStrict<'_>>,
    ) -> Self {
        let (sinks, ledger): (Vec<Box<dyn CueSink>>, _) = match strict {
            Some(FlowStrict {
                ghost,
                script,
                trace,
            }) => {
                let ledger = StrictLedger::new(ghost, script, trace.pending);
                let ledger = Rc::new(RefCell::new(ledger));
                let tap = StrictTap::new(sinks, trace.cue_spans, script, Rc::clone(&ledger));
                (vec![Box::new(tap)], Some(ledger))
            }
            None => (sinks.into_iter().map(|sink| sink as _).collect(), None),
        };
        Self {
            id,
            phase: FlowPhase::Armed { sheet, sinks },
            ledger,
            #[cfg(test)]
            unbuildable: false,
        }
    }

    /// 起点 `origin` から再生中の流れを作る。
    pub(crate) fn driving(
        id: ParallelId,
        sheet: CueSheet,
        origin: TimePoint,
        sinks: Vec<Box<dyn CueSink + Send>>,
        strict: Option<FlowStrict<'_>>,
    ) -> Result<Self, CueError> {
        let mut flow = Self::armed(id, sheet, sinks, strict);
        flow.arm(origin)?;
        Ok(flow)
    }

    pub(crate) fn id(&self) -> ParallelId {
        self.id
    }

    /// 最初の刻みを待つ流れの起点を `now` に押し、再生機を作って受け手を登録する。合図はまだ配らない。
    ///
    /// もう始まっていれば何もしない。`Err` なら流れは再生できないので、呼び手が落とす。
    pub(crate) fn arm(&mut self, now: TimePoint) -> Result<(), CueError> {
        let FlowPhase::Armed { sheet, sinks } = &mut self.phase else {
            return Ok(());
        };
        let sheet = std::mem::replace(sheet, CueSheet::new(Vec::new()));
        let sheet = sheet.with_absolute_start_time(now);
        #[cfg(test)]
        let sheet = if self.unbuildable {
            CueSheet::new(Vec::new())
        } else {
            sheet
        };
        let mut player = build_player(self.id, &sheet)?;
        for sink in sinks.drain(..) {
            player.register_sink(sink);
        }
        self.phase = FlowPhase::Driving(player);
        Ok(())
    }

    /// 次に進む時刻。始まっていない・区切りで待っている・終わった流れは `None`。
    pub(crate) fn next_due(&self) -> Option<TimePoint> {
        match &self.phase {
            FlowPhase::Armed { .. } => None,
            FlowPhase::Driving(player) => player.next_due(),
        }
    }

    /// 時刻 `now` までに来た項目を 1 件だけ進める。末尾まで再生したら、strict の残りの控えを記録する。
    pub(crate) fn step(&mut self, now: TimePoint) -> StepOutcome {
        let FlowPhase::Driving(player) = &mut self.phase else {
            return StepOutcome::Idle;
        };
        let outcome = player.step(now);
        if outcome == StepOutcome::Completed
            && let Some(ledger) = &self.ledger
        {
            ledger.borrow_mut().finish();
        }
        outcome
    }

    /// 知らせの処理を待つ区切りを `at` に解く。区切りの後ろは進めない（呼び手が進める）。
    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn release(&mut self, at: TimePoint) {
        match &mut self.phase {
            FlowPhase::Driving(player) => {
                player.resolve_release(at);
            }
            FlowPhase::Armed { .. } => {
                // 区切りは起点より後にしか出ない合図から解かれるので、ここへは来ない。
                tracing::warn!(
                    event = "release_wait_before_start",
                    flow = ?self.id,
                    "release received before the parallel flow started; ignoring"
                );
            }
        }
    }

    /// 末尾まで再生したか。
    pub(crate) fn is_completed(&self) -> bool {
        matches!(&self.phase, FlowPhase::Driving(player) if player.is_completed())
    }
}

/// 起点を押した表から再生機を作る。作れなければ `error!` を残す。
fn build_player(id: ParallelId, sheet: &CueSheet) -> Result<CuePlayer, CueError> {
    CuePlayer::from_sheet(sheet).inspect_err(|e| {
        tracing::error!(
            event = "parallel_flow_not_built",
            flow = ?id,
            error = %e,
            "cue player not built; the parallel flow cannot play"
        );
    })
}

#[cfg(test)]
#[path = "parallel_flow_tests.rs"]
mod tests;
