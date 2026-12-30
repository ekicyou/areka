//! 読み込みの入口を通した、キーフレームの値と記録の決定論テスト。

use areka_emo_atlas::MemoryDecoder;
use areka_emo_compose::keyframe::{ElementKey, KeyframeBody, ShellKeyframes};
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::super::source_tests::FixedLocator;
use super::super::test_support::{CapturedEvent, SHELL_TARGET, decoder_with, write_descript};
use super::super::*;

/// 今の読み手の記録になる範囲の行を、キーフレームの間違いより後ろに置く。
const SURFACES: &str = "\
charset,UTF-8
keyframe.揺れ
{
target,rotate
time,600ms
tiem, 5
frame,0%,0deg
frame,100%,10deg
}
surface0
{
element0,overlay,base.png,0,0,--name,体,--keyframe,揺れ
element1,overlay,200,0,0,--name,腕,--keyframe,hop
keyframe,swing
}
surface1-3
{
element0,overlay,base.png,0,0,--keyframe, 無い
}
surface5-9000
{
element0,overlay,base.png,0,0
}
";

const UNKNOWN_LINE: &str = "shell: surfaces.txt の 6 行目（ブレス `keyframe.揺れ`）の `tiem, 5` は知らない名前の行なのでこの行を無視します";
const MISSING_NAME: &str = "shell: surfaces.txt の 18 行目（ブレス `surface1-3`）の `element0,overlay,base.png,0,0,--keyframe, 無い` は`無い` という名前の定義が無いのでその名前を無視します";

fn shell() -> (TempPath, MemoryDecoder) {
    let dir = TempPath::under_target("shell-keyframe");
    std::fs::write(dir.child("surfaces.txt"), SURFACES).expect("書ける");
    write_descript(dir.path());
    std::fs::File::create(dir.child("200.png")).expect("置ける");
    let mut dec = decoder_with(dir.path(), &["base.png", "200.png"]);
    dec.insert_pna(dir.child("base.png"));
    (dir, dec)
}

/// 警告より重い、入口の記録の（重さ, 文言）。
fn loud(events: &[CapturedEvent]) -> Vec<(tracing::Level, &str)> {
    events
        .iter()
        .filter(|e| e.target == SHELL_TARGET && e.level <= tracing::Level::WARN)
        .map(|e| (e.level, e.message()))
        .collect()
}

/// サーフェス `id` の element `number` の固有名と、当たる定義の名前。
fn element(keyframes: &ShellKeyframes, id: u32, number: u32) -> (Option<&str>, Vec<&str>) {
    let surface = keyframes.surface(id).expect("サーフェスに割り当てが在る");
    let row = &surface.elements[&ElementKey { number, nth: 0 }];
    let names = row.target.applied.iter().map(|one| &*one.def().name);
    (row.name.as_deref(), names.collect())
}

#[test]
fn a_load_applies_the_keyframes_and_records_each_mistake_once_after_the_readers() {
    let (dir, dec) = shell();
    let (target, events) = capture(|| load_shell_target(dir.path(), &dec).expect("読める"));

    let loud = loud(&events);
    assert_eq!(loud.len(), 4, "{loud:#?}");
    assert_eq!(loud[0].0, tracing::Level::ERROR);
    assert!(loud[0].1.contains("`5-9000`"), "{loud:#?}");
    let warn = tracing::Level::WARN;
    assert_eq!(loud[1..3], [(warn, UNKNOWN_LINE), (warn, MISSING_NAME)]);
    assert!(loud[3].1.contains(".pna"), "{loud:#?}");

    let world = target.build_world();
    let keyframes = world.keyframes();
    let shake = keyframes.table().get("揺れ").expect("引ける");
    assert!(matches!(shake.body, KeyframeBody::Motion(_)));
    assert_eq!(element(keyframes, 0, 0), (Some("体"), vec!["揺れ"]));
    assert_eq!(element(keyframes, 0, 1), (Some("腕"), vec!["hop"]));
    let own = keyframes.surface(0).and_then(|one| one.own.as_ref());
    assert_eq!(&*own.expect("在る").applied[0].def().name, "swing");
}

#[test]
fn a_silent_load_records_nothing_and_gives_equal_keyframes() {
    let (dir, dec) = shell();
    let shown = load_shell_target(dir.path(), &dec).expect("読める");
    let (quiet, events) = capture(|| load_shell_target_quiet(dir.path(), &dec).expect("読める"));

    assert_eq!(loud(&events), []);
    let (shown, quiet) = (shown.build_world(), quiet.build_world());
    assert_eq!(quiet.keyframes(), shown.keyframes());
    assert_ne!(**quiet.keyframes(), ShellKeyframes::default());
}

#[test]
fn loading_twice_gives_equal_keyframes_and_the_same_records_in_order() {
    let (dir, dec) = shell();
    let load = || capture(|| load_shell_target(dir.path(), &dec).expect("読める"));
    let ((first, first_events), (second, second_events)) = (load(), load());

    assert_eq!(loud(&first_events), loud(&second_events));
    let (first, second) = (first.build_world(), second.build_world());
    assert_eq!(first.keyframes(), second.keyframes());
    assert_ne!(**first.keyframes(), ShellKeyframes::default());
}

#[test]
fn every_world_shares_one_value_and_rebuilding_records_nothing() {
    let (dir, dec) = shell();
    let mut target = load_shell_target(dir.path(), &dec).expect("読める");
    let (worlds, events) = capture(|| {
        target.set_compose_mode(ComposeMode::F16);
        let (first, second) = (target.take_world(), target.take_world());
        [first, second, target.build_world()]
    });

    assert_eq!(loud(&events), []);
    assert_eq!(
        element(worlds[0].keyframes(), 0, 0),
        (Some("体"), vec!["揺れ"])
    );
    for world in &worlds {
        assert!(Arc::ptr_eq(world.keyframes(), target.keyframes()));
    }
}

#[test]
fn a_composite_shell_keeps_its_own_keyframes_and_records_them_once() {
    let tmp = TempPath::under_target("shell-keyframe-composite");
    let (own, lender) = (tmp.child("me"), tmp.child("a"));
    let place = |dir: &Path, surfaces: &str| {
        std::fs::create_dir_all(dir).expect("作れる");
        std::fs::write(dir.join("surfaces.txt"), surfaces).expect("書ける");
        write_descript(dir);
    };
    place(
        &lender,
        "charset,UTF-8\nsurface1\n{\nelement0,overlay,p1.png,0,0\n}\n",
    );
    let borrow = "sakura.surface.alias\n{\n10,[a:1]\n}\n";
    place(&own, &format!("{SURFACES}{borrow}"));
    std::fs::File::create(own.join("200.png")).expect("置ける");
    let mut dec = decoder_with(&own, &["base.png", "200.png"]);
    dec.insert(lender.join("p1.png"), 1, 1, 4, vec![1, 2, 3, 255], true);
    let locator = FixedLocator {
        dir: lender,
        asked: Default::default(),
    };
    let source = ShellSource {
        dir: &own,
        ghost_dir: tmp.path(),
        locator: &locator,
    };
    let mode = LoadMode::Display(AnimationLimits::current());
    let (target, events) = capture(|| load_shell_target_from(&source, &dec, mode).expect("読める"));

    let world = target.build_world();
    assert!(world.lenders().is_composite());
    let loud = loud(&events);
    let count = |text| loud.iter().filter(|(_, message)| *message == text).count();
    assert_eq!((count(UNKNOWN_LINE), count(MISSING_NAME)), (1, 1));
    assert_eq!(element(world.keyframes(), 0, 0), (Some("体"), vec!["揺れ"]));
    assert_eq!(element(world.keyframes(), 0, 1), (Some("腕"), vec!["hop"]));
}
