//! `--option callghost` の起動の後の呼び出しの決定論テスト。
//!
//! 確かめること: 起動の席から `OnGhostCalling` を送らずに 1 回だけ呼ぶこと・呼ぶ相手がもう動いていれば
//! 呼ばないこと・起動の席が無ければ記録だけ残すこと。根は `TempPath::under_target`。

use std::sync::mpsc::{self, Receiver};

use areka_ghost::BasewareRoot;
use areka_kanade::KanadeMsg;
use areka_session::ghost_seats_test_support::seat_for_test;
use areka_session::ghost_session::GhostSession;
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture};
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

fn named<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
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

    let requested = named(&events, "ghost_call_requested");
    assert_eq!(requested.len(), 1, "{events:?}");
    assert_eq!(requested[0].field("raise_event"), Some("false"));
    assert_eq!(requested[0].field_str("origin"), Some("automatic"));
    assert_eq!(named(&events, "startup_callghost_requested").len(), 1);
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

    let running = named(&events, "startup_callghost_already_running");
    assert_eq!(running.len(), 1, "{events:?}");
    assert_eq!(running[0].level, tracing::Level::INFO);
    assert!(named(&events, "ghost_call_requested").is_empty());
    assert!(named(&events, "ghost_call_refused").is_empty());
    assert!(rx.try_iter().next().is_none());
}

/// 起動の席が無ければ呼ばず、warn `startup_callghost_no_caller` を 1 件残す。
#[test]
fn no_boot_seat_records_and_calls_nothing() {
    let (mut world, _rx, _tmp) = world_with("startup-call-no-seat", false);
    world.insert_resource(StartupCallGhost("C".to_owned()));

    let ((), events) = capture(|| run(&mut world));

    let warned = named(&events, "startup_callghost_no_caller");
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].level, tracing::Level::WARN);
    assert!(named(&events, "ghost_call_requested").is_empty());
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
