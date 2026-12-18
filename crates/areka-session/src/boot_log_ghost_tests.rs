//! 起動の記録の行が名乗るゴースト（起動と切り替えで、起こしているゴーストの名を出す）。

use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use areka_placement::seat::SeatMapForTest as _;

use crate::ghost_switch::SwitchInFlight;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};

const BOOTED: &str = "実 sink 結線で起動しました（runtime wire 成立・SERIKO ループ ticker 稼働）";

fn booted_ghosts(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e.message() == BOOTED)
        .map(|e| e.field_str("ghost").unwrap_or("<none>").to_owned())
        .collect()
}

/// A を起こして台本で B へ切り替えると、起動の記録の行は A、切り替えの行は B を名乗る。
///
/// # 非空虚性
/// 行の `ghost` を席の名から引く形に戻すと、起動の行は空、切り替えの行は前のゴースト A になって赤。
#[test]
fn boot_line_names_the_ghost_being_booted() {
    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::Scripted(Box::new(|| {
                standard_script("\\0A\\![change,ghost,B,--option=raise-event]\\e")
                    .get("OnGhostChanging", Ok(Some("\\0Bへ\\e".to_owned())))
            })),
        ),
        (
            "B",
            FakeShiori::Scripted(Box::new(|| {
                standard_script("\\0B\\e").get("OnGhostChanged", Ok(None))
            })),
        ),
    ]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.plant_boot_record("A");
    rig.plant_boot_record("B");

    let cfg = rig.cfg("A");
    let (prepared, booted) = capture(|| {
        let prepared = super::prepare_ghost_windows(&mut rig.world, &cfg).is_ok();
        rig.boot("A");
        prepared
    });
    let steady = rig.wait_steady();
    let (welcomed, switched) = capture(|| {
        rig.pump_talking_until(|rig| {
            rig.exit_requested()
                || (!rig.calls("B").is_empty()
                    && rig.world.first_seat_map::<SwitchInFlight>().is_none())
        })
    });
    let shutdown_ok = rig.shutdown();

    assert_eq!(
        (
            prepared,
            steady,
            welcomed,
            booted_ghosts(&booted),
            booted_ghosts(&switched),
            shutdown_ok,
        ),
        (
            true,
            true,
            true,
            vec!["A".to_owned()],
            vec!["B".to_owned()],
            true,
        ),
        "起動の記録の行のゴーストがずれる（準備が通った・A の定常・B の定常・起動の行・切り替えの行・降ろせた）"
    );
}
