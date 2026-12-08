//! 実物の emo2 の表で、温まりの後の seriko の刻みが確保しないこと。
//!
//! 並びは emo2 の決定論の檻と同じ 60 秒（本番の種・33〜67ms の刻み・途中で `\1` を 10 → 2200）。
//! 1 回目で温め、`\1` を 10 へ戻してから同じ並びをもう 1 回回し、その全部の刻みを 1 つずつ数える。

use super::parts_emo2_tests::{RUN_MS, SEED, SWITCH_MS, emo2_shell_table, step};
use super::tests::cfg;
use super::*;
use crate::bind::build_static_bindset;
use crate::resolve::SurfaceTarget;
use crate::state::ApplyOutcome;
use alloc_count_kit::{AllocSession, AllocSite, AllocTally};
use dola::time::testing::{at_ms, ms};

const KERO_FIRST: u32 = 10;
const KERO_SECOND: u32 = 2200;

struct Stage {
    rt: LoopRuntime,
    states: ScopeStates,
    kero: ActorKey,
}

fn stage() -> Stage {
    let binds = build_static_bindset(&[1100, 1207, 1302, 1400, 1500, 1800]);
    let rt = LoopRuntime::new(cfg(emo2_shell_table(), seeded_rng(SEED)));
    let mut states = ScopeStates::new(crate::DefaultBinds::uniform(binds));
    let kero = ActorKey::from("1");
    states.apply(&ActorKey::from("0"), SurfaceTarget::Show(1000));
    states.apply(&kero, SurfaceTarget::Show(KERO_FIRST));
    Stage { rt, states, kero }
}

/// actor の Emote の扱いと同じ手順で `\1` を替える（数えない）。
fn switch_kero(stage: &mut Stage, to: u32) {
    let left = stage
        .states
        .surface_of(&stage.kero, Slot::Shell)
        .unwrap_or_default();
    if let ApplyOutcome::Changed(_) = stage.states.apply(&stage.kero, SurfaceTarget::Show(to)) {
        stage
            .rt
            .on_surface_changed(&stage.kero, Slot::Shell, left, StopCause::SurfaceChanged);
    }
}

/// 刻み 1 つの数と、その刻みが出した `Show` の面。
struct TickCount {
    at_ms: i64,
    tally: AllocTally,
    sites: Vec<AllocSite>,
    shown: Vec<u32>,
}

/// `origin_ms` から 60 秒の並びを回す。`session` があれば刻みごとに数え、`extra_at` 番目の刻みの中で確保を 1 つ足す。
fn run_lap(
    stage: &mut Stage,
    origin_ms: i64,
    session: Option<&AllocSession>,
    extra_at: Option<usize>,
) -> Vec<TickCount> {
    let mut counts = Vec::with_capacity(2_000);
    let mut shown = Vec::with_capacity(8);
    let mut switched = false;
    let mut now = at_ms(origin_ms);
    let mut i = 0;
    while now <= at_ms(origin_ms + RUN_MS) {
        if !switched && now > at_ms(origin_ms + SWITCH_MS) {
            switch_kero(stage, KERO_SECOND);
            switched = true;
        }
        let (rt, states) = (&mut stage.rt, &mut stage.states);
        let mut tick = || {
            rt.tick_into(now, states, &mut |cmd| {
                if let DisplayCommand::Show { surface_id, .. } = cmd {
                    shown.push(surface_id);
                }
            });
            if extra_at == Some(i) {
                drop(std::hint::black_box(Box::new(0u64)));
            }
        };
        match session {
            Some(session) => {
                let ((), tally, sites) = session.window_with_sites(3, tick);
                counts.push(TickCount {
                    at_ms: now.as_ticks() / ms(1).as_ticks(),
                    tally,
                    sites,
                    shown: shown.clone(),
                });
            }
            None => tick(),
        }
        shown.clear();
        now = now + step(i as u64);
        i += 1;
    }
    counts
}

/// 1 回目で温め、`\1` を最初の面へ戻してから 2 回目を数える。
fn counted_second_lap(extra_at: Option<usize>) -> Vec<TickCount> {
    let session = AllocSession::begin();
    let mut stage = stage();
    run_lap(&mut stage, 0, None, None);
    switch_kero(&mut stage, KERO_FIRST);
    let origin = RUN_MS + 1_000;
    run_lap(&mut stage, origin, Some(&session), extra_at)
}

fn nonzero(counts: &[TickCount]) -> Vec<&TickCount> {
    counts
        .iter()
        .filter(|c| c.tally.allocs != 0 || c.tally.reallocs != 0)
        .collect()
}

fn describe(bad: &[&TickCount]) -> String {
    let mut out = String::new();
    for c in bad {
        out.push_str(&format!(
            "\n=== {}ms 確保 {}・再確保 {}・出した面 {:?}",
            c.at_ms, c.tally.allocs, c.tally.reallocs, c.shown
        ));
        for site in &c.sites {
            out.push_str(&format!(
                "\n--- {} バイト・{}\n{}",
                site.size, site.thread, site.backtrace
            ));
        }
    }
    out
}

#[test]
fn every_seriko_tick_of_the_second_emo2_lap_allocates_nothing() {
    let counts = counted_second_lap(None);
    let bad = nonzero(&counts);
    let report = describe(&bad);
    for c in &counts {
        assert_eq!(c.tally.allocs, 0, "{}ms の刻みの確保:{report}", c.at_ms);
        assert_eq!(c.tally.reallocs, 0, "{}ms の刻みの再確保:{report}", c.at_ms);
    }
    let shows: Vec<u32> = counts
        .iter()
        .flat_map(|c| c.shown.iter().copied())
        .collect();
    let quiet = counts.iter().filter(|c| c.shown.is_empty()).count();
    assert!(quiet > 0, "コマが進まない刻みを踏む");
    for surface in [1000, KERO_FIRST, KERO_SECOND] {
        assert!(
            shows.contains(&surface),
            "2 回目の並びで面 {surface} のコマが進む: {shows:?}"
        );
    }
}

#[test]
fn one_added_allocation_in_a_seriko_tick_turns_the_cage_red() {
    let counts = counted_second_lap(Some(100));
    let bad = nonzero(&counts);
    assert_eq!(bad.len(), 1, "足した刻みだけが 0 でない:{}", describe(&bad));
    assert!(std::ptr::eq(bad[0], &counts[100]));
    assert_eq!(bad[0].tally.allocs, 1);
}
