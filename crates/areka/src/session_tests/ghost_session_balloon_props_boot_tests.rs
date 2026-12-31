//! 本物の起動（切替の試験台）を通し、毎フレームの配線と受け口の送出端の束が同じバルーンのプロパティの表を持つことを見る。

use std::sync::Arc;

use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::balloon_props::{BalloonNameKey, BalloonNames, BalloonPropsTable};
use areka_runtime::frame::RuntimeWiring;
use areka_session::ghost_seats_test_support::session_for_test;
use areka_session::ghost_session::{RuntimeRebuild, rebuild_runtime_in_place};
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig};

use super::ghost_session_switch_tests::{A_TO_B, ghost_a, ghost_b, lap_rig, pump_to_welcomed};

fn booted_rig(a: FakeShiori) -> SwitchRig {
    let mut rig = lap_rig(a, ghost_b());
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    rig
}

fn wiring_table(rig: &SwitchRig) -> BalloonPropsTable {
    rig.world
        .first_seat_map::<RuntimeWiring>()
        .expect("毎フレームの配線がある")
        .property_tables()
        .balloon_props
}

fn sources_table(rig: &SwitchRig) -> BalloonPropsTable {
    session_for_test(&rig.world)
        .and_then(|session| session.sink_sources())
        .expect("受け口の送出端の束がある")
        .balloon_props
        .clone()
}

fn named(name: &str) -> Arc<BalloonNames> {
    Arc::new(BalloonNames {
        name: name.to_owned(),
        ..BalloonNames::default()
    })
}

fn name_in(table: &BalloonPropsTable) -> Option<String> {
    table.name_text(BalloonNameKey::Name)
}

/// 配線の取り出し口の表へ書いた値を束の表が読み、SHIORI だけの読み直しの後も同じ表のまま。
///
/// # 非空虚性
/// `PreparedRuntime::finish` が配線へ束と別の表を渡すと、束の読みが値なしで赤。
#[test]
fn wiring_and_sink_sources_share_one_table_across_shiori_reload() {
    let mut rig = booted_rig(ghost_a("\\0A\\e", None));
    wiring_table(&rig).set_names(named("first"));
    let booted = name_in(&sources_table(&rig));
    let rebuilt = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let carried = name_in(&wiring_table(&rig));
    sources_table(&rig).set_names(named("second"));
    let reloaded = name_in(&wiring_table(&rig));
    let down = rig.shutdown();

    assert!(matches!(rebuilt, RuntimeRebuild::Rebuilt), "{rebuilt:?}");
    assert_eq!(
        (booted, carried, reloaded, down),
        (
            Some("first".to_owned()),
            Some("first".to_owned()),
            Some("second".to_owned()),
            true
        ),
        "（起動の後に束が読んだ名前・読み直しの直後に配線が読んだ名前・書き換えた後に配線が読んだ名前・降ろせた）"
    );
}

/// B へ替えた（配線の作り直し）後の表は、A の表に書いた値を持たず、B のバルーンの名前を持つ。
#[test]
fn switching_to_another_ghost_starts_a_new_table() {
    let mut rig = booted_rig(ghost_a(A_TO_B, None));
    wiring_table(&rig).set_names(named("A"));
    let welcomed = pump_to_welcomed(&mut rig, "B", 1);
    let switched = (name_in(&wiring_table(&rig)), name_in(&sources_table(&rig)));
    let down = rig.shutdown();

    assert_eq!(
        (welcomed, switched, down),
        (
            true,
            (
                Some("kakukaku for emo-gs".to_owned()),
                Some("kakukaku for emo-gs".to_owned())
            ),
            true
        ),
        "（B の定常・B へ替えた後の配線と束の名前・降ろせた）"
    );
}
