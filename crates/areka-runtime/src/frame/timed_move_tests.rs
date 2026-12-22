//! 時間つきの移動の始まり・途中・終わりの檻（席の窓の足場・差し込んだ時刻）。

use std::sync::mpsc::{Receiver, channel};

use areka_emo_compose::ScaleRatio;
use areka_kanade::talk::{FlowId, ReleaseLine};
use areka_placement::diag::WindowKind;
use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::follow::{Anchored, OsuwariSeat, ShownShellScale, begin_osuwari};
use areka_placement::osuwari_args::OsuwariSpec;
use areka_placement::resolver::{Anchor, PointPx};
use areka_placement::seat::GhostSeatId;
use areka_placement::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};
use areka_sakura::{EasingChoice, TalkId};
use areka_sylphya::PersistKey;
use bevy_ecs::prelude::Entity;
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use wintf::ecs::{FrameTime, SizeI, WindowDragging, WindowPos};

use super::super::persist_test_support::PersistStore;
use super::super::run_move_drain_with;
use super::super::shared_test_support::{LOW_DPI, steady_harness, wiring};
use super::super::test_support::{
    FakeReports, FrameHarness, all_shown, capture_logs, pos_of, s2_monitors_with_work_area,
    s2_taskbar_hidden_work_area, zero_clock,
};
use super::super::timed_window::{TimedRequest, TimedWindows, run_timed_window_phase};
use super::super::transition_test_support::{settle_at, writes_for};
use super::super::work_area_sync::resnap_for_work_area_change;
use super::{MoveEndKind, MoveEnded};
use crate::move_cue::{
    CueStamp, MotionSpec, MoveMode, PositionCue, ReleaseToken, apply_move_directive,
    parse_move_directive,
};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn motion(duration: TimeSpan) -> MotionSpec {
    MotionSpec {
        duration,
        easing: EasingChoice::Linear,
    }
}

fn stamp(fire_time: TimePoint) -> CueStamp {
    CueStamp {
        fire_time,
        flow: Some(FlowId::Main(TalkId(7))),
    }
}

fn token() -> (ReleaseToken, Receiver<(FlowId, TimePoint)>) {
    let (tx, rx) = channel();
    let line = ReleaseLine::new(move |flow, at| tx.send((flow, at)).is_ok());
    (
        ReleaseToken::for_test(FlowId::Main(TalkId(7)), line, zero_clock()),
        rx,
    )
}

fn tokens(args: &[String]) -> Vec<String> {
    let mut all = args.to_vec();
    all.push("--base=global".to_string());
    all
}

/// `scope` の窓を原点基準の `args`（`--X=…` など）へ `duration` で動かす、ID つきの非同期の移動。
fn timed_move(scope: u32, args: &[String], duration: TimeSpan, fire: TimePoint) -> TimedRequest {
    TimedRequest::Move {
        directive: parse_move_directive(scope, &tokens(args)).directive,
        motion: motion(duration),
        mode: MoveMode::Async {
            event: Some("OnDone".into()),
        },
        stamp: stamp(fire),
        release: None,
        k: ScaleRatio::ONE,
    }
}

fn x_to(x: i32) -> Vec<String> {
    vec![format!("--X={x}")]
}

fn at(harness: &FrameHarness, scope: usize) -> PointPx {
    let p = pos_of(&harness.world, harness.char_window(scope)).expect("位置がある");
    PointPx { x: p.x, y: p.y }
}

fn advance(timed: &mut TimedWindows, harness: &mut FrameHarness, now_ms: i64) -> Vec<MoveEnded> {
    timed.advance(&mut harness.world, SEAT, at_ms(now_ms)).ended
}

fn events<'a>(logs: &'a [String], name: &str) -> Vec<&'a String> {
    let needle = format!("event=\"{name}\"");
    logs.iter().filter(|l| l.contains(&needle)).collect()
}

/// 両方の窓を自由な向きにした定常のハーネス（吸い付きが行き先を変えない）。
fn free_harness() -> FrameHarness {
    let mut harness = steady_harness();
    for scope in [0, 1] {
        let window = harness.char_window(scope);
        harness
            .world
            .entity_mut(window)
            .insert(Anchored(Anchor::Free));
    }
    harness
}

/// 組 0・1 を作る。
fn sticky_pair(harness: &mut FrameHarness) {
    seed_sticky_descript(&mut harness.world, SEAT, None);
    let members = ["0", "1"].map(String::from);
    assert!(apply_set_sticky(&mut harness.world, SEAT, &members));
}

fn delta(now: PointPx, before: PointPx) -> PointPx {
    PointPx {
        x: now.x - before.x,
        y: now.y - before.y,
    }
}

/// 相 15 を通った合図は、同じフレームの相 15b で発火時刻から数えた途中の位置に書かれる。
#[test]
fn the_mid_position_counted_from_the_fire_time_is_written_in_the_same_frame() {
    let mut harness = free_harness();
    let start = at(&harness, 1).x;
    let (tx, mut wiring) = wiring();
    tx.send(PositionCue::Move {
        directive: parse_move_directive(1, &tokens(&x_to(start + 1000))).directive,
        motion: motion(ms(1000)),
        mode: MoveMode::Async { event: None },
        stamp: stamp(at_ms(0)),
        release: None,
    })
    .expect("送れる");
    harness.world.insert_resource(FrameTime(at_ms(250)));

    run_move_drain_with(&wiring, &all_shown, SEAT, &mut harness.world);
    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);

    assert_eq!(at(&harness, 1).x, start + 250);
}

/// 預かった後に放した合図も、放したフレームでなく発火時刻から数える。
#[test]
fn a_held_cue_released_later_still_counts_from_its_fire_time() {
    let mut harness = free_harness();
    let start = at(&harness, 1).x;
    let (tx, mut wiring) = wiring();
    tx.send(PositionCue::Move {
        directive: parse_move_directive(1, &tokens(&x_to(start + 1000))).directive,
        motion: motion(ms(1000)),
        mode: MoveMode::Async { event: None },
        stamp: stamp(at_ms(0)),
        release: None,
    })
    .expect("送れる");
    let not_shown = |_scope: u32| None::<ScaleRatio>;

    harness.world.insert_resource(FrameTime(at_ms(100)));
    run_move_drain_with(&wiring, &not_shown, SEAT, &mut harness.world);
    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);
    assert_eq!(at(&harness, 1).x, start, "預かっている間は動かない");

    harness.world.insert_resource(FrameTime(at_ms(400)));
    run_move_drain_with(&wiring, &all_shown, SEAT, &mut harness.world);
    run_timed_window_phase(&mut wiring, SEAT, &mut harness.world);
    assert_eq!(at(&harness, 1).x, start + 400);
}

/// 組の相方は途中のたびに同じ量動き、最後は残りだけ動く。位置の記憶は書かない。
#[test]
fn the_partner_moves_by_the_same_amount_and_no_position_is_remembered() {
    let mut harness = free_harness();
    sticky_pair(&mut harness);
    let store = PersistStore::fake();
    store.wire(&mut harness.world);
    let (target0, partner0) = (at(&harness, 1), at(&harness, 0));
    let mut timed = TimedWindows::default();
    let args = [
        format!("--X={}", target0.x + 1000),
        format!("--Y={}", target0.y + 100),
    ];
    timed.accept(timed_move(1, &args, ms(1000), at_ms(0)));

    for now in [250, 600, 1000] {
        advance(&mut timed, &mut harness, now);
        assert_eq!(
            delta(at(&harness, 0), partner0),
            delta(at(&harness, 1), target0),
            "{now} ms"
        );
    }
    assert_eq!(
        at(&harness, 1),
        PointPx {
            x: target0.x + 1000,
            y: target0.y + 100
        }
    );

    let remembered = store.load();
    assert!(
        !remembered
            .keys()
            .any(|k| matches!(k, PersistKey::WindowPos { .. })),
        "{remembered:?}"
    );
}

#[test]
fn ignore_sticky_window_leaves_the_partner_during_and_at_the_end() {
    let mut harness = free_harness();
    sticky_pair(&mut harness);
    let (target0, partner0) = (at(&harness, 1), at(&harness, 0));
    let mut timed = TimedWindows::default();
    let args = [
        format!("--X={}", target0.x + 1000),
        "--option=ignore-sticky-window".to_string(),
    ];
    timed.accept(timed_move(1, &args, ms(1000), at_ms(0)));

    advance(&mut timed, &mut harness, 500);
    assert_eq!(at(&harness, 1).x, target0.x + 500);
    assert_eq!(at(&harness, 0), partner0);

    advance(&mut timed, &mut harness, 1000);
    assert_eq!(at(&harness, 1).x, target0.x + 1000);
    assert_eq!(at(&harness, 0), partner0);
}

fn seated_scope1(harness: &mut FrameHarness) -> Entity {
    harness.set_monitor_sources_for_dpi(96);
    let window = harness.char_window(1);
    harness
        .world
        .entity_mut(window)
        .insert(ShownShellScale(ScaleRatio::ONE));
    let spec = OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    };
    assert!(begin_osuwari(
        &mut harness.world,
        SEAT,
        1,
        window,
        spec,
        true,
        &[]
    ));
    window
}

/// お座りの窓は途中では確定せず、着いたときに 1 回だけ確定し、`move_applied` は時間つきの印つきで 1 行。
#[test]
fn a_seated_window_commits_its_seat_once_on_arrival() {
    let mut harness = free_harness();
    let window = seated_scope1(&mut harness);
    let seat0 = harness.world.get::<OsuwariSeat>(window).unwrap().clone();
    assert!(seat0.last_placed.is_some(), "前提: 座っている");
    let start = at(&harness, 1);
    let mut timed = TimedWindows::default();
    timed.accept(timed_move(1, &x_to(start.x - 100), ms(1000), at_ms(0)));

    let mid = capture_logs(|| {
        advance(&mut timed, &mut harness, 500);
    });
    assert_eq!(at(&harness, 1).x, start.x - 50);
    let seat_mid = harness.world.get::<OsuwariSeat>(window).unwrap();
    assert_eq!(seat_mid.last_placed, seat0.last_placed, "途中は確定しない");
    assert_eq!(seat_mid.ratio, seat0.ratio);
    assert!(events(&mid, "move_applied").is_empty(), "{mid:?}");

    let end = capture_logs(|| {
        advance(&mut timed, &mut harness, 1000);
    });
    let landed = at(&harness, 1);
    assert_eq!(landed.x, start.x - 100);
    assert_eq!(
        harness
            .world
            .get::<OsuwariSeat>(window)
            .unwrap()
            .last_placed,
        Some(landed)
    );
    let applied = events(&end, "move_applied");
    assert_eq!(applied.len(), 1, "{end:?}");
    assert!(applied[0].contains("timed=true"), "{end:?}");
}

/// 同じ形の窓を瞬時の移動で `x` へ置いたときのお座りの状態。
fn seat_after_instant_move_to(args: &[String]) -> OsuwariSeat {
    let mut harness = free_harness();
    let window = seated_scope1(&mut harness);
    let directive = parse_move_directive(1, &tokens(args)).directive;
    assert!(apply_move_directive(
        &mut harness.world,
        SEAT,
        &directive,
        ScaleRatio::ONE
    ));
    harness.world.get::<OsuwariSeat>(window).unwrap().clone()
}

/// 止めたお座りの窓は、止めた位置で比率と前回の位置を確定する（始まりに求めた行き先のものではない）。
#[test]
fn a_canceled_seated_window_commits_the_position_it_stopped_at() {
    let mut harness = free_harness();
    let window = seated_scope1(&mut harness);
    let start = at(&harness, 1);
    let mut timed = TimedWindows::default();
    timed.accept(timed_move(1, &x_to(start.x - 100), ms(1000), at_ms(0)));
    advance(&mut timed, &mut harness, 400);
    timed.accept(TimedRequest::MoveCancel {
        scope: 1,
        stamp: stamp(at_ms(300)),
    });

    let logs = capture_logs(|| {
        advance(&mut timed, &mut harness, 450);
    });

    let landed = at(&harness, 1);
    assert_eq!(landed.x, start.x - 30);
    let seat = harness.world.get::<OsuwariSeat>(window).unwrap();
    assert_eq!(seat.last_placed, Some(landed));
    assert_eq!(
        seat.ratio,
        seat_after_instant_move_to(&x_to(start.x - 30)).ratio
    );
    assert_eq!(events(&logs, "move_applied").len(), 1, "{logs:?}");
}

/// 横だけを書き直した移動で、前の移動から続いた縦の行き先へ着いたら、着いた位置で確定する。
#[test]
fn a_seated_window_commits_the_landed_position_when_an_axis_continues() {
    let mut harness = free_harness();
    harness.set_monitor_sources_for_dpi(96);
    let window = harness.char_window(1);
    harness
        .world
        .entity_mut(window)
        .insert(ShownShellScale(ScaleRatio::ONE));
    let spec = OsuwariSpec {
        xmove: true,
        ymove: true,
        ..OsuwariSpec::default()
    };
    assert!(begin_osuwari(
        &mut harness.world,
        SEAT,
        1,
        window,
        spec,
        true,
        &[]
    ));
    let s = at(&harness, 1);
    let mut timed = TimedWindows::default();
    let first = [format!("--X={}", s.x - 200), format!("--Y={}", s.y - 100)];
    timed.accept(timed_move(1, &first, ms(1000), at_ms(0)));
    advance(&mut timed, &mut harness, 500);
    assert_eq!(at(&harness, 1).y, s.y - 50, "前提: 縦が動いている");
    timed.accept(timed_move(1, &x_to(s.x - 300), ms(1000), at_ms(500)));

    advance(&mut timed, &mut harness, 1500);

    let landed = at(&harness, 1);
    assert_eq!(
        landed,
        PointPx {
            x: s.x - 300,
            y: s.y - 100
        }
    );
    assert!(!timed.moving(1));
    assert_eq!(
        harness
            .world
            .get::<OsuwariSeat>(window)
            .unwrap()
            .last_placed,
        Some(landed)
    );
}

/// 止める指令の発火時刻に移動が着いていれば、止めずに着いた種で確定する。
#[test]
fn a_cancel_fired_after_the_move_ended_reports_arrival() {
    let mut harness = free_harness();
    let start = at(&harness, 1).x;
    let mut timed = TimedWindows::default();
    timed.accept(timed_move(1, &x_to(start + 1000), ms(1000), at_ms(0)));
    timed.accept(TimedRequest::MoveCancel {
        scope: 1,
        stamp: stamp(at_ms(1200)),
    });

    let ended = advance(&mut timed, &mut harness, 1300);

    assert_eq!(at(&harness, 1).x, start + 1000);
    assert!(!timed.moving(1));
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].kind, MoveEndKind::Arrived);
    assert_eq!(ended[0].elapsed, ms(1000));
    assert_eq!(ended[0].remaining, Some(PointPx { x: 0, y: 0 }));
}

/// 止める指令はその時刻の位置で確定し、止めた知らせの種を返す。
#[test]
fn cancel_lands_at_the_value_of_its_fire_time() {
    let mut harness = free_harness();
    let start = at(&harness, 1).x;
    let mut timed = TimedWindows::default();
    timed.accept(timed_move(1, &x_to(start + 1000), ms(1000), at_ms(0)));
    advance(&mut timed, &mut harness, 400);
    assert_eq!(at(&harness, 1).x, start + 400);
    timed.accept(TimedRequest::MoveCancel {
        scope: 1,
        stamp: stamp(at_ms(300)),
    });

    let ended = advance(&mut timed, &mut harness, 450);

    assert_eq!(at(&harness, 1).x, start + 300);
    assert!(!timed.moving(1));
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].kind, MoveEndKind::Canceled);
    assert_eq!(ended[0].elapsed, ms(300));
    assert_eq!(ended[0].remaining.expect("窓がある").x, 700);
}

/// ドラッグの始まった窓は窓へ書かずに今の位置で止まる。
#[test]
fn a_drag_stops_the_move_where_the_window_is_without_writing() {
    let mut harness = free_harness();
    let start = at(&harness, 1).x;
    let mut timed = TimedWindows::default();
    let (release, released) = token();
    let TimedRequest::Move {
        directive,
        motion,
        stamp,
        k,
        ..
    } = timed_move(1, &x_to(start + 1000), ms(1000), at_ms(0))
    else {
        unreachable!()
    };
    timed.accept(TimedRequest::Move {
        directive,
        motion,
        mode: MoveMode::Sync { event: None },
        stamp,
        release: Some(release),
        k,
    });
    advance(&mut timed, &mut harness, 250);
    let window = harness.char_window(1);
    harness.world.entity_mut(window).insert(WindowDragging);

    let logs = capture_logs(|| {
        let ended = advance(&mut timed, &mut harness, 500);
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].kind, MoveEndKind::Dragged);
        assert_eq!(ended[0].position.expect("窓がある").x, start + 250);
        assert_eq!(ended[0].elapsed, ms(500));
    });

    assert_eq!(at(&harness, 1).x, start + 250);
    assert!(!timed.moving(1));
    assert!(events(&logs, "move_applied").is_empty(), "{logs:?}");
    assert!(released.try_recv().is_ok(), "区切りを解く");
}

/// 次の移動が横だけを書けば、前の移動の縦の変化は前の長さと行き先のまま続く。
#[test]
fn a_replacement_writing_only_x_keeps_the_running_y() {
    let mut harness = free_harness();
    let s = at(&harness, 1);
    let mut timed = TimedWindows::default();
    let first = [format!("--X={}", s.x + 1000), format!("--Y={}", s.y + 1000)];
    timed.accept(timed_move(1, &first, ms(1000), at_ms(0)));
    advance(&mut timed, &mut harness, 500);
    timed.accept(timed_move(1, &x_to(s.x - 500), ms(1000), at_ms(500)));

    let ended = advance(&mut timed, &mut harness, 750);
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].kind, MoveEndKind::Replaced);
    assert_eq!(
        at(&harness, 1),
        PointPx {
            x: s.x + 500 - 250,
            y: s.y + 750
        }
    );

    advance(&mut timed, &mut harness, 1000);
    assert_eq!(at(&harness, 1).y, s.y + 1000, "縦は前の行き先で着く");
    assert!(timed.moving(1));

    let ended = advance(&mut timed, &mut harness, 1500);
    assert_eq!(
        at(&harness, 1),
        PointPx {
            x: s.x - 500,
            y: s.y + 1000
        }
    );
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].kind, MoveEndKind::Arrived);
    assert_eq!(ended[0].remaining, Some(PointPx { x: 0, y: 0 }));
    assert_eq!(ended[0].elapsed, ms(1000));
}

/// 発火時刻までに着いていた前の移動は、次の移動の前に行き先へ着いた種として確定する。
#[test]
fn a_previous_move_finished_before_the_next_fire_time_lands_as_arrived() {
    let mut harness = free_harness();
    let s = at(&harness, 1);
    let mut timed = TimedWindows::default();
    timed.accept(timed_move(1, &x_to(s.x + 500), ms(500), at_ms(0)));
    advance(&mut timed, &mut harness, 400);
    timed.accept(timed_move(
        1,
        &[format!("--Y={}", s.y + 100)],
        ms(1000),
        at_ms(600),
    ));

    let ended = advance(&mut timed, &mut harness, 700);

    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].kind, MoveEndKind::Arrived);
    assert_eq!(ended[0].elapsed, ms(500));
    assert_eq!(
        at(&harness, 1),
        PointPx {
            x: s.x + 500,
            y: s.y + 10
        }
    );
}

fn instant_cue(scope: u32, args: &[String], fire: TimePoint, event: Option<&str>) -> PositionCue {
    PositionCue::Move {
        directive: parse_move_directive(scope, &tokens(args)).directive,
        motion: motion(TimeSpan::ZERO),
        mode: MoveMode::Async {
            event: event.map(Into::into),
        },
        stamp: stamp(fire),
        release: None,
    }
}

fn timed_cue(scope: u32, args: &[String], duration: TimeSpan, fire: TimePoint) -> PositionCue {
    PositionCue::Move {
        directive: parse_move_directive(scope, &tokens(args)).directive,
        motion: motion(duration),
        mode: MoveMode::Async {
            event: Some("OnDone".into()),
        },
        stamp: stamp(fire),
        release: None,
    }
}

/// 相 15 と相 15b を `now_ms` のフレームで 1 回ずつ回し、終わった移動の種を返す。
fn frame_at(
    wiring: &super::super::RuntimeWiring,
    harness: &mut FrameHarness,
    now_ms: i64,
) -> Vec<MoveEnded> {
    harness.world.insert_resource(FrameTime(at_ms(now_ms)));
    run_move_drain_with(wiring, &all_shown, SEAT, &mut harness.world);
    wiring
        .timed
        .borrow_mut()
        .advance(&mut harness.world, SEAT, at_ms(now_ms))
        .ended
}

/// 瞬時の移動は走っている移動を発火時刻で置き換え、ID があれば経過 0・残り 0 の着いた種を作る。
#[test]
fn an_instant_move_replaces_the_running_move_and_reports_arrival_at_once() {
    let mut harness = free_harness();
    let s = at(&harness, 1).x;
    let (tx, wiring) = wiring();
    tx.send(timed_cue(1, &x_to(s + 1000), ms(1000), at_ms(0)))
        .expect("送れる");
    frame_at(&wiring, &mut harness, 400);
    assert_eq!(at(&harness, 1).x, s + 400, "前提: 動いている");

    tx.send(instant_cue(1, &x_to(s - 100), at_ms(500), Some("OnPut")))
        .expect("送れる");
    let ended = frame_at(&wiring, &mut harness, 500);

    assert_eq!(at(&harness, 1).x, s - 100);
    assert!(!wiring.timed.borrow().moving(1));
    let kinds: Vec<_> = ended.iter().map(|e| e.kind).collect();
    assert_eq!(kinds, [MoveEndKind::Replaced, MoveEndKind::Arrived]);
    assert_eq!(ended[0].elapsed, ms(500));
    assert_eq!(ended[1].position.expect("窓がある").x, s - 100);
    assert_eq!(ended[1].remaining, Some(PointPx { x: 0, y: 0 }));
    assert_eq!(ended[1].elapsed, TimeSpan::ZERO);

    frame_at(&wiring, &mut harness, 1200);
    assert_eq!(at(&harness, 1).x, s - 100, "止めた移動は書き戻さない");
}

/// ID の無い瞬時の移動は種を作らない。
#[test]
fn an_instant_move_without_an_id_leaves_no_seed() {
    let mut harness = free_harness();
    let s = at(&harness, 1).x;
    let (tx, wiring) = wiring();
    tx.send(instant_cue(1, &x_to(s + 30), at_ms(0), None))
        .expect("送れる");

    let ended = frame_at(&wiring, &mut harness, 0);

    assert_eq!(at(&harness, 1).x, s + 30);
    assert!(ended.is_empty(), "{ended:?}");
}

/// 同じフレームに届いた、先に発火した時間つきの移動も、後の瞬時の移動に止められる。
#[test]
fn an_instant_move_stops_a_timed_move_fired_earlier_in_the_same_frame() {
    let mut harness = free_harness();
    let s = at(&harness, 1).x;
    let (tx, wiring) = wiring();
    tx.send(timed_cue(1, &x_to(s + 1000), ms(1000), at_ms(0)))
        .expect("送れる");
    tx.send(instant_cue(1, &x_to(s - 100), at_ms(100), None))
        .expect("送れる");

    let ended = frame_at(&wiring, &mut harness, 300);

    assert_eq!(at(&harness, 1).x, s - 100);
    assert!(!wiring.timed.borrow().moving(1));
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(ended[0].kind, MoveEndKind::Replaced);
    assert_eq!(ended[0].elapsed, ms(100));
}

/// 横だけを書いた瞬時の移動は前の移動を置き換えた種で終え（札もそこで解く）、縦の変化だけを前の
/// 行き先へ続ける。続いた縦が着いても前の ID の種は出ない。
#[test]
fn an_instant_move_writing_only_x_replaces_the_move_and_keeps_the_running_y() {
    let mut harness = free_harness();
    let s = at(&harness, 1);
    let (tx, wiring) = wiring();
    let both = [format!("--X={}", s.x + 1000), format!("--Y={}", s.y + 1000)];
    let (release, released) = token();
    tx.send(PositionCue::Move {
        directive: parse_move_directive(1, &tokens(&both)).directive,
        motion: motion(ms(1000)),
        mode: MoveMode::Sync {
            event: Some("OnDone".into()),
        },
        stamp: stamp(at_ms(0)),
        release: Some(release),
    })
    .expect("送れる");
    frame_at(&wiring, &mut harness, 400);
    assert!(released.try_recv().is_err(), "前提: 動いている間は解かない");

    tx.send(instant_cue(1, &x_to(s.x - 100), at_ms(500), Some("OnPut")))
        .expect("送れる");
    let ended = frame_at(&wiring, &mut harness, 500);
    let kinds: Vec<_> = ended.iter().map(|e| e.kind).collect();
    assert_eq!(kinds, [MoveEndKind::Replaced, MoveEndKind::Arrived]);
    assert_eq!(
        ended[0].mode,
        MoveMode::Sync {
            event: Some("OnDone".into())
        }
    );
    assert_eq!(ended[0].elapsed, ms(500));
    assert_eq!(
        ended[0].remaining,
        Some(PointPx {
            x: 1100,
            y: 1000 - 400
        }),
        "元の行き先 − 置いた位置"
    );
    assert_eq!(ended[1].position.expect("窓がある").x, s.x - 100);
    assert_eq!(ended[1].remaining, Some(PointPx { x: 0, y: 0 }));
    assert!(ended[0].release.is_some(), "置き換えた種が札を運ぶ");
    assert!(released.try_recv().is_err(), "札は知らせを送る側が使う");
    assert_eq!(
        at(&harness, 1),
        PointPx {
            x: s.x - 100,
            y: s.y + 500
        }
    );

    let ended = frame_at(&wiring, &mut harness, 1000);
    assert_eq!(
        at(&harness, 1),
        PointPx {
            x: s.x - 100,
            y: s.y + 1000
        }
    );
    assert!(!wiring.timed.borrow().moving(1));
    assert!(
        ended
            .iter()
            .all(|e| e.mode == MoveMode::Async { event: None }),
        "前の ID の種は出ない: {ended:?}"
    );
    assert!(released.try_recv().is_err(), "解くのは 1 回");
}

/// 整合待ちの間は窓へ書かずに時計だけ進み、外れたフレームにその時刻の値を書く。着く時刻を
/// 待ちの中で過ぎても、外れたフレームに行き先へ着く。
#[test]
fn a_dpi_sync_hold_pauses_writes_and_the_move_catches_up_when_released() {
    let mut harness = free_harness();
    let s = at(&harness, 1).x;
    let window = harness.char_window(1);
    let mut timed = TimedWindows::default();
    timed.accept(timed_move(1, &x_to(s + 1000), ms(1000), at_ms(0)));
    advance(&mut timed, &mut harness, 250);
    assert_eq!(at(&harness, 1).x, s + 250);

    harness
        .world
        .entity_mut(window)
        .insert(DpiSyncHold { since_frame: 0 });
    advance(&mut timed, &mut harness, 500);
    assert_eq!(at(&harness, 1).x, s + 250, "待ちの間は書かない");

    harness.world.entity_mut(window).remove::<DpiSyncHold>();
    advance(&mut timed, &mut harness, 600);
    assert_eq!(at(&harness, 1).x, s + 600, "外れたらその時刻の値");

    harness
        .world
        .entity_mut(window)
        .insert(DpiSyncHold { since_frame: 0 });
    assert!(advance(&mut timed, &mut harness, 1100).is_empty());
    assert_eq!(at(&harness, 1).x, s + 600, "待ちの間は着かない");
    assert!(timed.moving(1));

    harness.world.entity_mut(window).remove::<DpiSyncHold>();
    let ended = advance(&mut timed, &mut harness, 1150);
    assert_eq!(at(&harness, 1).x, s + 1000);
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].kind, MoveEndKind::Arrived);
    assert_eq!(ended[0].elapsed, ms(1000));
}

/// 作業領域が動いても移動中の窓は沿わせ直さず行き先まで動き、着いた後に 1 回だけ沿わせ直す。
#[test]
fn a_work_area_change_mid_move_resnaps_once_after_arrival() {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, LOW_DPI);
    let window = harness.char_window(0);
    assert_eq!(
        harness.world.get::<Anchored>(window).copied(),
        Some(Anchored(Anchor::Bottom)),
        "前提: 下に吸い付いている"
    );
    let s = at(&harness, 0);
    let old_ground = harness.ground_point(0).1;
    let mut timed = TimedWindows::default();
    timed.accept(timed_move(0, &x_to(s.x + 200), ms(1000), at_ms(0)));
    advance(&mut timed, &mut harness, 400);
    assert_eq!(
        at(&harness, 0),
        PointPx {
            x: s.x + 80,
            y: s.y
        }
    );
    harness.drain_writes();

    harness.set_monitor_table(s2_monitors_with_work_area(
        LOW_DPI,
        s2_taskbar_hidden_work_area(LOW_DPI),
    ));
    let change = harness.run_work_area_sync().expect("作業領域が動く");
    resnap_for_work_area_change(&mut harness.world, SEAT, &change, &mut |w| {
        timed.defer_resnap(w)
    });
    assert_eq!(
        harness.ground_point(0).1,
        old_ground,
        "移動中は沿わせ直さない"
    );

    advance(&mut timed, &mut harness, 700);
    assert_eq!(
        at(&harness, 0),
        PointPx {
            x: s.x + 140,
            y: s.y
        }
    );
    let ended = advance(&mut timed, &mut harness, 1000);
    assert_eq!(ended.len(), 1);
    assert_eq!(at(&harness, 0).x, s.x + 200);
    let new_ground = s2_taskbar_hidden_work_area(LOW_DPI).bottom;
    assert_ne!(new_ground, old_ground, "前提: 下端が動く");
    assert_eq!(
        harness.ground_point(0).1,
        new_ground,
        "着いた後に沿わせ直す"
    );
    assert_eq!(ended[0].position, Some(at(&harness, 0)));
    harness.drain_writes();
    advance(&mut timed, &mut harness, 1100);
    assert!(
        writes_for(&harness.drain_writes(), 0, WindowKind::Char).is_empty(),
        "沿わせ直しは着いた時の 1 回だけ"
    );
}

/// 下に吸い付いた窓を横へ動かし、途中で窓の高さを `grow` だけ変える。着いたフレームの沿わせ直しの
/// 書き込みの数・着いた後の下端・着いた後の左上・始まりの左上を返す。
fn resize_mid_move(grow: i32) -> (usize, i32, PointPx, PointPx) {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    settle_at(&mut harness, &mut source, LOW_DPI);
    let window = harness.char_window(0);
    assert_eq!(
        harness.world.get::<Anchored>(window).copied(),
        Some(Anchored(Anchor::Bottom)),
        "前提: 下に吸い付いている"
    );
    let s = at(&harness, 0);
    let mut timed = TimedWindows::default();
    timed.accept(timed_move(0, &x_to(s.x + 200), ms(1000), at_ms(0)));
    advance(&mut timed, &mut harness, 400);
    let mut wp = harness.world.get_mut::<WindowPos>(window).expect("窓");
    let size = wp.size.expect("大きさがある");
    wp.size = Some(SizeI::new(size.width, size.height + grow));
    harness.drain_writes();

    let ended = advance(&mut timed, &mut harness, 1000);
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].position, Some(at(&harness, 0)));
    // 位置だけの書き込みは大きさ 0 で出る。大きさのある書き込みが沿わせ直し。
    let refits = writes_for(&harness.drain_writes(), 0, WindowKind::Char)
        .iter()
        .filter(|w| (w.width, w.height) != (0, 0))
        .count();
    advance(&mut timed, &mut harness, 1100);
    assert!(
        writes_for(&harness.drain_writes(), 0, WindowKind::Char).is_empty(),
        "着いた後は書かない"
    );
    (refits, harness.ground_point(0).1, at(&harness, 0), s)
}

/// 作業領域が動かなくても、移動の間に窓の大きさが変われば着いた時に今の大きさで 1 回沿わせ直す。
#[test]
fn a_size_change_mid_move_refits_once_after_arrival() {
    let (_, ground, _, _) = resize_mid_move(0);
    let (refits, refit_ground, landed, s) = resize_mid_move(40);

    assert_eq!(refits, 1);
    assert_eq!(refit_ground, ground, "下端は作業領域の下に留まる");
    assert_eq!(
        landed,
        PointPx {
            x: s.x + 200,
            y: s.y - 40
        }
    );
}

/// 窓の大きさも作業領域も変わらなければ、着いた時に沿わせ直さない。
#[test]
fn an_unchanged_size_does_not_refit_after_arrival() {
    let (refits, _, landed, s) = resize_mid_move(0);

    assert_eq!(refits, 0);
    assert_eq!(
        landed,
        PointPx {
            x: s.x + 200,
            y: s.y
        }
    );
}
