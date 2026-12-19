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
use crate::test_support::table_of;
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
        stage.rt.on_surface_changed(
            &stage.kero,
            Slot::Shell,
            left,
            StopCause::SurfaceChanged,
            at_ms(0),
        );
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

/// 刻みで見た animation の進み（数えるだけで確保しない）。
#[derive(Default)]
struct Seen {
    sometimes_ticks: usize,
    always_laps: usize,
    always_last: Option<u32>,
    always_lap_at: Option<TimePoint>,
    always_long_laps: usize,
}

/// 範囲つきの `sometimes` と `always` を持つ手作りのシェルで、温まりの後の刻みが確保しない。
#[test]
fn ranged_sometimes_and_always_ticks_allocate_nothing_after_warm_up() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // `always` のコマの待ちを刻みの最大 67ms より長くして、どのコマも刻みに映るようにする。
    let table = table_of(
        "surface0
{
         animation1.interval,sometimes
         animation1.pattern0,overlay,10,50-150,0,0
         animation1.pattern1,overlay,11,50-150,0,0
         animation2.interval,always
         animation2.pattern0,overlay,12,100-300,0,0
         animation2.pattern1,overlay,13,100-300,0,0
         animation2.pattern2,overlay,14,100-300,0,0
}
surface10
{
}
surface11
{
}
surface12
{
}
surface13
{
}
surface14
{
}
",
    );
    let session = AllocSession::begin();
    let draws = Arc::new(AtomicUsize::new(0));
    let mut config = cfg(table, super::tests::always_fire());
    config.pick_rng = seeded_rng(SEED);
    let mut wait = seeded_rng(SEED);
    let counted = Arc::clone(&draws);
    config.wait_rng = Box::new(move |bound| {
        counted.fetch_add(1, Ordering::Relaxed);
        wait(bound)
    });
    let mut rt = LoopRuntime::new(config);
    let mut states = ScopeStates::new(crate::DefaultBinds::uniform(build_static_bindset(&[])));
    states.apply(&ActorKey::from("0"), SurfaceTarget::Show(0));
    let mut seen = Seen::default();
    let mut now = at_ms(0);
    let mut i = 0u64;
    let mut run = |until_ms: i64,
                   session: Option<&AllocSession>,
                   seen: &mut Seen,
                   now: &mut _,
                   i: &mut u64| {
        let mut counts = Vec::new();
        while *now <= at_ms(until_ms) {
            let mut tick = || {
                rt.tick_into(*now, &mut states, &mut |cmd| {
                    if let DisplayCommand::Show { pattern, .. } = cmd {
                        if pattern.get(1).is_some() {
                            seen.sometimes_ticks += 1;
                        }
                        let always = pattern.get(2).map(|f| f.surface_id);
                        if seen.always_last == Some(14) && always == Some(12) {
                            seen.always_laps += 1;
                            // 固定の最小の周 300ms は 33〜67ms の刻みで見ても 367ms に届かない。
                            if seen.always_lap_at.is_some_and(|head| *now > head + ms(450)) {
                                seen.always_long_laps += 1;
                            }
                            seen.always_lap_at = Some(*now);
                        }
                        seen.always_last = always;
                    }
                });
            };
            match session {
                Some(session) => {
                    let ((), tally, sites) = session.window_with_sites(3, tick);
                    counts.push((tally, sites));
                }
                None => tick(),
            }
            *now = *now + step(*i);
            *i += 1;
        }
        counts
    };
    run(20_000, None, &mut seen, &mut now, &mut i);
    seen = Seen::default();
    draws.store(0, Ordering::Relaxed);
    let counts = run(40_000, Some(&session), &mut seen, &mut now, &mut i);
    for (tally, sites) in &counts {
        assert_eq!(tally.allocs, 0, "{tally:?}{sites:#?}");
        assert_eq!(tally.reallocs, 0, "{tally:?}{sites:#?}");
    }
    let draws = draws.load(Ordering::Relaxed);
    assert!(
        draws >= 10,
        "範囲つきの `sometimes` の再生が 20 秒で待ちを引く: {draws}"
    );
    assert!(seen.sometimes_ticks > 0, "`sometimes` のコマが出る");
    // 固定の最小の周 300ms なら 20 秒で 66 周ほど回る。
    assert!(
        (15..50).contains(&seen.always_laps),
        "`always` が範囲から選んだ長さの周をまたぐ: {}",
        seen.always_laps
    );
    assert!(
        seen.always_long_laps >= 20,
        "`always` の周が固定の最小より長い: {}",
        seen.always_long_laps
    );
}

/// 排他の `random`（相手に `always` と `sometimes`）・`shared-index` と `background` の `always` を持つ
/// 手作りのシェルで、温まりの後の刻みが確保しない。
#[test]
fn exclusive_shared_index_and_background_ticks_allocate_nothing_after_warm_up() {
    let table = table_of(
        "surface0
{
         animation1.interval,random,2
         animation1.option,exclusive,(2,3)
         animation1.pattern0,overlay,10,100-200,0,0
         animation1.pattern1,overlay,11,100,0,0
         animation2.interval,always
         animation2.pattern0,overlay,12,100-300,0,0
         animation2.pattern1,overlay,13,100-300,0,0
         animation3.interval,sometimes
         animation3.pattern0,overlay,14,50-150,0,0
         animation4.interval,always
         animation4.option,shared-index
         animation4.pattern0,overlay,15,100,0,0
         animation4.pattern1,overlay,16,100,0,0
         animation5.interval,always
         animation5.option,background
         animation5.pattern0,overlay,17,100,0,0
         animation5.pattern1,overlay,18,100,0,0
}
surface10
{
}
surface11
{
}
surface12
{
}
surface13
{
}
surface14
{
}
surface15
{
}
surface16
{
}
surface17
{
}
surface18
{
}
",
    );
    let session = AllocSession::begin();
    let mut rt = LoopRuntime::new(cfg(table, seeded_rng(SEED)));
    let mut states = ScopeStates::new(crate::DefaultBinds::uniform(build_static_bindset(&[])));
    states.apply(&ActorKey::from("0"), SurfaceTarget::Show(0));
    let mut now = at_ms(0);
    let mut i = 0u64;
    let mut run = |until_ms: i64, session: Option<&AllocSession>, now: &mut _, i: &mut u64| {
        let mut counts = Vec::with_capacity(1_000);
        let mut exclusive_shows = 0usize;
        while *now <= at_ms(until_ms) {
            let mut tick = || {
                rt.tick_into(*now, &mut states, &mut |cmd| {
                    if let DisplayCommand::Show { pattern, .. } = cmd
                        && pattern.get(1).is_some()
                    {
                        exclusive_shows += 1;
                    }
                });
            };
            match session {
                Some(session) => {
                    let ((), tally, sites) = session.window_with_sites(3, tick);
                    counts.push((tally, sites));
                }
                None => tick(),
            }
            *now = *now + step(*i);
            *i += 1;
        }
        (counts, exclusive_shows)
    };
    run(20_000, None, &mut now, &mut i);
    let (counts, exclusive_shows) = run(40_000, Some(&session), &mut now, &mut i);
    for (tally, sites) in &counts {
        assert_eq!(tally.allocs, 0, "{tally:?}{sites:#?}");
        assert_eq!(tally.reallocs, 0, "{tally:?}{sites:#?}");
    }
    assert!(exclusive_shows > 0, "排他のコマが 2 回目の並びに出る");
}
