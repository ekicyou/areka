//! 一番上の抽選の再生が境界の前に終わり、終わりと境界の間に刻みが無い列のテスト。

use super::tests::*;
use super::*;
use areka_parsers::shell::Interval;
use dola::time::testing::at_ms;

/// 1000ms の境界で始まった再生（先頭コマ 0ms・`-1` が `end_ms`）を持つ `random,1` の実行体と、
/// 最初の刻み（0ms）と 1000ms の刻みを済ませた状態を返す。
fn after_first_fire(
    end_ms: u32,
) -> (
    LoopRuntime,
    ScopeStates,
    std::sync::Arc<std::sync::Mutex<RngProbe>>,
) {
    let table = table_single(
        1000,
        1400,
        Interval::Random { k: 1 },
        &[(1410, 0), (-1, end_ms)],
    );
    let (rng, probe) = counting_rng(&[0, 0]);
    let mut rt = LoopRuntime::new(cfg(table, rng));
    let (mut states, _scope) = shown_shell_with_binds(1000, BindSet::from_ids([]));
    assert!(rt.on_tick(at_ms(0), &mut states).is_empty());
    assert!(!rt.on_tick(at_ms(1000), &mut states).is_empty());
    assert_eq!(probe.lock().unwrap().calls, 1);
    (rt, states, probe)
}

#[test]
fn lottery_ended_before_boundary_without_tick_in_between_draws_at_crossing_tick() {
    let (mut rt, mut states, probe) = after_first_fire(50);
    rt.on_tick(at_ms(2000), &mut states);
    assert_eq!(probe.lock().unwrap().calls, 2, "終わった再生はくじに入る");
}

#[test]
fn lottery_ended_after_boundary_before_tick_is_not_playing_at_the_tick() {
    let (mut rt, mut states, probe) = after_first_fire(1050);
    rt.on_tick(at_ms(2100), &mut states);
    assert_eq!(probe.lock().unwrap().calls, 2);
}

#[test]
fn lottery_still_playing_at_crossing_tick_does_not_draw() {
    let (mut rt, mut states, probe) = after_first_fire(1050);
    rt.on_tick(at_ms(2040), &mut states);
    assert_eq!(probe.lock().unwrap().calls, 1);
}

#[test]
fn ended_play_keeps_the_emptied_slot_playback() {
    let (mut rt, mut states, _probe) = after_first_fire(50);
    rt.on_tick(at_ms(1100), &mut states);
    let key = (ActorKey::from("0"), Slot::Shell);
    assert!(rt.playback.get(&key).is_some_and(|pb| pb.is_empty()));
}
