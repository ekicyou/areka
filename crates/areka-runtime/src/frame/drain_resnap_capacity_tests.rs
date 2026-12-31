//! トークの列から取り出したフレームの終わりに、取り出しの作業の入れ物が待機の大きさへ戻り、
//! 受け口のトークの列の容量が返ること。定常の列だけのフレームの大きさは待機の大きさとして残ること。
//! 出直した対象の控えだけは、後の相が読むので、次の取り出しの頭で戻ること。

use alloc_count_kit::AllocSession;
use areka_actor::{RetainedReceiver, RetainedSender};
use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::{PresentCommand, TargetId};

use super::super::drain_fold::MAX_DRAIN_PER_FRAME;
use super::PresentDrainBuffers;

fn show(target: u32, surface_id: u32) -> PresentCommand {
    PresentCommand::ShowSurface {
        target: TargetId(target),
        surface_id,
        binds: BindSet::default(),
        pattern: PatternState::default(),
        reply: None,
    }
}

/// 対象 0 が出直す待機の指令（畳んで 2 件になる）。
fn idle_commands(n: u32) -> Vec<PresentCommand> {
    vec![show(0, n + 100), show(0, n), show(1, n)]
}

/// 7 つの作業の入れ物のどれも待機の大きさより伸ばす山（1 フレームの上限の 3 倍弱）。
/// `Hide` のすぐ後に同じ target が出るので、16 件ごとに 1 つ出直す（畳まれる指令は無い）。
/// target は待機の指令（0・1）と重ならない。
fn pile() -> Vec<PresentCommand> {
    (0..3000)
        .map(|n| {
            if n % 16 == 15 {
                PresentCommand::Hide {
                    target: TargetId(101 + n),
                    reply: None,
                }
            } else {
                show(100 + n, n)
            }
        })
        .collect()
}

struct Rig {
    tx: RetainedSender<PresentCommand>,
    rx: RetainedReceiver<PresentCommand>,
    buffers: PresentDrainBuffers,
}

impl Rig {
    fn cold() -> Self {
        let (tx, rx) = areka_actor::retained_channel::<PresentCommand>();
        Self {
            tx,
            rx,
            buffers: PresentDrainBuffers::default(),
        }
    }

    fn warmed() -> (Self, [usize; 7]) {
        let mut rig = Self::cold();
        rig.frame();
        for n in 0..3 {
            rig.send(idle_commands(n));
            rig.frame();
        }
        let idle = rig.buffers.capacities();
        assert!(
            idle.iter().all(|&c| c > 0),
            "待機のフレームで容量が付く: {idle:?}"
        );
        (rig, idle)
    }

    fn send(&self, cmds: Vec<PresentCommand>) {
        for cmd in cmds {
            self.tx.send(cmd).expect("受信端は生きている");
        }
    }

    fn send_talk(&self, cmds: Vec<PresentCommand>) {
        for cmd in cmds {
            self.tx.send_burst(cmd).expect("受信端は生きている");
        }
    }

    /// 取り出しの 1 フレーム（`run_drain_phase` と同じ順）。取り出した数と、戻す前の容量を返す。
    fn frame(&mut self) -> (usize, [usize; 7]) {
        let took_talk = self.buffers.collect(&self.rx);
        let PresentDrainBuffers { cmds, shown, .. } = &mut self.buffers;
        let applied = cmds.len();
        for cmd in cmds.drain(..) {
            if let PresentCommand::ShowSurface { target, .. } = &cmd
                && !shown.contains(target)
            {
                shown.push(*target);
            }
        }
        shown.clear();
        let peak = self.buffers.capacities();
        self.buffers.settle_capacity(&self.rx, took_talk);
        (applied, peak)
    }

    /// 控えのほかの 6 つはもう待機の大きさで、控えも次の取り出しの頭で戻る。
    fn assert_back_to_idle(&mut self, session: &AllocSession, idle: [usize; 7]) {
        assert_eq!(self.buffers.capacities()[..6], idle[..6]);
        assert!(!self.buffers.fold.reappeared.is_empty(), "控えはまだ読める");
        let ((applied, _), tally) = session.window(|| self.frame());
        assert_eq!(applied, 0);
        assert_eq!(tally.allocs, 0, "控えを戻すフレーム: {tally:?}");
        assert!(tally.reallocs <= 1, "控えを戻すフレーム: {tally:?}");
        assert_eq!(self.buffers.capacities(), idle);
    }

    fn assert_idle_frames_do_not_allocate(&mut self, session: &AllocSession, idle: [usize; 7]) {
        for n in 3..6 {
            self.send(idle_commands(n));
            let ((applied, _), tally) = session.window(|| self.frame());
            assert_eq!(applied, 2);
            assert_eq!(
                (tally.allocs, tally.reallocs),
                (0, 0),
                "戻した後の待機のフレーム: {tally:?}"
            );
        }
        assert_eq!(
            self.buffers.capacities(),
            idle,
            "待機の大きさは伸びていない"
        );
    }
}

fn all_grown(peak: [usize; 7], idle: [usize; 7]) -> bool {
    peak.iter().zip(idle).all(|(p, i)| *p > i)
}

#[test]
fn a_talk_pile_over_the_per_frame_cap_leaves_the_work_buffers_at_the_idle_size_after_each_drain() {
    let session = AllocSession::begin();
    let (mut rig, idle) = Rig::warmed();
    let steady = rig.rx.capacity();
    rig.send_talk(pile());
    assert_eq!(
        rig.rx.capacity(),
        steady,
        "トークの山は定常の列を伸ばさない"
    );

    for (frame, expected) in [MAX_DRAIN_PER_FRAME, MAX_DRAIN_PER_FRAME, 952]
        .into_iter()
        .enumerate()
    {
        assert!(rig.rx.burst_capacity() >= 952, "山が残っている間は返さない");
        let (applied, peak) = rig.frame();
        assert_eq!(applied, expected, "{frame} 番目の取り出し");
        assert!(
            all_grown(peak, idle),
            "山の取り出しで 7 つとも伸びる: {peak:?} {idle:?}"
        );
        assert_eq!(
            rig.buffers.capacities()[..6],
            idle[..6],
            "{frame} 番目の取り出しの終わりで待機の大きさへ戻る"
        );
    }
    assert_eq!(
        rig.rx.burst_capacity(),
        0,
        "山を取り終えたフレームでトークの列を返す"
    );
    assert_eq!(rig.rx.capacity(), steady);
    rig.assert_back_to_idle(&session, idle);
    rig.assert_idle_frames_do_not_allocate(&session, idle);
}

#[test]
fn the_same_pile_through_the_steady_lane_is_kept_as_the_idle_size() {
    let (mut rig, idle) = Rig::warmed();
    let steady = rig.rx.capacity();
    rig.send(pile());
    assert!(rig.rx.capacity() > steady);
    for _ in 0..3 {
        rig.frame();
    }
    let kept = rig.buffers.capacities();
    assert!(
        all_grown(kept, idle),
        "定常の列の山は待機の大きさになる: {kept:?} {idle:?}"
    );
    assert_eq!(rig.rx.burst_capacity(), 0);
}

#[test]
fn a_frame_that_takes_idle_commands_and_a_talk_pile_together_returns_to_the_idle_size() {
    let session = AllocSession::begin();
    let (mut rig, idle) = Rig::warmed();
    rig.send(idle_commands(3));
    rig.send_talk(pile().into_iter().take(600).collect());
    rig.send(idle_commands(4));
    let (applied, peak) = rig.frame();
    assert_eq!(applied, 604);
    assert!(all_grown(peak, idle), "{peak:?} {idle:?}");
    assert_eq!(rig.rx.burst_capacity(), 0);
    rig.assert_back_to_idle(&session, idle);
    rig.assert_idle_frames_do_not_allocate(&session, idle);
}

#[test]
fn a_talk_pile_drained_before_any_idle_frame_is_not_kept_as_the_idle_size() {
    let session = AllocSession::begin();
    let mut rig = Rig::cold();
    rig.send_talk(pile().into_iter().take(600).collect());
    let (applied, peak) = rig.frame();
    assert_eq!(applied, 600);
    assert!(all_grown(peak, [0; 7]), "{peak:?}");
    assert_eq!(rig.rx.burst_capacity(), 0);
    rig.assert_back_to_idle(&session, [0; 7]);
}

#[test]
fn a_frame_that_takes_talk_commands_within_the_idle_size_does_not_allocate() {
    let session = AllocSession::begin();
    let (mut rig, idle) = Rig::warmed();
    for n in 3..6 {
        rig.send_talk(idle_commands(n));
        let ((applied, _), tally) = session.window(|| rig.frame());
        assert_eq!(applied, 2);
        assert_eq!(
            (tally.allocs, tally.reallocs),
            (0, 0),
            "トークの指令を取るフレーム: {tally:?}"
        );
        assert_eq!(rig.rx.burst_capacity(), 0);
    }
    assert_eq!(rig.buffers.capacities(), idle);
}

#[test]
fn the_reappeared_targets_are_read_once_and_an_unread_list_is_gone_at_the_next_drain() {
    let mut rig = Rig::cold();
    rig.send(idle_commands(0));
    rig.frame();
    assert_eq!(
        rig.buffers.take_reappeared().as_slice(),
        [TargetId(0)],
        "取り出しのフレームの終わりまで残る"
    );
    assert_eq!(rig.buffers.take_reappeared().as_slice(), []);

    rig.send(idle_commands(1));
    rig.frame();
    rig.frame();
    assert_eq!(rig.buffers.take_reappeared().as_slice(), []);
}
