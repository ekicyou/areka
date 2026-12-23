//! 引き継いだ選択肢と、消えた選択肢の檻: 列の順・スコープごとの消し・空の列の区切り・待ちを残す知らせ。

use super::{
    ActorKey, BarrierKind, Cue, CueCommand, CuePlayer, CuePlayerState, CueSink, Rc, RefCell,
    TalkCue, at_ms, sheet_at_zero,
};
use crate::test_support::{barrier, choice, logged_commands, ms, recording_sink, text};
use dola::cue::{PendingChoice, StepOutcome};
use dola::time::TimeSpan;

fn in_scope(scope: &str, cue: Cue) -> Cue {
    Cue {
        actor: ActorKey::from(scope),
        ..cue
    }
}

fn command(start_time: TimeSpan, scope: &str, command: CueCommand) -> Cue {
    Cue {
        actor: ActorKey::from(scope),
        start_time,
        payload: command.into(),
        duration: TimeSpan::ZERO,
    }
}

fn choice_barrier(start_time: TimeSpan) -> Cue {
    barrier(start_time, BarrierKind::WaitForChoice { timeout: None })
}

fn carried(id: &str, scope: &str) -> PendingChoice {
    PendingChoice {
        id: id.into(),
        scope: ActorKey::from(scope),
    }
}

/// 引き継いだ選択肢 `seed` を積み、`cues` を最後まで刻んだ再生機。
fn played(seed: Vec<PendingChoice>, cues: Vec<Cue>) -> CuePlayer {
    let mut player = CuePlayer::from_sheet(&sheet_at_zero(cues)).unwrap();
    player.seed_choices(seed);
    player.tick(at_ms(10_000));
    player
}

/// 引き継いだ選択肢は渡した順で列の先頭に並び、台本の選択肢はその後ろに続く。
/// どちらの ID でも解け、1 つ選べば全部の待ちが終わる。
#[test]
fn seeded_choices_come_before_the_sheet_choices_and_one_pick_ends_all() {
    for picked in ["old1", "old2", "new"] {
        let mut player = played(
            vec![carried("old1", "1"), carried("old2", "0")],
            vec![
                in_scope("1", choice(ms(0), "new", "新")),
                choice_barrier(ms(100)),
            ],
        );
        assert_eq!(player.state(), &CuePlayerState::WaitingForChoice);
        assert_eq!(
            player.pending_choices(),
            [
                carried("old1", "1"),
                carried("old2", "0"),
                carried("new", "1")
            ]
        );

        assert_eq!(player.resolve_choice(picked), Some(picked.to_string()));
        assert!(player.pending_choices().is_empty());
        player.tick(at_ms(10_000));
        assert_eq!(player.state(), &CuePlayerState::Completed);
    }
}

/// 列に選択肢が在る時に積んでも、引き継いだ方が先頭へ入る。
#[test]
fn seeding_puts_choices_at_the_head_of_a_non_empty_list() {
    let mut player = CuePlayer::from_sheet(&sheet_at_zero(vec![
        choice(ms(0), "new", "新"),
        choice_barrier(ms(100)),
    ]))
    .unwrap();
    player.tick(at_ms(0));
    player.seed_choices(vec![carried("old1", "1"), carried("old2", "1")]);
    assert_eq!(
        player.pending_choices(),
        [
            carried("old1", "1"),
            carried("old2", "1"),
            carried("new", "0")
        ]
    );
}

/// 台本に選択肢が無くても、引き継いだ選択肢が残っていれば区切りで待つ。
#[test]
fn seeded_choices_alone_hold_the_barrier() {
    let player = played(
        vec![carried("old", "1")],
        vec![text(ms(0), "追記", ms(100)), choice_barrier(ms(100))],
    );
    assert_eq!(player.state(), &CuePlayerState::WaitingForChoice);
    assert_eq!(player.pending_choices(), [carried("old", "1")]);
}

/// スコープの消去は、そのスコープの選択肢だけを（引き継いだ物も台本の物も）列から外す。
#[test]
fn clear_removes_only_the_choices_of_its_scope() {
    let mut player = played(
        vec![carried("old0", "0"), carried("old1", "1")],
        vec![
            choice(ms(0), "new0", "新0"),
            in_scope("1", choice(ms(0), "new1", "新1")),
            command(ms(50), "1", CueCommand::Clear),
            choice_barrier(ms(100)),
        ],
    );
    assert_eq!(player.state(), &CuePlayerState::WaitingForChoice);
    assert_eq!(
        player.pending_choices(),
        [carried("old0", "0"), carried("new0", "0")]
    );
    assert_eq!(
        player.resolve_choice("old1"),
        None,
        "消えた選択肢は選べない"
    );
    assert_eq!(player.resolve_choice("new0"), Some("new0".to_string()));
}

/// 選択肢の無いスコープの消去は、ほかのスコープの待ちを変えない。
#[test]
fn clear_of_another_scope_keeps_the_wait() {
    let player = played(
        vec![carried("old", "1")],
        vec![
            command(ms(0), "0", CueCommand::Clear),
            choice_barrier(ms(100)),
        ],
    );
    assert_eq!(player.state(), &CuePlayerState::WaitingForChoice);
    assert_eq!(player.pending_choices(), [carried("old", "1")]);
}

/// 選択肢が 1 つも残らなければ区切りで止まらず、同じ刻みで後ろの合図まで配って完了する。
#[test]
fn barrier_with_every_choice_cleared_does_not_stop() {
    for clears in [
        vec![
            command(ms(50), "0", CueCommand::Clear),
            command(ms(50), "1", CueCommand::Clear),
        ],
        vec![command(ms(50), "0", CueCommand::ClearAll)],
    ] {
        let mut cues = vec![in_scope("1", choice(ms(0), "new", "新"))];
        cues.extend(clears);
        cues.push(choice_barrier(ms(100)));
        cues.push(text(ms(100), "後", ms(0)));

        let mut player = CuePlayer::from_sheet(&sheet_at_zero(cues)).unwrap();
        player.seed_choices(vec![carried("old", "0")]);
        let (log, sink) = recording_sink();
        player.register_sink(sink);

        player.tick(at_ms(100));

        assert!(player.pending_choices().is_empty());
        assert_eq!(player.current_barrier(), None);
        assert_eq!(player.state(), &CuePlayerState::Completed);
        assert_eq!(
            logged_commands(&log).last(),
            Some(&CueCommand::Text("後".into()))
        );
    }
}

/// 選択肢の無い台本の選択肢の区切りは止まらずに過ぎ、完了は占有の終わりまで待つ。
#[test]
fn empty_choice_barrier_is_passed_without_completing_early() {
    let mut player = CuePlayer::from_sheet(&sheet_at_zero(vec![
        choice_barrier(ms(100)),
        text(ms(100), "後", ms(200)),
    ]))
    .unwrap();
    assert_eq!(player.step(at_ms(100)), StepOutcome::Passed);
    assert_eq!(player.step(at_ms(100)), StepOutcome::Delivered);
    assert_eq!(player.step(at_ms(100)), StepOutcome::Idle);
    assert_eq!(player.state(), &CuePlayerState::Playing);
    assert_eq!(player.step(at_ms(300)), StepOutcome::Completed);
}

/// 同じ時刻の消去と選択肢は、合図の並びの順に効く: 消去より後ろの選択肢は残る。
#[test]
fn clear_and_choice_at_the_same_time_apply_in_cue_order() {
    for clear in [CueCommand::Clear, CueCommand::ClearAll] {
        let player = played(
            vec![carried("old", "1")],
            vec![
                command(ms(0), "1", clear.clone()),
                in_scope("1", choice(ms(0), "after", "後")),
                choice_barrier(ms(0)),
            ],
        );
        assert_eq!(player.state(), &CuePlayerState::WaitingForChoice);
        assert_eq!(player.pending_choices(), [carried("after", "1")]);

        let player = played(
            vec![],
            vec![
                in_scope("1", choice(ms(0), "before", "前")),
                command(ms(0), "1", clear),
                choice_barrier(ms(0)),
            ],
        );
        assert_eq!(player.state(), &CuePlayerState::Completed);
    }
}

struct KeptSink {
    id: usize,
    log: Rc<RefCell<Vec<usize>>>,
}

impl CueSink for KeptSink {
    fn emit(&mut self, _cue: TalkCue) {}

    fn choice_wait_kept(&mut self) {
        self.log.borrow_mut().push(self.id);
    }
}

/// `announce_choice_wait_kept` は全部の受け手へ登録順に 1 回ずつ配り、待ちも選択肢も変えない。
#[test]
fn announce_choice_wait_kept_reaches_every_sink_once_and_keeps_the_wait() {
    let mut player = CuePlayer::from_sheet(&sheet_at_zero(vec![
        in_scope("1", choice(ms(0), "a", "A")),
        choice_barrier(ms(100)),
    ]))
    .unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for id in 0..3 {
        player.register_sink(Box::new(KeptSink {
            id,
            log: log.clone(),
        }));
    }
    player.tick(at_ms(10_000));
    player.announce_choice_wait();
    assert!(log.borrow().is_empty(), "再生と待ちの始まりでは配らない");

    player.announce_choice_wait_kept();

    assert_eq!(*log.borrow(), [0, 1, 2]);
    assert_eq!(player.state(), &CuePlayerState::WaitingForChoice);
    assert_eq!(player.pending_choices(), [carried("a", "1")]);
}
