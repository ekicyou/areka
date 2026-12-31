//! 検査用の入口で 2 体目を起こす決定論テスト（偽の SHIORI・実際の窓は作らない）。

use areka_interface::seat_ghost::seat_ghost;
use areka_placement::seat::SeatMapForTest as _;
use std::sync::mpsc;

use areka_kanade::CloseReason;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_runtime::spine::{Progress, RecordedCall, run_bounded_watching};
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::boot_resolve::{read_last_ghost, read_last_shell};
use crate::ghost_seats_test_support::first_seat;
use crate::ghost_session::ghost_seats::{seat_origin, take_seat_session_for_test};
use crate::ghost_session::seat_running;
use crate::ghost_session::shell_balloon_switch_session_lap_test_support::kinds;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::readonly::tests::tree;

pub(super) fn booted(rig: &SwitchRig, folder: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "basewareversion"))
    })
}

fn on_boot_refs(rig: &SwitchRig, folder: &str) -> Option<usize> {
    rig.calls(folder).last().and_then(|calls| {
        calls.iter().find_map(|c| match c {
            RecordedCall::Get { id, references } if id == "OnBoot" => Some(references.len()),
            _ => None,
        })
    })
}

/// A を 1 体目として起こした足場（B の SHIORI は `b`）。App スコープの置き場を実行系へ渡す。
pub(super) fn rig_with_a(b: FakeShiori) -> (SwitchRig, GhostSeatId) {
    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
        ),
        ("B", b),
    ]);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.wire_app_memory();
    rig.boot("A");
    assert!(rig.pump_until(|rig| booted(rig, "A")), "A が起きない");
    let a = first_seat(&rig.world).expect("A の席");
    (rig, a)
}

fn seat_count(rig: &SwitchRig) -> usize {
    rig.world
        .resource::<GhostSeatIndex>()
        .in_boot_order()
        .count()
}

fn running(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    seat_ghost(&rig.world, seat).is_some_and(|s| s.runtime().is_some())
}

/// 席のセッションを取り出して有界に降ろす。
pub(super) fn shut_down(rig: &mut SwitchRig, seat: GhostSeatId) -> bool {
    let Some(session) = take_seat_session_for_test(&mut rig.world, seat) else {
        return true;
    };
    let (session, _wiring) = session.into_sendable_for_test();
    let (tx, rx) = mpsc::channel();
    let probe = rig.progress_probe();
    run_bounded_watching(
        "席のゴーストを降ろす",
        Progress::Count(&probe),
        move || {
            let _ = tx.send(
                session
                    .into_inner()
                    .shutdown(CloseReason::User { scope: 0 })
                    .is_ok(),
            );
        },
    );
    rx.recv().unwrap_or(false)
}

fn barrier(rig: &SwitchRig, seat: GhostSeatId) {
    let runtime = seat_ghost(&rig.world, seat)
        .and_then(|s| s.runtime())
        .expect("実行系");
    runtime.sylphya_publisher().barrier().expect("記憶の書き手");
}

#[test]
fn second_ghost_boots_like_the_first_and_writes_only_its_ghost_scope() {
    let (mut rig, a) = rig_with_a(FakeShiori::Scripted(Box::new(|| {
        standard_script("\\0B\\e")
    })));
    let b_dir = rig.root.ghost_dir("B");

    let b =
        boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B を起こす");
    let reached = rig.pump_until(|rig| booted(rig, "B"));
    barrier(&rig, a);
    barrier(&rig, b);

    let a_kinds: Vec<_> = rig.calls("A").iter().map(|c| kinds(c)).collect();
    let b_kinds: Vec<_> = rig.calls("B").iter().map(|c| kinds(c)).collect();
    let observed = (
        reached,
        b != a,
        seat_origin(&rig.world, b),
        running(&rig, a),
        b_kinds == a_kinds,
        on_boot_refs(&rig, "B"),
        read_last_ghost(&rig.app_dir()),
        read_last_shell(&b_dir).is_some(),
    );
    let down = (shut_down(&mut rig, b), shut_down(&mut rig, a));

    assert_eq!(
        observed,
        (
            true,
            true,
            Some(GhostSeatOrigin::TestEntry),
            true,
            true,
            Some(1),
            Some("A".to_owned()),
            true,
        ),
        "届いた・別の席・由来・A が動いている・起動の呼出列が A と同じ・OnBoot の Reference の数・\
         App の最後のゴースト・B のシェルの記憶"
    );
    assert_eq!(down, (true, true));
}

#[test]
fn same_folder_is_refused_and_leaves_the_first_running() {
    let (mut rig, a) = rig_with_a(FakeShiori::ConnectFail);
    let a_dir = rig.root.ghost_dir("A");

    let (got, events) =
        capture(|| boot_extra_seat(&mut rig.world, &a_dir, GhostSeatOrigin::TestEntry));
    let observed = (
        got,
        seat_count(&rig),
        running(&rig, a),
        events
            .iter()
            .filter(|e| e.field_str("event") == Some("extra_seat_duplicate"))
            .count(),
    );
    let down = shut_down(&mut rig, a);

    assert_eq!(
        observed,
        (
            Err(ExtraSeatRefusal::DuplicateGhost { seated: a }),
            1,
            true,
            1
        )
    );
    assert!(down);
}

#[test]
fn missing_folder_is_refused_without_a_seat() {
    let (mut rig, a) = rig_with_a(FakeShiori::ConnectFail);
    let missing = rig.root.ghost_dir("無い");

    let (got, events) =
        capture(|| boot_extra_seat(&mut rig.world, &missing, GhostSeatOrigin::TestEntry));
    let observed = (
        got,
        seat_count(&rig),
        running(&rig, a),
        events
            .iter()
            .filter(|e| e.field_str("event") == Some("extra_seat_not_found"))
            .count(),
    );
    let down = shut_down(&mut rig, a);

    assert_eq!(observed, (Err(ExtraSeatRefusal::NotFound), 1, true, 1));
    assert!(down);
}

#[test]
fn boot_failure_leaves_no_seat_and_the_first_running() {
    let (mut rig, a) = rig_with_a(FakeShiori::WiringFail);
    let b_dir = rig.root.ghost_dir("B");

    let (got, events) =
        capture(|| boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry));
    let observed = (
        matches!(got, Err(ExtraSeatRefusal::BootFailed { .. })),
        seat_count(&rig),
        seat_running(&rig.world, "B", None),
        running(&rig, a),
        events
            .iter()
            .filter(|e| e.field_str("event") == Some("extra_seat_boot_failed"))
            .count(),
    );
    let down = shut_down(&mut rig, a);

    assert_eq!(observed, (true, 1, None, true, 1));
    assert!(down);
}

/// A を `origin` の席で起こし、台本の `\![change,ghost,B]` で B へ切り替えて定常に入れる。
/// 返すのは App スコープの最後のゴーストと起動中の印、B のシェルの記憶が在るか。
fn switch_a_to_b_on(origin: GhostSeatOrigin) -> (Option<String>, Option<String>, bool) {
    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::Scripted(Box::new(|| {
                standard_script(r"\0A\![change,ghost,B,--option=raise-event]\e")
                    .get("OnGhostChanging", Ok(Some(r"\0Bへ\e".to_owned())))
            })),
        ),
        (
            "B",
            FakeShiori::Scripted(Box::new(|| {
                standard_script(r"\0B\e").get("OnGhostChanged", Ok(None))
            })),
        ),
    ]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.plant_boot_record("B");
    rig.boot("A");
    let a = first_seat(&rig.world).expect("A の席");
    assert!(rig.wait_steady(), "A が定常に入らない");
    barrier(&rig, a);
    let entity = rig
        .world
        .resource::<GhostSeatIndex>()
        .entity(a)
        .expect("席");
    rig.world.entity_mut(entity).insert(origin);

    let switched = rig.pump_talking_until(|rig| {
        rig.exit_requested()
            || (!rig.calls("B").is_empty()
                && rig
                    .world
                    .first_seat_map::<areka_interface::switch_in_flight::SwitchInFlight>()
                    .is_none())
    });
    assert!(switched && !rig.exit_requested(), "B へ切り替わらない");
    barrier(&rig, a);
    let observed = (
        read_last_ghost(&rig.app_dir()),
        crate::boot_resolve::read_session_mark(&rig.app_dir()),
        read_last_shell(&rig.root.ghost_dir("B")).is_some(),
    );
    assert!(shut_down(&mut rig, a));
    observed
}

#[test]
fn switch_on_a_test_entry_seat_writes_no_app_scope() {
    assert_eq!(
        switch_a_to_b_on(GhostSeatOrigin::TestEntry),
        (Some("A".to_owned()), Some("A".to_owned()), true),
        "最後のゴースト・起動中の印・B のシェルの記憶"
    );
}

#[test]
fn switch_on_the_startup_seat_still_writes_the_app_scope() {
    assert_eq!(
        switch_a_to_b_on(GhostSeatOrigin::Startup),
        (Some("B".to_owned()), Some("B".to_owned()), true),
        "最後のゴースト・起動中の印・B のシェルの記憶"
    );
}

fn called_from_a() -> BootOrigin {
    BootOrigin::Called(areka_kanade::ChangedFrom {
        sakura_name: "えー".to_owned(),
        script: r"\0呼ぶね\e".to_owned(),
        name: "A".to_owned(),
        dir: r"C:\ghosts\A".to_owned(),
    })
}

/// 起動入力の作り口へ渡った由来を控える（作り口そのものは足場のものへ渡す）。
fn record_boot_origins(rig: &mut SwitchRig) -> std::rc::Rc<std::cell::RefCell<Vec<BootOrigin>>> {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let inner = rig
        .world
        .remove_non_send::<GhostBootInputsSource>()
        .expect("起動入力の作り口")
        .into_replaced();
    let log = std::rc::Rc::clone(&seen);
    rig.world
        .insert_non_send(GhostBootInputsSource::Replaced(Box::new(
            move |cfg, origin, modules| {
                log.borrow_mut().push(origin.clone());
                inner(cfg, origin, modules)
            },
        )));
    seen
}

#[test]
fn called_origin_reaches_the_boot_inputs_and_the_seat_is_called() {
    let (mut rig, a) = rig_with_a(FakeShiori::Scripted(Box::new(|| standard_script(r"\0B\e"))));
    let seen = record_boot_origins(&mut rig);
    let b_dir = rig.root.ghost_dir("B");

    let b = boot_extra_seat_with(
        &mut rig.world,
        &b_dir,
        GhostSeatOrigin::Called,
        called_from_a(),
    )
    .expect("B を起こす");
    let observed = (seen.borrow().clone(), seat_origin(&rig.world, b));
    let _ = shut_down(&mut rig, b);
    let down = shut_down(&mut rig, a);

    assert_eq!(
        observed,
        (vec![called_from_a()], Some(GhostSeatOrigin::Called)),
        "kanade への起動の由来・席の由来"
    );
    assert!(down);
}

#[test]
fn plain_entry_passes_the_plain_boot_origin() {
    let (mut rig, a) = rig_with_a(FakeShiori::Scripted(Box::new(|| standard_script(r"\0B\e"))));
    let seen = record_boot_origins(&mut rig);
    let b_dir = rig.root.ghost_dir("B");

    let b =
        boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B を起こす");
    let reached = rig.pump_until(|rig| booted(rig, "B"));
    let observed = (reached, seen.borrow().clone());
    let down = (shut_down(&mut rig, b), shut_down(&mut rig, a));

    assert_eq!(observed, (true, vec![BootOrigin::Plain]));
    assert_eq!(down, (true, true));
}

#[test]
fn same_ghost_from_another_place_is_refused_before_windows_and_roster() {
    let (mut rig, a) = rig_with_a(FakeShiori::ConnectFail);
    let a_dir = rig.root.ghost_dir("A");
    let copy = a_dir
        .parent()
        .and_then(|ghosts| ghosts.parent())
        .expect("根")
        .join("copy")
        .join("a");
    crate::ghost_switch_test_support::copy_tree(&a_dir, &copy, None);
    let entities = rig.world.entities().len();

    let (got, events) = capture(|| {
        boot_extra_seat_with(
            &mut rig.world,
            &copy,
            GhostSeatOrigin::Called,
            called_from_a(),
        )
    });
    let observed = (
        got,
        seat_count(&rig),
        rig.world.entities().len() == entities,
        running(&rig, a),
        events
            .iter()
            .filter(|e| e.field_str("event") == Some("extra_seat_duplicate"))
            .count(),
        events
            .iter()
            .filter(|e| e.field_str("event") == Some("roster_written"))
            .count(),
    );
    let down = shut_down(&mut rig, a);

    assert_eq!(
        observed,
        (
            Err(ExtraSeatRefusal::DuplicateGhost { seated: a }),
            1,
            true,
            true,
            1,
            0
        ),
        "断り・席の数・窓の実体が増えない・A が動いている・断りの記録・名簿に触れない"
    );
    assert!(down);
}

/// 入れ先（`dir` そのもの）を守る走りにする。並びの先頭には書ける根の印を置く。
pub(crate) fn seal(world: &mut World, dir: &Path) -> temp_path_kit::TempPath {
    let user = temp_path_kit::TempPath::under_target("extra-seat-guard");
    let root = dir
        .parent()
        .and_then(Path::parent)
        .expect("根")
        .to_path_buf();
    world.resource_mut::<BootContext>().roots = areka_ghost::BasewareRoots::new(vec![
        areka_ghost::BasewareRoot::user_root(user.path().to_path_buf(), false),
        areka_ghost::BasewareRoot::new(root),
    ]);
    world.insert_resource(crate::package::InstallSide::Sealed {
        dir: dir.to_path_buf(),
    });
    user
}

#[test]
fn a_ghost_in_the_install_folder_is_refused_and_can_be_called_again() {
    let (mut rig, a) = rig_with_a(FakeShiori::Scripted(Box::new(|| standard_script(r"\0B\e"))));
    let b_dir = rig.root.ghost_dir("B");
    let _user = seal(&mut rig.world, &b_dir);
    let install = tree(&b_dir);
    let entities = rig.world.entities().len();

    let (got, events) = capture(|| {
        boot_extra_seat_with(
            &mut rig.world,
            &b_dir,
            GhostSeatOrigin::Called,
            called_from_a(),
        )
    });
    let count = |name: &str| {
        events
            .iter()
            .filter(|e| e.field_str("event") == Some(name))
            .count()
    };
    let observed = (
        got,
        seat_count(&rig),
        rig.world.entities().len() == entities,
        running(&rig, a),
        count("install_folder_refused"),
        count("roster_written"),
        tree(&b_dir) == install,
    );
    rig.world.insert_resource(crate::package::InstallSide::Open);
    let again = boot_extra_seat_with(
        &mut rig.world,
        &b_dir,
        GhostSeatOrigin::Called,
        called_from_a(),
    );
    let down = (
        again.map(|b| shut_down(&mut rig, b)),
        shut_down(&mut rig, a),
    );

    let refused = ExtraSeatRefusal::BootFailed {
        reason: "install_folder".to_owned(),
    };
    assert_eq!(
        observed,
        (Err(refused), 1, true, true, 1, 0, true),
        "断り・席の数・窓の実体が増えない・A が動いている・断りの記録・名簿に触れない・入れ先の木"
    );
    assert_eq!(down, (Ok(true), true), "原因が無くなれば呼べる");
}

/// 起動の文脈の SHIORI の読み方の指定が、2 体目の起動入力へ届く。
#[test]
fn an_extra_seat_boots_with_the_module_policy_of_the_boot_context() {
    use areka_interface::boot_context::ModulePolicy;
    let (mut rig, a) = rig_with_a(FakeShiori::Scripted(Box::new(|| standard_script(r"\0B\e"))));
    let seen = rig.record_modules();
    rig.world.resource_mut::<BootContext>().modules = ModulePolicy::Skip;
    let b_dir = rig.root.ghost_dir("B");

    let b = boot_extra_seat_with(
        &mut rig.world,
        &b_dir,
        GhostSeatOrigin::Called,
        called_from_a(),
    )
    .expect("B を起こす");
    let down = (shut_down(&mut rig, b), shut_down(&mut rig, a));

    assert_eq!(*seen.borrow(), [ModulePolicy::Skip]);
    assert_eq!(down, (true, true));
}
