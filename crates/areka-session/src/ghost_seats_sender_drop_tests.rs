//! 席のゴーストの送り手（kanade と seriko）が落ちる時点のテスト。
//!
//! 送り手が残っていないことは、受信端が切れたことで見る（どこかに複製が残れば切れない）。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use areka_ghost::sink::{BootCueSink, BootKey};
use areka_ghost::ticker::TickerMsg;
use areka_interface::cue_sinks::ScriptCueSinks;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute};
use areka_interface::seat_ghost::{seat_ghost_mut, seat_kanade, seat_seriko};
use areka_kanade::KanadeMsg;
use dola::cue::{CueSink, TalkCue};
use log_capture_kit::capture;
use sample_ghost_kit::SampleRoot;

use super::*;
use crate::body_systems::NO_BODY;
use crate::ghost_seats_shutdown::{shutdown_all_seats, take_seats_for_exit};
use crate::ghost_seats_test_support::{SerikoEnd, watched_seriko};
use crate::ghost_session::shell_balloon_switch_session_lap_test_support::pump_messages;
use crate::ghost_switch_test_support::{FakeShiori, RigSample, SwitchRig, standard_script};

/// 送り手の先の端。
struct Ends {
    kanade: Receiver<KanadeMsg>,
    seriko: SerikoEnd,
}

impl Ends {
    fn kanade_gone(&self) -> bool {
        matches!(self.kanade.try_recv(), Err(TryRecvError::Disconnected))
    }

    /// (kanade の受信端が切れた・seriko の受信端が切れた)
    fn gone(&self) -> (bool, bool) {
        (self.kanade_gone(), self.seriko.disconnected())
    }
}

/// 偽の kanade と本物の seriko の送り手を 1 本ずつ持つセッション。
fn session(name: &str) -> (GhostSession, Ends) {
    let (kanade_tx, kanade) = mpsc::channel();
    let (sink, seriko) = watched_seriko();
    let session = GhostSession::for_test(Some(kanade_tx), PathBuf::from("ghosts").join(name))
        .with_seriko_sink(sink);
    (session, Ends { kanade, seriko })
}

fn empty_seat(world: &mut World, name: &str) -> GhostSeatId {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

fn seated(world: &mut World, name: &str) -> (GhostSeatId, Ends) {
    let seat = empty_seat(world, name);
    let (session, ends) = session(name);
    store_session(world, seat, session);
    (seat, ends)
}

/// (席のゴーストの表に在る・セッションの表に在る)
fn held(world: &World, seat: GhostSeatId) -> (bool, bool) {
    (
        seat_ghost(world, seat).is_some(),
        world
            .get_non_send::<GhostSeats>()
            .is_some_and(|seats| seats.get(seat).is_some()),
    )
}

/// 取り出しても送り手は落ちず、据え直すとまた両方の表に在る。
#[test]
fn storing_fills_both_tables_and_taking_empties_both() {
    let mut world = World::new();
    let (seat, ends) = seated(&mut world, "a");
    let stored = held(&world, seat);

    let taken = take_session(&mut world, seat).expect("席に居たセッション");
    let after_take = held(&world, seat);
    store_session(&mut world, seat, taken);
    let restored = held(&world, seat);
    let kanade_kept = !ends.kanade_gone();

    let _ = take_session(&mut world, seat)
        .expect("据え直したセッション")
        .shutdown(CloseReason::System);

    assert_eq!(
        (stored, after_take, restored),
        ((true, true), (false, false), (true, true))
    );
    assert!(kanade_kept, "取り出しと据え直しでは送り手は落ちない");
    assert_eq!(ends.gone(), (true, true));
}

#[test]
fn a_seat_held_by_only_one_table_is_logged_and_left_in_neither() {
    for ghost_only in [true, false] {
        let mut world = World::new();
        let seat = empty_seat(&mut world, "a");
        let (GhostSession { ghost, seated }, ends) = session("a");
        world.insert_non_send(GhostSeats::default());
        if ghost_only {
            put_in_seat_map(&mut world, seat, ghost);
        } else {
            drop(ghost);
            world.non_send_mut::<GhostSeats>().put(seat, seated);
        }
        let before = held(&world, seat);

        let (taken, events) = capture(|| take_session(&mut world, seat));

        assert_eq!(before, (ghost_only, !ghost_only));
        assert!(taken.is_none(), "ghost_only={ghost_only}");
        assert_eq!(held(&world, seat), (false, false), "{ghost_only}");
        let logged: Vec<_> = events
            .iter()
            .filter(|e| e.field_str("event") == Some("seat_tables_disagree"))
            .map(|e| (e.level, e.field("has_ghost")))
            .collect();
        assert_eq!(
            logged,
            [(
                tracing::Level::ERROR,
                Some(if ghost_only { "true" } else { "false" })
            )]
        );
        assert_eq!(ends.gone(), (true, true), "ghost_only={ghost_only}");
    }
}

#[test]
fn unseating_drops_the_senders_once_the_session_is_down() {
    let mut world = World::new();
    let (seat, ends) = seated(&mut world, "a");

    let session = unseat(&mut world, seat).expect("降ろした席のセッション");
    let after_unseat = (held(&world, seat), ends.kanade_gone());
    let (result, _) = session.detach_for_reap().finish(CloseReason::System, None);

    assert_eq!(after_unseat, ((false, false), false));
    assert!(result.is_ok());
    assert_eq!(ends.gone(), (true, true));
}

#[test]
fn forgetting_a_seated_seat_drops_both_senders() {
    let mut world = World::new();
    install(&mut world);
    let (seat, ends) = seated(&mut world, "a");

    forget_seat(&mut world, seat);

    assert_eq!(held(&world, seat), (false, false));
    assert_eq!(ends.gone(), (true, true));
}

#[test]
fn taking_every_seat_for_exit_drops_the_senders_when_they_go_down() {
    let mut world = World::new();
    let (a, a_ends) = seated(&mut world, "a");
    let (b, b_ends) = seated(&mut world, "b");

    let seats = take_seats_for_exit(&mut world);
    let after_take = (
        held(&world, a),
        held(&world, b),
        a_ends.kanade_gone() || b_ends.kanade_gone(),
    );
    let down = shutdown_all_seats(seats, CloseReason::System, None);

    assert_eq!(after_take, ((false, false), (false, false), false));
    assert!(down.result.is_ok());
    assert_eq!(
        (a_ends.gone(), b_ends.gone()),
        ((true, true), (true, true)),
        "(a・b)"
    );
}

#[test]
fn splitting_off_the_runtime_drops_kanade_and_keeps_seriko() {
    let mut world = World::new();
    let (seat, ends) = seated(&mut world, "a");

    let _ = seat_ghost_mut(&mut world, seat)
        .expect("席のゴースト")
        .split_runtime();

    assert!(ends.kanade_gone(), "kanade の送り手は外した時に落ちる");
    assert!(seat_kanade(&world, seat).is_none());
    assert!(
        seat_seriko(&world, seat).is_some_and(|sink| sink.close().is_ok()),
        "seriko の送り手は席に残り、受信端も生きている"
    );
}

/// 降ろす最初の段で loop ticker と seriko の送り手が落ち、kanade の送り手は残りを降ろし終えるまで残る。
#[test]
fn detaching_drops_seriko_at_once_and_kanade_when_the_rest_is_down() {
    let (mut session, ends) = session("a");
    let (ticker, ticker_rx) = mpsc::channel();
    session.seated.loop_ticker = Some(ticker);

    let remains = session.detach_for_reap();

    assert!(ends.seriko.disconnected());
    assert!(matches!(ticker_rx.try_recv(), Ok(TickerMsg::Close)));
    assert!(matches!(
        ticker_rx.try_recv(),
        Err(TryRecvError::Disconnected)
    ));
    assert!(!ends.kanade_gone(), "kanade の送り手は残りが持つ");

    assert!(remains.finish(CloseReason::System, None).0.is_ok());
    assert!(ends.kanade_gone());
}

/// 起動の鍵を受けたとき（seriko を起こした後で実行系を起こす前）に、起動の起点を消す受け口。
struct OriginEraser(PathBuf);

impl CueSink for OriginEraser {
    fn emit(&mut self, _cue: TalkCue) {}
}

impl BootCueSink for OriginEraser {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self(self.0.clone()))
    }

    fn bind_boot(&mut self, _boot: BootKey) {
        std::fs::remove_file(&self.0).expect("起動の起点を消す");
    }
}

/// seriko を起こした後で実行系を起こせなければ、起こしたアクターは全部終わり、返るセッションは送り手を持たない。
///
/// 窓の中で起こしたアクターは窓の受け手の写しを持つので、受け手が消えたことで seriko が終わったと分かる。
#[test]
fn a_failed_boot_leaves_no_sender() {
    let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let mut rig = SwitchRig::with(
        RigSample::of(sample),
        NO_BODY,
        vec![(
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
        )],
    );
    let origin = rig.cfg("A").ghost_root.join("ghost/master/descript.txt");
    rig.world
        .get_resource_or_init::<ScriptCueSinks>()
        .register(Box::new(OriginEraser(origin)));
    let dir = rig.cfg("A").balloon_root;
    let balloon = BalloonDecision {
        route: BalloonRoute::Companion,
        folder: dir.file_name().map(|n| n.to_string_lossy().into_owned()),
        dir,
    };

    let ((session, window), events) = capture(|| {
        let session = rig.boot_unseated("A", balloon);
        let window = tracing::dispatcher::get_default(|d| d.downgrade());
        (session, window)
    });

    let seriko_started = events
        .iter()
        .any(|e| e.message().contains("SERIKO ループ乱数 seed"));
    let boot_failed = events
        .iter()
        .any(|e| e.field_str("event") == Some("runtime_boot_origin_missing"));
    assert_eq!(
        (seriko_started, boot_failed),
        (true, true),
        "(seriko を起こす所まで進んだ・実行系の起動で失敗した): {events:?}"
    );
    assert!(session.ghost.kanade().is_none());
    assert!(session.ghost.seriko().is_none());
    assert!(
        rig.wait_for(|| {
            // 文字の層の受け手（UI スレッドのタスク）も写しを持ち、メッセージを配ると終わる。
            pump_messages();
            window.upgrade().is_none()
        }),
        "起動の間に起こしたアクターが残っている"
    );
}
