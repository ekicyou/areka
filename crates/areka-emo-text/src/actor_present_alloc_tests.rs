//! 文字の提示のフレーム（`present_frame` の本番の道・実 GPU）が、温まりの後に確保しないこと。
//!
//! 待機で面が残るフレームと、トーク中の文字が進まないフレームを、それぞれ 1 回目の並びで温め、
//! 2 回目の並びの数えるフレームを 1 つずつ数える。数える区間は `present_frame` の 1 回で、
//! wintf の描画の係は区間の外で回す（wintf の側は wintf の檻が数える）。

use alloc_count_kit::{AllocSession, AllocTally};
use areka_sakura::contract::{ActorKey, CueCommand};
use bevy_ecs::prelude::World;
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};

use super::present_frame;
use super::test_support::{REVEAL_INTERVAL, com_world, cue, geo_model, render_frame};
use super::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use crate::state::TextLayerConfig;

const IMAGE: (u32, u32) = (240, 120);
const TALK: &str = "あいうえおかきくけこさしすせそたちつてと";

struct Rig {
    world: World,
    rt: TextLayerRuntime,
}

fn rig() -> Rig {
    let (world, window, slot) = com_world();
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(
        ActorKey::from("0"),
        TextSlotBinding::new(slot, window, 1.0, IMAGE, IMAGE),
        ResolvedBalloonText::resolve(&geo_model(), IMAGE),
    );
    rt.apply_cue(&cue("0", ms(0), CueCommand::Text(TALK.into())));
    Rig { world, rt }
}

/// 1 つの並び: フレームの時刻と、そのフレームを数えるか。
type Lap = Vec<(TimePoint, bool)>;

/// トークの `n` 番目の字の間隔の中の 5 フレーム。初めのフレームは字が進むので数えず、残りの 4 つは進まない。
fn talk_lap(n: i64) -> Lap {
    let base = REVEAL_INTERVAL.to_std().as_millis() as i64 * (n + 2);
    [5, 15, 25, 35, 45]
        .into_iter()
        .map(|d| (at_ms(base + d), d != 5))
        .collect()
}

/// 全部の字が見えた後の 8 フレーム（60 Hz 相当の刻み）。どれも数える。
fn idle_lap(n: i64) -> Lap {
    let base = 5_000 + 1_000 * n;
    (0..8).map(|i| (at_ms(base + 16 * i), true)).collect()
}

/// wintf の 1 フレームの後半（描画の係と変化の記録の空け）。区間の外で回す。
fn end_frame(rig: &mut Rig) {
    render_frame(&mut rig.world);
    rig.world.clear_trackers();
}

fn run_uncounted(rig: &mut Rig, lap: &Lap) {
    for &(at, _) in lap {
        present_frame(&mut rig.rt, &mut rig.world, at).expect("フレーム");
        end_frame(rig);
    }
}

/// 並びを回し、数えるフレームの数を返す。`extra_at` のフレームの中で確保を 1 つ足す（較正）。
fn count_lap(
    rig: &mut Rig,
    session: &AllocSession,
    lap: &Lap,
    extra_at: Option<usize>,
) -> Vec<(usize, AllocTally)> {
    let hits_before = rig.rt.frame_gate_hits;
    let mut out = Vec::new();
    for (i, &(at, counted)) in lap.iter().enumerate() {
        let (rt, world) = (&mut rig.rt, &mut rig.world);
        let (result, tally) = session.window(|| {
            let result = present_frame(rt, world, at);
            if extra_at == Some(i) {
                drop(std::hint::black_box(Box::new(0u64)));
            }
            result
        });
        result.expect("フレーム");
        end_frame(rig);
        if counted {
            out.push((i, tally));
        }
    }
    assert_eq!(
        rig.rt.frame_gate_hits - hits_before,
        out.len() as u32,
        "数えるフレームはどれも前のフレームと同じ答えになるフレーム"
    );
    out
}

fn nonzero(tallies: &[(usize, AllocTally)]) -> Vec<(usize, AllocTally)> {
    tallies
        .iter()
        .copied()
        .filter(|(_, t)| t.allocs != 0 || t.reallocs != 0)
        .collect()
}

/// 0 でないフレームの初めの確保の場所を、同じ形の並びをもう 1 周回して採る（失敗の時だけ）。
fn first_sites(rig: &mut Rig, session: &AllocSession, lap: &Lap, frames: &[usize]) -> String {
    let mut out = String::new();
    for (i, &(at, _)) in lap.iter().enumerate() {
        let budget = if frames.contains(&i) { 3 } else { 0 };
        let (rt, world) = (&mut rig.rt, &mut rig.world);
        let (_, _, sites) = session.window_with_sites(budget, || present_frame(rt, world, at));
        end_frame(rig);
        for site in sites {
            out.push_str(&format!(
                "\n--- フレーム {i}・{} バイト・{}\n{}",
                site.size, site.thread, site.backtrace
            ));
        }
    }
    out
}

fn assert_cage(lap: fn(i64) -> Lap) {
    let session = AllocSession::begin();
    let mut rig = rig();
    run_uncounted(&mut rig, &lap(0));
    let tallies = count_lap(&mut rig, &session, &lap(1), None);
    let bad = nonzero(&tallies);
    let sites = if bad.is_empty() {
        String::new()
    } else {
        let frames: Vec<usize> = bad.iter().map(|(i, _)| *i).collect();
        first_sites(&mut rig, &session, &lap(2), &frames)
    };
    for (i, tally) in &tallies {
        assert_eq!(tally.allocs, 0, "フレーム {i} の確保: {bad:?}{sites}");
        assert_eq!(tally.reallocs, 0, "フレーム {i} の再確保: {bad:?}{sites}");
    }
}

fn assert_calibration(lap: fn(i64) -> Lap, extra_at: usize) {
    let session = AllocSession::begin();
    let mut rig = rig();
    run_uncounted(&mut rig, &lap(0));
    let tallies = count_lap(&mut rig, &session, &lap(1), Some(extra_at));
    let bad = nonzero(&tallies);
    assert_eq!(bad.len(), 1, "足したフレームだけが 0 でない: {bad:?}");
    assert_eq!(bad[0].0, extra_at);
    assert_eq!(bad[0].1.allocs, 1);
}

#[test]
fn an_idle_frame_with_the_surface_kept_presents_without_allocating_on_real_gpu() {
    assert_cage(idle_lap);
}

#[test]
fn a_talk_frame_without_a_new_char_presents_without_allocating_on_real_gpu() {
    assert_cage(talk_lap);
}

#[test]
fn one_added_allocation_in_an_idle_frame_turns_the_cage_red() {
    assert_calibration(idle_lap, 3);
}

#[test]
fn one_added_allocation_in_a_talk_frame_without_a_new_char_turns_the_cage_red() {
    assert_calibration(talk_lap, 2);
}
