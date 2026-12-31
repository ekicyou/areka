//! 台帳が答える、渡す値の全部と、次に変わる時刻と、渡し直すかどうかのテスト。

use dola::TimePoint;
use dola::runtime::NextChange::{self, At, EveryFrame, Never};

use super::*;
use crate::draw_plan::PlanItem;
use crate::look::{Crop, Look};
use crate::look_apply::{LookScratch, apply_looks};
use crate::motion::issue::MotionIssue;
use crate::motion::test_support::Scene;
use crate::origin::PathStep;
use crate::pattern::PatternState;

const DEFS: &str = "\
keyframe.進む
{
target,translate-x
time,10s
easing,linear
frame,0%,0
frame,100%,100
}
keyframe.遅れて濃く
{
target,alpha
time,2s
delay,3s
easing,linear
frame,0%,0%
frame,100%,100%
}
keyframe.止まって跳ぶ
{
target,translate-y
time,10s
easing,step-end
frame,0%,2em
frame,50%,7
frame,100%,9
}
keyframe.倍
{
target,scaling
time,10s
frame,0%,200%
frame,100%,200%
}
keyframe.閉じる
{
target,clipping
time,10s
easing,linear
frame,0%,default
frame,100%,10 0 10 30
}
";

const PICTURES: &[(&str, (u32, u32))] = &[("body.png", (20, 30)), ("arm.png", (4, 6))];

pub(super) struct Stage {
    pub(super) scene: Scene,
    pub(super) motions: ShellMotions,
    pub(super) scope: u32,
    pub(super) plan: Option<DrawPlan>,
    /// 表示中のサーフェス。計画の無いフレームでは、最後の計画の番号のまま。
    pub(super) surface: u32,
    pub(super) serial: u64,
    pub(super) presence: Presence,
    pub(super) reappeared: bool,
    pub(super) em: f64,
    /// 返った記録の全部。
    pub(super) issues: Vec<MotionIssue>,
}

impl Stage {
    pub(super) fn new(surfaces: &str) -> Self {
        let scene = Scene::new(&format!("{DEFS}{surfaces}"), PICTURES);
        assert_eq!(scene.issues, []);
        let plan = Some(scene.plan(0, &[], &PatternState::default()));
        Self {
            scene,
            motions: ShellMotions::new(7),
            scope: 0,
            plan,
            surface: 0,
            serial: 1,
            presence: Presence::Seen,
            reappeared: false,
            em: 20.0,
            issues: Vec::new(),
        }
    }

    /// `element0` の行に `options` を足した絵 1 枚のサーフェス。
    pub(super) fn picture(options: &str) -> Self {
        Self::new(&format!(
            "surface0\n{{\nelement0,overlay,body.png,0,0{options}\n}}\n"
        ))
    }

    pub(super) fn at(&mut self, secs: f64) -> (Option<Looks>, NextChange) {
        if let Some(plan) = &self.plan {
            self.surface = plan.surface_id;
        }
        let input = MotionInput {
            scope: self.scope,
            world: &self.scene.world,
            atlas: &self.scene.atlas,
            plan: self.plan.as_ref(),
            surface: (self.presence != Presence::Gone).then_some(self.surface),
            shown_serial: self.serial,
            presence: self.presence,
            reappeared: std::mem::take(&mut self.reappeared),
            em: self.em,
            now: time(secs),
        };
        let output = self.motions.advance(input, &mut self.issues);
        (output.looks.cloned(), output.next)
    }
}

pub(super) fn time(secs: f64) -> TimePoint {
    TimePoint::from_ticks((secs * 10_000_000.0) as i64)
}

const PICTURE: PathStep = element(0);

const fn element(number: u32) -> PathStep {
    PathStep::Element { number, nth: 0 }
}

/// `center` を中心にして横・縦へずらした値。
fn moved(translate: (f32, f32), center: (f32, f32)) -> Look {
    Look {
        translate,
        center: Some(center),
        ..Look::default()
    }
}

fn looks<const N: usize>(rows: [(&[PathStep], Look); N]) -> Option<Looks> {
    let path = |steps: &[PathStep]| PicturePath {
        root: 0,
        steps: steps.into(),
    };
    Some(rows.map(|(steps, look)| (path(steps), look)).into())
}

/// `body.png` 1 枚を横・縦へずらした組。
pub(super) fn body(x: f32, y: f32) -> Option<Looks> {
    looks([(&[PICTURE], moved((x, y), (10.0, 15.0)))])
}

#[test]
fn a_part_its_element_its_inner_picture_and_the_whole_get_separate_values() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0\n\
         element1,overlay,1,3,4,--keyframe,進む\nkeyframe,進む\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0,--keyframe,進む,--delay,-1s\n\
         keyframe,倍,進む\n}\n",
    );
    stage.at(0.0);
    let (placed, part) = (element(1), PathStep::Surface { id: 1, nth: 0 });
    let doubled = Look {
        scale: (2.0, 2.0),
        ..moved((20.0, 0.0), (2.0, 6.0))
    };
    let expected = looks([
        (&[], moved((20.0, 0.0), (10.0, 30.0))),
        (&[placed], moved((20.0, 0.0), (2.0, 3.0))),
        // 部品の全体は足元を中心にする。
        (&[placed, part], doubled),
        (&[placed, part, PICTURE], moved((30.0, 0.0), (2.0, 3.0))),
    ]);
    assert_eq!(stage.at(2.0), (expected, EveryFrame));
}

#[test]
fn a_group_and_its_inner_picture_both_move() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0\nanimation10.interval,bind\n\
         animation10.pattern0,overlay,1,0,0,0\nanimation10.keyframe,進む\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0,--keyframe,進む\n}\n",
    );
    stage.plan = Some(stage.scene.plan(0, &[10], &PatternState::default()));
    stage.at(0.0);
    let (group, part) = (PathStep::Animation(10), PathStep::Surface { id: 1, nth: 0 });
    let look = moved((10.0, 0.0), (2.0, 3.0));
    let expected = looks([(&[group], look), (&[group, part, PICTURE], look)]);
    assert_eq!(stage.at(1.0), (expected, EveryFrame));
}

#[test]
fn motions_of_a_target_are_layered_in_the_order_of_the_references() {
    // 後の `replace` は前の答えを置き換え、後の `add` は前の答えに足す。
    let defs = "keyframe.足す\n{\ntarget,translate-x\ncomposition,add\ntime,10s\n\
                frame,0%,3\nframe,100%,3\n}\n\
                keyframe.置く\n{\ntarget,translate-x\ncomposition,replace\ntime,10s\n\
                frame,0%,50\nframe,100%,50\n}\n";
    for (order, x) in [("足す,置く", 50.0), ("置く,足す", 53.0)] {
        let mut stage = Stage::new(&format!(
            "{defs}surface0\n{{\nelement0,overlay,body.png,0,0,--keyframe,{order}\n}}\n"
        ));
        assert_eq!(stage.at(0.0), (body(x, 0.0), At(time(10.0))), "{order}");
    }
}

#[test]
fn a_shared_motion_takes_the_center_and_the_percentage_from_each_target() {
    let mut stage = Stage::new(
        "keyframe.寄る\n{\ntarget,translate-x\noption,shared\ntime,10s\niteration-count,infinite\n\
         easing,linear\nframe,0%,0%\nframe,100%,100%\n}\n\
         surface0\n{\nelement0,overlay,body.png,0,0\n\
         element1,overlay,arm.png,3,4,--keyframe,寄る\nkeyframe,寄る\n}\n",
    );
    stage.at(0.0);
    let expected = looks([
        (&[], moved((10.0, 0.0), (10.0, 30.0))),
        (&[element(1)], moved((2.0, 0.0), (2.0, 3.0))),
    ]);
    assert_eq!(stage.at(5.0), (expected, EveryFrame));
}

#[test]
fn a_finished_motion_hands_over_an_empty_set_once() {
    let mut stage = Stage::picture(",--keyframe,進む");
    stage.at(0.0);
    assert_eq!(stage.at(9.0), (body(90.0, 0.0), EveryFrame));
    assert_eq!(stage.at(12.0), (looks([]), Never));
    assert_eq!(stage.at(12.1), (None, Never));
    assert_eq!(stage.at(1000.0), (None, Never));
}

#[test]
fn a_motion_that_waits_sleeps_until_its_start() {
    let mut stage = Stage::picture(",--keyframe,遅れて濃く");
    // 最初の 1 回は、前のシェルの値を消すために空でも渡す。
    assert_eq!(stage.at(0.0), (looks([]), At(time(3.0))));
    assert_eq!(stage.at(1.0), (None, At(time(3.0))));
    let faint = |opacity| Look {
        opacity,
        ..moved((0.0, 0.0), (10.0, 15.0))
    };
    let started = (looks([(&[PICTURE], faint(0.0))]), EveryFrame);
    assert_eq!(stage.at(3.0), started);
    // 遅れたフレームは、間を飛ばして今の時刻の値になる。
    let later = (looks([(&[PICTURE], faint(0.5))]), EveryFrame);
    assert_eq!(stage.at(4.0), later);
}

#[test]
fn held_values_are_not_handed_over_again_until_something_changes() {
    let mut stage = Stage::picture(",--keyframe,止まって跳ぶ");
    assert_eq!(stage.at(0.0), (body(0.0, 40.0), At(time(5.0))));
    assert_eq!(stage.at(1.0), (None, At(time(5.0))));

    stage.em = 10.0;
    assert_eq!(stage.at(2.0), (body(0.0, 20.0), At(time(5.0))));
    assert_eq!(stage.at(2.5), (None, At(time(5.0))));

    // 番号が進めば、値が同じでも渡す。
    stage.serial += 1;
    assert_eq!(stage.at(3.0), (body(0.0, 20.0), At(time(5.0))));
    assert_eq!(stage.at(4.0), (None, At(time(5.0))));

    assert_eq!(stage.at(5.0), (body(0.0, 7.0), At(time(10.0))));
    assert_eq!(stage.at(9.0), (None, At(time(10.0))));

    stage.reappeared = true;
    assert_eq!(stage.at(9.5), (body(0.0, 20.0), At(time(14.5))));
}

#[test]
fn the_earliest_change_of_all_visible_targets_is_answered() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,止まって跳ぶ\n\
         element1,overlay,arm.png,0,0,--keyframe,遅れて濃く\n}\n\
         surface1\n{\nelement0,overlay,body.png,0,0\n}\n",
    );
    assert_eq!(stage.at(0.0).1, At(time(3.0)));
    assert_eq!(stage.at(4.0).1, EveryFrame);
    assert_eq!(stage.at(5.5).1, At(time(10.0)));

    // 見えなくなった相手は、値も起きる時刻も出さない。
    stage.plan = Some(stage.scene.plan(1, &[], &PatternState::default()));
    stage.serial += 1;
    assert_eq!(stage.at(6.0), (looks([]), Never));
}

#[test]
fn values_that_did_not_reach_the_screen_are_answered_once_more() {
    let mut stage = Stage::picture(",--keyframe,止まって跳ぶ");
    stage.at(0.0);
    assert_eq!(stage.at(1.0).0, None);
    stage.motions.looks_failed(0);
    assert_eq!(stage.at(2.0), (body(0.0, 40.0), At(time(5.0))));
    assert_eq!(stage.at(3.0).0, None);

    // 終わって空になった組も同じ。
    assert_eq!(stage.at(11.0), (looks([]), Never));
    stage.motions.looks_failed(0);
    assert_eq!(stage.at(12.0), (looks([]), Never));
    assert_eq!(stage.at(13.0), (None, Never));

    // 台帳の無いスコープの知らせは、何もしない。
    stage.motions.looks_failed(9);
    assert_eq!(stage.motions.scopes.len(), 1);
}

#[test]
fn a_frame_without_a_plan_uses_the_previous_targets_and_the_next_plan_rebuilds_them() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,止まって跳ぶ\n}\n\
         surface1\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\n}\n",
    );
    stage.at(0.0);
    let plan = stage.plan.take();
    assert_eq!(stage.at(1.0), (body(0.0, 40.0), At(time(5.0))));
    assert_eq!(stage.at(6.0), (body(0.0, 7.0), At(time(10.0))));

    // 番号が進まなくても作り直し、続きから見せる。
    stage.plan = plan;
    assert_eq!(stage.at(7.0), (body(0.0, 7.0), At(time(10.0))));
    assert_eq!(stage.at(8.0).0, None);

    // 番号が進んだフレームに計画が無ければ、在る次のフレームで新しい相手にする。
    stage.plan = None;
    stage.serial += 1;
    assert_eq!(stage.at(8.5), (body(0.0, 7.0), At(time(10.0))));
    stage.plan = Some(stage.scene.plan(1, &[], &PatternState::default()));
    assert_eq!(stage.at(9.0), (looks([]), EveryFrame));
    let (looks, _) = stage.at(10.0);
    let looks: Vec<_> = looks.expect("値").into_iter().collect();
    assert_eq!((looks[0].0.root, looks[0].1.translate), (1, (10.0, 0.0)));
}

#[test]
fn a_return_without_a_plan_still_restarts_in_that_frame() {
    let mut stage = Stage::picture(",--keyframe,進む");
    stage.at(0.0);
    let plan = stage.plan.take();
    stage.reappeared = true;
    assert_eq!(stage.at(4.0), (looks([]), EveryFrame));
    stage.plan = plan;
    assert_eq!(stage.at(5.0), (body(10.0, 0.0), EveryFrame));
}

#[test]
fn nothing_is_answered_before_the_first_plan() {
    let mut stage = Stage::picture(",--keyframe,進む");
    let plan = stage.plan.take();
    assert_eq!(stage.at(0.0), (looks([]), Never));
    stage.plan = plan;
    stage.at(1.0);
    assert_eq!(stage.at(2.0), (body(10.0, 0.0), EveryFrame));
}

#[test]
fn a_still_scope_stays_silent_beside_a_moving_one() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\n}\n\
         surface1\n{\nelement0,overlay,body.png,0,0\n}\n",
    );
    let moving = stage.plan.clone();
    let still = Some(stage.scene.plan(1, &[], &PatternState::default()));
    let mut both = |secs| {
        [(0, &moving), (1, &still)].map(|(scope, plan)| {
            stage.scope = scope;
            stage.plan = plan.clone();
            stage.at(secs)
        })
    };
    both(0.0);
    for step in 1..5_u8 {
        let expected = body(f32::from(step) * 10.0, 0.0);
        assert_eq!(
            both(f64::from(step)),
            [(expected, EveryFrame), (None, Never)]
        );
    }
}

#[test]
fn clipping_that_has_not_begun_does_not_cut_a_part_that_moves_out() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,1,0,0,--keyframe,閉じる\n}\n\
         surface1\n{\nelement0,overlay,body.png,0,0,--keyframe,進む,--delay,-5s\n}\n",
    );
    let mut crops = |secs| {
        let looks = stage.at(secs).0.expect("値");
        let inner = looks.values().map(|look| look.translate.0);
        assert!(inner.into_iter().any(|x| x >= 50.0), "部品が外に出ていない");
        let plan = stage.plan.as_ref().expect("計画");
        let mut out = plan.clone();
        let mut issues = Vec::new();
        let atlas = &stage.scene.atlas;
        let mut scratch = LookScratch::default();
        apply_looks(plan, atlas, &looks, &mut out, &mut scratch, &mut issues);
        assert_eq!(issues, []);
        let crops = out.items.iter().filter_map(|item| match item {
            PlanItem::GroupBegin { crop, .. } => *crop,
            _ => None,
        });
        crops.collect::<Vec<_>>()
    };
    assert_eq!(crops(0.0), []);
    let half = Crop {
        left: 2.0,
        top: 0.0,
        right: 18.0,
        bottom: 30.0,
    };
    assert_eq!(crops(2.0), [half]);
}

#[test]
fn endless_and_finite_motions_are_layered_in_the_order_of_the_references() {
    let defs = "keyframe.足し続ける\n{\ntarget,translate-x\ncomposition,add\ntime,10s\n\
                iteration-count,infinite\nframe,0%,3\nframe,100%,3\n}\n\
                keyframe.置く\n{\ntarget,translate-x\ncomposition,replace\ntime,10s\n\
                frame,0%,50\nframe,100%,50\n}\n";
    for (order, x) in [("足し続ける,置く", 50.0), ("置く,足し続ける", 53.0)] {
        let mut stage = Stage::new(&format!(
            "{defs}surface0\n{{\nelement0,overlay,body.png,0,0,--keyframe,{order}\n}}\n"
        ));
        assert_eq!(stage.at(0.0).0, body(x, 0.0), "{order}");
        assert_eq!(stage.at(11.0).0, body(3.0, 0.0), "{order}");
    }
}

#[test]
fn pictures_on_one_clock_keep_their_own_sizes_and_centers() {
    let mut stage = Stage::new(
        "keyframe.幅だけ\n{\ntarget,translate-x\ntime,10s\niteration-count,infinite\n\
         easing,linear\nframe,0%,0%\nframe,100%,100%\n}\n\
         surface0\n{\nelement0,overlay,1,0,0\nelement1,overlay,2,0,0\n}\n\
         surface1\n{\nelement0,overlay,body.png,0,0,--name,体,--keyframe,幅だけ\n}\n\
         surface2\n{\nelement0,overlay,arm.png,0,0,--name,体,--keyframe,幅だけ\n}\n",
    );
    stage.at(0.0);
    let part = |id| PathStep::Surface { id, nth: 0 };
    let expected = looks([
        (
            &[element(0), part(1), PICTURE],
            moved((10.0, 0.0), (10.0, 15.0)),
        ),
        (
            &[element(1), part(2), PICTURE],
            moved((2.0, 0.0), (2.0, 3.0)),
        ),
    ]);
    assert_eq!(stage.at(5.0), (expected, EveryFrame));
}

#[test]
fn an_endless_motion_out_of_sight_does_not_wake_and_returns_with_the_value_of_now() {
    let mut stage = Stage::new(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,止まって跳ぶ,\
         --iteration-count,infinite\n}\n\
         surface1\n{\nelement0,overlay,body.png,0,0\n}\n",
    );
    let shown = stage.plan.clone();
    assert_eq!(stage.at(0.0), (body(0.0, 40.0), At(time(5.0))));
    assert_eq!(stage.at(1.0), (None, At(time(5.0))));

    stage.plan = Some(stage.scene.plan(1, &[], &PatternState::default()));
    stage.serial += 1;
    assert_eq!(stage.at(2.0), (looks([]), Never));
    assert_eq!(stage.at(12.0), (None, Never));

    stage.plan = shown;
    stage.serial += 1;
    assert_eq!(stage.at(27.0), (body(0.0, 7.0), At(time(30.0))));
}

#[test]
fn a_return_without_a_plan_keeps_the_endless_motion() {
    let mut stage = Stage::picture(",--keyframe,進む,--iteration-count,infinite");
    stage.at(0.0);
    stage.plan = None;
    stage.reappeared = true;
    assert_eq!(stage.at(4.0), (body(40.0, 0.0), EveryFrame));
}
