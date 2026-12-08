//! スレッド開始フック（[`super::install_thread_start_hook`]）の決定論テスト。
//!
//! フックはプロセス共有で **1 度しか導入できない**（最初が勝つ）。テストが並列に走る中で
//! 導入順を取り合わないよう、どのテストも [`install_probe_hook`] を通して同じ検査用フックを入れる。

use super::*;
use std::sync::{Mutex, Once};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// フックが観測した（アクター名, 走ったスレッド）の記録。
static OBSERVED: Mutex<Vec<(String, ThreadId)>> = Mutex::new(Vec::new());

/// フックの中の記録の宛先（このファイル専用・ほかの試験の記録と混ざらない）。
const TARGET: &str = "areka_actor::spawn_hook_tests";

/// 検査用フックが panic するアクター名。
const PANICKING: &str = "hook-panics";

/// 検査用フック。名前と「今どのスレッドで走っているか」を記録し、追跡の記録を 1 件出す。
/// 名前が [`PANICKING`] の時だけ panic する。
fn probe_hook(name: &str) {
    tracing::trace!(target: TARGET, actor = name, "フックの中の追跡");
    if name == PANICKING {
        panic!("フックの中の panic");
    }
    let mut seen = OBSERVED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    seen.push((name.to_owned(), thread::current().id()));
}

/// 2 度目の導入が `Err` になることの対照に使う別のフック（呼ばれない）。
fn never_installed_hook(_name: &str) {}

fn install_probe_hook() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        install_thread_start_hook(probe_hook).expect("最初の導入は成功するはず");
    });
}

#[test]
fn hook_runs_on_the_spawned_thread_and_only_the_first_install_wins() {
    install_probe_hook();

    let caller = thread::current().id();
    let (tx, handle) = spawn_actor::<(), _>("hook-probe", |_rx| {});
    drop(tx);
    handle.join().expect("body は正常終了するはず");

    let seen = OBSERVED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let hit = seen
        .iter()
        .find(|(name, _)| name == "hook-probe")
        .expect("フックはアクター名を受け取って呼ばれるはず");
    assert_ne!(
        hit.1, caller,
        "フックは生成された側のスレッドの中で走るはず（呼び出し側では走らない）"
    );

    assert!(
        install_thread_start_hook(never_installed_hook).is_err(),
        "2 度目の導入は Err（最初の導入が勝つ）"
    );

    let (tx2, handle2) = spawn_actor::<(), _>("hook-probe-2", |rx| {
        while rx.recv_timeout(Duration::from_millis(50)).is_ok() {}
    });
    drop(tx2);
    handle2.join().expect("2 本目も正常終了するはず");

    // 窓の中で起こしたアクターでは、フックの中の記録も窓に入る（受け手を据えるのがフックより前）。
    let ((), events) = log_capture_kit::capture(|| {
        let (tx3, handle3) = spawn_actor::<(), _>("hook-probe-window", |_rx| {});
        drop(tx3);
        handle3.join().expect("3 本目も正常終了するはず");
    });
    assert!(
        events
            .iter()
            .any(|e| e.target == TARGET && e.field_str("actor") == Some("hook-probe-window")),
        "窓の中で起こしたアクターのフックの記録が窓に入るはず: {events:?}"
    );
}

fn assert_hook_panic(joined: Result<(), ActorError>) {
    match joined {
        Err(ActorError::Panicked { actor, message }) => {
            assert_eq!(actor, PANICKING);
            assert_eq!(message, "フックの中の panic");
        }
        Ok(()) => panic!("フックの panic は join で見えるはず"),
    }
}

#[test]
fn a_panicking_hook_is_reported_by_join_on_a_reused_thread_as_on_a_spawned_one() {
    install_probe_hook();

    let (tx, handle) = spawn_actor::<(), _>(PANICKING, |_rx| {});
    drop(tx);
    assert_hook_panic(handle.join());

    let carriers = ActorCarriers::new();
    let (ran_tx, ran_rx) = mpsc::channel();
    let (tx, handle) = spawn_actor_reused::<(), _>(&carriers, PANICKING, move |_rx| {
        let _ = ran_tx.send(());
    });
    drop(tx);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !handle.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(1));
    }
    assert!(
        handle.is_finished(),
        "フックが panic しても本体の終わりは知らされるはず（知らされないと join が戻らない）"
    );
    assert_hook_panic(handle.join());
    assert_eq!(
        ran_rx.try_recv(),
        Err(mpsc::TryRecvError::Disconnected),
        "フックが panic した時は本体を回さない"
    );

    let (tx, handle) = spawn_actor_reused::<(), _>(&carriers, "hook-panics-next", |_rx| {});
    drop(tx);
    handle
        .join()
        .expect("フックが panic したスレッドでも次の本体は正常に終わる");
}

#[test]
fn hook_runs_once_per_reused_thread_and_logs_into_the_window_of_its_first_body() {
    install_probe_hook();
    let carriers = ActorCarriers::new();
    let ((), events) = log_capture_kit::capture(|| {
        for name in ["hook-reused-1", "hook-reused-2"] {
            let (tx, handle) = spawn_actor_reused::<(), _>(&carriers, name, |_rx| {});
            drop(tx);
            handle.join().expect("本体は正常に終わる");
        }
    });
    let hooked: Vec<_> = events
        .iter()
        .filter(|e| e.target == TARGET)
        .map(|e| e.field_str("actor"))
        .collect();
    assert_eq!(
        hooked,
        [Some("hook-reused-1")],
        "フックはスレッドを起こした最初の本体の窓の中で 1 度だけ走るはず"
    );
}
