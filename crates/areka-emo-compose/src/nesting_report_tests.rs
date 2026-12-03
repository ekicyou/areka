//! 無い番号と循環の報告。
//!
//! 無い番号: element定義が指した番号が面の表に無い、または範囲を超える数。
//! 循環: element定義の辺 (親, element, 子) について、子から element定義の辺とすべての pattern定義の辺
//! （欄 2 が animation の番号になる 7 語と、サーフェスの番号を無視する `move` は除く）をたどって親へ戻れるなら 1 件。
//! 並びは親の番号 → element定義の番号の昇順（同じ番号は書いた順）。

use areka_parsers::shell::parse;

use super::{NestIssue, NestReport};
use crate::log_capture::capture_logs;
use crate::plan_test_support::image_map;
use crate::world::EmoWorld;

const FIXTURE: &str = include_str!("../tests/fixtures/surface-nesting/surfaces.txt");

fn report_of(text: &str) -> Vec<NestIssue> {
    EmoWorld::build(&parse(text)).nest_report().issues
}

fn missing(surface: u32, element: u32, target: &str) -> NestIssue {
    NestIssue::MissingTarget {
        surface,
        element,
        target: target.to_string(),
    }
}

fn cycle(surface: u32, element: u32, target: u32) -> NestIssue {
    NestIssue::Cycle {
        surface,
        element,
        target,
    }
}

/// 無い番号・範囲を超える数が無い番号として、欄の原文のまま載る。画像の element定義は載らない。
#[test]
fn missing_number_and_out_of_range_are_missing_targets() {
    let issues = report_of(
        "surface0\n{\nelement0,overlay,body.png,0,0\nelement1,overlay,0100,0,0\n\
         element2,overlay,4294967296,0,0\nelement3,overlay,1,0,0\n}\n\
         surface1\n{\nelement0,overlay,eye.png,0,0\n}\n",
    );
    assert_eq!(
        issues,
        vec![missing(0, 1, "0100"), missing(0, 2, "4294967296")]
    );
}

/// 自分自身・2 つの相互・element定義と pattern定義が混ざった循環が、辺 1 本につき 1 件載る。
///
/// 5→5＝自分自身／6→7・7→6＝2 つの相互／8 →(element) 9 →(pattern) 8＝混ざった循環
/// （pattern定義の辺そのものは報告に載らない）。
#[test]
fn self_mutual_and_mixed_cycles_are_listed() {
    let issues = report_of(
        "surface5\n{\nelement0,overlay,5,0,0\n}\n\
         surface6\n{\nelement1,overlay,7,0,0\n}\n\
         surface7\n{\nelement2,overlay,6,0,0\n}\n\
         surface8\n{\nelement3,overlay,9,0,0\n}\n\
         surface9\n{\nelement0,overlay,eye.png,0,0\n\
         animation0.interval,random,2\nanimation0.pattern0,overlay,8,50,0,0\n}\n",
    );
    assert_eq!(
        issues,
        vec![
            cycle(5, 0, 5),
            cycle(6, 1, 7),
            cycle(7, 2, 6),
            cycle(8, 3, 9)
        ]
    );
}

/// 描画メソッドに依らず、すべての pattern定義の辺をたどる。欄 2 が animation の番号になる 7 語と `move` の辺と、
/// 負の番号は辺にしない。pattern定義だけの循環は報告に載らない（合成のたびの知らせは debug）。
#[test]
fn pattern_edges_skip_the_seven_animation_id_words_and_move() {
    let words = [
        "start",
        "stop",
        "alternativestart",
        "alternativestop",
        "parallelstart",
        "parallelstop",
        "insert",
        "move",
    ];
    for word in words {
        let text = format!(
            "surface0\n{{\nelement0,overlay,1,0,0\n}}\n\
             surface1\n{{\nanimation0.interval,random,2\nanimation0.pattern0,{word},0,50,0,0\n\
             animation0.pattern1,overlay,-1,50,0,0\n}}\n"
        );
        assert_eq!(report_of(&text), vec![], "{word} の欄 2 は辺にならない");
    }
    // 7 語と move の他は動かない描画メソッド（reduce）でも辺になる。
    let issues = report_of(
        "surface0\n{\nelement0,overlay,1,0,0\n}\n\
         surface1\n{\nanimation0.interval,random,2\nanimation0.pattern0,reduce,0,50,0,0\n}\n",
    );
    assert_eq!(issues, vec![cycle(0, 0, 1)]);
    // pattern定義だけの循環（2→3→2）は element定義の辺が無いので載らない。
    let issues = report_of(
        "surface2\n{\nanimation0.interval,random,2\nanimation0.pattern0,overlay,3,50,0,0\n}\n\
         surface3\n{\nanimation0.interval,random,2\nanimation0.pattern0,overlay,2,50,0,0\n}\n",
    );
    assert_eq!(issues, vec![]);
}

/// 同じ子を 2 つの経路から置いても循環にならない。同じ親の中で 2 度置いても同じ。
#[test]
fn same_child_by_two_paths_is_not_a_cycle() {
    let issues = report_of(
        "surface0\n{\nelement0,overlay,1,0,0\nelement1,overlay,2,0,0\nelement2,overlay,3,0,0\n\
         element3,overlay,3,9,9\n}\n\
         surface1\n{\nelement0,overlay,3,0,0\n}\n\
         surface2\n{\nelement0,overlay,3,0,0\nanimation0.interval,random,2\n\
         animation0.pattern0,overlay,1,50,0,0\n}\n\
         surface3\n{\nelement0,overlay,eye.png,0,0\n}\n",
    );
    assert_eq!(issues, vec![]);
}

/// ファイル名の慣習だけで建つ子は無い番号にならない。画像の対応が無ければ無い番号。
#[test]
fn filename_convention_child_is_not_missing() {
    let text = "surface0\n{\nelement0,overlay,body.png,0,0\nelement1,overlay,11,0,0\n}\n";
    let images = image_map(&[(11, "surface11.png")]);
    let with_image = EmoWorld::build_with_images(&parse(text), &images);
    assert_eq!(with_image.nest_report(), NestReport::default());
    assert_eq!(report_of(text), vec![missing(0, 1, "11")]);
}

/// 同じ番号の element定義が複数あるときは書いた順。親の番号 → element定義の番号の昇順で並ぶ。
#[test]
fn order_is_parent_then_element_then_source_order() {
    let issues = report_of(
        "surface9\n{\nelement4,overlay,77,0,0\nelement1,overlay,9,0,0\n}\n\
         surface3\n{\nelement2,overlay,88,0,0\nelement2,overlay,3,0,0\nelement2,overlay,66,0,0\n}\n",
    );
    assert_eq!(
        issues,
        vec![
            missing(3, 2, "88"),
            cycle(3, 2, 3),
            missing(3, 2, "66"),
            cycle(9, 1, 9),
            missing(9, 4, "77"),
        ]
    );
}

/// 検体: 仕込んだ誤り（無い番号 2・循環の辺 3）が 1 件につき 1 件ずつ決まった順で並び、他は 0 件。
/// 報告を作る間は記録を 1 行も出さない（記録は入口の役目）。
#[test]
fn fixture_yields_exactly_the_planted_issues() {
    let images = image_map(&[(2, "surface2.png"), (11, "surface11.png")]);
    let world = EmoWorld::build_with_images(&parse(FIXTURE), &images);
    let mut report = NestReport::default();
    let logs = capture_logs(|| report = world.nest_report());
    assert_eq!(
        report.issues,
        vec![
            missing(50, 1, "9999"),
            missing(50, 2, "4294967296"),
            cycle(60, 1, 60),
            cycle(61, 1, 62),
            cycle(62, 1, 61),
        ]
    );
    assert!(logs.is_empty(), "報告は記録を出さない: {logs}");
}

/// 面と辺の数の和が [`crate::budget::VISIT_BUDGET`] を超える表でも、循環を報告する。輪（element定義で
/// 70000 → 70001・pattern定義で 70001 → 70000）は番号の最後に置く（表 1 つに予算を掛けると先の面で尽きる並び）。
#[test]
fn cycle_is_reported_in_a_table_larger_than_the_visit_budget() {
    const FILLER: u32 = 1 << 16;
    // 面だけで予算に届き、輪の面と辺の 4 を足して超える。
    assert!(FILLER as usize >= crate::budget::VISIT_BUDGET);
    let mut text = String::from("charset,UTF-8\n");
    for i in 0..FILLER {
        text.push_str(&format!("surface{i}\n{{\ncollision0,0,0,1,1,A\n}}\n"));
    }
    text.push_str(
        "surface70000\n{\nelement0,overlay,70001,0,0\n}\nsurface70001\n{\nanimation0.interval,never\nanimation0.pattern0,overlay,70000,0,0,0\n}\n",
    );
    let world = EmoWorld::build(&parse(&text));
    let mut report = NestReport::default();
    let mut issues = Vec::new();
    let logs = capture_logs(|| {
        report = world.nest_report();
        issues = crate::plan_issues::shape_issues(&world);
    });
    assert_eq!(report.issues, vec![cycle(70000, 0, 70001)]);
    assert_eq!(
        issues,
        vec![crate::plan_issues::ShapeIssue::Cycle {
            surface: 70001,
            animation: 0,
            pattern: 0,
            target: 70000
        }]
    );
    assert!(logs.is_empty(), "{logs}");
}

/// 出る辺が多い面を経ても、循環を取りこぼさない（1 → 3 → 1 で面 1 は辺 9 本）。
#[test]
fn wide_surface_on_the_cycle_is_still_reported() {
    let mut text = String::from("surface1\n{\nelement0,overlay,3,0,0\n");
    for i in 1..9 {
        text.push_str(&format!("element{i},overlay,99,0,0\n"));
    }
    text.push_str("}\nsurface3\n{\nelement0,overlay,1,0,0\n}\n");
    let world = EmoWorld::build(&parse(&text));
    let cycles: Vec<_> = world
        .nest_report()
        .issues
        .into_iter()
        .filter(|i| matches!(i, NestIssue::Cycle { .. }))
        .collect();
    assert_eq!(cycles, vec![cycle(1, 0, 3), cycle(3, 0, 1)]);
}

/// 循環の判定の手間は面と辺の数に比例する。面 0 が面 1 を 1,000 行で置き、面 1 … 200 が鎖になる
/// （循環は無い）。報告 1 つで開く面は 201、なめる辺は 1,000 ＋ 199（組ごとにたどり直さない）。
#[test]
fn cycle_check_work_is_linear_in_surfaces_and_edges() {
    let mut text = String::from("charset,UTF-8\nsurface0\n{\n");
    for i in 0..1_000 {
        text.push_str(&format!("element{i},overlay,1,0,0\n"));
    }
    text.push_str("}\n");
    for i in 1..200 {
        text.push_str(&format!(
            "surface{i}\n{{\nelement0,overlay,{},0,0\n}}\n",
            i + 1
        ));
    }
    text.push_str("surface200\n{\ncollision0,0,0,1,1,A\n}\n");
    let world = EmoWorld::build(&parse(&text));
    super::scc::WORK.with(|w| w.set((0, 0)));
    assert!(world.nest_report().issues.is_empty());
    assert_eq!(super::scc::WORK.with(|w| w.get()), (201, 1_199));
}
