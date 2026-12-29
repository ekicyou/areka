//! 交代モードの入り切りの記憶のテスト（値の読み・書き手・読み取りだけの走り・覚えた状態の起動）。

use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use std::sync::{Arc, Mutex};

use areka_sylphya::persist::withhold::WithholdGuard;
use dola::time::testing::at_ms;
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::super::board::Mode;
use super::super::gate::tests::{fields, some, world_at};
use super::super::toggle;
use super::super::windows::tests::seat;
use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::boot_resolve::{app_roots, read_last, read_last_ghost};
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_session::{GhostSeatOrigin, GhostSeats};
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_interface::seat_closing::SeatClosing;
use areka_placement::seat::GhostSeatId;

fn put(app: &Path, key: PersistKey, value: &str) {
    let saved = save_scope(
        PersistScope::App,
        &app_roots(app),
        &fs_backend(),
        vec![(key, value.to_owned())],
    );
    assert_eq!(saved, PersistOutcome::Saved);
}

fn stored(app: &Path) -> Option<String> {
    read_last(
        PersistScope::App,
        &app_roots(app),
        PersistKey::GhostSwapMode,
    )
}

fn rig(folders: &[&'static str]) -> SwitchRig {
    let script = || FakeShiori::Scripted(Box::new(|| standard_script(r"\0待つ台本\e")));
    let mut rig = SwitchRig::new(folders.iter().map(|&f| (f, script())).collect());
    rig.wire_app_memory();
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig
}

/// 書き手の席の投函が済むまで待つ。
fn settle(rig: &SwitchRig) {
    let seats = rig.world.non_send::<GhostSeats>();
    let runtime = seats.get(GhostSeatId::FIRST).and_then(|s| s.runtime());
    let publisher = runtime.expect("実行系").sylphya_publisher();
    publisher.barrier().expect("記憶の書き手は生きている");
}

/// 入だけが真。知らない値だけが警告を 1 件残す。
#[test]
fn only_the_on_value_is_read_as_on_and_unknown_values_warn() {
    let tmp = TempPath::under_target("ghost-swap-memory-read");
    let cases = [
        (None, false, 0),
        (Some("on"), true, 0),
        (Some(""), false, 0),
        (Some("On!"), false, 1),
    ];
    for (i, (value, on, warned)) in cases.into_iter().enumerate() {
        let app = tmp.child(&i.to_string());
        if let Some(value) = value {
            put(&app, PersistKey::GhostSwapMode, value);
        }
        let (read, events) = capture(|| read_remembered(&app));
        let warnings = events_named(&events, "ghost_swap_memory_unknown");
        assert_eq!((read, warnings.len()), (on, warned), "{value:?}");
        for warning in warnings {
            assert_eq!(warning.level, tracing::Level::WARN);
            assert_eq!(fields(warning, ["value"]), some(["On!"]));
        }
    }
}

/// 入り切りのたびに書き、断った時は書かない。読み取りだけの走りでは効くが、置き場に残らない。
#[test]
fn every_switch_is_remembered_unless_the_run_is_readonly() {
    let mut rig = rig(&["A"]);
    rig.boot("A");
    let app = rig.app_dir();
    put(&app, PersistKey::LastGhost, "A");
    let mut seen = vec![stored(&app)];

    for _ in 0..2 {
        toggle(&mut rig.world, GhostSeatId::FIRST);
        settle(&rig);
        seen.push(stored(&app));
    }
    {
        let _guard = WithholdGuard::under(rig.root.dir());
        assert!(toggle(&mut rig.world, GhostSeatId::FIRST));
        settle(&rig);
    }
    seen.push(stored(&app));
    put(&app, PersistKey::GhostSwapMode, "on");
    drop(lock(&rig.world.resource::<GhostSwap>().board).suspend());
    toggle(&mut rig.world, GhostSeatId::FIRST);
    settle(&rig);
    seen.push(stored(&app));
    let last = read_last_ghost(&app);
    let exit = rig.exit_requested();
    let down = rig.shutdown();

    assert_eq!(
        seen,
        [None, Some("on"), Some(""), Some(""), Some("on")].map(|v| v.map(str::to_owned))
    );
    assert_eq!(last.as_deref(), Some("A"), "ほかの鍵に触れない");
    assert_eq!((exit, down), (false, true));
}

/// 記憶の書き手が居なければ、起動の文脈の置き場へ直に書く。
#[test]
fn switch_without_a_writer_is_stored_directly() {
    let mut rig = rig(&["A"]);
    rig.boot("A");
    let ctx = rig
        .world
        .remove_resource::<areka_interface::boot_context::BootContext>();
    assert!(rig.shutdown());
    let app = rig.app_dir();
    let mut world = world_at(&Arc::new(Mutex::new(at_ms(0))));
    world.insert_resource(crate::body_systems::NO_BODY);
    world.init_resource::<SeatClosing>();
    world.insert_resource(ctx.expect("起動の文脈"));
    let a = seat(&mut world, "A");

    assert!(toggle(&mut world, a.id));
    let on = stored(&app);
    assert!(!toggle(&mut world, a.id));

    assert_eq!(
        (on.as_deref(), stored(&app).as_deref()),
        (Some("on"), Some(""))
    );
}

/// 覚えた状態で起こすと、1 体目が表示中になり、残りは隠れて起きて起動の台本が待ち行列に並ぶ。
#[test]
fn remembered_mode_boots_the_first_ghost_shown_and_queues_the_rest() {
    let mut rig = rig(&["A", "B"]);
    let app = rig.app_dir();
    put(&app, PersistKey::GhostSwapMode, "on");
    let remembered = read_remembered(&app);
    set_remembered(&mut rig.world, remembered);
    rig.boot("A");
    let dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(&mut rig.world, &dir, GhostSeatOrigin::Startup).expect("B");

    let board = Arc::clone(&rig.world.resource::<GhostSwap>().board);
    let key = lock(&board).key_at(b).expect("結んだ鍵");
    let queued = rig.wait_for(|| lock(&board).held_by(key).is_some());
    let seen = {
        let board = lock(&board);
        (
            board.mode(),
            board.displayed_seat(),
            [GhostSeatId::FIRST, b].map(|seat| board.is_hidden(seat)),
        )
    };
    let session = take_seat_session_for_test(&mut rig.world, b);
    let b_down = session.is_some_and(|s| s.shutdown(areka_kanade::CloseReason::System).is_ok());
    let down = (b_down, rig.shutdown());

    assert!(queued, "B の起動の台本が待ち行列に並ぶ");
    assert_eq!(seen, (Mode::On, Some(GhostSeatId::FIRST), [false, true]));
    assert_eq!(down, (true, true));
}
