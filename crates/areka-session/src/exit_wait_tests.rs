//! 終了で背景の仕事を待つ口の決定論テスト。
//!
//! 確かめること: 書いていない仕事は待たずに記録を 1 件残す・書いている最中は書き終わりの合図で戻る・
//! 待った時間 `ms` は門ごとに数える・
//! 残り 0 の予算では直ちに戻って `warn!(exit_wait_timeout)` が 1 件・前の段と同じ出発点から数える・
//! 閉じた門は「始める」「書く段へ入る」を断る・終了の始まりの知らせが `begin_close` の中で 1 回だけ届く。
//!
//! 時間の運に依らない: 書き終わりは別スレッドが合図で知らせ（寝て待つスレッドと競わない）、
//! 上限は出発点を過去に置いて使い切る。実時間を待つのは短い予算を期限まで待つ所だけ。

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use areka_interface::layer_notice::{LayerNoticeDrain, subscribe, unsettled};
use log_capture_kit::capture;
use wintf::ecs::world::EcsWorld;
use wintf::ecs::world::tick_waker::testing;

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;

// ---------------------------------------------------------------- 道具立て

const NAME: &str = "test-work";
const LABEL: &str = r"C:\areka-exit-wait-tests\sample.nar";

/// 門を 1 つ登記した World と、その門を返す。
fn world_with_gate() -> (World, Arc<WorkGate>) {
    let mut world = World::new();
    let gate = Arc::new(WorkGate::default());
    register_gate(&mut world, NAME, gate.clone());
    (world, gate)
}

/// 出発点から上限まで使い切った予算（残り 0）。
fn spent_budget() -> WaitBudget {
    WaitBudget {
        started: Instant::now() - EXIT_WAIT_LIMIT,
        limit: EXIT_WAIT_LIMIT,
    }
}

// ---------------------------------------------------------------- 書いていない仕事

/// 書く前の段に居る仕事は待たない。途中でやめた物の名前を `warn!` に 1 件残す。
#[test]
fn work_not_writing_is_abandoned_without_waiting() {
    let (mut world, gate) = world_with_gate();
    assert!(gate.begin(LABEL.to_owned()));

    let (waits, events) = capture(|| begin_close(&mut world));
    let abandoned = events_named(&events, "exit_wait_abandoned");
    assert_eq!(abandoned.len(), 1, "途中でやめた記録は 1 件: {events:?}");
    assert_eq!(abandoned[0].level, tracing::Level::WARN);
    assert_eq!(abandoned[0].field_str("name"), Some(NAME));
    assert_eq!(abandoned[0].field_str("label"), Some(LABEL));
    assert_eq!(events.len(), 1, "記録は途中でやめた 1 件だけ: {events:?}");

    // 待つ物が無いので、上限の遠い予算でも直ちに戻り、記録を足さない。
    let t0 = Instant::now();
    let (all_written, events) = capture(|| {
        waits.wait(WaitBudget {
            started: Instant::now(),
            limit: Duration::from_secs(3600),
        })
    });
    assert!(all_written, "待つ物が無ければ書き終えている");
    assert!(t0.elapsed() < Duration::from_secs(1), "待たない");
    assert!(events.is_empty(), "待つ物が無ければ記録 0 件: {events:?}");
}

/// 何も扱っていない門・門の登記が無い World は、記録 0 件で直ちに戻る。
#[test]
fn idle_gate_and_empty_world_leave_no_record() {
    let (mut world, _gate) = world_with_gate();
    let (waits, events) = capture(|| begin_close(&mut world));
    assert!(events.is_empty(), "{events:?}");
    let (all_written, events) = capture(|| waits.wait(spent_budget()));
    assert!(all_written);
    assert!(events.is_empty(), "{events:?}");

    let mut bare = World::new();
    let (waits, events) = capture(|| begin_close(&mut bare));
    assert!(events.is_empty(), "{events:?}");
    let (all_written, events) = capture(|| waits.wait(spent_budget()));
    assert!(all_written);
    assert!(events.is_empty(), "{events:?}");
}

// ---------------------------------------------------------------- 書いている最中の仕事

/// 書いている最中の仕事は、書き終わりの合図で戻り `info!(exit_wait_done)` を 1 件残す。
#[test]
fn writing_work_returns_when_write_ends() {
    let (mut world, gate) = world_with_gate();
    assert!(gate.begin(LABEL.to_owned()));
    assert!(gate.enter_write());

    let (waits, events) = capture(|| begin_close(&mut world));
    assert!(
        events.is_empty(),
        "書いている最中は途中でやめた扱いにしない: {events:?}"
    );

    let (go_tx, go_rx) = mpsc::channel::<()>();
    let worker_gate = gate.clone();
    let worker = thread::spawn(move || {
        go_rx.recv().expect("合図を受ける");
        worker_gate.leave_write();
        worker_gate.end();
    });
    go_tx.send(()).expect("合図を送る");

    let (all_written, events) = capture(|| {
        waits.wait(WaitBudget {
            started: Instant::now(),
            limit: Duration::from_secs(3600),
        })
    });
    worker.join().expect("背景の仕事が終わる");
    assert!(all_written, "書き終えたら真");

    let done = events_named(&events, "exit_wait_done");
    assert_eq!(done.len(), 1, "間に合った記録は 1 件: {events:?}");
    assert_eq!(done[0].level, tracing::Level::INFO);
    assert!(done[0].field("ms").is_some(), "待った時間を載せる");
    assert!(events_named(&events, "exit_wait_timeout").is_empty());
}

/// `ms` は門ごとに数える: 先の門を上限まで待っても、書き終えていた後の門にその待ちを足さない。
#[test]
fn done_ms_is_counted_per_gate() {
    let mut world = World::new();
    let slow = Arc::new(WorkGate::default());
    let fast = Arc::new(WorkGate::default());
    register_gate(&mut world, "slow", slow.clone());
    register_gate(&mut world, "fast", fast.clone());
    assert!(slow.enter_write());
    assert!(fast.enter_write());
    let waits = begin_close(&mut world);
    fast.leave_write();

    let budget = WaitBudget {
        started: Instant::now(),
        limit: Duration::from_millis(200),
    };
    let (all_written, events) = capture(|| waits.wait(budget));
    let since_deadline = (budget.started + budget.limit).elapsed();
    assert!(
        !all_written,
        "1 本でも待ちきれなければ、後の門が間に合っても偽"
    );

    let timeout = events_named(&events, "exit_wait_timeout");
    assert_eq!(timeout.len(), 1, "先の門は上限まで待つ: {events:?}");
    assert_eq!(timeout[0].field_str("name"), Some("slow"));
    let done = events_named(&events, "exit_wait_done");
    assert_eq!(done.len(), 1, "後の門は間に合った: {events:?}");
    assert_eq!(done[0].field_str("name"), Some("fast"));
    let ms: u64 = done[0]
        .field("ms")
        .and_then(|ms| ms.parse().ok())
        .unwrap_or_else(|| panic!("fast の記録に ms が無い: {events:?}"));
    // 後の門の番は先の門が期限まで待った後に始まるので、門ごとに数えた `ms` は期限から
    // 今までの時間を越えない（スレッドがどこで止まっても成り立つ）。先の門の待ちを足すと越える。
    assert!(
        Duration::from_millis(ms) <= since_deadline,
        "待たなかった門に先の門の待ちが足されている（期限から {since_deadline:?}）: {events:?}"
    );
}

/// 残り 0 の予算では待たずに戻り、`warn!(exit_wait_timeout)` を 1 件残す。本文は門に
/// 依らない語で、書きかけの場所は `label` の欄が運ぶ。
#[test]
fn spent_budget_returns_at_once_with_one_timeout_warning() {
    let (mut world, gate) = world_with_gate();
    assert!(gate.begin(LABEL.to_owned()));
    assert!(gate.enter_write());
    let waits = begin_close(&mut world);

    let t0 = Instant::now();
    let (all_written, events) = capture(|| waits.wait(spent_budget()));
    assert!(!all_written, "待ちきれなければ偽");
    assert!(t0.elapsed() < Duration::from_secs(1), "残り 0 なら待たない");

    let timeout = events_named(&events, "exit_wait_timeout");
    assert_eq!(timeout.len(), 1, "上限の記録は 1 件: {events:?}");
    assert_eq!(timeout[0].level, tracing::Level::WARN);
    assert_eq!(timeout[0].field_str("name"), Some(NAME));
    assert_eq!(timeout[0].field_str("label"), Some(LABEL));
    // 本文は門（インストール・更新）に依らない語で、場所は `label` が運ぶ。
    let message = timeout[0].message();
    assert!(
        message.contains("取得か書き込みの途中だった")
            && message.contains("書きかけの物が作業場所に残っているかもしれない")
            && message.contains("label"),
        "書きかけの物が残りうることと、場所は label を見ることを書く: {message}"
    );
    assert!(
        !message.contains(".nar-work"),
        "インストールの作業フォルダに決め打ちしない: {message}"
    );
    assert_eq!(events.len(), 1, "{events:?}");
}

/// OS の終了の形: 前の段（ゴーストを降ろす待ち）と同じ出発点を渡すと、使った分だけ短く待ち、
/// 出発点からの合計は上限を超えない。今から上限を数え直すと 1 秒以上待つ。
#[test]
fn shared_start_keeps_total_within_limit() {
    // 前の段が上限を使い切った（さらに超えた）後: 待たずに戻る。
    let (mut world, gate) = world_with_gate();
    assert!(gate.begin(LABEL.to_owned()));
    assert!(gate.enter_write());
    let waits = begin_close(&mut world);
    let t0 = Instant::now();
    waits.wait(WaitBudget {
        started: Instant::now() - Duration::from_secs(10),
        limit: EXIT_WAIT_LIMIT,
    });
    assert!(
        t0.elapsed() < Duration::from_secs(1),
        "使い切った後は待たない"
    );

    // 前の段が上限のほとんどを使った後: 残り（20 ミリ秒）だけ待つ。
    let (mut world, gate) = world_with_gate();
    assert!(gate.enter_write());
    let waits = begin_close(&mut world);
    let used = Duration::from_secs(1);
    let budget = WaitBudget {
        started: Instant::now() - used,
        limit: used + Duration::from_millis(20),
    };
    let t0 = Instant::now();
    waits.wait(budget);
    assert!(
        t0.elapsed() < used,
        "残りだけ待つ（今から上限を数え直さない）: {:?}",
        t0.elapsed()
    );
    assert!(budget.started.elapsed() >= budget.limit, "上限までは待つ");
}

// ---------------------------------------------------------------- 閉じた門・知らせ

/// 門が閉じた後は「始める」「書く段へ入る」が偽を返す。
#[test]
fn closed_gate_refuses_begin_and_enter_write() {
    let (mut world, gate) = world_with_gate();
    assert!(!gate.is_closing());
    let _ = begin_close(&mut world);
    assert!(gate.is_closing());
    assert!(!gate.begin(LABEL.to_owned()), "閉じた後は始めない");
    assert!(!gate.enter_write(), "閉じた後は書く段へ入らない");
}

/// 受け手が見た `ExitStarted` 1 件ごとの、門が閉じていたか。
#[derive(Resource, Default)]
struct Told(Vec<bool>);

/// 刻みを回した後の `begin_close` は、戻る前に受け手へ `ExitStarted` を門を閉じた後の 1 件だけ渡し、2 回目は送らない。
#[test]
fn begin_close_delivers_exit_started_once_before_returning() {
    let _wakes = testing::lock();
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    areka_runtime::register_frame_system(world);
    world.init_resource::<Told>();
    let inbox = Mutex::new(subscribe(world));
    let gate = Arc::new(WorkGate::default());
    register_gate(world, NAME, gate.clone());
    world.resource_mut::<Schedules>().add_systems(
        LayerNoticeDrain,
        move |mut told: ResMut<Told>| {
            for notice in inbox.lock().expect("受信端").try_iter() {
                assert!(matches!(notice, LayerNotice::ExitStarted), "{notice:?}");
                told.0.push(gate.is_closing());
            }
        },
    );
    ecs.try_tick_world();
    let world = ecs.world_mut();
    assert!(world.resource::<Told>().0.is_empty());

    let _ = begin_close(world);
    assert_eq!(world.resource::<Told>().0, [true]);
    let _ = begin_close(world);
    assert_eq!(world.resource::<Told>().0, [true]);
    assert_eq!(unsettled(world), None);
}
