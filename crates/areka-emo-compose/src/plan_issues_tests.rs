//! 形の誤りを集める関数 [`shape_issues`] と、面を組むたびの知らせが warn にならないことの試験。

use std::path::Path;

use areka_emo_atlas::AtlasTable;
use areka_parsers::shell::{ShellIssue, parse, parse_all};

use super::{ShapeIssue, shape_issues};
use crate::Composer;
use crate::bind::BindSet;
use crate::log_capture::capture_logs;
use crate::method::ComposeMethod;
use crate::pattern::{PatternFrame, PatternState};
use crate::plan_test_support::{bake_atlas_sized, bound_world, frame};
use crate::world::EmoWorld;

/// 循環（面 10 の bind が自分を指す）・描かないメソッド（面 0 の `replace` が面 20 を指す）を 1 つずつ
/// 持つ。`move`・`start`・負の番号の `replace` は誤りでない。
const TEXT: &str = "charset,UTF-8\r\n\
    surface0\r\n{\r\nelement0,overlay,base.png,0,0\r\n\
    animation0.interval,bind\r\nanimation0.pattern0,overlay,10,0,0,0\r\n\
    animation1.interval,bind\r\nanimation1.pattern0,auto,20,0,0,0\r\n\
    animation2.interval,sometimes\r\nanimation2.pattern0,move,0,0,5,5\r\nanimation2.pattern1,start,0,0,0,0\r\nanimation2.pattern2,auto,-1,0,0,0\r\n}\r\n\
    surface10\r\n{\r\nelement0,overlay,part.png,0,0\r\n\
    animation0.interval,bind\r\nanimation0.pattern0,overlay,10,0,1,1\r\n}\r\n\
    surface20\r\n{\r\nelement0,overlay,part.png,0,0\r\n}\r\n";

/// 循環と描かないメソッドの pattern がそれぞれ 1 件ずつ、面の番号の昇順で返る。記録は出さない。
#[test]
fn collects_cycle_and_undrawn_pattern_once_each() {
    let world = EmoWorld::build(&parse(TEXT));
    let mut issues = Vec::new();
    let logs = capture_logs(|| issues = shape_issues(&world));
    assert_eq!(
        issues,
        vec![
            ShapeIssue::UndrawnPattern {
                surface: 0,
                animation: 1,
                pattern: 0,
                method: "auto".to_string(),
            },
            ShapeIssue::Cycle {
                surface: 10,
                animation: 0,
                pattern: 0,
                target: 10,
            },
        ]
    );
    assert!(logs.trim().is_empty(), "集める関数は記録を出さない: {logs}");
}

/// 1 つの pattern が循環と描かないメソッドの両方に当たる（面 10 の `replace` が自分を指す）と、`Cycle`
/// が先。
#[test]
fn cycle_comes_before_undrawn_for_the_same_pattern() {
    let world = EmoWorld::build(&parse(
        "charset,UTF-8\r\nsurface10\r\n{\r\nelement0,overlay,part.png,0,0\r\n\
         animation0.interval,bind\r\nanimation0.pattern0,auto,10,0,0,0\r\n}\r\n",
    ));
    assert_eq!(
        shape_issues(&world),
        vec![
            ShapeIssue::Cycle {
                surface: 10,
                animation: 0,
                pattern: 0,
                target: 10,
            },
            ShapeIssue::UndrawnPattern {
                surface: 10,
                animation: 0,
                pattern: 0,
                method: "auto".to_string(),
            },
        ]
    );
}

/// 誤りの無いシェルは空。
#[test]
fn clean_shell_has_no_issues() {
    let world = EmoWorld::build(&parse(
        "charset,UTF-8\r\nsurface0\r\n{\r\nelement0,overlay,base.png,0,0\r\n\
         animation0.interval,bind\r\nanimation0.pattern0,overlay,20,0,0,0\r\n}\r\n\
         surface20\r\n{\r\nelement0,overlay,part.png,0,0\r\n}\r\n",
    ));
    assert_eq!(shape_issues(&world), Vec::new());
}

/// 文面を面の表にし、アトラスを当てて返す。
fn world_of(text: &str) -> (EmoWorld, AtlasTable) {
    let white = Some((255, 255, 255));
    let atlas = bake_atlas_sized(
        Path::new("shell/master"),
        &[("base.png", (2, 2), white), ("part.png", (2, 2), white)],
    );
    (bound_world(&parse(text), &[], &atlas), atlas)
}

/// 同じ面を何度組んでも、形の誤り（入れ子の循環・描かないメソッドの pattern0 とコマ）の知らせは
/// warn にならず debug に留まり、絵は 3 回とも同じ（決定性）。
#[test]
fn composing_repeatedly_adds_no_warn() {
    let (world, atlas) = world_of(TEXT);
    let binds = BindSet::from_ids([0, 1]);
    let mut pattern = PatternState::default();
    pattern.set(
        2,
        PatternFrame {
            method: ComposeMethod::Auto,
            ..frame(20, 0, 0)
        },
    );
    let mut composer = Composer::new();
    let mut shots = Vec::new();
    let logs = capture_logs(|| {
        for _ in 0..3 {
            for id in [0, 10] {
                shots.push(
                    composer
                        .plan(&world, &atlas, id, &binds, &pattern)
                        .expect("組める"),
                );
            }
        }
    });
    assert!(
        !logs.contains("level=WARN"),
        "計画は warn を出さない: {logs}"
    );
    for kind in ["循環", "描けない語の現在コマ"] {
        assert!(
            logs.lines()
                .any(|l| l.contains("level=DEBUG") && l.contains(kind)),
            "{kind} は debug に残る: {logs}"
        );
    }
    assert_eq!(shots[0..2], shots[2..4], "3 回とも同じ計画（決定性）");
    assert_eq!(shots[0..2], shots[4..6], "3 回とも同じ計画（決定性）");
}

/// 面 0 が面 1 を置き（element定義と pattern定義）、面 1 の `move` が面 0 を指しても循環でない。
/// `move` はサーフェスの番号を無視する（ukadoc）ので辺にならず、形の誤りと入れ子の報告が同じに判じる。
#[test]
fn move_back_to_parent_is_not_a_cycle() {
    let world = EmoWorld::build(&parse(
        "charset,UTF-8\r\nsurface0\r\n{\r\nelement0,overlay,base.png,0,0\r\nelement1,overlay,1,0,0\r\n\
         animation0.interval,bind\r\nanimation0.pattern0,overlay,1,0,0,0\r\n}\r\n\
         surface1\r\n{\r\nelement0,overlay,part.png,0,0\r\n\
         animation0.interval,sometimes\r\nanimation0.pattern0,move,0,0,5,5\r\n}\r\n",
    ));
    assert_eq!(shape_issues(&world), Vec::new());
    assert_eq!(world.nest_report().issues, Vec::new());
}

/// 知らない `animation-sort`（シェル全体に 1 つの欄）を持つ、面 2 つのシェル。
const UNKNOWN_SORT: &str = "charset,UTF-8\r\nanimation-sort,sideways\r\n\
    surface0\r\n{\r\nelement0,overlay,base.png,0,0\r\n\
    animation0.interval,bind\r\nanimation0.pattern0,overlay,20,0,0,0\r\n}\r\n\
    surface20\r\n{\r\nelement0,overlay,part.png,0,0\r\n}\r\n";

/// 知らない `animation-sort` は読みの崩れとして 1 件だけ返り、面の表の形の誤りには入らない。
#[test]
fn unknown_animation_sort_is_an_issue_of_the_text_and_not_of_the_shape() {
    let text = parse_all(UNKNOWN_SORT);
    let unknown = ShellIssue::UnknownAnimationSort {
        value: "sideways".to_string(),
    };
    assert_eq!(text.issues.iter().filter(|i| **i == unknown).count(), 1);
    assert_eq!(shape_issues(&EmoWorld::build(&text.shell)), vec![]);
}

/// 知らない `animation-sort` の面を何度組んでも warn は出ず、知らせは debug に留まり、絵は毎回同じ。
#[test]
fn composing_unknown_sort_repeatedly_adds_no_warn() {
    let (world, atlas) = world_of(UNKNOWN_SORT);
    let binds = BindSet::from_ids([0]);
    let pattern = PatternState::default();
    let mut composer = Composer::new();
    let mut shots = Vec::new();
    let logs = capture_logs(|| {
        for _ in 0..3 {
            shots.push(
                composer
                    .plan(&world, &atlas, 0, &binds, &pattern)
                    .expect("組める"),
            );
        }
    });
    assert!(
        !logs.contains("level=WARN"),
        "計画は warn を出さない: {logs}"
    );
    assert!(
        logs.lines()
            .any(|l| l.contains("level=DEBUG") && l.contains("未知の animation-sort")),
        "知らない sort は debug に残る: {logs}"
    );
    assert_eq!(shots[0], shots[1], "計画は毎回同じ");
    assert_eq!(shots[0], shots[2], "計画は毎回同じ");
}

/// 先の無い（負の番号の）pattern は、未知の語なら描かない pattern に数え、知っている語なら数えない。
#[test]
fn unknown_word_without_a_target_is_undrawn_but_known_word_is_not() {
    let issues = |method: &str| {
        let text = format!(
            "surface0\n{{\nelement0,overlay,base.png,0,0\n\
             animation0.interval,sometimes\nanimation0.pattern0,{method},-1,0,0,0\n}}\n"
        );
        shape_issues(&EmoWorld::build(&parse(&text)))
    };
    assert_eq!(
        issues("foo"),
        vec![ShapeIssue::UndrawnPattern {
            surface: 0,
            animation: 0,
            pattern: 0,
            method: "foo".to_string(),
        }]
    );
    assert_eq!(issues("auto"), vec![]);
}

/// 描ける語（重ね方の語・`base`・ブレンドと重ね方の正規の名と別名）の pattern定義は数えない。
#[test]
fn drawable_pattern_words_are_not_issues() {
    for method in [
        "overlay",
        "overlay-fast",
        "overlayfast",
        "interpolate",
        "replace",
        "asis",
        "reduce",
        "base",
        "blend-multiply",
        "d2d-multiply",
        "d2d-xor",
        "d2d-screen-source-atop",
    ] {
        let world = EmoWorld::build(&parse(&format!(
            "surface0\n{{\nelement0,overlay,base.png,0,0\n\
             animation0.interval,sometimes\nanimation0.pattern0,{method},20,0,0,0\n}}\n\
             surface20\n{{\nelement0,overlay,part.png,0,0\n}}\n"
        )));
        assert_eq!(shape_issues(&world), vec![], "{method}");
    }
}

/// `blend-*` の部品を持つ面を何度組んでも warn は出ず、知らせは debug に留まる。
#[test]
fn composing_blend_element_repeatedly_adds_no_warn() {
    let (world, atlas) = world_of(
        "charset,UTF-8\r\nsurface0\r\n{\r\nelement0,overlay,base.png,0,0\r\n\
         element1,blend-add-glow,part.png,0,0\r\n}\r\n",
    );
    let binds = BindSet::from_ids([0]);
    let pattern = PatternState::default();
    let mut composer = Composer::new();
    let logs = capture_logs(|| {
        for _ in 0..3 {
            composer
                .plan(&world, &atlas, 0, &binds, &pattern)
                .expect("組める");
        }
    });
    assert!(
        !logs.contains("level=WARN"),
        "計画は warn を出さない: {logs}"
    );
    assert!(
        logs.lines().any(|l| l.contains("level=DEBUG")),
        "描かない部品は debug に残る: {logs}"
    );
}

/// 描ける語（ブレンド・`-source-atop` の組・重ね方の正規の名）の部品を持つ面を何度組んでも warn は出ず、
/// どの部品も計画に入る。
#[test]
fn composing_drawable_word_elements_repeatedly_adds_no_warn() {
    let (world, atlas) = world_of(
        "charset,UTF-8\r\nsurface0\r\n{\r\nelement0,overlay,base.png,0,0\r\n\
         element1,blend-multiply,part.png,0,0\r\nelement2,d2d-screen-source-atop,part.png,0,0\r\n\
         element3,d2d-xor,part.png,0,0\r\n}\r\n",
    );
    let binds = BindSet::from_ids([0]);
    let pattern = PatternState::default();
    let mut composer = Composer::new();
    let mut plans = Vec::new();
    let logs = capture_logs(|| {
        for _ in 0..3 {
            plans.push(
                composer
                    .plan(&world, &atlas, 0, &binds, &pattern)
                    .expect("組める"),
            );
        }
    });
    assert!(
        !logs.contains("level=WARN"),
        "計画は warn を出さない: {logs}"
    );
    assert_eq!(shape_issues(&world), vec![]);
    for plan in &plans {
        assert_eq!(plan.items.len(), 4, "4 つの部品が計画に入る: {plan:?}");
    }
}

/// `import` の行は欄 2 がファイル名でも、描かない pattern にも循環にも数えない。
#[test]
fn import_rows_are_not_issues() {
    let text = "surface0\n{\nelement0,overlay,base.png,0,0\n\
         animation0.interval,always\nanimation0.pattern0,import,anim.png,100,10,20\n\
         animation1.interval,bind\nanimation1.pattern0,Import,anim.png,0,0,0\n}\n";
    assert_eq!(shape_issues(&EmoWorld::build(&parse(text))), vec![]);
}
