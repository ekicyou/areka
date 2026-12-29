//! 本物の起動（切替の試験台）を通し、tooltipブレスの定義リストが席の配線に届き、読み直しで保たれることを見る。

use std::io::Write as _;

use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::shell_tooltip_table::ShellTooltipTable;
use areka_session::ghost_seats_test_support::session_for_test;
use areka_session::ghost_session::{RuntimeRebuild, rebuild_runtime_in_place};
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig};
use areka_sylphya::{
    AskerContext, AskerId, DottedResolution, PersistScope, SylphyaReader, WriteOutcome,
};

use super::ghost_session_switch_tests::{A_TO_B, ghost_a, ghost_b, lap_rig, pump_to_welcomed};

/// A のシェルにだけ tooltipブレスを足した土台（まだ起こさない）。
pub(super) fn tooltip_rig(a: FakeShiori) -> SwitchRig {
    let rig = lap_rig(a, ghost_b());
    let surfaces = rig.cfg("A").ghost_root.join("shell/master/surfaces.txt");
    std::fs::OpenOptions::new()
        .append(true)
        .open(surfaces)
        .and_then(|mut f| f.write_all(b"\r\nsakura.tooltips\r\n{\r\nHead,written\r\n}\r\n"))
        .expect("A のシェルに tooltipブレスを足せる");
    rig
}

fn booted_rig(a: FakeShiori) -> SwitchRig {
    let mut rig = tooltip_rig(a);
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    rig
}

pub(super) fn table(rig: &SwitchRig) -> ShellTooltipTable {
    rig.world
        .first_seat_map::<RuntimeWiring>()
        .expect("毎フレームの配線がある")
        .property_tables()
        .shell_tooltips
}

fn head(table: &ShellTooltipTable) -> Option<String> {
    table.by_name(0, "Head").map(|e| e.text)
}

const HEAD: &str = "currentghost.seriko.tooltip.scope(0).textlist(Head).text";

fn reader(rig: &SwitchRig) -> &SylphyaReader {
    session_for_test(&rig.world)
        .and_then(|session| session.runtime())
        .expect("置き場に実行系がある")
        .sylphya_reader()
}

fn read_head(rig: &SwitchRig) -> Option<String> {
    let asker = AskerContext {
        asker: AskerId::new("test"),
    };
    match reader(rig).resolve_dotted_str(&asker, HEAD) {
        DottedResolution::Value(value) => Some(value),
        DottedResolution::NotFound => None,
    }
}

fn set_head(rig: &SwitchRig, value: &str) -> WriteOutcome {
    reader(rig)
        .kvs(AskerId::new("test"))
        .set(PersistScope::Ghost, HEAD, value)
}

/// プロパティの名前は起動した席の表を読み書きし、SHIORI だけの読み直しの後の新しい実行系でも同じ表を指す。
#[test]
fn the_property_names_read_and_write_the_seat_table_across_a_shiori_reload() {
    let mut rig = booted_rig(ghost_a("\\0A\\e", None));
    let booted = read_head(&rig);
    let first = set_head(&rig, "set");
    let held = head(&table(&rig));
    let rebuilt = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let reloaded = read_head(&rig);
    let second = set_head(&rig, "set again");
    let held_again = head(&table(&rig));
    let down = rig.shutdown();

    assert!(matches!(rebuilt, RuntimeRebuild::Rebuilt), "{rebuilt:?}");
    assert_eq!(
        (booted.as_deref(), first, held.as_deref()),
        (Some("written"), WriteOutcome::Written, Some("set")),
        "（起動の後の読み・SET の答え・表の文字）"
    );
    assert_eq!(
        (reloaded.as_deref(), second, held_again.as_deref(), down),
        (Some("set"), WriteOutcome::Written, Some("set again"), true),
        "（読み直しの後の読み・SET の答え・表の文字・降ろせた）"
    );
}

/// SHIORI だけの読み直しの後も、SET した文字が残り、前に受け取った取っ手と同じ表のまま。
#[test]
fn shiori_reload_keeps_the_set_tooltips() {
    let mut rig = booted_rig(ghost_a("\\0A\\e", None));
    let earlier = table(&rig);
    let booted = head(&earlier);
    earlier.set_by_name(0, "Head", "set").unwrap();
    let rebuilt = rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A");
    let reloaded = head(&table(&rig));
    earlier.set_by_name(0, "Head", "set again").unwrap();
    let same = head(&table(&rig));
    let down = rig.shutdown();

    assert!(matches!(rebuilt, RuntimeRebuild::Rebuilt), "{rebuilt:?}");
    assert_eq!(
        (booted, reloaded, same, down),
        (
            Some("written".to_owned()),
            Some("set".to_owned()),
            Some("set again".to_owned()),
            true
        ),
        "（起動の後・読み直しの後・前の取っ手で書き換えた後・降ろせた）"
    );
}

/// B へ替えた後の席は、A の定義も A への SET も持たない。
#[test]
fn switching_to_another_ghost_starts_from_its_own_tooltips() {
    let mut rig = booted_rig(ghost_a(A_TO_B, None));
    table(&rig).set_by_name(0, "Added", "set").unwrap();
    let booted = table(&rig).count(0);
    let welcomed = pump_to_welcomed(&mut rig, "B", 1);
    let switched = table(&rig).count(0);
    let down = rig.shutdown();

    assert_eq!(
        (booted, welcomed, switched, down),
        (2, true, 0, true),
        "（A の件数・B の定常・B の件数・降ろせた）"
    );
}
