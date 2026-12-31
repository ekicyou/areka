//! 隠れている席へ足したスコープの窓が、同じ `frame_system` の中で隠れることの檻。

use areka_interface::swap_board::{SwapBoard, lock};
use areka_placement::seat::put_in_seat_map;
use log_capture_kit::capture;
use wintf::ecs::window::WindowBandQueue;
use wintf::ecs::{FrameTime, WindowHidden};

use super::super::super::frame_system;
use super::super::super::window_state::test_support::{queue_in, queue_text};
use super::*;

/// 席を隠すかどうかを決めた盤を置き、字を出している台本のスコープ 2 を足すフレームを 1 回回す。
/// 答えは、（足したキャラ窓とバルーン窓の印, 手前に出す指令が積まれたか, 手前に出す相の記録の数）。
fn add_a_talking_scope(hidden: bool) -> ([bool; 2], bool, usize) {
    let mut rig = Rig::new();
    let swap = SwapBoard::default();
    {
        let mut board = lock(&swap.0);
        let key = board.enroll();
        let _ = board.bind(key, SEAT);
        let other = board.enroll();
        board.enter(if hidden { other } else { key });
    }
    rig.world.insert_resource(swap);
    crate::seat_hidden::sync_seat_windows(&mut rig.world, SEAT);
    rig.world.init_resource::<WindowBandQueue>();
    rig.name(2);
    rig.phase();
    rig.deliver_real(0);
    rig.wiring
        .runtime
        .borrow_mut()
        .apply_cue(&cue(2, CueCommand::ClearAll));
    rig.say(2, "あ");

    let wiring = std::mem::replace(&mut rig.wiring, bare_wiring(synth_assets(&[])));
    put_in_seat_map(&mut rig.world, SEAT, wiring);
    rig.world.insert_resource(FrameTime(at_ms(1_000)));
    let ((), events) = capture(|| frame_system(&mut rig.world));

    let gw = seat_windows(&rig.world, SEAT).expect("席の窓の表");
    let marks = [gw.char_window(2), gw.balloon_window(2)].map(|window| {
        let window = window.expect("足したスコープの窓");
        rig.world.get::<WindowHidden>(window).is_some()
    });
    let raised = queue_in(&rig.world) != Some(queue_text(&[]));
    let records = events
        .iter()
        .filter(|e| {
            e.field_str("event")
                .is_some_and(|name| name.starts_with("raise_on_talk"))
        })
        .count();
    (marks, raised, records)
}

#[test]
fn a_scope_added_to_a_hidden_seat_is_hidden_before_the_same_frame_picks_windows_to_raise() {
    let (marks, raised, records) = add_a_talking_scope(false);
    assert_eq!(
        (marks, raised),
        ([false; 2], true),
        "前提: 出ている席は手前に出す"
    );
    assert!(records > 0);

    assert_eq!(add_a_talking_scope(true), ([true; 2], false, 0));
}
