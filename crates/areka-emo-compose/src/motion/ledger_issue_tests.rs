//! 使えない動きの記録を、読み込みごとに 1 度だけ返すテスト。

use std::collections::BTreeMap;

use areka_emo_atlas::SetId;
use areka_parsers::package::ScopeBinds;
use areka_parsers::shell::LenderId;

use super::values_tests::Stage;
use super::*;
use crate::lenders::{LenderFacts, LenderKey, Lenders};
use crate::motion::issue::{MotionFault, MotionIssue};
use crate::motion::test_support::Scene;
use crate::pattern::PatternState;
use crate::world::AssetColorSpace;

const DEFS: &str = "\
keyframe.歩く
{
target,translate-x
time,10s
delay,-1s
easing,linear
frame,0%,0
frame,100%,100
}
keyframe.回る
{
target,rotate
time,1s
frame,50%,30deg
}
keyframe.絵
{
target,image
time,1s
frame,0%,arm.png
}
keyframe.速い
{
target,translate-y
time,50ms
iteration-count,infinite
frame,50%,3
}
";

const PICTURES: &[(&str, (u32, u32))] = &[("body.png", (20, 30)), ("arm.png", (4, 6))];

/// サーフェス自身に、使えない `回る` と使える `歩く` を当てた絵 1 枚。
const TURNING: &str = "surface0\n{\nelement0,overlay,body.png,0,0\nkeyframe,回る,歩く\n}\n";

const TURN: &str = "shell: サーフェス 0 のサーフェス自身の動き `回る` は`rotate` がこの相手では使えない値なので、この動きを使いません";

fn scene(surfaces: &str) -> Scene {
    Scene::new(&format!("{DEFS}{surfaces}"), PICTURES)
}

impl Stage {
    fn over(scene: Scene) -> Self {
        let mut stage = Stage::picture("");
        stage.scene = scene;
        stage.appear(0, &[]);
        stage
    }

    /// 別の絵に替える。表示の番号も進む。
    fn appear(&mut self, surface: u32, binds: &[u32]) {
        self.plan = Some(self.scene.plan(surface, binds, &PatternState::default()));
        self.serial += 1;
    }

    /// `secs` 秒のフレームで返った記録の文言。
    fn told(&mut self, secs: f64) -> Vec<String> {
        self.at(secs);
        self.issues.drain(..).map(|one| one.message()).collect()
    }
}

#[test]
fn every_reason_is_told_once_and_the_motions_beside_go_on() {
    let mut stage = Stage::over(scene(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,絵,歩く,速い\n\
         keyframe,回る,歩く\n\
         animation10.interval,bind\nanimation10.pattern0,overlay,1,0,0,0\n\
         animation10.keyframe,絵,歩く\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0\n}\n",
    ));
    stage.appear(0, &[10]);
    assert_eq!(
        stage.told(0.0),
        [
            TURN,
            "shell: サーフェス 0 のelement0の動き `絵` は`image` がまだ使えない値（書き方は合っていて、対応していないだけ）なので、この動きを使いません",
            "shell: サーフェス 0 のelement0の動き `速い` は終わらない動きなのに 1 回が 50ms で、100ms より短いので、この動きを使いません",
            "shell: サーフェス 0 のanimation10の動き `絵` は`image` がこの相手では使えない値なので、この動きを使いません",
        ]
    );
    let looks = stage.at(2.0).0.expect("値");
    let shifts: Vec<_> = looks.values().map(|look| look.translate).collect();
    assert_eq!(shifts, [(30.0, 0.0); 3]);
    assert_eq!(stage.issues, []);
}

#[test]
fn a_motion_dola_refuses_is_told_and_the_ones_beside_go_on() {
    let mut stage = Stage::over(scene(
        "surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,歩く,回る,--delay,2s\n\
         element1,overlay,arm.png,0,0,--keyframe,歩く\n}\n",
    ));
    let told = stage.told(f64::MAX);
    let refused = |name| {
        format!(
            "shell: サーフェス 0 のelement0の動き `{name}` は始まりか 1 回の時間が扱える範囲を越えるため再生できないので、この動きを使いません"
        )
    };
    assert_eq!(told, [refused("歩く"), refused("回る")]);
    let targets = &stage.motions.scopes[&0].targets;
    let started: Vec<_> = targets.iter().map(|one| one.motions.len()).collect();
    assert_eq!(started, [0, 1]);
}

#[test]
fn two_scopes_and_every_return_tell_it_only_once() {
    let mut stage = Stage::over(scene(&format!(
        "{TURNING}surface1\n{{\nelement0,overlay,arm.png,0,0\n}}\n"
    )));
    assert_eq!(stage.told(0.0), [TURN]);
    stage.scope = 1;
    assert_eq!(stage.told(0.0), [""; 0]);
    stage.scope = 0;
    for (secs, surface) in [(1.0, 1), (2.0, 0)] {
        stage.appear(surface, &[]);
        assert_eq!(stage.told(secs), [""; 0]);
    }
    stage.reappeared = true;
    assert_eq!(stage.told(3.0), [""; 0]);
    (stage.plan, stage.reappeared) = (None, true);
    assert_eq!(stage.told(4.0), [""; 0]);

    // スコープが全部無くなって戻っても、同じ読み込みのまま。
    stage.motions.retain_scopes(|_| false);
    stage.appear(0, &[]);
    assert_eq!(stage.told(5.0), [""; 0]);
}

#[test]
fn a_restart_without_a_plan_tells_what_it_could_not_start() {
    let mut stage = Stage::over(scene(TURNING));
    stage.at(0.0);
    stage.issues.clear();
    stage.motions.reported.clear();
    (stage.plan, stage.reappeared) = (None, true);
    assert_eq!(stage.told(1.0), [TURN]);
}

#[test]
fn a_reload_tells_it_once_more_even_when_the_scopes_move_one_after_another() {
    let mut stage = Stage::over(scene(TURNING));
    let frame = |stage: &mut Stage, scope, secs| {
        stage.scope = scope;
        stage.told(secs).len()
    };
    assert_eq!([0, 1].map(|scope| frame(&mut stage, scope, 0.0)), [1, 0]);

    let mut before = std::mem::replace(&mut stage.scene, scene(TURNING));
    assert_eq!(frame(&mut stage, 0, 1.0), 1);
    std::mem::swap(&mut stage.scene, &mut before);
    assert_eq!(frame(&mut stage, 1, 1.0), 0);
    std::mem::swap(&mut stage.scene, &mut before);
    assert_eq!([0, 1].map(|scope| frame(&mut stage, scope, 2.0)), [0, 0]);

    stage.scene = scene(TURNING);
    assert_eq!([0, 1].map(|scope| frame(&mut stage, scope, 3.0)), [1, 0]);
}

#[test]
fn a_scope_still_on_the_old_shell_tells_nothing_of_it() {
    let rest = "surface1\n{\nelement0,overlay,arm.png,0,0\n}\n";
    let mut stage = Stage::over(scene(&format!("{TURNING}{rest}")));
    let frame = |stage: &mut Stage, scope, surface, secs| {
        stage.scope = scope;
        stage.appear(surface, &[]);
        stage.reappeared = true;
        stage.told(secs)
    };
    assert_eq!(frame(&mut stage, 0, 0, 0.0), [TURN]);
    assert_eq!(frame(&mut stage, 1, 1, 0.0), [""; 0]);

    // 読み直したシェルでは、同じ組が別の理由で使えない。
    let new = Scene::new(
        &format!(
            "keyframe.回る\n{{\ntarget,image\ntime,1s\nframe,0%,arm.png\n}}\n\
             surface0\n{{\nelement0,overlay,body.png,0,0\nkeyframe,回る\n}}\n{rest}"
        ),
        PICTURES,
    );
    let mut before = std::mem::replace(&mut stage.scene, new);
    assert_eq!(frame(&mut stage, 0, 1, 1.0), [""; 0]);
    std::mem::swap(&mut stage.scene, &mut before);
    assert_eq!(frame(&mut stage, 1, 0, 1.0), [""; 0]);
    std::mem::swap(&mut stage.scene, &mut before);
    assert_eq!(
        frame(&mut stage, 1, 0, 2.0),
        [
            "shell: サーフェス 0 のサーフェス自身の動き `回る` は`image` がこの相手では使えない値なので、この動きを使いません"
        ]
    );
    assert_eq!(frame(&mut stage, 0, 0, 3.0), [""; 0]);
}

#[test]
fn two_scopes_on_two_shells_do_not_tell_it_every_frame() {
    let mut stage = Stage::over(scene(TURNING));
    let mut other = scene(TURNING);
    let mut told = Vec::new();
    for step in 0..6_u32 {
        stage.scope = step % 2;
        stage.reappeared = true;
        told.push(stage.told(f64::from(step)).len());
        std::mem::swap(&mut stage.scene, &mut other);
    }
    assert_eq!(told, [1, 1, 0, 0, 0, 0]);
}

#[test]
fn an_endless_motion_without_a_time_is_told_as_unused_beside_the_reading_issue() {
    let scene = Scene::new(
        "keyframe.書き忘れ\n{\ntarget,alpha\niteration-count,infinite\nframe,50%,50%\n}\n\
         surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,書き忘れ\n}\n",
        PICTURES,
    );
    assert_eq!(scene.issues.len(), 1, "{:?}", scene.issues);
    let mut stage = Stage::over(scene);
    stage.at(0.0);
    let faults: Vec<_> = stage.issues.iter().map(|one| &one.fault).collect();
    let lap = dola::TimeSpan::ZERO;
    assert_eq!(faults, [&MotionFault::TooShortLap { lap }]);
}

#[test]
fn turning_a_whole_surface_is_told_only_when_the_surface_itself_is_shown() {
    let mut stage = Stage::over(scene(
        "surface0\n{\nelement0,overlay,1,0,0\n}\n\
         surface1\n{\nelement0,overlay,arm.png,0,0\nkeyframe,回る\n}\n",
    ));
    stage.at(0.0);
    assert_eq!(stage.issues.capacity(), 0, "記録が無いのに確保している");
    stage.appear(1, &[]);
    assert_eq!(
        stage.told(1.0),
        [TURN.replace("サーフェス 0", "サーフェス 1")]
    );
}

#[test]
fn definitions_of_one_name_from_two_shells_are_told_apart() {
    let turn = "keyframe,回る\n";
    let mut scene = Scene::with_lender(
        &format!("{DEFS}surface0\n{{\nelement0,overlay,body.png,0,0\n{turn}}}\n{TURN_ONE}"),
        &format!("{DEFS}{TURN_ONE}"),
        PICTURES,
    );
    let lenders = Lenders::new(
        "home".into(),
        vec![LenderFacts {
            key: LenderKey {
                borrower: ("home".into(), 0),
                lender: ("friend".into(), 0),
            },
            set: SetId(1),
            asset_space: AssetColorSpace::default(),
            animation_sort: None,
            binds: ScopeBinds::default(),
            direct: true,
        }],
        BTreeMap::from([(1, (LenderId(1), 11))]),
        BTreeMap::new(),
    );
    scene
        .world
        .set_lenders(Arc::new(lenders), Default::default());
    let mut stage = Stage::over(scene);
    stage.at(0.0);
    stage.appear(1, &[]);
    stage.at(1.0);

    let issue = |surface, shell, lent: Option<(&str, u32)>| MotionIssue {
        surface,
        slot: Slot::Own,
        keyframe: DefId {
            shell: Some(SetId(shell)),
            name: "回る".into(),
        },
        fault: MotionFault::Unsupported(crate::keyframe::KeyframeTarget::Rotate),
        lent: lent.map(|(folder, number)| (folder.into(), number)),
    };
    let friend = Some(("friend", 11));
    assert_eq!(
        stage.issues,
        [issue(0, 0, None), issue(1, 0, friend), issue(1, 1, friend)]
    );
}

/// 両方のシェルが、同じサーフェスに自分の `回る` を当てる。
const TURN_ONE: &str = "surface1\n{\nelement0,overlay,arm.png,0,0\nkeyframe,回る\n}\n";
