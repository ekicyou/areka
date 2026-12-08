//! 辺の種類ごとの答え・一番上へ戻る辺を渡さない・辺だけで組んだ見える部品が既存の檻の答えと同じ。

use areka_parsers::shell::parse;

use super::NestEdge;
use crate::bind::BindSet;
use crate::nesting::NestTable;
use crate::nesting::visible_tests::cases;
use crate::pattern::PatternState;
use crate::plan_test_support::{frame, visible_parts_of};
use crate::world::EmoWorld;

fn table_of(text: &str) -> NestTable {
    EmoWorld::build(&parse(text)).nest_table()
}

fn edges(
    table: &NestTable,
    surface: u32,
    top: u32,
    binds: &BindSet,
    pattern: &PatternState,
) -> Vec<(u32, NestEdge)> {
    let mut got = Vec::new();
    table.edges_from(surface, top, binds, pattern, |t, e| got.push((t, e)));
    got
}

/// 0 は ① で 5・② で 6（着せ替え 9）・②' で 7（`always` 2）・③ の欄を持つ。5 は ① で 0（一番上）へ戻り、
/// `bind+random` 4（先 8）を持つ。
const SHELL: &str = "\
surface0
{
element0,overlay,body.png,0,0
element1,overlay,5,0,0
animation9.interval,bind
animation9.pattern0,overlay,6,0,0,0
animation2.interval,always
animation2.pattern0,overlay,7,0,0,0
animation2.pattern1,overlay,8,100,0,0
animation3.interval,random,2
animation3.pattern0,overlay,8,50,0,0
}
surface5
{
element0,overlay,part.png,0,0
element1,overlay,0,0,0
animation4.interval,bind+random,2
animation4.pattern0,overlay,8,50,0,0
}
surface6
{
element0,overlay,a.png,0,0
}
surface7
{
element0,overlay,b.png,0,0
}
surface8
{
element0,overlay,c.png,0,0
}
";

#[test]
fn each_edge_kind_comes_in_order_element_bind_always_rest_frame() {
    let table = table_of(SHELL);
    let mut pattern = PatternState::default();
    pattern.set(3, frame(8, 0, 0));
    assert_eq!(
        edges(&table, 0, 0, &BindSet::from_ids([9]), &pattern),
        vec![
            (5, NestEdge::Element),
            (6, NestEdge::Bind { animation: 9 }),
            (7, NestEdge::AlwaysRest { animation: 2 }),
            (8, NestEdge::Frame { animation: 3 }),
        ]
    );
}

#[test]
fn frames_replace_bind_and_always_rest_edges() {
    let table = table_of(SHELL);
    let mut pattern = PatternState::default();
    pattern.set(9, frame(8, 0, 0));
    pattern.set(2, frame(6, 0, 0));
    assert_eq!(
        edges(&table, 0, 0, &BindSet::from_ids([9]), &pattern),
        vec![
            (5, NestEdge::Element),
            (6, NestEdge::Frame { animation: 2 }),
            (8, NestEdge::Frame { animation: 9 }),
        ]
    );
    let mut blank = PatternState::default();
    blank.set_blank(2);
    assert_eq!(
        edges(&table, 0, 0, &BindSet::default(), &blank),
        vec![(5, NestEdge::Element)],
        "無効な着せ替え・消えている always は渡さない"
    );
}

#[test]
fn part_reads_its_own_cells_and_gates_bind_random() {
    let table = table_of(SHELL);
    let mut pattern = PatternState::default();
    pattern.set_part(5, 4, frame(8, 0, 0));
    pattern.set(4, frame(6, 0, 0));
    assert!(
        edges(&table, 5, 0, &BindSet::default(), &pattern).is_empty(),
        "無効な bind+random のコマ・一番上の欄は部品の辺にならない"
    );
    assert_eq!(
        edges(&table, 5, 0, &BindSet::from_ids([4]), &pattern),
        vec![(8, NestEdge::Frame { animation: 4 })]
    );
}

#[test]
fn edges_back_to_top_are_not_passed() {
    let table = table_of(SHELL);
    let mut pattern = PatternState::default();
    pattern.set_part(5, 1, frame(0, 0, 0));
    assert!(edges(&table, 5, 0, &BindSet::default(), &pattern).is_empty());
    // 一番上が 5 なら、0 の ① は 5 へ戻るので渡さない。
    assert_eq!(
        edges(&table, 0, 5, &BindSet::default(), &PatternState::default()),
        vec![(7, NestEdge::AlwaysRest { animation: 2 })]
    );
}

/// 辺と訪れた印だけで組んだ見える部品が、既存の檻の 3 つの検体で `visible_parts` と同じ。
#[test]
fn parts_built_from_edges_alone_match_visible_parts() {
    for case in cases() {
        for binds in &case.binds {
            for pattern in &case.patterns {
                for top in case.ids() {
                    let mut seen = Vec::new();
                    let mut next = 0;
                    let mut surface = top;
                    loop {
                        case.table.edges_from(surface, top, binds, pattern, |t, _| {
                            if !seen.contains(&t) {
                                seen.push(t);
                            }
                        });
                        let Some(&s) = seen.get(next) else { break };
                        next += 1;
                        surface = s;
                    }
                    seen.sort_unstable();
                    assert_eq!(
                        seen,
                        visible_parts_of(&case.table, top, binds, pattern),
                        "{}: 一番上 {top}",
                        case.name
                    );
                }
            }
        }
    }
}

fn always_rest_edges(wait: &str) -> Vec<(u32, NestEdge)> {
    let table = table_of(&format!(
        "surface0\n{{\nanimation2.interval,always\nanimation2.pattern0,overlay,7,{wait},0,0\n}}\nsurface7\n{{\nelement0,overlay,b.png,0,0\n}}\n"
    ));
    edges(&table, 0, 0, &BindSet::default(), &PatternState::default())
}

#[test]
fn always_rest_is_judged_by_the_range_minimum() {
    let rest = vec![(7, NestEdge::AlwaysRest { animation: 2 })];
    assert_eq!(always_rest_edges("0-100"), rest);
    assert_eq!(always_rest_edges("100-0"), rest);
    assert_eq!(always_rest_edges("0"), rest);
    assert_eq!(always_rest_edges("10-100"), vec![]);
    assert_eq!(always_rest_edges("100"), vec![]);
}
