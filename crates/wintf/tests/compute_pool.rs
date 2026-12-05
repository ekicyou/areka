//! World を組むと bevy の ComputeTaskPool のワーカーが名簿に載ることの確かめ
//!
//! ComputeTaskPool はプロセスに 1 つなので、最初に初期化する者が決まるよう専用のテストバイナリに置く。

use std::time::{Duration, Instant};

use bevy_tasks::{ComputeTaskPool, available_parallelism, futures_lite::future::block_on};
use wintf::ecs::world::EcsWorld;
use wintf::ecs::world::thread_registry::{
    ROLE_COMPUTE_POOL, ThreadEntry, get_current_thread_id, snapshot,
};

fn compute_pool_entries() -> Vec<ThreadEntry> {
    snapshot()
        .into_iter()
        .filter(|e| e.role == ROLE_COMPUTE_POOL)
        .collect()
}

fn wait_for_compute_pool_entries(n: usize) -> Vec<ThreadEntry> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let entries = compute_pool_entries();
        if entries.len() >= n || Instant::now() >= deadline {
            return entries;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn building_the_world_puts_compute_pool_workers_in_the_roster_once() {
    assert!(
        ComputeTaskPool::try_get().is_none(),
        "このバイナリでは World を組む前にプールは無い"
    );

    let _first = EcsWorld::new();
    let pool = ComputeTaskPool::get();
    assert_eq!(pool.thread_num(), available_parallelism());

    let worker_tid = block_on(pool.spawn(async { get_current_thread_id() }));
    let entries = wait_for_compute_pool_entries(pool.thread_num());
    assert_eq!(entries.len(), pool.thread_num());
    assert!(entries.iter().any(|e| e.tid == worker_tid));

    let _second = EcsWorld::new();
    assert!(std::ptr::eq(ComputeTaskPool::get(), pool));
    assert_eq!(compute_pool_entries().len(), pool.thread_num());
}
