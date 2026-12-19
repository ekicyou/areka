//! 作成待ちのスコープに関わる位置の指令を、窓ができて表示されるまで預かる檻。

use log_capture_kit::CapturedEvent;
use tracing::Level;

use super::super::super::run_move_drain_phase;
use super::*;
use crate::move_cue::{AxisSpec, MoveBase, MoveDirective, PositionCue, RefPoint};
use areka_placement::test_support::fake_handle;

fn move_to(scope: u32, x: i32, y: i32, base: MoveBase) -> PositionCue {
    PositionCue::instant_move(MoveDirective {
        scope,
        x: AxisSpec::Px(x),
        y: AxisSpec::Px(y),
        base,
        base_offset: RefPoint::LEFT_TOP,
        move_offset: RefPoint::LEFT_TOP,
        ignore_sticky_window: true,
    })
}

/// `\![move]` を当てた記録（スコープ・基準の左上・動いた先の左上）を当たった順に。
fn applied_moves(events: &[CapturedEvent]) -> Vec<(u32, [i64; 4])> {
    let num = |e: &CapturedEvent, k: &str| e.field(k).and_then(|v| v.parse().ok());
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("move_applied"))
        .map(|e| {
            let fields = ["base_left", "base_top", "to_x", "to_y"].map(|k| num(e, k).unwrap());
            (num(e, "scope").unwrap() as u32, fields)
        })
        .collect()
}

fn noisy(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e.level <= Level::WARN)
        .map(|e| e.message().to_owned())
        .collect()
}

#[test]
fn moves_of_or_based_on_a_pending_scope_apply_after_its_window_is_made_and_shown() {
    let mut rig = Rig::new();
    let (present, rx) = areka_actor::retained_channel();
    rig.wiring.rx = rx;
    let (moves, move_rx) = mpsc::channel();
    rig.wiring.move_rx = move_rx;
    for cmd in [show(shell_target(0), 0), show(shell_target(1), 10)] {
        present.send(cmd).expect("線は生きている");
    }
    run_drain_phase(&mut rig.wiring, SEAT, &mut rig.world);

    rig.name(3);
    for cue in [
        move_to(3, 500, 600, MoveBase::Global),
        move_to(0, 0, 0, MoveBase::Scope(3)),
        move_to(1, 100, 120, MoveBase::Global),
    ] {
        moves.send(cue).expect("線は生きている");
    }
    let ((), events) =
        log_capture_kit::capture(|| run_move_drain_phase(&mut rig.wiring, SEAT, &mut rig.world));
    assert_eq!(
        rig.requested(),
        vec![3],
        "位置の取り出しが名指しを取り出した"
    );
    let applied: Vec<u32> = applied_moves(&events).iter().map(|m| m.0).collect();
    assert_eq!(applied, vec![1], "作成待ちに関わらない指令は先に当たる");
    let held: Vec<u32> = rig
        .wiring
        .move_held
        .borrow()
        .iter()
        .map(|h| match &h.cue {
            PositionCue::Move { directive: d, .. } => d.scope,
            other => panic!("預けていない指令: {other:?}"),
        })
        .collect();
    assert_eq!(held, vec![3, 0], "作成待ちに関わる指令は順のまま預かる");
    assert!(noisy(&events).is_empty(), "{:?}", noisy(&events));

    rig.deliver_real(0);
    rig.phase();
    assert_eq!(rig.window_scopes(), vec![0, 1, 3], "前提: 窓ができた");
    let gw = seat_windows(&rig.world, SEAT).cloned().expect("席の窓の表");
    // 檻の World は窓を生む系を回さないので、書く口が要る窓の印を偽で付ける。
    for (raw, window) in [(0x300, gw.char_window(3)), (0x301, gw.balloon_window(3))] {
        let window = window.expect("スコープ 3 の窓");
        rig.world.entity_mut(window).insert(fake_handle(raw));
    }
    run_move_drain_phase(&mut rig.wiring, SEAT, &mut rig.world);
    assert_eq!(
        rig.wiring.move_held.borrow().len(),
        2,
        "表示の前は預かり続ける"
    );

    present
        .send(show(shell_target(3), 10))
        .expect("線は生きている");
    run_drain_phase(&mut rig.wiring, SEAT, &mut rig.world);
    let ((), events) =
        log_capture_kit::capture(|| run_move_drain_phase(&mut rig.wiring, SEAT, &mut rig.world));
    assert!(
        rig.wiring.move_held.borrow().is_empty(),
        "表示した巡に当たる"
    );
    let applied = applied_moves(&events);
    assert_eq!(
        applied.iter().map(|m| m.0).collect::<Vec<_>>(),
        vec![3, 0],
        "預けた順に当たる: {applied:?}"
    );
    let [_, _, moved_x, moved_y] = applied[0].1;
    let [base_left, base_top, ..] = applied[1].1;
    assert_eq!(
        (base_left, base_top),
        (moved_x, moved_y),
        "スコープ 3 を動かした後の窓を基準にする"
    );
    assert!(noisy(&events).is_empty(), "{:?}", noisy(&events));
}
