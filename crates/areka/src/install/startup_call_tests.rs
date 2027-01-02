//! `--option callghost` の起動の後の呼び出しの決定論テスト。
//!
//! 確かめること: 起動の席から `OnGhostCalling` を送らずに 1 回だけ呼ぶこと・呼ぶ相手がもう動いていれば
//! 呼ばないこと・起動の席が無ければ記録だけ残すこと。根は `TempPath::under_target`。

use std::sync::mpsc::{self, Receiver};

use areka_ghost::BasewareRoot;
use areka_kanade::KanadeMsg;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_seats_test_support::seat_for_test;
use areka_session::ghost_session::GhostSession;
use bevy_ecs::world::World;
use log_capture_kit::{capture, events_named};
use temp_path_kit::TempPath;

use super::*;
use areka_session::reload::test_support::boot_context;

fn put_ghost(tmp: &TempPath, folder: &str) {
    let master = tmp.child("ghost").join(folder).join("ghost").join("master");
    std::fs::create_dir_all(&master).expect("フォルダを組む");
    std::fs::write(
        master.join("descript.txt"),
        format!("charset,UTF-8\nname,{folder}\n"),
    )
    .expect("descript");
}

/// 根に `A`・`C`、起動の席に `A` を据えた World（`seated` が偽なら席を据えない）。
fn world_with(label: &str, seated: bool) -> (World, Receiver<KanadeMsg>, TempPath) {
    let tmp = TempPath::under_target(label);
    put_ghost(&tmp, "A");
    put_ghost(&tmp, "C");
    let root = BasewareRoot::new(tmp.path().to_path_buf());
    let ctx = boot_context(tmp.path(), &root);
    let (tx, rx) = mpsc::channel();
    let mut world = World::new();
    let ghost_root = ctx.startup.cfg.ghost_root.clone();
    world.insert_resource(ctx);
    if seated {
        seat_for_test(&mut world, GhostSession::for_test(Some(tx), ghost_root));
    }
    (world, rx, tmp)
}

/// 入れたゴーストが動いていなければ、起動の席から `OnGhostCalling` を送らずに 1 回だけ呼ぶ。
#[test]
fn calls_the_installed_ghost_once_from_the_boot_seat_without_raise_event() {
    let (mut world, rx, _tmp) = world_with("startup-call-once", true);
    world.insert_resource(StartupCallGhost("C".to_owned()));

    let ((), events) = capture(|| {
        run(&mut world);
        run(&mut world);
    });

    let requested = events_named(&events, "ghost_call_requested");
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(requested[0].field("raise_event"), Some("false"));
    assert_eq!(requested[0].field_str("origin"), Some("automatic"));
    assert_eq!(
        events_named(&events, "startup_callghost_requested").len(),
        1
    );
    assert!(
        rx.try_iter().next().is_none(),
        "OnGhostCalling の台詞の切れ目の待ちは送らない"
    );
    assert!(world.get_resource::<StartupCallGhost>().is_none());
}

/// 入れたゴーストがもう動いていれば呼ばず、info `startup_callghost_already_running` を 1 件残す。
#[test]
fn already_running_ghost_is_not_called() {
    let (mut world, rx, _tmp) = world_with("startup-call-running", true);
    world.insert_resource(StartupCallGhost("A".to_owned()));

    let ((), events) = capture(|| run(&mut world));

    let running = events_named(&events, "startup_callghost_already_running");
    assert_eq!(running.len(), 1, "{events:?}");
    assert_eq!(running[0].level, tracing::Level::INFO);
    assert!(events_named(&events, "ghost_call_requested").is_empty());
    assert!(events_named(&events, "ghost_call_refused").is_empty());
    assert!(rx.try_iter().next().is_none());
}

/// 起動の席が無ければ呼ばず、warn `startup_callghost_no_caller` を 1 件残す。
#[test]
fn no_boot_seat_records_and_calls_nothing() {
    let (mut world, _rx, _tmp) = world_with("startup-call-no-seat", false);
    world.insert_resource(StartupCallGhost("C".to_owned()));

    let ((), events) = capture(|| run(&mut world));

    let warned = events_named(&events, "startup_callghost_no_caller");
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].level, tracing::Level::WARN);
    assert!(events_named(&events, "ghost_call_requested").is_empty());
}

/// 資源が無ければ何もしない（`--install`＋`callghost` で起動しなかった）。
#[test]
fn without_the_resource_nothing_happens() {
    let (mut world, rx, _tmp) = world_with("startup-call-none", true);

    let ((), events) = capture(|| run(&mut world));

    assert!(
        events.iter().all(|e| !e
            .field_str("event")
            .is_some_and(|n| n.starts_with("startup_callghost") || n.starts_with("ghost_call"))),
        "{events:?}"
    );
    assert!(rx.try_iter().next().is_none());
}

/// 渡された席から呼ぶ（起動の席ではない）。もう動いているゴーストなら呼ばない。
#[test]
fn call_installed_calls_from_the_given_seat_unless_already_running() {
    let (mut world, boot_rx, tmp) = world_with("startup-call-given-seat", true);
    put_ghost(&tmp, "B");
    let (kanade, given_rx) = mpsc::channel();
    let (_notice_tx, notices) = mpsc::channel();
    let given = add_seat_for_test(
        &mut world,
        SeatFixture {
            name: "B".to_owned(),
            sakura_name: String::new(),
            ghost_dir: tmp.child("ghost").join("B"),
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    assert_ne!(orderless_target_seat(&world), Some(given));

    let ((), events) = capture(|| call_installed(&mut world, given, "B".to_owned()));
    assert_eq!(
        events_named(&events, "startup_callghost_already_running").len(),
        1,
        "{events:?}"
    );
    assert!(events_named(&events, "ghost_call_requested").is_empty());

    let ((), events) = capture(|| call_installed(&mut world, given, "C".to_owned()));
    let requested = events_named(&events, "ghost_call_requested");
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(
        requested[0].field("caller"),
        Some(given.to_string().as_str())
    );
    assert_eq!(requested[0].field("raise_event"), Some("false"));
    assert!(boot_rx.try_iter().next().is_none());
    assert!(given_rx.try_iter().next().is_none());
}
