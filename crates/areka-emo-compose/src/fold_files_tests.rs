//! 分けた複数のファイルにまたがる、同じサーフェス番号の重なりと `surface.append`。
//!
//! 文面の列を `parse_files` に渡して面の表を組む。ファイル名と座標はテストのための作り物。

use std::collections::BTreeMap;

use areka_parsers::shell::{Interval, parse_files};

use crate::log_capture::capture_logs;
use crate::world::EmoWorld;

/// 渡した順の文面を読んで面の表を組み、そのときの記録も返す。
fn build(texts: &[&str], images: &[(u32, &str)]) -> (EmoWorld, String) {
    let shell = parse_files(texts.iter().copied()).shell;
    let images: BTreeMap<u32, String> = images
        .iter()
        .map(|&(id, name)| (id, name.to_string()))
        .collect();
    let mut built = None;
    let logs = capture_logs(|| built = Some(EmoWorld::build_with_images(&shell, &images)));
    (built.expect("面の表"), logs)
}

fn elements(world: &EmoWorld, id: u32) -> Vec<(u32, &str)> {
    world
        .surface(id)
        .unwrap_or_else(|| panic!("面 {id} が在る"))
        .elements
        .iter()
        .map(|e| (e.layer, e.path.as_str()))
        .collect()
}

fn collisions(world: &EmoWorld, id: u32) -> Vec<(u32, &str)> {
    world
        .surface(id)
        .unwrap_or_else(|| panic!("面 {id} が在る"))
        .collisions
        .iter()
        .map(|c| (c.index, c.name.as_str()))
        .collect()
}

fn animations(world: &EmoWorld, id: u32) -> Vec<(u32, Interval)> {
    world
        .surface(id)
        .unwrap_or_else(|| panic!("面 {id} が在る"))
        .animations
        .iter()
        .map(|a| (a.id, a.interval.clone()))
        .collect()
}

const DEFINES_10: &str = "\
surface10
{
element0,overlay,a0.png,0,0
collision0,0,0,10,10,Old
animation1.interval,random,3
animation1.pattern0,overlay,100,50,0,0
}
";

#[test]
fn two_definitions_in_two_files_add_up_and_the_first_animation_wins() {
    let second = "\
surface10
{
element0,overlay,b0.png,0,0
collision0,0,0,30,30,New
animation1.interval,bind
animation1.pattern0,overlay,200,50,0,0
animation2.interval,bind
animation2.pattern0,overlay,201,50,0,0
}
";
    let (world, _) = build(&[DEFINES_10, second], &[]);

    assert_eq!(elements(&world, 10), vec![(0, "a0.png"), (0, "b0.png")]);
    assert_eq!(collisions(&world, 10), vec![(0, "Old"), (0, "New")]);
    assert_eq!(
        animations(&world, 10),
        vec![(1, Interval::Random { k: 3 }), (2, Interval::Bind)]
    );
}

#[test]
fn append_in_a_later_file_reaches_a_surface_of_an_earlier_file() {
    let second = "\
surface.append10
{
element1,overlay,b1.png,0,0
collision1,0,0,30,30,Added
animation2.interval,bind
animation2.pattern0,overlay,201,50,0,0
}
";
    let (world, logs) = build(&[DEFINES_10, second], &[]);

    assert_eq!(elements(&world, 10), vec![(0, "a0.png"), (1, "b1.png")]);
    assert_eq!(collisions(&world, 10), vec![(0, "Old"), (1, "Added")]);
    assert_eq!(
        animations(&world, 10),
        vec![(1, Interval::Random { k: 3 }), (2, Interval::Bind)]
    );
    assert!(!logs.contains("level=WARN"), "{logs}");
}

#[test]
fn append_in_a_later_file_reaches_an_image_only_surface() {
    let second = "\
surface.append7
{
element1,overlay,b1.png,0,0
collision0,0,0,30,30,Added
}
";
    let (world, logs) = build(&["charset,UTF-8\n", second], &[(7, "surface7.png")]);

    assert_eq!(
        elements(&world, 7),
        vec![(0, "surface7.png"), (1, "b1.png")]
    );
    assert_eq!(collisions(&world, 7), vec![(0, "Added")]);
    assert!(!logs.contains("level=WARN"), "{logs}");
}

#[test]
fn append_does_not_reach_a_surface_first_defined_in_a_later_file() {
    let appends = "\
surface.append10
{
element1,overlay,add.png,0,0
collision1,0,0,30,30,Added
}
";
    let (world, logs) = build(&[appends, DEFINES_10], &[]);

    assert_eq!(elements(&world, 10), vec![(0, "a0.png")]);
    assert_eq!(collisions(&world, 10), vec![(0, "Old")]);
    let warned: Vec<&str> = logs.lines().filter(|l| l.contains("level=WARN")).collect();
    assert_eq!(warned.len(), 1, "{logs}");
    assert!(warned[0].contains("未存在"), "{logs}");
    assert!(warned[0].contains("id=10"), "{logs}");

    // 順を入れ替えれば、同じ追記が効いて記録は出ない。
    let (world, logs) = build(&[DEFINES_10, appends], &[]);
    assert_eq!(elements(&world, 10), vec![(0, "a0.png"), (1, "add.png")]);
    assert_eq!(collisions(&world, 10), vec![(0, "Old"), (1, "Added")]);
    assert!(!logs.contains("level=WARN"), "{logs}");
}
