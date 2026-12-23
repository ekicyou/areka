//! パラレルの流れが運んだ位置の指令の預かりが、その流れの終わりの知らせで解ける檻。

use std::collections::{BTreeSet, HashSet, VecDeque};

use areka_emo_present::NeverShown;
use areka_ghost::sink::BootCueSink as _;
use areka_kanade::KanadeMsg;
use areka_kanade::talk::{FlowId, ParallelId, ReleaseLine};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::{GhostWindows, ScopeWindows};
use areka_sakura::contract::{CueCommand, TalkCue};
use areka_sakura::{EasingChoice, ScriptOrigin, TalkId, TalkMeta};
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};

use super::super::default_pos_query::ResetGate;
use super::super::reset_hold_test_support::SettledSource;
use super::super::run_move_drain_with;
use super::super::shared_test_support::{attach_kanade, steady_harness, wiring};
use super::super::test_support::{all_shown, capture_logs, pos_of, zero_clock};
use super::super::timed_window::run_timed_window_phase;
use super::{BaseAt, HeldCue, PositionCue, RuntimeWiring, forget_scope_cues, release_ready};
use crate::move_cue::{
    CueStamp, MotionSpec, MoveBase, MoveCueSink, MoveMode, ReleaseToken, parse_move_directive,
};
use wintf::ecs::FrameTime;

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const MAIN: FlowId = FlowId::Main(TalkId(7));
const SCRIPT: ParallelId = ParallelId::Script(TalkId(7));

const NONE: [&str; 0] = [];

fn section(index: u32) -> ParallelId {
    let talk = TalkId(7);
    ParallelId::Section { talk, index }
}

fn move_by(flow: FlowId, scope: u32, duration: TimeSpan) -> PositionCue {
    let tokens = ["--X=10", "--base=global"].map(String::from);
    PositionCue::Move {
        directive: parse_move_directive(scope, &tokens).directive,
        motion: MotionSpec {
            duration,
            easing: EasingChoice::Linear,
        },
        mode: MoveMode::Async { event: None },
        stamp: CueStamp {
            fire_time: TimePoint::ZERO,
            flow: Some(flow),
        },
        release: None,
    }
}

fn held_move(id: ParallelId) -> PositionCue {
    move_by(FlowId::Parallel(id), 1, TimeSpan::ZERO)
}

fn reset(flow: FlowId) -> PositionCue {
    PositionCue::ResetWindowPos { flow: Some(flow) }
}

/// 時刻 0 に書かれ、`end` ミリ秒に終わる、区切りを解く札つきの同期の移動。
fn sync_move(flow: FlowId, scope: u32, end: u32) -> PositionCue {
    sync_move_on(ReleaseLine::new(|_, _| true), flow, scope, end)
}

fn sync_move_on(line: ReleaseLine, flow: FlowId, scope: u32, end: u32) -> PositionCue {
    let mut cue = move_by(flow, scope, ms(end));
    if let PositionCue::Move { mode, release, .. } = &mut cue {
        *mode = MoveMode::Sync {
            event: Some("OnX".to_owned()),
        };
        *release = Some(ReleaseToken::for_test(flow, line, zero_clock()));
    }
    cue
}

fn async_move(flow: FlowId, scope: u32) -> PositionCue {
    move_by(flow, scope, TimeSpan::ZERO)
}

fn name_of(cue: &PositionCue) -> String {
    match cue {
        PositionCue::Move {
            directive, mode, ..
        } => match mode {
            MoveMode::Sync { .. } => format!("sync{}", directive.scope),
            MoveMode::Async { .. } => format!("async{}", directive.scope),
        },
        PositionCue::ResetWindowPos { .. } => "reset".to_owned(),
        PositionCue::SetSticky { .. } => "sticky".to_owned(),
        PositionCue::BalloonMoveLock { scope, .. } => format!("lock{scope}"),
        cue => format!("{cue:?}"),
    }
}

/// 預かりの列と、終わった流れの控え。
struct Hold {
    windows: GhostWindows,
    held: VecDeque<HeldCue>,
    ended: HashSet<ParallelId>,
    shown: SettledSource,
}

impl Hold {
    /// スコープ 1 が、面の指令をまだ受けていない席。
    fn new() -> Self {
        let harness = steady_harness();
        Self {
            windows: seat_windows(&harness.world, SEAT)
                .cloned()
                .expect("席の窓の表"),
            held: VecDeque::new(),
            ended: HashSet::new(),
            shown: SettledSource::new()
                .shown(0, (100, 100))
                .unshown(1, NeverShown::NotRequested),
        }
    }

    /// スコープ 2 にも、面の指令をまだ受けていない窓を足す。
    fn with_third_window(mut self) -> Self {
        let window = |of: Option<_>| of.expect("スコープ 1 の窓");
        self.windows.add_scope(
            2,
            ScopeWindows {
                char_window: window(self.windows.char_window(1)),
                balloon_window: window(self.windows.balloon_window(1)),
                default_char_pos: None,
                remembered_adjacency: None,
                origin: self.windows.origin(1).expect("スコープ 1 の由来"),
            },
        );
        self.shown = self.shown.unshown(2, NeverShown::NotRequested);
        self
    }

    /// トークの終わりの番号を 0 から `talk_ends` へ進めた 1 巡。当てた指令の数を返す。
    fn round_at(&mut self, arrived: Vec<PositionCue>, talk_ends: u64) -> usize {
        self.judge(arrived, talk_ends, None).len()
    }

    /// フレームの時刻が `now` ミリ秒の 1 巡。当てた指令の名前を当てた順に返す。
    fn round_when(&mut self, arrived: Vec<PositionCue>, now: i64) -> Vec<String> {
        self.judge(arrived, 0, Some(at_ms(now)))
    }

    fn judge(
        &mut self,
        arrived: Vec<PositionCue>,
        talk_ends: u64,
        now: Option<TimePoint>,
    ) -> Vec<String> {
        let ready = release_ready(
            &mut self.held,
            arrived,
            &mut self.ended,
            0,
            talk_ends,
            now,
            &self.windows,
            &BTreeSet::new(),
            &self.shown,
            None,
            &|_: &MoveBase| BaseAt::Unwaited,
            &mut ResetGate::default(),
        );
        assert!(
            !ready
                .iter()
                .any(|c| matches!(c, PositionCue::ParallelEnded(_))),
            "終わりの知らせは当てる指令に混ざらない"
        );
        ready.iter().map(name_of).collect()
    }

    fn round(&mut self, arrived: Vec<PositionCue>) -> usize {
        self.round_at(arrived, 0)
    }
}

/// 移動も並べ直しも、主のトークの終わりでは解けず、運んだ流れの終わりの知らせで解ける。
#[test]
fn a_flow_cue_waits_for_its_own_flow_end_not_for_the_talk_end() {
    for id in [SCRIPT, section(1)] {
        for cue in [held_move(id), reset(FlowId::Parallel(id))] {
            let mut hold = Hold::new();
            let name = format!("{cue:?}");
            assert_eq!(hold.round(vec![cue]), 0, "{name}");
            assert_eq!(hold.round_at(Vec::new(), 1), 0, "主の終わり: {name}");
            assert_eq!(
                hold.round(vec![PositionCue::ParallelEnded(id)]),
                1,
                "流れの終わり: {name}"
            );
            assert!(hold.held.is_empty() && hold.ended.is_empty(), "{name}");
        }
    }
}

/// 指令と終わりの知らせが同じ巡に届いても、運んだ流れは終わったと読む。
#[test]
fn a_cue_arriving_with_its_flow_end_applies_that_round() {
    let mut hold = Hold::new();
    let arrived = vec![held_move(SCRIPT), PositionCue::ParallelEnded(SCRIPT)];
    assert_eq!(hold.round(arrived), 1);
    assert!(hold.ended.is_empty());
}

/// 主のトーク・その区間・もう 1 つの区間・同じ番号の 1 本の終わりを取り違えない。
#[test]
fn an_end_releases_only_the_cue_of_the_named_flow() {
    let ids = [SCRIPT, section(1), section(2)];
    for id in ids {
        for other in ids.into_iter().filter(|o| *o != id) {
            let mut hold = Hold::new();
            hold.round(vec![held_move(id)]);
            assert_eq!(
                hold.round(vec![PositionCue::ParallelEnded(other)]),
                0,
                "{id:?} / {other:?}"
            );
            assert!(hold.ended.is_empty(), "{other:?}");
        }
    }
}

/// 主のトークが運んだ指令は、同じ番号の流れが終わっても通し番号が進むまで待つ。
#[test]
fn a_main_talk_cue_ignores_flow_ends_and_reads_the_talk_end() {
    for cue in [move_by(MAIN, 1, TimeSpan::ZERO), reset(MAIN)] {
        let mut hold = Hold::new();
        hold.round(vec![cue]);
        let ends = [SCRIPT, section(1)].map(PositionCue::ParallelEnded);
        assert_eq!(hold.round(ends.into()), 0);
        assert!(hold.ended.is_empty());
        assert_eq!(hold.round_at(Vec::new(), 1), 1);
    }
}

/// 先の指令に塞がれている間は終わりを控えに残し、塞ぎが解けた巡に当てて控えを空にする。
#[test]
fn an_end_received_while_blocked_is_kept_until_the_cue_leaves() {
    let mut hold = Hold::new();
    hold.round(vec![held_move(SCRIPT), held_move(section(1))]);
    assert_eq!(hold.round(vec![PositionCue::ParallelEnded(section(1))]), 0);
    assert_eq!(hold.ended, HashSet::from([section(1)]));
    assert_eq!(hold.round(vec![PositionCue::ParallelEnded(SCRIPT)]), 2);
    assert!(hold.held.is_empty() && hold.ended.is_empty());
}

#[test]
fn ended_flows_return_to_empty_after_many_flows() {
    let ids = || (1..=1_000).map(|n| ParallelId::Script(TalkId(n)));

    let mut hold = Hold::new();
    for id in ids() {
        hold.round(vec![PositionCue::ParallelEnded(id)]);
        assert!(hold.ended.is_empty());
    }

    // 表示の決まらない窓への指令は、流れが終わっても預かり続ける。
    hold.shown = SettledSource::new();
    for id in ids() {
        hold.round(vec![held_move(id), PositionCue::ParallelEnded(id)]);
    }
    assert_eq!((hold.held.len(), hold.ended.len()), (1_000, 1_000));

    hold.shown = SettledSource::new().shown(1, (100, 100));
    assert_eq!(hold.round(Vec::new()), 1_000);
    assert_eq!((hold.ended.len(), hold.ended.capacity()), (0, 0));
}

/// 預かったまま捨てた指令の流れも、次の巡で控えから消える。
#[test]
fn forgetting_the_scope_lets_the_ended_flow_go() {
    let mut hold = Hold::new();
    hold.shown = SettledSource::new();
    hold.round(vec![held_move(SCRIPT), PositionCue::ParallelEnded(SCRIPT)]);
    assert_eq!(hold.ended.len(), 1);
    assert_eq!(forget_scope_cues(&mut hold.held, 1), 1);
    hold.round(Vec::new());
    assert!(hold.ended.is_empty());
}

/// 流れの預かりがその流れの同期の移動を塞いでも、移動の終わりの時刻に両方とも当たり、後の主のトークの
/// 指令も通る。
#[test]
fn a_flow_waiting_at_its_sync_move_gets_its_own_held_cue_applied_first() {
    for id in [SCRIPT, section(1)] {
        let flow = FlowId::Parallel(id);
        for (cue, name) in [(reset(flow), "reset"), (async_move(flow, 1), "async1")] {
            let mut hold = Hold::new();
            let later = PositionCue::BalloonMoveLock {
                scope: 1,
                locked: true,
            };
            let arrived = vec![cue, sync_move(flow, 1, 100), later];
            assert_eq!(hold.round_when(arrived, 0), NONE, "{name}");
            assert_eq!(hold.round_when(Vec::new(), 99), NONE, "{name}");
            assert_eq!(
                hold.round_when(Vec::new(), 100),
                [name, "sync1", "lock1"],
                "{id:?}"
            );
            assert!(hold.held.is_empty() && hold.ended.is_empty(), "{name}");
        }
    }
}

/// 終わりの時刻の後に全部が 1 巡で届いても、その巡に当たる。
#[test]
fn an_overdue_sync_move_frees_the_held_cue_in_the_round_it_arrives() {
    let flow = FlowId::Parallel(SCRIPT);
    let mut hold = Hold::new();
    let arrived = vec![reset(flow), sync_move(flow, 1, 0)];
    assert_eq!(hold.round_when(arrived, 10), ["reset", "sync1"]);
}

/// 先に当てるのは同期の移動を塞ぐ預かりだけで、同じ流れの関わりの無い窓の指令は流れの終わりまで待つ。
#[test]
fn a_held_cue_that_does_not_block_the_sync_move_still_waits_for_the_flow_end() {
    let flow = FlowId::Parallel(SCRIPT);
    let mut hold = Hold::new().with_third_window();
    let arrived = vec![
        async_move(flow, 2),
        async_move(flow, 1),
        sync_move(flow, 1, 100),
    ];
    assert_eq!(hold.round_when(arrived, 0), NONE);
    assert_eq!(hold.round_when(Vec::new(), 100), ["async1", "sync1"]);
    assert_eq!(hold.round_when(Vec::new(), 200), NONE);
    let end = vec![PositionCue::ParallelEnded(SCRIPT)];
    assert_eq!(hold.round_when(end, 300), ["async2"]);
}

/// 同期の移動を直に塞ぐ指令がさらに流れの預かりに塞がれているときも、つながりの元から当たる。
#[test]
fn a_chain_of_held_cues_in_front_of_the_sync_move_is_freed_from_its_root() {
    let flow = FlowId::Parallel(SCRIPT);
    let mut hold = Hold::new();
    let tokens = ["0", "1"].map(String::from).into();
    let arrived = vec![
        async_move(flow, 1),
        PositionCue::SetSticky { tokens },
        sync_move(flow, 0, 100),
    ];
    assert_eq!(hold.round_when(arrived, 0), NONE);
    assert_eq!(
        hold.round_when(Vec::new(), 100),
        ["async1", "sticky", "sync0"]
    );
}

/// 進んでいる流れの預かりは、別の流れの同期の移動を塞いでいても、その流れの終わりまで待つ。
#[test]
fn a_running_flow_keeps_its_held_cue_in_front_of_another_flows_sync_move() {
    let (running, waiting) = (FlowId::Parallel(section(1)), FlowId::Parallel(section(2)));
    let mut hold = Hold::new();
    let arrived = vec![reset(running), sync_move(waiting, 1, 100)];
    assert_eq!(hold.round_when(arrived, 0), NONE);
    assert_eq!(hold.round_when(Vec::new(), 100), NONE);
    let end = vec![PositionCue::ParallelEnded(section(1))];
    assert_eq!(hold.round_when(end, 200), ["reset", "sync1"]);
}

/// 2 つの流れの預かりが互いの同期の移動を塞いでも、両方が区切りに着いた時刻に全部当たる。
#[test]
fn two_flows_blocking_each_others_sync_moves_both_go_on() {
    let (a, b) = (FlowId::Parallel(section(1)), FlowId::Parallel(section(2)));
    let mut hold = Hold::new().with_third_window();
    let arrived = vec![
        async_move(a, 1),
        async_move(b, 2),
        sync_move(a, 2, 100),
        sync_move(b, 1, 200),
    ];
    assert_eq!(hold.round_when(arrived, 0), NONE);
    assert_eq!(hold.round_when(Vec::new(), 100), NONE, "b はまだ進んでいる");
    assert_eq!(
        hold.round_when(Vec::new(), 200),
        ["async2", "sync2", "async1", "sync1"],
        "窓ごとの順は届いた順のまま"
    );
}

/// 区切りの札が捨てられて流れがまた進み出したら、塞いでいた預かりは流れの終わりまで待つ。
#[test]
fn a_held_cue_waits_for_the_flow_end_again_when_the_sync_move_is_dropped() {
    let flow = FlowId::Parallel(SCRIPT);
    let mut hold = Hold::new().with_third_window();
    let shown = |scopes: &[u32]| {
        scopes.iter().fold(
            SettledSource::new().unshown(2, NeverShown::NotRequested),
            |source, &scope| source.shown(scope, (100, 100)),
        )
    };
    hold.shown = shown(&[0]);
    let arrived = vec![reset(flow), sync_move(flow, 1, 0)];
    assert_eq!(hold.round_when(arrived, 100), NONE, "スコープ 1 の表示待ち");
    assert_eq!(forget_scope_cues(&mut hold.held, 1), 1);
    hold.shown = shown(&[0, 1]);
    assert_eq!(hold.round_when(Vec::new(), 200), NONE);
    let end = vec![PositionCue::ParallelEnded(SCRIPT)];
    assert_eq!(hold.round_when(end, 300), ["reset"]);
}

/// 主のトークの預かりは、流れの同期の移動を塞いでいても、主のトークの終わりまで待つ。
#[test]
fn a_main_talk_waiting_at_its_sync_move_gets_its_own_held_reset_applied_first() {
    let mut hold = Hold::new();
    let cues = vec![reset(MAIN), sync_move(MAIN, 0, 20)];
    assert_eq!(hold.round_when(cues, 19), NONE);
    assert_eq!(hold.round_when(Vec::new(), 20), ["reset", "sync0"]);
}

#[test]
fn a_main_talk_cue_in_front_of_a_flow_sync_move_waits_for_the_talk_end() {
    let flow = FlowId::Parallel(SCRIPT);
    let mut hold = Hold::new();
    let arrived = vec![reset(MAIN), sync_move(flow, 1, 100)];
    assert_eq!(hold.round_when(arrived, 200), NONE);
    assert_eq!(
        hold.judge(Vec::new(), 1, Some(at_ms(300))),
        ["reset", "sync1"]
    );
}

/// 流れと主のトークが互いの同期の移動を塞いだら、流れの預かりを当てて主のトークを進める。
#[test]
fn a_flow_cue_yields_to_the_main_talk_when_each_blocks_the_other() {
    let flow = FlowId::Parallel(SCRIPT);
    let mut hold = Hold::new().with_third_window();
    let arrived = vec![
        async_move(flow, 1),
        async_move(MAIN, 2),
        sync_move(MAIN, 1, 100),
        sync_move(flow, 2, 100),
    ];
    assert_eq!(hold.round_when(arrived, 0), NONE);
    assert_eq!(hold.round_when(Vec::new(), 100), ["async1", "sync1"]);
    assert_eq!(
        hold.judge(Vec::new(), 1, Some(at_ms(200))),
        ["async2", "sync2"]
    );
}

/// 塞がれた並べ直しの記録は、主のトークなら流れの欄を出さず、流れなら流れを出す。
#[test]
fn a_blocked_reset_names_its_flow_only_for_a_parallel_flow() {
    for (flow, named) in [(MAIN, false), (FlowId::Parallel(SCRIPT), true)] {
        let mut hold = Hold::new();
        hold.shown = SettledSource::new();
        let logs = capture_logs(|| {
            hold.round(vec![reset(MAIN), reset(flow)]);
        });
        let behind: Vec<_> = logs
            .iter()
            .filter(|l| l.contains("move_hold_behind"))
            .collect();
        assert_eq!(behind.len(), 1, "{logs:?}");
        assert!(behind[0].contains("cue=ResetWindowPos"), "{behind:?}");
        assert_eq!(behind[0].contains("flow: "), named, "{behind:?}");
    }
}

/// 位置の指令の相から時間つきの窓の相まで通し、同じ番号の利用者の中断が流れの移動を飛ばさない。
#[test]
fn a_user_break_skips_the_talk_move_and_leaves_the_flow_move_running() {
    let mut harness = steady_harness();
    let (tx, mut wiring) = wiring();
    let shown = SettledSource::new()
        .shown(0, (100, 100))
        .shown(1, (100, 100));
    for (flow, scope) in [(MAIN, 0), (FlowId::Parallel(SCRIPT), 1)] {
        tx.send(move_by(flow, scope, ms(1000))).expect("送れる");
    }
    harness.world.insert_resource(FrameTime(at_ms(250)));
    let landed = super::super::test_support::PerTargetSizes::new([
        (0, Some((100, 100))),
        (1, Some((100, 100))),
    ]);
    harness.run_resnap(&landed);
    run_move_drain_with(&wiring, &shown, SEAT, &mut harness.world);
    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);
    assert!(wiring.timed.borrow().moving(0) && wiring.timed.borrow().moving(1));

    wiring.timed.borrow_mut().note_user_break(Some(TalkId(7)));
    harness.world.insert_resource(FrameTime(at_ms(400)));
    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);

    let x = |scope| {
        pos_of(&harness.world, harness.char_window(scope))
            .expect("位置がある")
            .x
    };
    assert_eq!(x(0), 10, "主のトークの移動は終わりへ飛ぶ");
    assert!(!wiring.timed.borrow().moving(0));
    assert!(
        x(1) > 10 && wiring.timed.borrow().moving(1),
        "流れの移動は続く"
    );
}

/// 実行系だけを降ろして窓が残ると、止まった流れの指令は、預かった物も線に残る物も当たらない。主のトークの指令と、
/// 降ろす前に最後まで進んだ流れの指令は、元の順のまま当たる。
#[test]
fn stopped_flows_leave_no_move_behind_when_the_windows_stay() {
    let mut harness = steady_harness();
    harness.run_resnap(&super::super::test_support::PerTargetSizes::new([
        (0, Some((100, 100))),
        (1, Some((100, 100))),
    ]));
    let (tx, mut wiring) = wiring();
    let stopped = FlowId::Parallel(SCRIPT);
    let unshown = SettledSource::new()
        .shown(0, (100, 100))
        .unshown(1, NeverShown::NotRequested);
    let done = section(1);
    let mut round = |wiring: &RuntimeWiring, shown: &SettledSource| {
        run_move_drain_with(wiring, shown, SEAT, &mut harness.world);
    };
    let names = |wiring: &RuntimeWiring| -> Vec<String> {
        let held = wiring.move_held.borrow();
        held.iter()
            .map(|h| format!("{:?}", h.cue.carrier()))
            .collect()
    };
    let parallel = |id| format!("{:?}", Some(FlowId::Parallel(id)));
    let main = format!("{:?}", Some(MAIN));
    // 主のトークの後ろに、待つ相手の無い流れの指令を並べて預からせる。
    for cue in [
        reset(MAIN),
        reset(FlowId::Parallel(done)),
        PositionCue::ParallelEnded(done),
        reset(stopped),
    ] {
        tx.send(cue).expect("送れる");
    }
    round(&wiring, &unshown);
    let before = [main.clone(), parallel(done), parallel(SCRIPT)];
    assert_eq!(names(&wiring), before, "前提: 預かる");
    for cue in [
        held_move(SCRIPT),
        reset(MAIN),
        PositionCue::ParallelEnded(SCRIPT),
    ] {
        tx.send(cue).expect("送れる");
    }

    let logs = capture_logs(|| wiring.drop_stopped_flow_moves(&tx));

    assert_eq!(names(&wiring), before[..2]);
    let left: Vec<_> = wiring.move_rx.try_iter().collect();
    assert_eq!(
        left.iter().map(name_of).collect::<Vec<_>>(),
        ["reset"],
        "線には主のトークの指令だけが残る"
    );
    assert_eq!(left[0].carrier(), Some(MAIN));
    let dropped: Vec<_> = logs
        .iter()
        .filter(|l| l.contains("stopped_flow_moves_dropped"))
        .collect();
    assert_eq!(dropped.len(), 1, "{logs:?}");
    assert!(dropped[0].contains("dropped=2"), "{dropped:?}");
    wiring.talk_ends += 1;
    round(&wiring, &unshown);
    assert_eq!(names(&wiring), NONE, "残った指令は今までどおり当たる");
}

/// 流れの印を持たない 7 種の指令も、止まった流れが運んだ物は、預かった物も線に残る物も捨てる。主のトークの同じ指令と、
/// 最後まで進んだ流れの指令は、元の順のまま残る。
#[test]
fn stopped_flows_leave_no_unstamped_command_either() {
    let kinds: [(&str, &[&str]); 7] = [
        ("execute", &["resetballoonpos"]),
        ("set", &["sticky-window", "0", "1"]),
        ("reset", &["sticky-window"]),
        ("set", &["alignmenttodesktop", "free"]),
        ("lock", &["balloonmove"]),
        ("set", &["balloonoffset", "1", "2"]),
        ("set", &["balloonalign", "left"]),
    ];
    for (name, tokens) in kinds {
        let mut harness = steady_harness();
        harness.run_resnap(&super::super::test_support::PerTargetSizes::new([
            (0, Some((100, 100))),
            (1, Some((100, 100))),
        ]));
        let (tx, wiring) = wiring();
        let unshown = SettledSource::new()
            .shown(0, (100, 100))
            .unshown(1, NeverShown::NotRequested);
        let sink = MoveCueSink::new(tx.clone(), zero_clock());
        let command = || {
            let tokens = tokens.iter().map(|t| t.to_string()).collect();
            TalkCue::scheduled(
                TimePoint::ZERO,
                TimeSpan::ZERO,
                "1".into(),
                CueCommand::command_carrier(name, tokens),
                TimeSpan::ZERO,
            )
        };
        let mut main = sink.clone_box();
        main.begin_talk(TalkId(7), ScriptOrigin::GHOST, &TalkMeta::default());
        let flow_of = |id| {
            let mut copy = sink.clone_box();
            copy.begin_flow(id, ScriptOrigin::GHOST, &TalkMeta::default());
            copy
        };
        let held = || -> Vec<String> {
            let held = wiring.move_held.borrow();
            held.iter().map(|h| format!("{:?}", h.cue)).collect()
        };

        main.emit(command());
        let plain = format!("{:?}", wiring.move_rx.try_recv().expect("1 件送る"));
        tx.send(reset(MAIN)).expect("送れる");
        let first = format!("{:?}", reset(MAIN));
        let mut done = flow_of(section(1));
        done.emit(command());
        drop(done);
        let mut stopped = flow_of(SCRIPT);
        stopped.emit(command());
        main.emit(command());
        run_move_drain_with(&wiring, &unshown, SEAT, &mut harness.world);
        let kept = [first, plain.clone(), plain.clone()];
        assert_eq!(held().len(), 4, "前提: 預かる {name} {tokens:?}");
        assert_eq!(
            held()[1..],
            vec![plain.clone(); 3],
            "預かりには包みが残らない"
        );
        stopped.emit(command());
        main.emit(command());
        drop(stopped);

        wiring.drop_stopped_flow_moves(&tx);

        assert_eq!(held(), kept, "{name} {tokens:?}");
        let left: Vec<_> = wiring.move_rx.try_iter().collect();
        let left: Vec<_> = left.iter().map(|cue| format!("{cue:?}")).collect();
        assert_eq!(left, [plain], "{name} {tokens:?}");
    }
}

/// 止まった流れが残した同期の移動は、待つ流れがもう無いので、区切りを解く指示を送らず、警告にもしない。
#[test]
fn a_sync_move_of_a_stopped_flow_is_dropped_quietly() {
    let (tx, wiring) = wiring();
    let flow = FlowId::Parallel(SCRIPT);
    let (released, releases) = std::sync::mpsc::channel();
    let line = ReleaseLine::new(move |flow, _| released.send(flow).is_ok());
    let cue = sync_move_on(line, flow, 1, 100);
    tx.send(cue).expect("送れる");
    let (_, events) = log_capture_kit::capture(|| wiring.drop_stopped_flow_moves(&tx));
    let line = |e: &log_capture_kit::CapturedEvent| {
        let event = e.field_str("event").unwrap_or_default();
        format!("{} {event}", e.level)
    };
    assert_eq!(
        events.iter().map(line).collect::<Vec<_>>(),
        [
            "INFO stopped_flow_moves_dropped",
            "DEBUG move_release_dropped"
        ]
    );
    assert_eq!(events[1].field_str("reason"), Some("flow_stopped"));
    assert_eq!(releases.try_iter().count(), 0);
}

/// 走っている移動は、実行系を降ろしても行き先まで動く。止まった流れの同期の移動だけは、待つ流れがもう無いので、
/// 知らせも区切りを解く指示も警告も出さない。非同期の移動の知らせは、主のトークの物と同じに送る。
#[test]
fn a_running_move_of_a_stopped_flow_plays_on_and_only_the_sync_one_is_silent() {
    let async_mode = MoveMode::Async {
        event: Some("OnX".to_owned()),
    };
    let stopped = FlowId::Parallel(SCRIPT);
    for (flow, sync, sent) in [
        (stopped, true, 0),
        (stopped, false, 1),
        (MAIN, true, 1),
        (MAIN, false, 1),
    ] {
        // 走っている移動・相 15b がまだ受け取っていない指令・もう着いて知らせだけが残る移動。
        for (end, started) in [(500, true), (500, false), (0, false)] {
            let case = format!("{flow:?} sync={sync} end={end} started={started}");
            let mut harness = steady_harness();
            let kanade = attach_kanade(&mut harness.world);
            let (tx, mut wiring) = wiring();
            let (released, releases) = std::sync::mpsc::channel();
            let line = ReleaseLine::new(move |flow, _| released.send(flow).is_ok());
            let mut cue = sync_move_on(line, flow, 1, end);
            if let PositionCue::Move { mode, release, .. } = &mut cue
                && !sync
            {
                *mode = async_mode.clone();
                release.take().expect("札").hand_over();
            }
            tx.send(cue).expect("送れる");
            harness.world.insert_resource(FrameTime(at_ms(250)));
            run_move_drain_with(&wiring, &all_shown, SEAT, &mut harness.world);
            if started {
                run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);
            }

            let (_, events) = log_capture_kit::capture(|| {
                wiring.drop_stopped_flow_moves(&tx);
                harness.world.insert_resource(FrameTime(at_ms(500)));
                run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);
            });

            let x = pos_of(&harness.world, harness.char_window(1)).map(|p| p.x);
            assert_eq!(x, Some(10), "行き先まで動く {case}");
            let notices: Vec<_> = kanade
                .try_iter()
                .filter_map(|msg| match msg {
                    KanadeMsg::MoveFinished(f) => Some((f.flow, f.release.is_some())),
                    _ => None,
                })
                .collect();
            assert_eq!(notices, vec![(Some(flow), sync); sent], "{case}");
            assert_eq!(releases.try_iter().count(), 0, "{case}");
            let warned = events.iter().filter(|e| e.level <= tracing::Level::WARN);
            assert_eq!(warned.count(), 0, "{case}: {events:?}");
        }
    }
}

/// 組み直した後のトークの番号は 1 から始まり直す。残した指令の流れと同じ番号の新しい流れは、終わったと読まれず、
/// 並べ直しは預かられ、次の組み直しで捨てられる。残した指令は次の組み直しでも残る。
#[test]
fn a_new_flow_with_the_number_of_a_kept_command_is_not_taken_for_ended() {
    let mut harness = steady_harness();
    harness.run_resnap(&super::super::test_support::PerTargetSizes::new([
        (0, Some((100, 100))),
        (1, Some((100, 100))),
    ]));
    let (tx, mut wiring) = wiring();
    let unshown = SettledSource::new()
        .shown(0, (100, 100))
        .unshown(1, NeverShown::NotRequested);
    let mut round = |wiring: &RuntimeWiring| {
        run_move_drain_with(wiring, &unshown, SEAT, &mut harness.world);
        wiring.move_held.borrow().len()
    };
    let flow = FlowId::Parallel(SCRIPT);
    for cue in [reset(MAIN), reset(flow), PositionCue::ParallelEnded(SCRIPT)] {
        tx.send(cue).expect("送れる");
    }
    assert_eq!(round(&wiring), 2, "前提: 預かる");
    wiring.drop_stopped_flow_moves(&tx);
    assert_eq!(
        wiring.move_held.borrow().len(),
        2,
        "終わった流れの指令は残る"
    );

    tx.send(reset(flow)).expect("送れる");
    assert_eq!(round(&wiring), 3);
    wiring.drop_stopped_flow_moves(&tx);
    assert_eq!(
        wiring.move_held.borrow().len(),
        2,
        "新しい流れの分だけ捨てる"
    );

    tx.send(reset(flow)).expect("送れる");
    wiring.talk_ends += 1;
    assert_eq!(round(&wiring), 1, "新しい流れの並べ直しだけが待つ");
    tx.send(PositionCue::ParallelEnded(SCRIPT)).expect("送れる");
    assert_eq!(round(&wiring), 0);
}

/// 残した指令が無ければ、何も記録しない。
#[test]
fn nothing_is_recorded_when_no_flow_left_a_move() {
    let (tx, wiring) = wiring();
    tx.send(reset(MAIN)).expect("送れる");
    let logs = capture_logs(|| wiring.drop_stopped_flow_moves(&tx));
    assert_eq!(logs, NONE);
    assert_eq!(wiring.move_rx.try_iter().count(), 1);
}
