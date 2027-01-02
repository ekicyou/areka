//! 余白を見積もる時と、渡し直す時のテスト。

use super::values_tests::Stage;
use super::*;
use crate::motion::test_support::Scene;
use crate::pattern::PatternState;

/// 右へ 1em 寄る動きを持つサーフェス 0 と、動きの無いサーフェス 1。
const LEANING: &str = "\
keyframe.寄る
{
target,translate-x
time,10s
easing,linear
frame,0%,0
frame,100%,1em
}
surface0
{
element0,overlay,body.png,0,0,--keyframe,寄る
}
surface1
{
element0,overlay,body.png,0,0
}
";

fn scene(text: &str) -> Scene {
    Scene::new(text, &[("body.png", (20, 30))])
}

fn ask(motions: &mut ShellMotions, scope: u32, scene: &Scene, em: f64) -> Option<Margin> {
    motions.margin(scope, &scene.world, &scene.atlas, em)
}

fn right(width: u32) -> Option<Margin> {
    Some([0, 0, width, 0])
}

#[test]
fn a_new_ledger_tells_the_margin_once_whatever_is_shown() {
    let mut stage = Stage::picture("");
    stage.scene = scene(LEANING);
    stage.plan = Some(stage.scene.plan(0, &[], &PatternState::default()));
    let again = |stage: &mut Stage| ask(&mut stage.motions, 0, &stage.scene, stage.em);
    assert_eq!(again(&mut stage), right(20));
    // 同じ 1em では見積もり直さない（直せば、消した覚えが戻って渡る）。
    stage.motions.scopes.get_mut(&0).expect("台帳").margin = [0; 4];
    assert!(
        stage.at(0.0).0.is_some(),
        "余白を先に聞いても、値の初めの答えは渡る"
    );
    for secs in [0.0, 5.0] {
        stage.at(secs);
        assert_eq!(again(&mut stage), None);
    }
    stage.plan = Some(stage.scene.plan(1, &[], &PatternState::default()));
    stage.serial += 1;
    stage.at(6.0);
    assert_eq!(again(&mut stage), None);
}

#[test]
fn only_a_wider_em_tells_it_again() {
    let (mut motions, scene) = (ShellMotions::new(7), scene(LEANING));
    let told = [20.0, 30.0, 10.0, 25.0, 30.0, 40.0].map(|em| ask(&mut motions, 0, &scene, em));
    assert_eq!(told, [right(20), right(30), None, None, None, right(40)]);
}

#[test]
fn a_shell_that_needs_no_margin_tells_none() {
    let mut motions = ShellMotions::new(7);
    let still = scene("surface0\n{\nelement0,overlay,body.png,0,0\n}\n");
    let told = [20.0, 40.0, 10.0].map(|em| ask(&mut motions, 0, &still, em));
    assert_eq!(told, [None; 3]);
}

#[test]
fn each_scope_and_each_reading_of_a_shell_has_its_own_margin() {
    let (mut motions, first) = (ShellMotions::new(7), scene(LEANING));
    assert_eq!(
        [0, 1].map(|scope| ask(&mut motions, scope, &first, 20.0)),
        [right(20); 2]
    );
    assert_eq!(ask(&mut motions, 0, &first, 30.0), right(30));
    assert_eq!(ask(&mut motions, 1, &first, 20.0), None);

    let second = scene(LEANING);
    assert_eq!(ask(&mut motions, 0, &second, 10.0), right(10));
    assert_eq!(ask(&mut motions, 1, &first, 20.0), None);
}
