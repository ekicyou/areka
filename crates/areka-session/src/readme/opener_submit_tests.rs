//! 開く専用のスレッドと唯一の入口のテスト。
//!
//! 入口 `submit` は差し込んだ送り先（`Opener::from_sender`）で判定する。`Opener::spawn` で起こした
//! スレッドはテストのビルドでは OS を呼ばずに断る口を持つので、その記録に行き先が積まれるかを
//! 時間の上限つきで待って判定する（記録はプロセス共有なので件数や位置では判定しない）。

use crate::ghost_seats_test_support::seat_for_test;
use std::sync::mpsc;

use areka_ghost::BasewareRoot;
use areka_ghost::config::listed_name;
use areka_runtime::spine::{Progress, wait_until};
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::super::opener_test_support::{build_ghost_root, dest_url, refused_files};
use super::{OpenJob, Opener, submit, submit_for_talk};
use crate::ghost_seats_test_support::seat_slot_for_test;
use crate::ghost_session::GhostSession;
use crate::log_history::TARGET_ERROR;
use areka_ghost::sink::{GhostPlace, TalkRunner};
use areka_placement::seat::GhostSeatId;

/// 置き場にゴースト `g`（実行系なし）を据えた World。
fn world_with_ghost(root: &BasewareRoot) -> World {
    let mut world = World::new();
    seat_for_test(
        &mut world,
        GhostSession::for_test(None, root.ghost_dir("g")),
    );
    world
}

/// 入口で捨てた行がちょうど 1 行・理由が `reason` であることを判定する。
fn assert_one_drop(events: &[CapturedEvent], reason: &str) -> CapturedEvent {
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1, "error! はちょうど 1 行: {events:?}");
    let ev = errors[0].clone();
    assert_eq!(ev.target, TARGET_ERROR);
    assert_eq!(ev.field_str("event"), Some("open_external_dropped"));
    assert_eq!(ev.field_str("reason"), Some(reason));
    assert_eq!(ev.field_str("kind"), Some("url"));
    assert!(ev.field("destination").is_some());
    assert!(ev.field("tag").is_some());
    ev
}

#[test]
fn submit_copies_the_context_and_sends_one_job() {
    let tmp = TempPath::new("open-ext-submit");
    let root = build_ghost_root(&tmp, ("g", "G"), &[], &[]);
    let mut world = world_with_ghost(&root);
    world.insert_resource(crate::reload::test_support::boot_context(tmp.path(), &root));
    let (tx, rx) = mpsc::channel::<OpenJob>();
    world.insert_resource(Opener::from_sender(tx));

    let d = dest_url("https://example.invalid/a");
    let ((), events) = capture(|| submit(&world, GhostSeatId::FIRST, d.clone()));
    assert!(
        events.iter().all(|e| e.level != tracing::Level::ERROR),
        "{events:?}"
    );

    let job = rx.try_recv().expect("1 件届く");
    assert!(rx.try_recv().is_err(), "1 件だけ");
    assert_eq!(job.destination, d);
    let ghost_dir = std::path::absolute(root.ghost_dir("g")).unwrap();
    // 実行系の無い置き場は descript の名を持たないので、フォルダの絶対パスが名になる。
    assert_eq!(
        job.context.runner,
        TalkRunner {
            name: listed_name(None, &ghost_dir),
            place: Some(GhostPlace {
                master: ghost_dir.join("ghost").join("master"),
                root: ghost_dir,
            }),
        }
    );
    assert_eq!(
        job.context.baseware,
        Some(areka_ghost::BasewareRoots::single(root.dir().to_path_buf()))
    );
    assert_eq!(job.context.impact, None);
}

#[test]
fn submit_without_boot_context_sends_no_baseware() {
    let tmp = TempPath::new("open-ext-submit-noroot");
    let root = build_ghost_root(&tmp, ("g", "G"), &[], &[]);
    let mut world = world_with_ghost(&root);
    let (tx, rx) = mpsc::channel::<OpenJob>();
    world.insert_resource(Opener::from_sender(tx));

    submit(
        &world,
        GhostSeatId::FIRST,
        dest_url("https://example.invalid/b"),
    );
    assert_eq!(rx.try_recv().expect("1 件届く").context.baseware, None);
}

#[test]
fn submit_without_ghost_logs_one_error_and_sends_nothing() {
    for has_slot in [false, true] {
        let mut world = World::new();
        if has_slot {
            seat_slot_for_test(&mut world, None);
        }
        let (tx, rx) = mpsc::channel::<OpenJob>();
        world.insert_resource(Opener::from_sender(tx));

        let ((), events) = capture(|| {
            submit(
                &world,
                GhostSeatId::FIRST,
                dest_url("https://example.invalid/c"),
            )
        });
        let ev = assert_one_drop(&events, "no_ghost");
        assert_eq!(ev.field("ghost"), None, "ゴーストが居なければ名は無い");
        assert!(rx.try_recv().is_err(), "送らない");
    }
}

#[test]
fn submit_without_opener_logs_one_error_with_the_ghost_name() {
    let tmp = TempPath::new("open-ext-submit-noopener");
    let root = build_ghost_root(&tmp, ("g", "G"), &[], &[]);
    let world = world_with_ghost(&root);

    let ((), events) = capture(|| {
        submit(
            &world,
            GhostSeatId::FIRST,
            dest_url("https://example.invalid/d"),
        )
    });
    let ev = assert_one_drop(&events, "no_opener");
    let ghost_dir = std::path::absolute(root.ghost_dir("g")).unwrap();
    assert_eq!(
        ev.field_str("ghost").or(ev.field("ghost")),
        Some(listed_name(None, &ghost_dir).as_str())
    );
}

#[test]
fn submit_to_a_closed_thread_logs_one_error() {
    let tmp = TempPath::new("open-ext-submit-closed");
    let root = build_ghost_root(&tmp, ("g", "G"), &[], &[]);
    let mut world = world_with_ghost(&root);
    let (tx, rx) = mpsc::channel::<OpenJob>();
    drop(rx);
    world.insert_resource(Opener::from_sender(tx));

    let ((), events) = capture(|| {
        submit(
            &world,
            GhostSeatId::FIRST,
            dest_url("https://example.invalid/e"),
        )
    });
    assert_one_drop(&events, "disconnected");
}

/// テストのビルドで起こしたスレッドは OS を呼ばず、断る口の記録に積む。
#[test]
fn spawned_thread_in_test_build_records_and_refuses() {
    let tmp = TempPath::new("open-ext-spawn");
    let root = build_ghost_root(&tmp, ("g", "G"), &[], &[]);
    let mut world = world_with_ghost(&root);
    world.insert_resource(Opener::spawn().expect("スレッドを起こす"));

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let url = format!(
        "https://example.invalid/spawn-{}-{nanos}",
        std::process::id()
    );
    submit(&world, GhostSeatId::FIRST, dest_url(&url));

    wait_until(
        "断る口の記録に行き先が積まれる",
        Progress::Unknown,
        || refused_files().iter().any(|f| f == url.as_str()),
    )
    .unwrap_or_else(|e| panic!("断る口の記録に {url} が無い: {e}"));
}

/// 台本の要求は表示中のゴーストでなく、要求の実行するゴーストで文脈を組む。
#[test]
fn submit_for_talk_uses_the_runner_of_the_request() {
    let tmp = TempPath::new("open-ext-submit-talk");
    let root = build_ghost_root(&tmp, ("g", "G"), &[], &[]);
    let mut world = world_with_ghost(&root);
    world.insert_resource(crate::reload::test_support::boot_context(tmp.path(), &root));
    let (tx, rx) = mpsc::channel::<OpenJob>();
    world.insert_resource(Opener::from_sender(tx));
    let other = root.ghost_dir("other");
    let runner = TalkRunner {
        name: "Other".to_owned(),
        place: Some(GhostPlace {
            master: other.join("ghost").join("master"),
            root: other,
        }),
    };

    submit_for_talk(
        &world,
        dest_url("https://example.invalid/f"),
        runner.clone(),
        None,
    );

    let job = rx.try_recv().expect("1 件届く");
    assert_eq!(job.context.runner, runner);
    assert_eq!(
        job.context.baseware,
        Some(areka_ghost::BasewareRoots::single(root.dir().to_path_buf()))
    );
}

/// 台本の要求はゴーストが居なくても捨てない。
#[test]
fn submit_for_talk_without_ghost_still_sends_the_job() {
    let mut world = World::new();
    let (tx, rx) = mpsc::channel::<OpenJob>();
    world.insert_resource(Opener::from_sender(tx));

    let ((), events) = capture(|| {
        submit_for_talk(
            &world,
            dest_url("https://example.invalid/g"),
            TalkRunner::default(),
            None,
        )
    });
    assert!(
        events.iter().all(|e| e.level != tracing::Level::ERROR),
        "{events:?}"
    );
    assert_eq!(
        rx.try_recv().expect("1 件届く").context.runner,
        TalkRunner::default()
    );
}
