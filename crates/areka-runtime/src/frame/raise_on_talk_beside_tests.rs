//! 話し始めに積んだ帯の指令を、同じフレームの確定段まで進め、偽の画面の前後の順で固定する檻。

use std::sync::mpsc::channel;

use areka_emo_text::actor::TalkOpenings;
use areka_placement::raise_on_talk::RaiseOnTalkSetting;
use wintf::ecs::window::StayOnTop;

use super::super::super::super::raise_on_talk::{
    RaiseOnTalkState, TalkObservation, raise_observed,
};
use super::*;

/// 最初の席のゴーストが、どの窓にも座っていない画面。
fn standing() -> Stage {
    let mut stage = Stage::new(OsuwariZOrder::Front, &[&A]);
    let window = stage.rig.window;
    end_osuwari(&mut stage.rig.harness.world, window, Anchor::Bottom, true);
    stage
}

/// 最初の席が話し始めた 1 フレームを、確定段まで回す。書いた窓を返す。
fn talk(stage: &mut Stage) -> Vec<isize> {
    stage.frame();
    let observed = TalkObservation {
        openings: TalkOpenings {
            heads: 1,
            appends: 0,
        },
        open_before: false,
        glyph_visible: true,
        visible_windows: vec![stage.rig.window],
    };
    let world = &mut stage.rig.harness.world;
    put_seat_state(world, SEAT, RaiseOnTalkSetting::new(true));
    let mut state = RaiseOnTalkState::default();
    raise_observed(&mut state, SEAT, world, false, &observed);
    stage.finalize()
}

/// 最初の席へ、窓の状態の指令を 1 つ出した 1 フレームを、確定段まで回す。書いた窓を返す。
fn direct(stage: &mut Stage, directive: WindowStateDirective) -> Vec<isize> {
    let (tx, rx) = channel();
    stage.wiring().window_state.rx = Some(rx);
    tx.send(directive).unwrap();
    stage.round()
}

#[test]
fn a_ghost_sitting_behind_its_target_is_back_there_in_the_frame_it_starts_talking() {
    // 画面は同時に 1 つしか作れないので、1 つずつ作って捨てる。
    let in_one_frame = |start_talking: bool| {
        let mut stage = Stage::new(OsuwariZOrder::Back, &[&[W, E], &A, &B]);
        stage.ghost(1, &B);
        assert!(stage.round().is_empty(), "前提: 相手のすぐ奥に居る");
        let written = if start_talking {
            talk(&mut stage)
        } else {
            direct(&mut stage, WindowStateDirective::Raise)
        };
        (stage.order().to_vec(), written)
    };

    let (order, written) = in_one_frame(true);

    assert_eq!(order, [&[W, E], &A[..], &B].concat());
    assert!(!written.is_empty(), "手前に出してから戻す");
    assert_eq!(
        (order, written),
        in_one_frame(false),
        "手前へ出す指令と同じ"
    );
}

#[test]
fn a_ghost_that_stays_on_top_comes_to_the_front_of_the_topmost_windows() {
    let mut stage = standing();
    stage.ghost(1, &B);
    direct(&mut stage, WindowStateDirective::StayOnTop { on: true });
    // 窓ができた印が残ると、確定段が帯の外の窓を帯へ入れ直し、誤った指令を隠す。
    stage.rig.harness.world.clear_trackers();
    stage.stack(&[&[W], &B, &A, &[E]]);
    let topmost = [&[W], &B[..], &A].concat();
    stage
        .screen
        .in_band
        .extend(topmost.iter().map(|&raw| (raw, true)));

    talk(&mut stage);

    assert_eq!(stage.order(), [&A[..], &[W], &B, &[E]].concat());
    assert!(stage.is_topmost());
    let world = &stage.rig.harness.world;
    let windows = seat_windows(world, SEAT).unwrap();
    for scope in [0, 1] {
        for window in [windows.char_window(scope), windows.balloon_window(scope)] {
            assert!(world.get::<StayOnTop>(window.unwrap()).is_some());
        }
    }
}

#[test]
fn raising_a_ghost_keeps_every_other_order_and_the_window_places() {
    let mut stage = standing();
    let other = stage.ghost(1, &B);
    // 常に手前の W の奥で、2 体の窓が入り混じり、最初の席はバルーンがキャラクターより手前に居る。
    stage.stack(&[
        &[W],
        &[E, A[1], B[0], B[1], A[0]],
        &[A[3], B[3], B[2], A[2]],
    ]);
    stage.screen.in_band.insert(W, true);
    let places = |stage: &Stage| {
        let world = &stage.rig.harness.world;
        [SEAT, other].map(|seat| {
            [0, 1].map(|scope| {
                let window = stage.character(seat, scope);
                (pos_of(world, window), size_of(world, window))
            })
        })
    };
    stage.frame();
    let before = places(&stage);
    stage.rig.harness.drain_writes();

    let written = talk(&mut stage);

    let expected = [W, A[1], A[0], A[3], A[2], E, B[0], B[1], B[3], B[2]];
    assert_eq!(stage.order(), expected);
    assert!(written.iter().all(|raw| A.contains(raw)), "{written:x?}");
    assert!(!stage.is_topmost(), "常に手前にはしない");
    assert_eq!(places(&stage), before);
    assert!(stage.rig.harness.drain_writes().is_empty());
}
