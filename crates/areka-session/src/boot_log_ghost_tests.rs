//! 起動の記録の行が名乗るゴースト（起動と切り替えで、起こしているゴーストの名を出す）。

use areka_ghost::GhostBootError;
use areka_parsers::package::MountError;
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use areka_placement::seat::SeatMapForTest as _;

use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_interface::switch_in_flight::SwitchInFlight;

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

/// フォールバックの起動の記録（成功・起点なし・失敗のどれも）を届いた順に全部取る。
fn fallback_records(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| {
            e.field_str("event")
                .is_some_and(|name| name.starts_with("fallback_boot_"))
        })
        .collect()
}

/// 結線が成立せずフォールバックの起動が成功すると、情報の段の記録が 1 件残り、席の欄は無く、ゴーストの欄は空。
#[test]
fn wired_off_fallback_is_recorded_without_a_seat() {
    let mut rig = SwitchRig::new(vec![("A", FakeShiori::BalloonMissing)]);
    let ((), events) = capture(|| rig.boot("A"));
    let shutdown_ok = rig.shutdown();

    let records = fallback_records(&events);
    let [record] = records[..] else {
        panic!("フォールバックの起動の記録が 1 件でない: {records:?}");
    };
    assert_eq!(
        (
            record.field_str("event"),
            record.level,
            record.field("seat"),
            record.field_str("ghost"),
            shutdown_ok,
        ),
        (
            Some("fallback_boot_wired_off"),
            Level::INFO,
            None,
            Some(""),
            true,
        ),
        "記録がずれる（名・段・席・ゴースト・降ろせた）: {record:?}"
    );
}

/// シェルのフォルダが無くてフォールバックの起動も失敗すると、エラーの段の記録が 1 件残り、理由の欄は無いフォルダを名指す。
#[test]
fn failed_fallback_records_the_reason_from_the_input() {
    let mut rig = SwitchRig::new(vec![("C", FakeShiori::ConnectFail)]);
    let ghost_root = rig.root.ghost_dir("C");
    let master = ghost_root.join("ghost").join("master");
    std::fs::create_dir_all(&master).expect("起点のフォルダを作れない");
    std::fs::write(master.join("descript.txt"), "charset,UTF-8\nname,C\n")
        .expect("descript.txt を書けない");
    let reason = GhostBootError::Mount(MountError::ShellDirMissing {
        expected: ghost_root.join("shell").join("master"),
    })
    .to_string();

    let ((), events) = capture(|| rig.boot("C"));

    let records = fallback_records(&events);
    let [record] = records[..] else {
        panic!("フォールバックの起動の記録が 1 件でない: {records:?}");
    };
    assert_eq!(
        (
            record.field_str("event"),
            record.level,
            record.field("seat"),
            record.field_str("ghost"),
            record.field("error"),
        ),
        (
            Some("fallback_boot_failed"),
            Level::ERROR,
            None,
            Some(""),
            Some(reason.as_str()),
        ),
        "記録がずれる（名・段・席・ゴースト・理由）: {record:?}"
    );
}
