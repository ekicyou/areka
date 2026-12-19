//! 時間つきの移動の始まり・途中・終わりの檻（席の窓の足場・差し込んだ時刻）。

use std::sync::mpsc::{Receiver, channel};

use areka_emo_compose::ScaleRatio;
use areka_kanade::talk::ReleaseLine;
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
use wintf::ecs::{FrameTime, WindowDragging};

use super::super::persist_test_support::PersistStore;
use super::super::run_move_drain_with;
use super::super::shared_test_support::{steady_harness, wiring};
use super::super::test_support::{FrameHarness, all_shown, capture_logs, pos_of, zero_clock};
use super::super::timed_window::{TimedRequest, TimedWindows, run_timed_window_phase};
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
        talk: Some(TalkId(7)),
    }
}

fn token() -> (ReleaseToken, Receiver<(TalkId, TimePoint)>) {
    let (tx, rx) = channel();
    let line = ReleaseLine::new(move |talk, at| tx.send((talk, at)).is_ok());
    (ReleaseToken::for_test(TalkId(7), line, zero_clock()), rx)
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
    let (tx, wiring) = wiring();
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
    run_timed_window_phase(&wiring, SEAT, &mut harness.world);

    assert_eq!(at(&harness, 1).x, start + 250);
}

/// 預かった後に放した合図も、放したフレームでなく発火時刻から数える。
#[test]
fn a_held_cue_released_later_still_counts_from_its_fire_time() {
    let mut harness = free_harness();
    let start = at(&harness, 1).x;
    let (tx, wiring) = wiring();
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
    run_timed_window_phase(&wiring, SEAT, &mut harness.world);
    assert_eq!(at(&harness, 1).x, start, "預かっている間は動かない");

    harness.world.insert_resource(FrameTime(at_ms(400)));
    run_move_drain_with(&wiring, &all_shown, SEAT, &mut harness.world);
    run_timed_window_phase(&wiring, SEAT, &mut harness.world);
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
    assert_eq!(ended[0].remaining, PointPx { x: 0, y: 0 });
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
    assert_eq!(ended[0].remaining.x, 700);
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
        assert_eq!(ended[0].position.x, start + 250);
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
    assert_eq!(ended[0].remaining, PointPx { x: 0, y: 0 });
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
