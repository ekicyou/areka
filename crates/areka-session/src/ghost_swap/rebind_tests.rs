//! 本物の実行系での門の鍵の寿命のテスト（起動・shiori だけの読み直し・起動の失敗）。

use std::sync::mpsc::Sender;
use std::sync::{Arc, MutexGuard};

use areka_ghost::dispatcher::DispatcherMsg;
use areka_placement::seat::GhostSeatId;
use areka_talk::{StartTalk, TalkId};

use super::GhostSwap;
use crate::ghost_seats_test_support::{ghost_for_test, seat_for_test};
use crate::ghost_session::{GhostBootInputsSource, RuntimeRebuild, rebuild_runtime_in_place};
use crate::ghost_switch_test_support::{BALLOON, FakeShiori, SwitchRig, standard_script};
use areka_interface::seat_current::ConfigInputs;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute};
use areka_interface::swap_board::board::{Board, GateKey, Turn};
use areka_interface::swap_board::{SwapBoard, lock};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn rig_of_a() -> SwitchRig {
    let rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| {
            standard_script(r"\0A\e").get("username", Ok(None))
        })),
    )]);
    rig.plant_boot_record("A");
    rig
}

/// A を起こして定常に着かせ、交代モードに入れる（A が表示中）。
fn displayed_a() -> (SwitchRig, GateKey) {
    let mut rig = rig_of_a();
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    let key = board(&rig).key_at(SEAT).expect("起動で鍵が席に結ばれる");
    board(&rig).enter(key);
    (rig, key)
}

fn board(rig: &SwitchRig) -> MutexGuard<'_, Board> {
    lock(&rig.world.resource::<SwapBoard>().0)
}

fn dispatcher(rig: &SwitchRig) -> Sender<DispatcherMsg> {
    ghost_for_test(&rig.world)
        .and_then(|s| s.dispatcher().cloned())
        .expect("席の dispatcher")
}

/// shiori だけの読み直しの後も同じ席が表示中のままで、新しい実行系の開始が待たされずに始まる。
#[test]
fn reload_keeps_the_gate_bound_to_the_seat() {
    let (mut rig, old) = displayed_a();

    let answer = rebuild_runtime_in_place(&mut rig.world, SEAT, "A");
    assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
    let new = board(&rig).key_at(SEAT);
    assert!(new.is_some_and(|new| new != old), "新しい鍵が席に結ばれる");
    assert_eq!(board(&rig).displayed_seat(), Some(SEAT));
    assert_eq!(board(&rig).seat_of(old), None, "古い鍵は退いている");

    dispatcher(&rig)
        .send(DispatcherMsg::Start(StartTalk::new(TalkId(900), r"\0x\e")))
        .expect("開始を渡せる");
    let playing = rig.wait_for(|| board(&rig).turn_due(dola::now()) == Turn::Playing);
    let down = rig.shutdown();
    assert_eq!((playing, down), (true, true), "(再生が始まる・降ろせる)");
}

/// 読み直しの起動に失敗すると、鍵も門も残らない。表示中の席は変わらない。
#[test]
fn failed_boot_leaves_no_key_behind() {
    let (mut rig, _) = displayed_a();
    let original = rig
        .world
        .remove_non_send::<GhostBootInputsSource>()
        .expect("作り口が据わっている")
        .into_replaced();
    rig.world
        .insert_non_send(GhostBootInputsSource::Replaced(Box::new(
            move |cfg: &ConfigInputs, origin, modules| {
                let mut inputs = original(cfg, origin, modules);
                inputs.wiring.ghost_root = cfg.ghost_root.join("実在しない根");
                inputs
            },
        )));

    let answer = rebuild_runtime_in_place(&mut rig.world, SEAT, "A");
    assert!(matches!(answer, RuntimeRebuild::BootFailed), "{answer:?}");
    let swap = rig.world.resource::<GhostSwap>();
    let board_place = &rig.world.resource::<SwapBoard>().0;
    assert_eq!(swap.pending, None, "預かった鍵を捨てる");
    assert_eq!(Arc::strong_count(board_place), 1, "落ちていない門が無い");
    assert_eq!(board(&rig).key_at(SEAT), None);
    assert_eq!(board(&rig).displayed_seat(), Some(SEAT));
    assert!(rig.shutdown());
}

/// 起動の台本は席に結ぶ前でも門をすり抜けずに持たれ、結ぶと表示中のゴースト自身の番になる。
#[test]
fn boot_script_is_held_before_the_key_is_bound() {
    let mut rig = rig_of_a();
    board(&rig).enter_remembered();
    let balloon = BalloonDecision {
        route: BalloonRoute::Companion,
        dir: rig.cfg("A").balloon_root,
        folder: Some(BALLOON.to_owned()),
    };
    let session = rig.boot_unseated("A", balloon);
    let key = rig
        .world
        .resource::<GhostSwap>()
        .pending
        .expect("席を据えるまで鍵を預かる");
    let held = rig.wait_for(|| board(&rig).held_by(key).is_some());
    let before = board(&rig).turn_due(dola::now());

    seat_for_test(&mut rig.world, session);
    let after = board(&rig).turn_due(dola::now());
    let bound = board(&rig).seat_of(key);
    let displayed = board(&rig).displayed_seat();
    let down = rig.shutdown();

    assert_eq!((held, before, down), (true, Turn::Idle, true));
    assert_eq!((bound, displayed), (Some(SEAT), Some(SEAT)));
    assert!(
        matches!(after, Turn::PlayOwn { key: own, .. } if own == key),
        "{after:?}"
    );
}
