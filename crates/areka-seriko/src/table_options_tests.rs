//! 表の option の写し・排他の相手の判定・抽選の順・部品の中の `exclusive` の記録の檻。
//!
//! 入力は `surfaces.txt` の本文（読み手 → 畳み込み → 表の実経路）。

use areka_emo_compose::{EmoWorld, ImportSheet};

use crate::test_support::{count, table_and_logs, table_of, warns};
use crate::{AnimationTable, ExclusiveTargets, LoopAnimation, LoopOptions};

fn animation(table: &AnimationTable, surface: u32, id: u32) -> &LoopAnimation {
    table
        .animations(surface)
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("surface{surface} の animation{id} が表に無い"))
}

#[test]
fn options_are_copied_with_shared_patterns_in_frame_order() {
    let table = table_of(
        "surface0\n{\n\
         animation1.interval,random,2\n\
         animation1.option,exclusive\n\
         animation1.pattern0,overlay,100,50,0,0\n\
         animation2.interval,random,2\n\
         animation2.option,exclusive,(1,3)\n\
         animation2.pattern0,overlay,100,50,0,0\n\
         animation3.interval,random,2\n\
         animation3.option,shared-index\n\
         animation3.pattern5,overlay,105,50,0,0\n\
         animation3.pattern0,overlay,100,50,0,0\n\
         animation3.pattern2,overlay,102,50,0,0\n\
         animation4.interval,random,2\n\
         animation4.pattern0,overlay,100,50,0,0\n\
         }\n",
    );

    assert_eq!(
        animation(&table, 0, 1).options,
        LoopOptions {
            exclusive: Some(ExclusiveTargets::AllButBinds),
            shared_patterns: None,
        }
    );
    assert_eq!(
        animation(&table, 0, 2).options,
        LoopOptions {
            exclusive: Some(ExclusiveTargets::Listed(Box::from([1, 3]))),
            shared_patterns: None,
        }
    );
    let shared = animation(&table, 0, 3);
    assert_eq!(
        shared.options,
        LoopOptions {
            exclusive: None,
            shared_patterns: Some(Box::from([0, 2, 5])),
        }
    );
    let drawn: Vec<i64> = shared.frames.iter().map(|f| f.surface_id).collect();
    assert_eq!(drawn, [100, 102, 105], "pattern 番号の列はコマと同じ並び");
    assert_eq!(animation(&table, 0, 4).options, LoopOptions::default());
}

#[test]
fn shared_patterns_follow_frames_expanded_from_an_import_row() {
    let text = "surface0\n{\nelement0,overlay,body.png,0,0\n\
                animation1.interval,random,2\n\
                animation1.option,shared-index\n\
                animation1.pattern0,overlay,100,50,0,0\n\
                animation1.pattern1,import,anim.png,50,0,0\n}\n";
    let mut world = EmoWorld::build(&areka_parsers::shell::parse(text));
    world.bind_imports_with(|path| {
        (path == "anim.png").then(|| {
            (
                ImportSheet {
                    path: path.to_string(),
                    frames: vec![10, 11],
                    delays_ms: vec![100, 200],
                    original: (2, 2),
                },
                None,
            )
        })
    });
    let table = AnimationTable::from_world(&world);

    let a = animation(&table, 0, 1);
    let patterns = a.options.shared_patterns.as_deref().expect("shared-index");
    assert_eq!(patterns.len(), a.frames.len());
    assert_eq!(
        patterns,
        [0, 1, 1, 1],
        "取り込んだ絵のコマはすべて行の pattern 番号"
    );
}

#[test]
fn exclusive_targets_skip_itself_and_dressing() {
    let table = table_of(
        "surface0\n{\n\
         animation1.interval,random,2\n\
         animation1.option,exclusive\n\
         animation1.pattern0,overlay,100,50,0,0\n\
         animation2.interval,random,2\n\
         animation2.pattern0,overlay,100,50,0,0\n\
         animation3.interval,bind+always\n\
         animation3.pattern0,overlay,100,50,0,0\n\
         animation4.interval,bind+random,2\n\
         animation4.pattern0,overlay,100,50,0,0\n\
         animation5.interval,bind\n\
         animation5.pattern0,overlay,100,0,0,0\n\
         animation6.interval,random,2\n\
         animation6.option,exclusive,(2,3,5)\n\
         animation6.pattern0,overlay,100,50,0,0\n\
         }\n",
    );
    let excludes =
        |a: u32, b: u32| table.excludes(0, animation(&table, 0, a), animation(&table, 0, b));

    let unlisted = [(1, 1, false), (1, 2, true), (1, 3, false), (1, 4, false)];
    let listed = [(6, 2, true), (6, 3, true), (6, 1, false), (6, 4, false)];
    let pure_bind = [(1, 5, false), (6, 5, false)];
    let plain = [(2, 1, false), (2, 6, false), (1, 6, true), (6, 6, false)];
    for (a, b, expected) in unlisted
        .into_iter()
        .chain(listed)
        .chain(pure_bind)
        .chain(plain)
    {
        assert_eq!(
            excludes(a, b),
            expected,
            "animation{a} が animation{b} を相手にするか"
        );
    }
}

#[test]
fn lottery_puts_exclusive_animations_first_in_id_order() {
    let table = table_of(
        "surface0\n{\n\
         animation4.interval,random,2\n\
         animation4.option,exclusive\n\
         animation4.pattern0,overlay,100,50,0,0\n\
         animation1.interval,random,2\n\
         animation1.pattern0,overlay,100,50,0,0\n\
         animation3.interval,random,2\n\
         animation3.pattern0,overlay,100,50,0,0\n\
         animation2.interval,random,2\n\
         animation2.option,exclusive,(1)\n\
         animation2.pattern0,overlay,100,50,0,0\n\
         }\n\
         surface1\n{\n\
         animation3.interval,random,2\n\
         animation3.pattern0,overlay,100,50,0,0\n\
         animation1.interval,random,2\n\
         animation1.pattern0,overlay,100,50,0,0\n\
         animation2.interval,random,2\n\
         animation2.pattern0,overlay,100,50,0,0\n\
         }\n",
    );
    let order = |surface: u32| -> Vec<u32> { table.lottery_order(surface).map(|a| a.id).collect() };

    assert_eq!(order(0), [2, 4, 1, 3]);
    assert_eq!(order(1), [1, 2, 3], "排他の無い面は ID の順のまま");
}

#[test]
fn exclusive_inside_a_part_is_logged_once_per_animation() {
    let (_, logs) = table_and_logs(
        "surface0\n{\n\
         element0,overlay,200,0,0\n\
         animation0.interval,random,2\n\
         animation0.option,exclusive\n\
         animation0.pattern0,overlay,200,50,0,0\n\
         }\n\
         surface200\n{\n\
         animation1.interval,random,2\n\
         animation1.option,exclusive,(2)\n\
         animation1.pattern0,overlay,201,50,0,0\n\
         animation2.interval,random,2\n\
         animation2.pattern0,overlay,201,50,0,0\n\
         }\n\
         surface201\n{\n}\n",
    );

    let part = "部品の中では exclusive を働かせない";
    assert_eq!(count(&logs, part), 1, "{logs:#?}");
    let line = warns(&logs)
        .into_iter()
        .find(|l| l.contains(part))
        .expect("warn の行");
    assert!(line.contains("surface_id=200"), "{line}");
    assert!(line.contains("animation_id=1"), "{line}");
    assert!(line.contains("surface200"), "見出し: {line}");
    assert!(
        line.contains("animation1.option,exclusive,(2)"),
        "原文: {line}"
    );
}
