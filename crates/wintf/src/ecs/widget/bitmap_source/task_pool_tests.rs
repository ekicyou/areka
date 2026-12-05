//! `WintfTaskPool` の檻

use super::WintfTaskPool;

/// `with_threads(1)` のプールはスレッドを 1 本だけ持つ
#[test]
fn with_threads_one_builds_a_single_thread_pool() {
    assert_eq!(WintfTaskPool::with_threads(1).pool.thread_num(), 1);
}

/// タスクを走らせたワーカーは `decode_pool` で名簿に載っている
#[test]
fn a_worker_that_runs_a_task_is_in_the_roster_as_decode_pool() {
    use crate::ecs::world::thread_registry::{ROLE_DECODE_POOL, get_current_thread_id, snapshot};
    use std::sync::mpsc;
    use std::time::Duration;

    let pool = WintfTaskPool::with_threads(1);
    let (tid_tx, tid_rx) = mpsc::channel();
    pool.spawn(move |_| async move {
        let _ = tid_tx.send(get_current_thread_id());
    });
    let tid = tid_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("ワーカーがタスクを走らせる");

    let roles: Vec<String> = snapshot()
        .into_iter()
        .filter(|e| e.tid == tid)
        .map(|e| e.role)
        .collect();
    assert_eq!(roles, [ROLE_DECODE_POOL]);
}
