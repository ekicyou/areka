//! 描いている相手の動きを、いつ始めて、いつ続け、いつやり直すかのテスト。

use std::collections::BTreeSet;

use dola::TimePoint;

use super::*;
use crate::motion::test_support::Scene;
use crate::origin::{PathStep, PicturePath};
use crate::pattern::PatternState;
use crate::plan_test_support::frame;

/// `進む` と `続く` の値は、始めてからの秒の数。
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
keyframe.続く
{
target,translate-x
time,100s
iteration-count,infinite
easing,linear
frame,0%,0
frame,100%,100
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
    surface: u32,
    serial: u64,
}

impl Stage {
    fn new(surfaces: &str) -> Self {
        Self::with_lender(surfaces, "")
    }

    fn with_lender(surfaces: &str, lender: &str) -> Self {
        let scene = Scene::with_lender(&format!("{DEFS}{surfaces}"), lender, PICTURES);
        assert_eq!(scene.issues, []);
        let plan = scene.plan(0, &[], &PatternState::default());
        Self {
            scene,
            motions: ShellMotions::new(7),
            scope: 0,
            plan,
            surface: 0,
            serial: 0,
        }
    }

    /// `secs` 秒のフレームで、別の絵に替える。
    fn draw(&mut self, secs: f64, surface: u32, binds: &[u32], pattern: &PatternState) -> Shown {
        self.plan = self.scene.plan(surface, binds, pattern);
        self.surface = surface;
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
        let input = MotionInput {
            scope: self.scope,
            world: &self.scene.world,
            atlas: &self.scene.atlas,
            plan: Some(&self.plan),
            surface: Some(self.surface),
            shown_serial: self.serial,
            presence: Presence::Seen,
            reappeared,
            em: 20.0,
            now,
        };
        self.motions.advance(input, &mut Vec::new());
    }

    fn values(&mut self, now: TimePoint) -> Shown {
        let ledger = self.motions.scopes.get_mut(&self.scope).expect("台帳");
        let value = |motion: &mut Motion| {
            let playback = match motion {
                Motion::Own(playback) => {
                    playback.tick(now);
                    playback
                }
                // 台帳が刻んだ値を、そのまま見る。
                Motion::Endless(at) => &ledger.endless[*at].1,
            };
            let value = playback.sample().map_or(REST, |now| now.rows[0][0]);
            (value * 1000.0).round() / 1000.0
        };
        let targets = ledger.targets.iter_mut();
        targets
            .map(|one| {
                let values = one.motions.iter_mut().map(value).collect();
                (label(&one.path), values)
            })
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
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,続く,--iteration-count,1\n\
         element1,overlay,arm.png,0,0,--keyframe,続く\n\
         element2,overlay,arm.png,0,0,--keyframe,進む,--iteration-count,infinite\n\
         element3,overlay,arm.png,0,0,--keyframe,進む\n}\n",
    );
    let values = |finite: f64, endless: f64| {
        shown([
            ("0 e0", &[finite]),
            ("0 e1", &[endless]),
            ("0 e2", &[endless]),
            ("0 e3", &[finite]),
        ])
    };
    stage.surface(0.0, 0);
    assert_eq!(stage.stay(3.0, false), values(3.0, 3.0));
    assert_eq!(stage.stay(4.0, true), values(0.0, 4.0));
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

/// `element0` の行に `rows` の続きを書いたサーフェスを、0 から順に並べる。
fn faces<const N: usize>(rows: [&str; N]) -> String {
    let brace = |(at, row)| format!("surface{at}\n{{\nelement0,overlay,{row}\n}}\n");
    rows.iter().enumerate().map(brace).collect()
}

#[test]
fn an_endless_motion_goes_on_in_another_expression() {
    let mut stage = Stage::new(&faces([
        "body.png,0,0,--name,体,--keyframe,続く,進む",
        // 絵が違っても、相手と定義が同じなら同じ動き。
        "arm.png,3,4,--name,体,--keyframe,続く,進む",
    ]));
    assert_eq!(stage.surface(0.0, 0), shown([("0 e0", &[0.0, 0.0])]));
    assert_eq!(stage.surface(3.0, 1), shown([("1 e0", &[3.0, 0.0])]));
    assert_eq!(stage.stay(4.0, false), shown([("1 e0", &[4.0, 1.0])]));
    assert_eq!(stage.surface(9.0, 0), shown([("0 e0", &[9.0, 0.0])]));
}

#[test]
fn unnamed_targets_continue_by_number_and_the_whole_by_its_definition() {
    let row = "element1,overlay,arm.png,0,0,--keyframe,続く\nkeyframe,続く\n";
    let mut stage = Stage::new(&format!(
        "surface0\n{{\nelement0,overlay,body.png,0,0\n{row}}}\n\
         surface1\n{{\nelement0,overlay,body.png,0,0\n{row}\
         element2,overlay,arm.png,0,0,--keyframe,続く\n}}\n"
    ));
    stage.surface(0.0, 0);
    assert_eq!(
        stage.surface(3.0, 1),
        shown([("1", &[3.0]), ("1 e1", &[3.0]), ("1 e2", &[0.0])])
    );
}

#[test]
fn an_endless_motion_advances_through_an_expression_without_its_target() {
    let mut stage = Stage::new(&faces([
        "body.png,0,0,--name,体,--keyframe,続く",
        "body.png,0,0",
        "body.png,0,0,--name,体",
    ]));
    stage.surface(0.0, 0);
    assert_eq!(stage.surface(2.0, 1), shown([]));
    assert_eq!(stage.surface(4.0, 2), shown([]));
    assert_eq!(stage.surface(7.0, 0), shown([("0 e0", &[7.0])]));
}

#[test]
fn a_group_that_disappeared_returns_where_its_endless_motion_has_advanced_to() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0\nanimation10.interval,bind\n\
         animation10.pattern0,overlay,1,0,0,0\nanimation10.keyframe,続く,進む\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0\n}\n",
    );
    let still = PatternState::default();
    stage.draw(0.0, 0, &[10], &still);
    assert_eq!(stage.surface(2.0, 0), shown([]));
    assert_eq!(
        stage.draw(5.0, 0, &[10], &still),
        shown([("0 a10", &[5.0, 0.0])])
    );
}

#[test]
fn other_options_start_another_motion_and_the_first_one_still_advances() {
    let mut stage = Stage::new(&faces([
        "body.png,0,0,--name,体,--keyframe,続く",
        "body.png,0,0,--name,体,--keyframe,続く,--rate,2",
    ]));
    stage.surface(0.0, 0);
    assert_eq!(stage.surface(3.0, 1), shown([("1 e0", &[0.0])]));
    assert_eq!(stage.stay(4.0, false), shown([("1 e0", &[2.0])]));
    assert_eq!(stage.surface(5.0, 0), shown([("0 e0", &[5.0])]));
    assert_eq!(stage.surface(6.0, 1), shown([("1 e0", &[6.0])]));
}

#[test]
fn pictures_of_one_identity_share_the_endless_clock_and_start_the_finite_ones_apart() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0\n\
         animation10.interval,bind\nanimation10.pattern0,overlay,1,0,0,0\n\
         animation11.interval,bind\nanimation11.pattern0,overlay,1,5,0,0\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0,--name,髪,--keyframe,続く,進む\n}\n",
    );
    let still = PatternState::default();
    stage.draw(0.0, 0, &[10], &still);
    assert_eq!(
        stage.draw(2.0, 0, &[10, 11], &still),
        shown([("0 a10 s1 e0", &[2.0, 2.0]), ("0 a11 s1 e0", &[2.0, 0.0])])
    );
    assert_eq!(
        stage.stay(3.0, false),
        shown([("0 a10 s1 e0", &[3.0, 3.0]), ("0 a11 s1 e0", &[3.0, 1.0])])
    );
    // 2 つの絵が使う時計は、1 度だけ刻む。
    assert_eq!(stage.motions.scopes[&0].visible, [0]);
}

#[test]
fn named_hair_inside_a_part_goes_on_wherever_the_part_is_placed() {
    let mut stage = Stage::new(
        "surface0\n{\nelement2,overlay,200,0,0\n}\n\
         surface1\n{\nelement3,overlay,200,0,0\n}\n\
         surface200\n{\nelement0,overlay,arm.png,0,0,--name,髪,--keyframe,続く\n\
         element1,overlay,arm.png,0,0,--keyframe,続く\n}\n",
    );
    stage.surface(0.0, 0);
    // 名前の無い耳は、部品を置いた場所が違えば別の動きになる。
    assert_eq!(
        stage.surface(3.0, 1),
        shown([("1 e3 s200 e0", &[3.0]), ("1 e3 s200 e1", &[0.0])])
    );
    assert_eq!(
        stage.surface(5.0, 0),
        shown([("0 e2 s200 e0", &[5.0]), ("0 e2 s200 e1", &[5.0])])
    );
}

#[test]
fn definitions_of_one_name_from_two_shells_are_two_motions() {
    let row = "element0,overlay,body.png,0,0,--name,体,--keyframe,続く";
    let lender = format!("{DEFS}surface1\n{{\n{row}\n}}\n");
    let mut stage = Stage::with_lender(&format!("surface0\n{{\n{row}\n}}\n"), &lender);
    stage.surface(0.0, 0);
    assert_eq!(stage.surface(3.0, 1), shown([("1 e0", &[0.0])]));
    assert_eq!(stage.surface(5.0, 0), shown([("0 e0", &[5.0])]));
    assert_eq!(stage.surface(6.0, 1), shown([("1 e0", &[3.0])]));
}

#[test]
fn endless_motions_belong_to_one_scope_and_one_reading() {
    let text = faces(["body.png,0,0,--keyframe,続く"]);
    let mut stage = Stage::new(&text);
    stage.surface(0.0, 0);
    stage.scope = 1;
    assert_eq!(stage.stay(2.0, false), shown([("0 e0", &[0.0])]));
    stage.scope = 0;
    assert_eq!(stage.stay(3.0, false), shown([("0 e0", &[3.0])]));
    stage.scene = Stage::new(&text).scene;
    assert_eq!(stage.stay(4.0, false), shown([("0 e0", &[0.0])]));
}

#[test]
fn an_endless_motion_that_cannot_start_is_not_tried_every_frame() {
    let mut stage = Stage::new(&faces([
        "body.png,0,0,--keyframe,続く,進む,--time,0.05s,--iteration-count,infinite",
    ]));
    assert_eq!(stage.surface(0.0, 0), shown([("0 e0", &[])]));
    let seed = stage.motions.seed;
    stage.stay(1.0, false);
    assert_eq!(stage.motions.seed, seed);
    assert!(stage.motions.scopes[&0].endless.is_empty());
}

#[test]
fn going_back_and_forth_adds_no_motions() {
    let mut stage = Stage::new(&faces([
        "body.png,0,0,--name,体,--keyframe,続く",
        "body.png,0,0,--name,体,--keyframe,続く,--rate,2",
    ]));
    for step in 0..20_u32 {
        stage.surface(f64::from(step), step % 2);
    }
    assert_eq!(stage.motions.scopes[&0].endless.len(), 2);
}

/// `続く` と同じ進み方を、分け合うと書いた定義。
const SHARED: &str = "\
keyframe.分け合う
{
target,translate-x
option,shared
time,100s
iteration-count,infinite
easing,linear
frame,0%,0
frame,100%,100
}
";

#[test]
fn a_shared_motion_is_one_whatever_the_target_is_called_or_placed() {
    let row = "--keyframe,分け合う";
    let mut stage = Stage::new(&format!(
        "{SHARED}surface0\n{{\nelement0,overlay,body.png,0,0,--name,体,{row}\n}}\n\
         surface1-2\n{{\nelement1,overlay,arm.png,0,0,{row}\n\
         element2,overlay,arm.png,3,3\nkeyframe,分け合う\n}}\n\
         surface3\n{{\nelement0,overlay,body.png,0,0\n}}\n"
    ));
    stage.surface(0.0, 3);
    // 始まりは、使う相手が初めて出たフレーム。
    assert_eq!(stage.surface(2.0, 0), shown([("0 e0", &[0.0])]));
    assert_eq!(
        stage.surface(5.0, 1),
        shown([("1", &[3.0]), ("1 e1", &[3.0])])
    );
    // 使う相手が 1 つも無い間も進む。
    assert_eq!(stage.surface(6.0, 3), shown([]));
    assert_eq!(
        stage.surface(9.0, 2),
        shown([("2", &[7.0]), ("2 e1", &[7.0])])
    );
    assert_eq!(stage.motions.scopes[&0].endless.len(), 1);
}

#[test]
fn a_shared_motion_picks_one_wait_for_all_its_targets() {
    let mut stage = Stage::new(
        "keyframe.瞬く\n{\ntarget,alpha\noption,shared\ntime,1s\niteration-count,infinite\n\
         iteration-delay,1-9s\nframe,0%,50%\n}\n\
         surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,瞬く\nkeyframe,瞬く\n}\n",
    );
    stage.surface(0.0, 0);
    let steps = (0..500).map(|step| stage.stay(f64::from(step) * 0.1, false));
    let traces: Vec<_> = steps
        .map(|rows| (rows[0].1[0] == REST, rows[1].1[0] == REST))
        .collect();
    assert!(traces.iter().all(|&(whole, part)| whole == part));
    assert!(traces.contains(&(true, true)) && traces.contains(&(false, false)));
}

#[test]
fn a_shared_motion_belongs_to_one_scope_and_one_reading() {
    let text = format!("{SHARED}{}", faces(["body.png,0,0,--keyframe,分け合う"]));
    let mut stage = Stage::new(&text);
    stage.surface(0.0, 0);
    stage.scope = 1;
    assert_eq!(stage.stay(2.0, false), shown([("0 e0", &[0.0])]));
    stage.scope = 0;
    assert_eq!(stage.stay(3.0, false), shown([("0 e0", &[3.0])]));
    stage.scene = Stage::new(&text).scene;
    assert_eq!(stage.stay(4.0, false), shown([("0 e0", &[0.0])]));
}

#[test]
fn shared_definitions_of_one_name_from_two_shells_are_not_shared() {
    let row = "element0,overlay,body.png,0,0,--keyframe,分け合う";
    let lender = format!("{DEFS}{SHARED}surface1\n{{\n{row}\n}}\n");
    let mut stage = Stage::with_lender(&format!("{SHARED}surface0\n{{\n{row}\n}}\n"), &lender);
    stage.surface(0.0, 0);
    assert_eq!(stage.surface(3.0, 1), shown([("1 e0", &[0.0])]));
    assert_eq!(stage.surface(5.0, 0), shown([("0 e0", &[5.0])]));
}
