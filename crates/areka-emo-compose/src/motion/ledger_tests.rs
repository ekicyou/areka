//! 台帳の作り直し・捨てる時と、動きの有無の答えのテスト。

use areka_emo_atlas::SetId;
use dola::TimePoint;

use super::*;
use crate::keyframe::ElementKey;
use crate::motion::test_support::Scene;

const BODY: ElementKey = ElementKey { number: 0, nth: 0 };

const SHARED: &str = "\
keyframe.呼吸
{
target,scaling-y
time,3s
iteration-count,infinite
option,shared
frame,50%,102%
}
";

/// 絵 1 枚の `surface0` に行を足したシェル。`element` は絵の行の続きに書く。
fn scene(element: &str, rows: &str) -> Scene {
    let text = format!("{SHARED}surface0\n{{\nelement0,overlay,body.png,0,0{element}\n{rows}}}\n");
    let scene = Scene::new(&text, &[("body.png", (20, 30))]);
    assert_eq!(scene.issues, []);
    scene
}

fn breathing() -> Arc<ShellKeyframes> {
    scene("", "keyframe,呼吸\n").world.keyframes().clone()
}

fn breath() -> DefId {
    DefId {
        shell: Some(SetId(0)),
        name: "呼吸".into(),
    }
}

/// `scope` の台帳を作り、分け合う動きを 1 つ始めておく。
fn start_breath(motions: &mut ShellMotions, scope: u32, keyframes: &Arc<ShellKeyframes>) {
    assert!(motions.has_motion(scope, keyframes));
    let own = keyframes
        .surface(0)
        .and_then(|surface| surface.own.as_ref());
    let applied = &own.expect("サーフェス自身の参照").applied[0];
    let playback = Playback::start(applied, 1, TimePoint::from_ticks(0)).expect("始められる");
    let ledger = motions.scopes.get_mut(&scope).expect("台帳");
    ledger
        .endless
        .push((EndlessKey::Shared(breath()), playback));
}

fn endless(motions: &ShellMotions, scope: u32) -> Vec<&EndlessKey> {
    let endless = motions.scopes[&scope].endless.iter();
    endless.map(|(key, _)| key).collect()
}

#[test]
fn an_equal_but_different_instance_empties_only_that_scope() {
    let (before, after) = (breathing(), breathing());
    assert_eq!(before, after);
    let mut motions = ShellMotions::new(7);
    start_breath(&mut motions, 0, &before);
    start_breath(&mut motions, 1, &before);

    // 同じ実体なら、別の参照から尋ねても続ける。
    assert!(motions.has_motion(0, &Arc::clone(&before)));
    assert_eq!(endless(&motions, 0), [&EndlessKey::Shared(breath())]);

    assert!(motions.has_motion(0, &after));
    assert!(endless(&motions, 0).is_empty());
    assert_eq!(endless(&motions, 1), [&EndlessKey::Shared(breath())]);
}

#[test]
fn another_seat_keeps_its_motions() {
    let before = breathing();
    let (mut switched, mut other) = (ShellMotions::new(7), ShellMotions::new(8));
    start_breath(&mut switched, 0, &before);
    start_breath(&mut other, 0, &before);
    switched.has_motion(0, &breathing());
    assert!(endless(&switched, 0).is_empty());
    assert_eq!(endless(&other, 0), [&EndlessKey::Shared(breath())]);
}

#[test]
fn the_answer_follows_the_shell_in_use() {
    let (moving, still) = (breathing(), scene("", ""));
    let still = still.world.keyframes();
    let mut motions = ShellMotions::new(7);
    assert!(motions.has_motion(0, &moving));
    assert!(!motions.has_motion(0, still));
    assert!(motions.has_motion(1, &moving));
    assert!(motions.has_motion(0, &moving));
}

#[test]
fn the_ledger_keeps_the_keyframes_it_compares_with_alive() {
    let keyframes = breathing();
    let watch = Arc::downgrade(&keyframes);
    let mut motions = ShellMotions::new(7);
    motions.has_motion(0, &keyframes);
    drop(keyframes);
    // 放すと、次の読み込みが同じ番地に載って、同じ実体に見えうる。
    assert!(watch.upgrade().is_some());
    motions.has_motion(0, &breathing());
    assert!(watch.upgrade().is_none());
}

#[test]
fn a_scope_that_is_gone_is_dropped_and_the_seat_memory_stays() {
    let keyframes = breathing();
    let mut motions = ShellMotions::new(7);
    start_breath(&mut motions, 0, &keyframes);
    start_breath(&mut motions, 1, &keyframes);
    motions.reported.insert((0, Slot::Own, breath()));

    motions.retain_scopes(|scope| scope == 1);
    assert!(motions.scopes.keys().eq([&1]));
    assert_eq!(endless(&motions, 1), [&EndlessKey::Shared(breath())]);
    assert_eq!(motions.seed, 7);
    assert!(motions.reported.contains(&(0, Slot::Own, breath())));

    // 戻ったスコープは、同じ実体でも頭から始める。
    motions.has_motion(0, &keyframes);
    assert!(endless(&motions, 0).is_empty());
}

#[test]
fn definitions_names_and_origins_alone_are_not_motions() {
    let has = |scene: &Scene| ShellMotions::new(7).has_motion(0, scene.world.keyframes());

    let defined = scene("", "");
    assert!(defined.world.keyframes().table().get("呼吸").is_some());
    assert!(!has(&defined));

    let named = scene(
        ",--name,体",
        "animation10.interval,bind\nanimation10.pattern0,overlay,0,0,0,0\nanimation10.name,飾り\n",
    );
    let surface = named.world.keyframes().surface(0).expect("名前");
    assert!(surface.elements[&BODY].name.is_some());
    assert!(surface.animations[&10].name.is_some());
    assert!(!has(&named));

    let centered = scene(",--transform-origin,1px,2px", "");
    let surface = centered.world.keyframes().surface(0).expect("中心");
    assert!(surface.elements[&BODY].target.transform_origin.is_some());
    assert!(!has(&centered));

    assert!(!ShellMotions::new(7).has_motion(0, &Arc::default()));
}

#[test]
fn a_motion_on_any_target_of_any_surface_counts() {
    let shells = [
        scene("", "keyframe,呼吸\n"),
        scene(",--keyframe,呼吸", ""),
        scene(
            "",
            "animation10.interval,bind\nanimation10.pattern0,overlay,-1,0,0,0\nanimation10.keyframe,呼吸\n",
        ),
        scene(
            ",--name,体",
            "}\nsurface5\n{\nelement0,overlay,body.png,0,0\nkeyframe,呼吸\n",
        ),
    ];
    for (at, shell) in shells.iter().enumerate() {
        let mut motions = ShellMotions::new(7);
        assert!(motions.has_motion(0, shell.world.keyframes()), "{at}");
    }
}
