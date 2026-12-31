//! 描いている相手の動きを、いつ始めて、いつ続け、いつやり直すかのテスト。

use std::collections::BTreeSet;

use dola::TimePoint;

use super::*;
use crate::motion::test_support::Scene;
use crate::origin::{PathStep, PicturePath};
use crate::pattern::PatternState;
use crate::plan_test_support::frame;

/// `進む` の値は、始めてからの秒の数。
const DEFS: &str = "\
keyframe.進む
{
target,translate-x
time,100s
easing,linear
frame,0%,0
frame,100%,100
}
keyframe.遅れて2回
{
target,translate-y
time,10s
delay,2s
iteration-count,2
easing,linear
frame,0%,0
frame,100%,10
}
keyframe.間を空けて
{
target,alpha
time,1s
iteration-count,5
iteration-delay,1-9s
frame,0%,50%
}
";

const PICTURES: &[(&str, (u32, u32))] = &[("body.png", (20, 30)), ("arm.png", (4, 6))];

/// 動いていない間の値。
const REST: f64 = -1.0;

/// 相手の道筋と、参照の順の動きの値。
type Shown = Vec<(String, Vec<f64>)>;

struct Stage {
    scene: Scene,
    motions: ShellMotions,
    scope: u32,
    plan: DrawPlan,
    serial: u64,
}

impl Stage {
    fn new(surfaces: &str) -> Self {
        let scene = Scene::new(&format!("{DEFS}{surfaces}"), PICTURES);
        assert_eq!(scene.issues, []);
        let plan = scene.plan(0, &[], &PatternState::default());
        Self {
            scene,
            motions: ShellMotions::new(7),
            scope: 0,
            plan,
            serial: 0,
        }
    }

    /// `secs` 秒のフレームで、別の絵に替える。
    fn draw(&mut self, secs: f64, surface: u32, binds: &[u32], pattern: &PatternState) -> Shown {
        self.plan = self.scene.plan(surface, binds, pattern);
        self.serial += 1;
        self.stay(secs, false)
    }

    fn surface(&mut self, secs: f64, surface: u32) -> Shown {
        self.draw(secs, surface, &[], &PatternState::default())
    }

    /// `secs` 秒のフレームで、前と同じ絵のまま進める。
    fn stay(&mut self, secs: f64, reappeared: bool) -> Shown {
        self.advance(at(secs), reappeared);
        self.values(at(secs))
    }

    fn advance(&mut self, now: TimePoint, reappeared: bool) {
        self.motions.advance(MotionInput {
            scope: self.scope,
            world: &self.scene.world,
            atlas: &self.scene.atlas,
            plan: Some(&self.plan),
            shown_serial: self.serial,
            reappeared,
            em: 20.0,
            now,
        });
    }

    fn values(&mut self, now: TimePoint) -> Shown {
        let ledger = self.motions.scopes.get_mut(&self.scope).expect("台帳");
        let value = |playback: &mut Playback| {
            playback.tick(now);
            let value = playback.sample().map_or(REST, |now| now.rows[0][0]);
            (value * 1000.0).round() / 1000.0
        };
        let targets = ledger.targets.iter_mut();
        targets
            .map(|one| (label(&one.path), one.finite.iter_mut().map(value).collect()))
            .collect()
    }
}

fn at(secs: f64) -> TimePoint {
    TimePoint::from_ticks((secs * 10_000_000.0) as i64)
}

fn label(path: &PicturePath) -> String {
    let steps = path.steps.iter().map(|step| match step {
        PathStep::Element { number, nth: 0 } => format!(" e{number}"),
        PathStep::Element { number, nth } => format!(" e{number}#{nth}"),
        PathStep::Animation(id) => format!(" a{id}"),
        PathStep::Surface { id, .. } => format!(" s{id}"),
    });
    format!("{}{}", path.root, steps.collect::<String>())
}

fn shown<const N: usize>(rows: [(&str, &[f64]); N]) -> Shown {
    rows.map(|(path, values)| (path.into(), values.into()))
        .into()
}

#[test]
fn every_motion_of_a_target_starts_when_the_picture_appears_and_runs_on_its_own() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0\n\
         element1,overlay,arm.png,0,0,--keyframe,進む,遅れて2回\nkeyframe,進む\n}\n",
    );
    let values = |own: f64, late: f64| shown([("0", &[own]), ("0 e1", &[own, late])]);
    assert_eq!(stage.surface(5.0, 0), values(0.0, REST));
    assert_eq!(stage.stay(6.5, false), values(1.5, REST));
    assert_eq!(stage.stay(9.0, false), values(4.0, 2.0));
    assert_eq!(stage.stay(20.0, false), values(15.0, 3.0));
    assert_eq!(stage.stay(40.0, false), values(35.0, REST));
}

#[test]
fn another_surface_starts_from_the_top_even_with_the_same_named_picture() {
    let row = "element0,overlay,body.png,0,0,--name,体,--keyframe,進む";
    let mut stage = Stage::new(&format!(
        "surface0\n{{\n{row}\n}}\nsurface1\n{{\n{row}\n}}\n"
    ));
    assert_eq!(stage.surface(0.0, 0), shown([("0 e0", &[0.0])]));
    assert_eq!(stage.surface(3.0, 1), shown([("1 e0", &[0.0])]));
    assert_eq!(stage.stay(4.0, false), shown([("1 e0", &[1.0])]));
    assert_eq!(stage.surface(9.0, 0), shown([("0 e0", &[0.0])]));
}

#[test]
fn the_same_surface_again_does_not_restart() {
    let mut stage = Stage::new("surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\n}\n");
    stage.surface(0.0, 0);
    assert_eq!(stage.stay(3.0, false), shown([("0 e0", &[3.0])]));
    // 番号が進んでも、同じ道筋の絵が出たままなら続ける。
    assert_eq!(stage.surface(4.0, 0), shown([("0 e0", &[4.0])]));
}

#[test]
fn leaving_and_returning_inside_one_frame_restarts_every_target() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\n\
         element1,overlay,arm.png,0,0,--keyframe,進む\n}\n",
    );
    let values = |secs: f64| shown([("0 e0", &[secs]), ("0 e1", &[secs])]);
    stage.surface(0.0, 0);
    // 表示の層には最後の A しか届かないので、番号は進まない。
    assert_eq!(stage.stay(3.0, true), values(0.0));
    assert_eq!(stage.stay(5.0, false), values(2.0));
}

#[test]
fn dressing_starts_only_the_pictures_that_newly_appear() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\n\
         animation10.interval,bind\nanimation10.pattern0,overlay,1,0,0,0\n\
         animation10.keyframe,進む\n\
         animation11.interval,bind\nanimation11.pattern0,overlay,1,0,0,0\n\
         animation11.keyframe,進む\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0,--keyframe,進む\n}\n",
    );
    let still = PatternState::default();
    assert_eq!(
        stage.draw(0.0, 0, &[11], &still),
        shown([("0 e0", &[0.0]), ("0 a11", &[0.0]), ("0 a11 s1 e0", &[0.0])])
    );
    // 新しい相手が前に割り込んでも、出たままの相手は自分の動きを続ける。
    assert_eq!(
        stage.draw(2.0, 0, &[10, 11], &still),
        shown([
            ("0 e0", &[2.0]),
            ("0 a10", &[0.0]),
            ("0 a11", &[2.0]),
            ("0 a10 s1 e0", &[0.0]),
            ("0 a11 s1 e0", &[2.0]),
        ])
    );
    assert_eq!(
        stage.draw(5.0, 0, &[10], &still),
        shown([("0 e0", &[5.0]), ("0 a10", &[3.0]), ("0 a10 s1 e0", &[3.0])])
    );
    assert_eq!(
        stage.draw(6.0, 0, &[11], &still),
        shown([("0 e0", &[6.0]), ("0 a11", &[0.0]), ("0 a11 s1 e0", &[0.0])])
    );
}

const BLINK: &str = "\
surface0
{
element0,overlay,body.png,0,0
animation10.interval,never
animation10.pattern0,overlay,1,100,0,0
animation10.pattern1,overlay,1,100,3,0
animation10.pattern2,overlay,2,100,0,0
animation10.keyframe,進む
}
surface1
{
element0,overlay,arm.png,0,0,--keyframe,進む
}
surface2
{
element0,overlay,arm.png,0,0,--keyframe,進む
}
";

fn cell(surface: u32, x: i64) -> PatternState {
    let mut pattern = PatternState::default();
    pattern.set(10, frame(surface, x, 0));
    pattern
}

#[test]
fn a_frame_change_keeps_the_group_and_restarts_only_a_replaced_part() {
    let mut stage = Stage::new(BLINK);
    let values = |group: f64, part: &str, inner: f64| {
        let part = format!("0 a10 {part} e0");
        shown([("0 a10", &[group]), (&part, &[inner])])
    };
    assert_eq!(stage.draw(0.0, 0, &[], &cell(1, 0)), values(0.0, "s1", 0.0));
    assert_eq!(stage.draw(1.0, 0, &[], &cell(1, 3)), values(1.0, "s1", 1.0));
    assert_eq!(stage.draw(2.0, 0, &[], &cell(2, 0)), values(2.0, "s2", 0.0));
    // 絵を消さずに再生が頭のコマへ戻っても、まとまりは続ける。
    assert_eq!(stage.draw(5.0, 0, &[], &cell(1, 0)), values(5.0, "s1", 0.0));
}

#[test]
fn a_replay_restarts_only_after_a_frame_that_ended_without_the_picture() {
    let mut stage = Stage::new(BLINK);
    let values = |secs: f64| shown([("0 a10", &[secs]), ("0 a10 s1 e0", &[secs])]);
    stage.draw(0.0, 0, &[], &cell(1, 0));
    // 同じコマのまま再生が始め直されたフレーム。
    assert_eq!(stage.stay(2.0, false), values(2.0));
    assert_eq!(stage.surface(3.0, 0), shown([]));
    assert_eq!(stage.draw(4.0, 0, &[], &cell(1, 0)), values(0.0));
}

#[test]
fn rows_with_the_same_element_number_keep_their_own_motions() {
    let mut stage = Stage::new(
        "surface0\n{\nelement1,overlay,body.png,0,0,--keyframe,進む\n\
         element1,overlay,arm.png,5,0,--keyframe,遅れて2回\n}\n",
    );
    assert_eq!(
        stage.surface(0.0, 0),
        shown([("0 e1", &[0.0]), ("0 e1#1", &[REST])])
    );

    let both = stage.plan.clone();
    stage.plan.items.remove(0);
    stage.plan.item_origins.remove(0);
    stage.serial += 1;
    assert_eq!(stage.stay(5.0, false), shown([("0 e1#1", &[3.0])]));

    stage.plan = both;
    stage.serial += 1;
    assert_eq!(
        stage.stay(6.0, false),
        shown([("0 e1", &[0.0]), ("0 e1#1", &[4.0])])
    );
}

#[test]
fn a_reloaded_shell_starts_over_under_the_same_serial() {
    let text = "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\n}\n";
    let mut stage = Stage::new(text);
    stage.surface(0.0, 0);
    assert_eq!(stage.stay(2.0, false), shown([("0 e0", &[2.0])]));
    stage.scene = Stage::new(text).scene;
    assert_eq!(stage.stay(3.0, false), shown([("0 e0", &[0.0])]));
}

#[test]
fn targets_are_matched_again_only_when_the_serial_moves() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\n}\n\
         surface1\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\n}\n",
    );
    stage.surface(0.0, 0);
    stage.plan = stage.scene.plan(1, &[], &PatternState::default());
    assert_eq!(stage.stay(1.0, false), shown([("0 e0", &[1.0])]));
    stage.serial += 1;
    assert_eq!(stage.stay(2.0, false), shown([("1 e0", &[0.0])]));
}

#[test]
fn the_count_is_judged_after_the_reference_overrides_it() {
    let mut stage = Stage::new(
        "keyframe.続く\n{\ntarget,translate-x\ntime,10s\niteration-count,infinite\n\
         easing,linear\nframe,0%,0\nframe,100%,10\n}\n\
         surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,続く,--iteration-count,1\n\
         element1,overlay,arm.png,0,0,--keyframe,続く\n\
         element2,overlay,arm.png,0,0,--keyframe,進む,--iteration-count,infinite\n\
         element3,overlay,arm.png,0,0,--keyframe,進む\n}\n",
    );
    stage.surface(0.0, 0);
    let values = stage.stay(3.0, false);
    assert_eq!(values[0], ("0 e0".into(), vec![3.0]));
    assert_eq!(values[1], ("0 e1".into(), vec![]));
    assert_eq!(values[2], ("0 e2".into(), vec![]));
    assert_eq!(values[3], ("0 e3".into(), vec![3.0]));
}

#[test]
fn a_motion_that_cannot_start_leaves_the_others_running() {
    let mut stage = Stage::new(
        "keyframe.回る\n{\ntarget,rotate\ntime,1s\nframe,0%,30deg\n}\n\
         keyframe.絵\n{\ntarget,image\ntime,1s\nframe,0%,arm.png\n}\n\
         surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,絵,進む\n\
         keyframe,回る,進む\n}\n",
    );
    stage.surface(0.0, 0);
    assert_eq!(
        stage.stay(2.0, false),
        shown([("0", &[2.0]), ("0 e0", &[2.0])])
    );
}

#[test]
fn a_motion_whose_times_overflow_leaves_the_others_running() {
    let mut stage =
        Stage::new("surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,遅れて2回,進む\n}\n");
    stage.advance(TimePoint::MAX, false);
    assert_eq!(stage.values(TimePoint::MAX), shown([("0 e0", &[0.0])]));
}

#[test]
fn every_start_draws_its_own_random_waits_from_the_seed_of_the_seat() {
    let traces = |seed| {
        let mut stage = Stage::new(
            "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,間を空けて\n\
             element1,overlay,arm.png,0,0,--keyframe,間を空けて\n}\n",
        );
        stage.motions = ShellMotions::new(seed);
        let mut traces = Vec::new();
        // 2 つのスコープと、出直した後。
        for (scope, start) in [(0, 0), (1, 0), (0, 100)] {
            stage.scope = scope;
            stage.advance(at(start.into()), true);
            let steps = (0..500).map(|step| f64::from(start) + f64::from(step) * 0.1);
            let shown: Vec<_> = steps.map(|secs| stage.values(at(secs))).collect();
            traces.extend([0, 1].map(|target| {
                let values = shown.iter().map(|rows| rows[target].1[0]);
                values
                    .map(|value| if value == REST { '.' } else { '#' })
                    .collect::<String>()
            }));
        }
        traces
    };
    let first = traces(7);
    assert_eq!(first.iter().collect::<BTreeSet<_>>().len(), 6, "{first:#?}");
    assert_eq!(first, traces(7));
    assert_ne!(first, traces(70));
}
