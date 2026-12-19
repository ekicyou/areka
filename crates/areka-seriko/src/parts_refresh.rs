//! parts の子: 面の切り替え・着せ替えの変化の直後の作り直し（[`PartClocks::refresh`]）。

use std::collections::BTreeMap;

use areka_emo_compose::{PartKey, PatternState};
use areka_sakura::ActorKey;
use dola::TimePoint;

use super::part_calls::{Draws, advance_anchors, always_start, run_part_calls};
use super::part_trigger::{fire_part_triggers, judge_part};
use super::{
    ClockKey, Container, Gate, Look, OriginInputs, PartAnim, PartClocks, Phase, TopOrigin, close,
    drop_undressed, drop_unseen_transient, gate, kept, look, rebuild, sort_by_id, unwrite, write,
    write_always,
};
use crate::calls::CallOutcome;
use crate::origin::CellHistory;
use crate::state::Slot;
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger, SlotGates};
use crate::timeline::LoopRng;
use crate::trigger::TalkWindow;

impl PartClocks {
    /// 面の切り替え・着せ替えの変化の直後（出来事の時刻 `at`）に、抽選せずに `pattern` の部品の欄を
    /// 作り直す（置くのは `now` の時刻の絵）。見える部品の求め方は `advance` と同じ。見えている `always`
    /// の時計が無ければ `at` で作り、見えなくなった部品の回数つきの時計と 3 語の時計（と引き金の状態）を
    /// 捨てる。3 語は刻みと同じ形（`talk` は面の文字の窓
    /// `talk`）で `at` まで判定する（新しく見えた部品の `runonce` は `at` で鳴る）。抽選の animation の
    /// 時計は書き換えない（働きのコマが始めた・止めた時計を除く。末尾に着いたコマ・負の番号のコマも、時計を
    /// 移さず・消さずに、出す・出さないだけを決める）。`bind+random` で `binds` に無い animation の
    /// コマは書かない（時計を消すのは次の `advance`）。着せ替えが要る組み合わせで `binds` に無いものは、コマを書かず
    /// 時計もここで捨てる。`open` が偽なら `advance` と同じく時計を
    /// 作らず、回数つきの時計を全部捨てて（3 語の時計は残す）、引き金の状態を隠す。
    ///
    /// 新しく見えた部品の 3 語は、入れ物の前の評価の時刻と `at` の早い方（面に入った作り直しと、前の評価が
    /// 無いときは `at`）を下限に、一番上の欄の時計・着せ替えが有効になった時刻 `top` と控えから求めた起点で構える。
    /// 時計を終えた・置き換えた・外した所は `history` に足す。`entered`（面に入った作り直し）なら
    /// 入れ物の前の評価の時刻を `at` へ進める（一番上の再生を進めない作り直しでは進めない）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn refresh(
        &mut self,
        scope: &ActorKey,
        slot: Slot,
        surface_id: u32,
        gates: &SlotGates<'_>,
        table: &AnimationTable,
        (at, now): (TimePoint, TimePoint),
        open: bool,
        talk: Option<&TalkWindow<'_>>,
        (pick, wait): (&mut LoopRng, &mut LoopRng),
        top: &TopOrigin<'_>,
        entered: bool,
        history: &mut CellHistory,
        pattern: &mut PatternState,
    ) -> CallOutcome {
        let PartClocks {
            clocks,
            warned_negative,
            walk,
            order,
            fired,
        } = self;
        fired.clear();
        let binds = gates.binds;
        let mut draws = Draws { pick, wait };
        let container = clocks
            .entry(scope.clone())
            .or_default()
            .entry(slot)
            .or_default();
        if !open {
            close(container, table, scope, slot, Some((&mut *history, at)));
        }
        // 一番上の欄を入れ替えない作り直しは、前から見えていた部品の起点を出来事の時刻まで遅らせない。
        // 遅れて処理した出来事（前の評価より前の時刻）は、その時刻から見えたかもしれない。
        let floor = match container.evaluated_at {
            Some(prev) if !entered => prev.min(at),
            _ => at,
        };
        let Container {
            clocks,
            armed,
            stopped,
            ..
        } = &mut *container;
        // 窓が閉じている間は時計を作らない（今ある時計を読むだけ）。
        let create_at = open.then_some(at);
        let mut shift = CallOutcome::default();
        // 時計を書き換えずに今のコマを読んで置く（`always` は周の答え・時計が無ければ載せない）。
        let put = |clocks: &BTreeMap<ClockKey, PartAnim>,
                   pattern: &mut PatternState,
                   part: PartKey,
                   anim: &LoopAnimation,
                   at: TimePoint| {
            let clock = clocks.get(&(part, anim.id)).copied();
            match (anim.trigger, clock) {
                (
                    LoopTrigger::Always { laps, .. },
                    Some(PartAnim::Playing {
                        started_at, pace, ..
                    }),
                ) => write_always(pattern, part, anim, laps, (pace, started_at), at),
                (LoopTrigger::Always { .. }, _) => {}
                _ => {
                    if let Look::Frame(i) | Look::Finished(i) = look(anim, clock, at) {
                        write(pattern, part, anim, i);
                    }
                }
            }
        };
        let step = |phase: Phase,
                    part: PartKey,
                    pattern: &mut PatternState,
                    clocks: &mut BTreeMap<ClockKey, PartAnim>,
                    history: &mut CellHistory| {
            let anims = table.part_animations(part);
            // 2 段目（新しく見えた部品の構え）を通る部品か。
            let judged_late = matches!(part, PartKey::Surface(_))
                && table.has_triggers()
                && !armed.contains_key(&part)
                && anims.iter().any(LoopAnimation::has_word);
            if let Phase::Trigger { origin } = phase {
                // 構えてあった部品は 1 段目が時刻の順に判定済み。ここは新しく見えた部品だけを構える。
                if !judged_late {
                    return;
                }
                let who = (scope, slot, part);
                let mut heads = Vec::new();
                if let Some((started, outcome)) = judge_part(
                    armed,
                    clocks,
                    stopped,
                    warned_negative,
                    pattern,
                    anims,
                    who,
                    (origin, at, open),
                    talk,
                    (top, gates),
                    &mut draws,
                    history,
                    fired,
                ) {
                    shift = shift.then(outcome);
                    heads = started;
                }
                // 1 段目が `at` で止めた働きのコマを、鳴らした再生と時刻の順に揃えて `now` まで当て、
                // `now` の絵を置き直す（遅れて処理した合図）。
                let (outcome, called) = run_part_calls(
                    clocks, stopped, pattern, scope, slot, part, anims, now, &mut draws, history,
                );
                shift = shift.then(outcome);
                for anim in anims {
                    let head = heads.iter().any(|h| h.id == anim.id) || called.contains(&anim.id);
                    if anim.may_continue(gates) && (head || kept(anim, gates)) {
                        // 頭のコマをこの評価の絵に載せる（待ちの在る頭は次の刻みが置く）。
                        unwrite(pattern, part, anim.id);
                        put(clocks, pattern, part, anim, now);
                    }
                }
                return;
            }
            sort_by_id(anims, order);
            let logged = |a: &LoopAnimation| a.stopped_by_script(gates, top.hover_lent);
            drop_undressed(clocks, anims, (scope, part), (at, &logged), history, |a| {
                !a.may_continue(gates)
            });
            // 置くのは `now` の絵なので、周の錨も `now` まで進めてから読む。
            advance_anchors(clocks, part, anims, now);
            // 構えてあった部品の 3 語も刻みと同じく、出来事の時刻まで働きのコマと時刻の順に揃えて判定し、
            // 働きのコマを出来事の時刻まで当ててから `always` を始める（出来事の時刻に始まる再生に、
            // それより前の呼び出しを当てない）。
            if let Some(state) = armed.get_mut(&part) {
                state.follow(open, at, None);
                let who = (scope, slot, part);
                let (_, early, _) = fire_part_triggers(
                    state,
                    clocks,
                    stopped,
                    warned_negative,
                    pattern,
                    anims,
                    who,
                    at,
                    talk,
                    (top, gates),
                    &mut draws,
                    history,
                    fired,
                );
                shift = shift.then(early);
            }
            let (outcome, _) = run_part_calls(
                clocks, stopped, pattern, scope, slot, part, anims, at, &mut draws, history,
            );
            shift = shift.then(outcome);
            for &i in order.iter() {
                let anim = &anims[i];
                if let Gate::Always { laps } = gate(anim, gates)
                    && !stopped.contains(&(part, anim.id))
                {
                    always_start(
                        clocks,
                        (part, anim),
                        create_at,
                        draws.wait,
                        scope,
                        slot,
                        laps.is_some(),
                    );
                }
            }
            // 始めた `always` の頭の働きのコマを当てる（頭のコマを置く前）。置くのは `now` の絵なので
            // `now` まで当てる。2 段目で鳴る部品は、鳴る再生より先に (at, now] を当てないよう `at` で止める。
            let until = if judged_late { at } else { now };
            let (outcome, _) = run_part_calls(
                clocks, stopped, pattern, scope, slot, part, anims, until, &mut draws, history,
            );
            shift = shift.then(outcome);
            for &i in order.iter() {
                let anim = &anims[i];
                if kept(anim, gates) {
                    put(clocks, pattern, part, anim, now);
                }
            }
        };
        let inputs = OriginInputs { floor, now, top };
        rebuild(
            table, surface_id, binds, pattern, walk, inputs, clocks, history, step,
        );
        drop_unseen_transient(container, table, scope, slot, walk, fired);
        if entered {
            container.evaluated_at = Some(at);
        }
        shift
    }
}
