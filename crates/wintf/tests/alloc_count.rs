//! 装置なしの世界の 1 フレーム（門に問う・13 本を回すか省く）が、温まりの後に確保しないこと。
//!
//! 割り当て器はこのバイナリ全体に効くので、ほかのテストのバイナリと分けて置く。

use alloc_count_kit::{AllocSession, AllocTally};
use diag_channels_off::DiagChannelsOff;
use wintf::ecs::world::EcsWorld;
use wintf::ecs::world::tick_gate::{TICK_GATE_WARMUP_FRAMES, TICK_HEARTBEAT_FRAMES};

#[path = "support/diag_channels_off.rs"]
mod diag_channels_off;

#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

/// 本番の `tick_one_frame` と同じく、門に 1 度問い、回すなら 13 本を回し、省くなら数だけ記録する。
fn frame(world: &mut EcsWorld) -> bool {
    let run = world.decide_tick(dola::now()).is_run();
    if run {
        world.try_tick_world();
    } else {
        world.note_skipped_tick();
    }
    run
}

/// 起動直後の全走を抜け、心拍の 2 周ぶんを温める。
fn warmed_world(gate: bool) -> EcsWorld {
    let mut world = EcsWorld::new();
    world.set_tick_gate(gate);
    for _ in 0..TICK_GATE_WARMUP_FRAMES + 2 * TICK_HEARTBEAT_FRAMES {
        frame(&mut world);
    }
    world
}

/// 心拍の 2 周ぶんのフレームを 1 つずつ数える。`extra_at` のフレームで確保を 1 つ足す（較正）。
fn count_lap(
    world: &mut EcsWorld,
    session: &AllocSession,
    extra_at: Option<usize>,
) -> Vec<(bool, AllocTally)> {
    (0..2 * TICK_HEARTBEAT_FRAMES as usize)
        .map(|i| {
            session.window(|| {
                let run = frame(world);
                if extra_at == Some(i) {
                    drop(std::hint::black_box(Box::new(0u64)));
                }
                run
            })
        })
        .collect()
}

fn nonzero(lap: &[(bool, AllocTally)]) -> Vec<(usize, AllocTally)> {
    lap.iter()
        .map(|(_, t)| *t)
        .enumerate()
        .filter(|(_, t)| t.allocs != 0 || t.reallocs != 0)
        .collect()
}

/// 同じ並びをもう 1 周回し、初めに確保したフレームの場所を採る（失敗の時だけ）。
fn first_sites(world: &mut EcsWorld, session: &AllocSession) -> String {
    for i in 0..2 * TICK_HEARTBEAT_FRAMES as usize {
        let (_, _, sites) = session.window_with_sites(4, || frame(world));
        if !sites.is_empty() {
            return sites
                .iter()
                .map(|site| {
                    format!(
                        "\n--- フレーム {i}・{} バイト・{}\n{}",
                        site.size, site.thread, site.backtrace
                    )
                })
                .collect();
        }
    }
    String::new()
}

fn assert_zero(world: &mut EcsWorld, session: &AllocSession, lap: &[(bool, AllocTally)]) {
    let bad = nonzero(lap);
    let sites = if bad.is_empty() {
        String::new()
    } else {
        first_sites(world, session)
    };
    for (i, (_, tally)) in lap.iter().enumerate() {
        assert_eq!(tally.allocs, 0, "フレーム {i} の確保: {bad:?}{sites}");
        assert_eq!(tally.reallocs, 0, "フレーム {i} の再確保: {bad:?}{sites}");
    }
}

#[test]
fn a_frame_without_the_gate_does_not_allocate_after_warm_up() {
    let session = AllocSession::begin();
    let _diag_off = DiagChannelsOff::install();
    let mut world = warmed_world(false);
    let lap = count_lap(&mut world, &session, None);
    assert!(
        lap.iter().all(|(run, _)| *run),
        "門が無効なら毎フレーム回す"
    );
    assert_zero(&mut world, &session, &lap);
}

#[test]
fn heartbeat_and_skipped_frames_do_not_allocate_after_warm_up() {
    let session = AllocSession::begin();
    let _diag_off = DiagChannelsOff::install();
    let mut world = warmed_world(true);
    let lap = count_lap(&mut world, &session, None);
    let runs = lap.iter().filter(|(run, _)| *run).count();
    assert!(
        (2..lap.len()).contains(&runs),
        "心拍で回るフレームと省くフレームの両方を踏む: 回した数 {runs}"
    );
    assert_zero(&mut world, &session, &lap);
}

#[test]
fn one_added_allocation_in_a_frame_turns_the_cage_red() {
    let session = AllocSession::begin();
    let _diag_off = DiagChannelsOff::install();
    let mut world = warmed_world(false);
    let lap = count_lap(&mut world, &session, Some(5));
    let bad: Vec<(usize, u64)> = nonzero(&lap)
        .into_iter()
        .map(|(i, t)| (i, t.allocs))
        .collect();
    assert_eq!(bad, [(5, 1)]);
}
