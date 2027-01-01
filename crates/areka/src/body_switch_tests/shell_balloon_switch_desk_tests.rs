//! シェル・バルーンの切替の入口が、本体の更新の机の仕事の間に断ることの決定論テスト。
//!
//! 置き場のゴーストは kanade の送出端だけを持つテスト用の組み立てに、テスト用の seriko の送り手を
//! 持たせたもの。判定は集めてから 1 回。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_actor::reply_channel;
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_interface::switch_in_flight::{SwitchInFlight, SwitchStage};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::frame::shared_test_support::wiring;
use areka_runtime::skin_switch::{SkinSwitchInFlight, SkinSwitchStage};
use areka_session::shell_balloon_switch::test_support::{
    PLAIN, Rig, marker_folder, name, req, sent,
};
use areka_session::shell_balloon_switch::*;
use bevy_ecs::world::World;
use log_capture_kit::{capture, count, level_count};
use temp_path_kit::TempPath;
use tracing::Level;

use crate::update::desk::insert_running_desk_for_test;

/// 一時フォルダを根にした World。
fn rig(label: &str) -> Rig {
    let temp = TempPath::under_target(label);
    let root = temp.path().to_path_buf();
    Rig::new(&root, Box::new(temp))
}

/// 進行中の印を直に据える（受信端は空の線）。
fn plant_marker(world: &mut World) {
    world.put_first_seat_map(SkinSwitchInFlight {
        kind: SkinKind::Shell,
        target: SkinCandidate {
            dir: PathBuf::from("planted"),
            folder: "planted".to_owned(),
            name: None,
            hidden: false,
            shared: false,
        },
        stage: SkinSwitchStage::Waiting {
            gap: Some(reply_channel().1),
            gap_result: None,
            build: mpsc::channel().1,
            built: None,
        },
    });
}

/// 1 件の要求を記録つきで出し、(判定, 名指しの `warn!` の件数, `warn!` の総数, kanade への便りの数)。
fn refuse(rig: &mut Rig, request: SkinRequest, event: &str) -> (SkinVerdict, usize, usize, usize) {
    let (verdict, events) =
        capture(|| request_skin_switch(&mut rig.world, GhostSeatId::FIRST, request));
    (
        verdict,
        count(&events, event, Level::WARN),
        level_count(&events, Level::WARN),
        sent(&rig.kanade).len(),
    )
}

/// 判定は 進行中 → ゴースト切替中 → 更新中 → 文脈なし → 該当なし の順。断りの全部を立ててから
/// 1 つずつ外し、各段で名指しの `warn!` が 1 件・kanade への便りが 0 件、最後に受理へ至る。
#[test]
fn refusals_in_order_leave_one_warning_each_and_send_nothing() {
    let mut rig = rig("areka-skin-entry-refusals");
    plant_marker(&mut rig.world);
    rig.world
        .put_first_seat_map(areka_session::session_end::test_support::reservation(
            SwitchStage::SendOff,
        ));
    insert_running_desk_for_test(&mut rig.world);
    rig.world.take_first_seat_map::<RuntimeWiring>();
    let unknown = || req(SkinKind::Shell, name("無い"), PLAIN);

    let mut got = Vec::new();
    got.push(refuse(&mut rig, unknown(), "skin_switch_busy"));
    rig.world.take_first_seat_map::<SkinSwitchInFlight>();
    got.push(refuse(&mut rig, unknown(), "skin_switch_ghost_switching"));
    rig.world.take_first_seat_map::<SwitchInFlight>();
    got.push(refuse(&mut rig, unknown(), "skin_switch_updating"));
    crate::update::desk::remove_desk_for_test(&mut rig.world);
    got.push(refuse(&mut rig, unknown(), "skin_switch_no_context"));
    rig.world.put_first_seat_map(wiring().1);
    got.push(refuse(&mut rig, unknown(), "skin_switch_unknown"));
    let marker_before_accept = marker_folder(&rig.world);
    let accepted = request_skin_switch(
        &mut rig.world,
        GhostSeatId::FIRST,
        req(SkinKind::Shell, name("夏服"), PLAIN),
    );

    assert_eq!(
        (got, marker_before_accept, accepted, sent(&rig.kanade).len()),
        (
            vec![
                (SkinVerdict::Busy, 1, 1, 0),
                (SkinVerdict::GhostSwitching, 1, 1, 0),
                (SkinVerdict::Updating, 1, 1, 0),
                (SkinVerdict::NoContext, 1, 1, 0),
                (SkinVerdict::NotFound, 1, 1, 0),
            ],
            None,
            SkinVerdict::Accepted,
            1,
        ),
        "(断りの各段の (判定, 名指しの warn!, warn! の総数, 便り), 受理の前の印, 最後の判定, 受理の便り)"
    );
}
