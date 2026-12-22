//! コマが進むフレームの UI 側の提示（指令の受け取りから描き直しの依頼まで）が、温まりの後に確保しないこと。
//!
//! 検体は emo2 の本物のシェル（実の GPU）。並びは面 1000 のまばたき（`animation1400`）を 2 周回すコマの列で、
//! 合成メモの容量（3）より多い 4 つのコマを巡るので、控えに当たる適用と外れる適用の両方を踏む。
//! 1 回目の並びで温め、2 回目の並びの全部の適用を 1 つずつ数える。数える区間は `apply` の 1 回で、
//! wintf の描画の係は回さない（wintf の側は wintf の檻が数える）。

use super::*;

use alloc_count_kit::{AllocSession, AllocTally};
use areka_emo_atlas::WicDecoderArm;
use areka_emo_compose::{ComposeMethod, DrawPlan, Look, Looks, PathStep, PatternFrame};

use super::test_support::{make_world_with_gpu, spawn_window_with_dpi};
use crate::shell_target::load_shell_target;
use crate::shell_target::test_support::EMO2;

const TARGET: TargetId = TargetId(0);
const BODY: u32 = 1000;
const BLINK: u32 = 1400;

/// まばたきの並び（`animation1400` の pattern1..3 と、載っていない経過 0）を 2 周。
fn blink_frames() -> Vec<PatternState> {
    let frame = |surface_id| {
        let mut state = PatternState::default();
        state.set(
            BLINK,
            PatternFrame {
                surface_id,
                method: ComposeMethod::Overlay,
                x: 0,
                y: 0,
            },
        );
        state
    };
    let lap = [
        PatternState::default(),
        frame(1412),
        frame(1411),
        frame(1410),
    ];
    lap.iter().chain(&lap).cloned().collect()
}

struct Stage {
    world: World,
    presenter: EmoPresenter,
    binds: BindSet,
    frames: Vec<PatternState>,
}

fn stage() -> Stage {
    let mut world = make_world_with_gpu();
    let window = spawn_window_with_dpi(&mut world, 96);
    let decoder = WicDecoderArm::new().expect("WIC の復号器");
    let shell = load_shell_target(&EMO2.folder().join("shell").join("master"), &decoder)
        .expect("emo2 のシェルを読む");
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(
        TARGET,
        window,
        shell.build_world(),
        shell.atlas().clone(),
        96,
    );
    Stage {
        world,
        presenter,
        binds: BindSet::from_ids([1100, 1207, 1302, BLINK, 1500, 1800]),
        frames: blink_frames(),
    }
}

fn show_command(stage: &Stage, pattern: &PatternState) -> PresentCommand {
    PresentCommand::ShowSurface {
        target: TARGET,
        surface_id: BODY,
        binds: stage.binds.clone(),
        pattern: pattern.clone(),
        reply: None,
    }
}

/// wintf の 1 フレームの終わり（`try_tick_world` の末尾）と同じく変化の記録を空ける。描画の係は回さない。
fn end_frame(stage: &mut Stage) {
    stage.world.clear_trackers();
}

/// 並びを 1 周回す（数えない）。どの適用も成り立つこと。
fn warm_up(stage: &mut Stage) {
    for i in 0..stage.frames.len() {
        let cmd = show_command(stage, &stage.frames[i]);
        stage.presenter.apply(&mut stage.world, cmd);
        end_frame(stage);
        let t = &stage.presenter.targets[&TARGET];
        assert_eq!(
            t.current_surface_id,
            Some(BODY),
            "温まりの {i} 番目が成り立たない"
        );
    }
}

/// 並びを 1 周回し、適用ごとの数を返す。`extra_at` の適用の中で確保を 1 つ足す（較正）。
fn count_lap(
    stage: &mut Stage,
    session: &AllocSession,
    extra_at: Option<usize>,
) -> Vec<AllocTally> {
    (0..stage.frames.len())
        .map(|i| {
            let cmd = show_command(stage, &stage.frames[i]);
            let (world, presenter) = (&mut stage.world, &mut stage.presenter);
            let ((), tally) = session.window(|| {
                presenter.apply(world, cmd);
                if extra_at == Some(i) {
                    drop(std::hint::black_box(Box::new(0u64)));
                }
            });
            end_frame(stage);
            tally
        })
        .collect()
}

/// 全部の適用で確保も再確保も 0 か。0 でない適用を並べて返す。
fn nonzero(tallies: &[AllocTally]) -> Vec<(usize, AllocTally)> {
    tallies
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, t)| t.allocs != 0 || t.reallocs != 0)
        .collect()
}

/// 0 でない適用の初めの確保の場所を、同じ並びをもう 1 周回して採る（失敗の時だけ）。
fn first_sites(stage: &mut Stage, session: &AllocSession, frames: &[usize]) -> String {
    let mut out = String::new();
    for i in 0..stage.frames.len() {
        let cmd = show_command(stage, &stage.frames[i]);
        let (world, presenter) = (&mut stage.world, &mut stage.presenter);
        let budget = if frames.contains(&i) { 3 } else { 0 };
        let ((), _, sites) = session.window_with_sites(budget, || presenter.apply(world, cmd));
        end_frame(stage);
        for site in sites {
            out.push_str(&format!(
                "\n--- 適用 {i}・{} バイト・{}\n{}",
                site.size, site.thread, site.backtrace
            ));
        }
    }
    out
}

#[test]
fn a_frame_advance_presents_without_allocating_after_warm_up_on_real_gpu() {
    let session = AllocSession::begin();
    let mut stage = stage();
    warm_up(&mut stage);
    let tallies = count_lap(&mut stage, &session, None);
    let bad = nonzero(&tallies);
    let bad_frames: Vec<usize> = bad.iter().map(|(i, _)| *i).collect();
    let sites = if bad.is_empty() {
        String::new()
    } else {
        first_sites(&mut stage, &session, &bad_frames)
    };
    for (i, tally) in tallies.iter().enumerate() {
        assert_eq!(tally.allocs, 0, "適用 {i} の確保: {bad:?}{sites}");
        assert_eq!(tally.reallocs, 0, "適用 {i} の再確保: {bad:?}{sites}");
    }
    let t = &stage.presenter.targets[&TARGET];
    assert_eq!(t.current_surface_id, Some(BODY), "2 回目の並びも成り立つ");
}

/// 計画の絵の 1 枚ずつに `look` を当てる値の組。
fn looks_of_images(plan: &DrawPlan, look: Look) -> Looks {
    let looks: Looks = plan
        .pictures()
        .filter(|path| matches!(path.steps.last(), Some(PathStep::Element { .. })))
        .map(|path| (path, look))
        .collect();
    assert!(looks.len() > 3, "較正: 値を当てる絵が在る");
    looks
}

/// 絵の 1 枚ずつに値を当てる道も、温まりの後に確保しない（コマごとに節の形が変わる、まとまりとまばたきの絵には当てない）。
#[test]
fn a_frame_advance_with_values_presents_without_allocating_after_warm_up_on_real_gpu() {
    let session = AllocSession::begin();
    let mut stage = stage();
    let still = show_command(&stage, &PatternState::default());
    stage.presenter.apply(&mut stage.world, still);
    let plan = stage.presenter.shown_plan(TARGET).expect("表示中");
    let look = Look {
        rotate: 5.0,
        opacity: 0.5,
        ..Look::default()
    };
    let looks = looks_of_images(plan, look);
    stage
        .presenter
        .set_target_looks(&mut stage.world, TARGET, &looks)
        .expect("装着済み");
    warm_up(&mut stage);
    let tallies = count_lap(&mut stage, &session, None);
    let bad = nonzero(&tallies);
    let bad_frames: Vec<usize> = bad.iter().map(|(i, _)| *i).collect();
    if !bad.is_empty() {
        panic!(
            "確保した適用: {bad:?}{}",
            first_sites(&mut stage, &session, &bad_frames)
        );
    }
}

#[test]
fn a_value_only_frame_presents_without_allocating_after_warm_up_on_real_gpu() {
    let session = AllocSession::begin();
    let mut stage = stage();
    let still = show_command(&stage, &PatternState::default());
    stage.presenter.apply(&mut stage.world, still);
    let plan = stage.presenter.shown_plan(TARGET).expect("表示中");
    let steps: Vec<Looks> = (1..=8)
        .map(|i| {
            let look = Look {
                rotate: i as f32,
                opacity: 0.9 - 0.1 * i as f32,
                ..Look::default()
            };
            looks_of_images(plan, look)
        })
        .collect();
    let lap = |stage: &mut Stage| -> Vec<AllocTally> {
        let mut tallies = Vec::with_capacity(steps.len());
        for looks in &steps {
            let (world, presenter) = (&mut stage.world, &mut stage.presenter);
            let nodes = |p: &EmoPresenter| p.targets[&TARGET].nodes.as_ref().map(|n| n.items());
            let before = nodes(presenter);
            let (outcome, tally) =
                session.window(|| presenter.set_target_looks(world, TARGET, looks));
            outcome.expect("装着済み");
            assert_ne!(nodes(presenter), before, "較正: 描き直している");
            end_frame(stage);
            tallies.push(tally);
        }
        tallies
    };
    lap(&mut stage);
    let bad = nonzero(&lap(&mut stage));
    assert!(bad.is_empty(), "確保した値の変化: {bad:?}");
}

#[test]
fn one_added_allocation_in_a_frame_advance_turns_the_cage_red() {
    let session = AllocSession::begin();
    let mut stage = stage();
    warm_up(&mut stage);
    let tallies = count_lap(&mut stage, &session, Some(2));
    let bad = nonzero(&tallies);
    assert_eq!(bad.len(), 1, "足した適用だけが 0 でない: {bad:?}");
    assert_eq!(bad[0].0, 2);
    assert_eq!(bad[0].1.allocs, 1);
}
