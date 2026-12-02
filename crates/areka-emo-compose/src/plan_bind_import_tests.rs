//! 着せ替え（純 `bind`）の中の `import` の段と、その子が見えるかの答え。
//!
//! 段は子の欄が絵ならその絵、空なら子の経過 0 の絵を段の位置＋ X,Y に `overlay` で積み、ほかの段と
//! 書いた番号の順に重なる。見える子は、合成が手順を描く着せ替え（有効でその段にコマが無い）の子だけ。

use std::collections::BTreeSet;

use areka_emo_atlas::AtlasTable;

use super::import_tests::{FILM, RGB, at, build, op, ops_with, picture};
use crate::bind::BindSet;
use crate::bind_steps::BindStep::{Draw, Import, Insert};
use crate::draw_plan::Mix;
use crate::import::ImportKey;
use crate::log_capture::capture_logs;
use crate::pattern::PatternState;
use crate::plan_mix::NestWord;
use crate::plan_test_support::frame;
use crate::world::EmoWorld;

/// 面 0 の animation1 は書いた位置と番号の順が違う。欄 2 が空の行は段にならず、焼けていない行は
/// 段になるが子を持たない。animation2 は animation3 を差し込む。面 20 は部品、面 30 は見えない面。
const SHELL: &str = "\
surface0
{
element0,overlay,body.png,0,0
element1,overlay,20,10,10
animation1.interval,bind
animation1.pattern0,overlay,5,0,0,0
animation1.pattern2,import,rgb.apng,100,1,2
animation1.pattern1,import,film.apng,0,3,4
animation1.pattern3,import,,0,0,0
animation1.pattern4,import,missing.png,0,0,0
animation1.pattern5,overlay,5,0,9,9
animation2.interval,bind
animation2.pattern0,insert,3
animation3.interval,bind
animation3.pattern0,import,film.apng,0,7,7
animation4.interval,bind
animation4.pattern0,import,rgb.apng,0,5,5
}
surface20
{
element0,overlay,part.png,0,0
animation0.interval,bind
animation0.pattern0,import,film.apng,0,1,1
}
surface30
{
element0,overlay,part.png,0,0
animation0.interval,bind
animation0.pattern0,import,rgb.apng,0,0,0
}
surface5
{
element0,overlay,a.png,0,0
}
";

fn key(surface: u32, animation: u32, position: usize) -> ImportKey {
    ImportKey {
        surface,
        animation,
        position,
    }
}

fn fixture() -> (EmoWorld, AtlasTable) {
    build(SHELL)
}

fn visible(world: &EmoWorld, binds: &BindSet, pattern: &PatternState) -> Vec<ImportKey> {
    let table = world.nest_table();
    let mut parts = Vec::new();
    table.visible_parts(0, binds, pattern, &mut parts);
    let mut out = vec![key(9, 9, 9)];
    table.visible_imports(0, &parts, binds, pattern, &mut out);
    out
}

/// 欄 2 が空でない `import` の行は書いた位置の鍵と X,Y を持つ段になり、番号の順に並ぶ。
/// `import` を含まない着せ替えの手順は今と同じ。
#[test]
fn bind_steps_place_import_rows_by_written_position() {
    let (world, _) = fixture();
    let over = NestWord::Mix(Mix::SOURCE_OVER);
    assert_eq!(
        world.bind_steps(0, 1),
        [
            Draw {
                surface: 5,
                x: 0,
                y: 0,
                word: over
            },
            Import {
                key: key(0, 1, 2),
                x: 3,
                y: 4
            },
            Import {
                key: key(0, 1, 1),
                x: 1,
                y: 2
            },
            Import {
                key: key(0, 1, 4),
                x: 0,
                y: 0
            },
            Draw {
                surface: 5,
                x: 9,
                y: 9,
                word: over
            },
        ]
    );
    assert_eq!(world.bind_steps(0, 2), [Insert { target: 3 }]);
    assert_eq!(
        world.nest_table().parts(0).map(|p| p.bind_imports.clone()),
        Some(vec![key(0, 1, 1), key(0, 1, 2), key(0, 3, 0), key(0, 4, 0)]),
        "子を持たない行（焼けていない）は載らない"
    );
}

/// 見える子は一番上・見える部品・差し込まれた着せ替えの、有効でコマの無い着せ替えの子だけ。
#[test]
fn visible_imports_follow_enabled_bind_without_frame() {
    let (world, _) = fixture();
    let none = PatternState::default();
    assert_eq!(visible(&world, &BindSet::default(), &none), []);
    assert_eq!(
        visible(&world, &BindSet::from_ids([1]), &none),
        [key(0, 1, 1), key(0, 1, 2)]
    );
    // 差し込まれた着せ替え（3）と部品の面 20 の着せ替え（0）。見えない面 30 は返さない。
    assert_eq!(
        visible(&world, &BindSet::from_ids([0, 2, 3]), &none),
        [key(0, 3, 0), key(20, 0, 0)]
    );
    // 呼ばれてコマを持つ着せ替え: サーフェスを指すコマ（1）・取り込んだ絵のコマ（4）・部品の欄のコマ（面 20 の 0）。
    let mut held = PatternState::default();
    held.set(1, frame(5, 0, 0));
    held.set_import(4, at(0, 0, 0));
    held.set_part(20, 0, frame(5, 0, 0));
    assert_eq!(
        visible(&world, &BindSet::from_ids([0, 1, 2, 3, 4]), &held),
        [key(0, 3, 0)]
    );
}

/// 呼ばれた着せ替えの今のコマが取り込んだ絵なら、手順の描く先を見える部品に数えない。
#[test]
fn visible_parts_skip_bind_targets_of_a_bind_holding_an_imported_frame() {
    let (world, _) = fixture();
    let table = world.nest_table();
    let binds = BindSet::from_ids([1]);
    let mut parts = Vec::new();
    table.visible_parts(0, &binds, &PatternState::default(), &mut parts);
    assert_eq!(parts, [5, 20]);
    let mut held = PatternState::default();
    held.set_import(1, at(0, 0, 0));
    table.visible_parts(0, &binds, &held, &mut parts);
    assert_eq!(parts, [20]);
}

/// 子の欄が空なら子の経過 0: 冒頭の待ち 100 は描かず、冒頭の待ち 0 は待ちが 0 でない最初のコマ。
/// 部品の段の子は部品の位置に足す。
#[test]
fn empty_child_cell_draws_the_child_rest() {
    let (world, atlas) = fixture();
    let none = PatternState::default();
    assert_eq!(
        ops_with(&world, &atlas, 0, &BindSet::from_ids([1]), &none),
        vec![
            op("body.png", 0, 0),
            op("part.png", 10, 10),
            op("a.png", 0, 0),
            op("film.apng#1", 3, 4),
            op("a.png", 9, 9),
        ]
    );
    assert_eq!(
        ops_with(&world, &atlas, 0, &BindSet::from_ids([0]), &none),
        vec![
            op("body.png", 0, 0),
            op("part.png", 10, 10),
            op("film.apng#1", 11, 11),
        ]
    );
}

/// 子の欄の絵は段の位置＋ X,Y に置かれ、着せ替えのほかの段と書いた番号の順に重なる。
#[test]
fn child_cell_pictures_stack_in_pattern_order() {
    let (world, atlas) = fixture();
    let mut pattern = PatternState::default();
    pattern.set_import_child(key(0, 1, 1), picture(&atlas, RGB, 1));
    pattern.set_import_child(key(0, 1, 2), picture(&atlas, FILM, 0));
    assert_eq!(
        ops_with(&world, &atlas, 0, &BindSet::from_ids([1]), &pattern),
        vec![
            op("body.png", 0, 0),
            op("part.png", 10, 10),
            op("a.png", 0, 0),
            op("film.apng#0", 3, 4),
            op("rgb.apng#1", 1, 2),
            op("a.png", 9, 9),
        ]
    );
}

/// 子の欄の絵が子の絵の列に無いときは `debug!` を出して子の経過 0 を描く。
#[test]
fn foreign_child_picture_falls_back_to_rest_with_debug() {
    let (world, atlas) = fixture();
    let mut pattern = PatternState::default();
    pattern.set_import_child(key(0, 1, 2), picture(&atlas, RGB, 0));
    let mut got = Vec::new();
    let logs = capture_logs(|| {
        got = ops_with(&world, &atlas, 0, &BindSet::from_ids([1]), &pattern);
    });
    assert!(got.contains(&op("film.apng#1", 3, 4)), "{got:?}");
    assert!(
        logs.contains("level=DEBUG") && logs.contains("position=2"),
        "{logs}"
    );
}

/// 同じ検体で「描く段」と「見える子」が一致する。全部の子の欄に絵を置き、子ごとに違う位置に出るかで
/// 描いたかを見る。
#[test]
fn drawn_import_steps_match_visible_imports() {
    let (world, atlas) = fixture();
    let film0 = picture(&atlas, FILM, 0);
    let rgb0 = picture(&atlas, RGB, 0);
    // 子 → （絵の名前, 絵, 描かれる位置）。
    let expected = [
        (key(0, 1, 1), ("rgb.apng#0", rgb0, 1, 2)),
        (key(0, 1, 2), ("film.apng#0", film0, 3, 4)),
        (key(0, 3, 0), ("film.apng#0", film0, 7, 7)),
        (key(0, 4, 0), ("rgb.apng#0", rgb0, 5, 5)),
        (key(20, 0, 0), ("film.apng#0", film0, 11, 11)),
        (key(30, 0, 0), ("rgb.apng#0", rgb0, 0, 0)),
    ];
    // 4 の取り込んだ絵のコマは全透明（命令にならず、子の位置の判定に混ざらない）。
    let blank = picture(&atlas, FILM, 2);
    let holds: [fn(&mut PatternState, u32); 4] = [
        |_, _| {},
        |p, _| p.set(1, frame(5, 0, 0)),
        |p, blank| p.set_import(4, at(blank, 0, 0)),
        |p, _| p.set_part(20, 0, frame(5, 0, 0)),
    ];
    let bind_sets: [&[u32]; 5] = [&[], &[1], &[2, 3], &[3], &[0, 1, 2, 3, 4]];
    for ids in bind_sets {
        for hold in holds {
            let mut pattern = PatternState::default();
            for &(k, (_, picture, ..)) in &expected {
                pattern.set_import_child(k, picture);
            }
            hold(&mut pattern, blank);
            let binds = BindSet::from_ids(ids.iter().copied());
            let ops = ops_with(&world, &atlas, 0, &binds, &pattern);
            let drawn: BTreeSet<ImportKey> = expected
                .iter()
                .filter(|(_, (name, _, x, y))| ops.contains(&op(name, *x, *y)))
                .map(|&(k, _)| k)
                .collect();
            let seen: BTreeSet<ImportKey> = visible(&world, &binds, &pattern).into_iter().collect();
            assert_eq!(drawn, seen, "binds={ids:?} ops={ops:?}");
        }
    }
}
