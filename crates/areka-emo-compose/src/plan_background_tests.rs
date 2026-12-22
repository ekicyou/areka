//! `background` を付けた animation の絵を段の背面の塊に描く計画の並びの檻。

use std::path::Path;

use areka_emo_atlas::{AtlasTable, SetId};
use areka_parsers::shell::{SortOrder, parse};

use crate::bind::BindSet;
use crate::draw_plan::{Mix, PlanItem};
use crate::method::CompositeRule;
use crate::normalized::Transform;
use crate::pattern::PatternState;
use crate::plan::{PlanScratch, derive_ops};
use crate::plan_base::tests::base_frame;
use crate::plan_mix::{Mark, NestWord};
use crate::plan_test_support::{
    bake_atlas, bound_world, frame, id_to_path, named_ops, op_images, ops_and_extent, plan_images,
    plan_of,
};
use crate::world::EmoWorld;

const RELS: &[&str] = &["a.png", "b.png", "c.png", "d.png", "e.png"];

/// 面 1・2・3 は c・d・e を 1 枚ずつ置く部品。面 0 は背面の 10・12 と前面の 11 を持つ。
const SHELL: &str = "charset,UTF-8\n\
    surface0\n{\n\
    element0,overlay,a.png,0,0\n\
    element1,overlay,b.png,5,6\n\
    animation10.interval,random,2\n\
    animation10.option,background\n\
    animation10.pattern0,overlay,1,100,0,0\n\
    animation11.interval,random,2\n\
    animation11.pattern0,overlay,2,100,1,1\n\
    animation12.interval,random,2\n\
    animation12.option,background\n\
    animation12.pattern0,overlay,2,100,0,0\n\
    }\n\
    surface1\n{\nelement0,overlay,c.png,0,0\n}\n\
    surface2\n{\nelement0,overlay,d.png,0,0\n}\n\
    surface3\n{\nelement0,overlay,e.png,0,0\n}\n\
    surface5\n{\n\
    element0,overlayfast,a.png,0,0\n\
    element1,overlayfast,b.png,1,0\n\
    animation10.interval,random,2\n\
    animation10.option,background\n\
    animation10.pattern0,overlay,1,100,0,0\n\
    }\n\
    surface7\n{\n\
    element0,overlay,a.png,0,0\n\
    animation20.interval,bind\n\
    animation20.option,background\n\
    animation20.pattern0,overlay,1,0,0,0\n\
    animation30.interval,always\n\
    animation30.option,background\n\
    animation30.pattern0,overlay,2,0,0,0\n\
    animation40.interval,hover,頭\n\
    animation40.option,background\n\
    animation40.pattern0,overlay,3,0,0,0\n\
    }\n\
    surface8\n{\n\
    element0,overlay,a.png,0,0\n\
    element1,overlay,9,3,4\n\
    }\n\
    surface9\n{\n\
    element0,overlay,b.png,0,0\n\
    animation50.interval,always\n\
    animation50.option,background\n\
    animation50.pattern0,overlay,1,0,0,0\n\
    }\n\
    surface10\n{\n\
    element0,overlay,a.png,0,0\n\
    animation60.interval,bind\n\
    animation60.option,background\n\
    animation60.pattern0,insert,61\n\
    animation61.interval,bind\n\
    animation61.pattern0,overlay,2,0,0,0\n\
    animation62.interval,bind\n\
    animation62.pattern0,insert,63\n\
    animation63.interval,bind\n\
    animation63.option,background\n\
    animation63.pattern0,overlay,3,0,0,0\n\
    }\n\
    surface11\n{\n\
    element0,overlay,a.png,0,0\n\
    animation70.interval,random,2\n\
    animation70.option,background\n\
    animation70.pattern0,base,1,100,0,0\n\
    animation71.interval,random,2\n\
    animation71.option,background\n\
    animation71.pattern0,overlay,2,100,0,0\n\
    animation72.interval,random,2\n\
    animation72.pattern0,base,3,100,0,0\n\
    }\n";

fn world_of(text: &str, sort: Option<SortOrder>) -> (EmoWorld, AtlasTable) {
    let atlas = bake_atlas(Path::new("shell/master"), RELS);
    let mut shell = parse(text);
    shell.animation_sort = sort;
    (bound_world(&shell, &[], &atlas), atlas)
}

pub(crate) fn world() -> (EmoWorld, AtlasTable) {
    world_of(SHELL, None)
}

/// 面 `top` の計画の絵の項を (絵, X, Y) で返す。まとめの無い計画で、命令の列と同じ順・位置であることも確かめる。
fn planned(
    world: &EmoWorld,
    atlas: &AtlasTable,
    top: u32,
    binds: &BindSet,
    pattern: &PatternState,
) -> Vec<(&'static str, i64, i64)> {
    let (ops, _) = ops_and_extent(world, atlas, top, binds, pattern);
    let plan = plan_of(world, atlas, top, binds, pattern).expect("計画を組める");
    assert_eq!(plan_images(&plan), op_images(&ops), "計画と命令の列が同じ");
    named_ops(&ops, &id_to_path(atlas, RELS))
}

fn image(atlas: &AtlasTable, rel: &str, x: i64, y: i64, mix: Mix) -> PlanItem {
    PlanItem::Image {
        fit: None,
        opacity: 1.0,
        element: atlas.resolve(SetId(0), rel).expect(rel),
        transform: Transform::translate(x, y),
        mix,
        range: None,
    }
}

/// 背面のコマはベースサーフェスの element より前に、前面のコマはその後に描く。
#[test]
fn a_back_frame_is_drawn_before_the_base_surface_elements() {
    let (world, atlas) = world();
    let mut pattern = PatternState::default();
    pattern.set(10, frame(1, 0, 0));
    pattern.set(11, frame(2, 1, 1));
    let got = planned(&world, &atlas, 0, &BindSet::default(), &pattern);
    assert_eq!(
        got,
        [
            ("c.png", 0, 0),
            ("a.png", 0, 0),
            ("b.png", 5, 6),
            ("d.png", 1, 1)
        ]
    );
}

/// 背面の 2 つの前後は `animation-sort` に従う（`descend` は ID の昇順・`ascend` は降順に描く）。
#[test]
fn two_back_animations_follow_the_animation_sort() {
    let mut pattern = PatternState::default();
    pattern.set(10, frame(1, 0, 0));
    pattern.set(12, frame(2, 0, 0));
    let (world, atlas) = world_of(SHELL, Some(SortOrder::Descend));
    let descend = planned(&world, &atlas, 0, &BindSet::default(), &pattern);
    assert_eq!(
        descend,
        [
            ("c.png", 0, 0),
            ("d.png", 0, 0),
            ("a.png", 0, 0),
            ("b.png", 5, 6)
        ]
    );
    let (world, atlas) = world_of(SHELL, Some(SortOrder::Ascend));
    let ascend = planned(&world, &atlas, 0, &BindSet::default(), &pattern);
    assert_eq!(
        ascend,
        [
            ("d.png", 0, 0),
            ("c.png", 0, 0),
            ("a.png", 0, 0),
            ("b.png", 5, 6)
        ]
    );
}

/// 最初の element が `overlayfast` なら前面の層は `SourceOver` のまとめになり、中の最初の項が
/// `SourceOver` に読み替わる。背面のコマが無いときは今と同じ計画になる。
#[test]
fn an_overlayfast_first_element_groups_the_front_layer() {
    let (world, atlas) = world();
    let atop = Mix::Composite(CompositeRule::SourceAtop);
    let mut pattern = PatternState::default();
    pattern.set(10, frame(1, 0, 0));
    let plan = plan_of(&world, &atlas, 5, &BindSet::default(), &pattern).expect("計画を組める");
    assert_eq!(
        plan.items,
        [
            image(&atlas, "c.png", 0, 0, Mix::SOURCE_OVER),
            PlanItem::GroupBegin {
                crop: None,
                fit: None,
                opacity: 1.0,
                transform: Transform::translate(0, 0),
                mix: Mix::SOURCE_OVER,
                range: None,
            },
            image(&atlas, "a.png", 0, 0, Mix::SOURCE_OVER),
            image(&atlas, "b.png", 1, 0, atop),
            PlanItem::GroupEnd,
        ]
    );
    let none = PatternState::default();
    let plan = plan_of(&world, &atlas, 5, &BindSet::default(), &none).expect("計画を組める");
    assert_eq!(
        plan.items,
        [
            image(&atlas, "a.png", 0, 0, Mix::SOURCE_OVER),
            image(&atlas, "b.png", 1, 0, atop),
        ]
    );
}

/// `background` の無い面と、背面の塊に描くものが無い面の計画は、今の計画と項ごとに同じ。
#[test]
fn a_surface_without_back_frames_plans_as_before() {
    let plain = SHELL.replace("option,background", "option,shared-index");
    let (plain_world, plain_atlas) = world_of(&plain, None);
    let (world, atlas) = world();
    let binds = BindSet::default();
    let mut pattern = PatternState::default();
    pattern.set(10, frame(1, 0, 0));
    pattern.set(11, frame(2, 1, 1));
    assert_eq!(
        planned(&plain_world, &plain_atlas, 0, &binds, &pattern),
        [
            ("a.png", 0, 0),
            ("b.png", 5, 6),
            ("c.png", 0, 0),
            ("d.png", 1, 1)
        ]
    );
    pattern.remove(10);
    for top in [0, 5] {
        let plain_plan = plan_of(&plain_world, &plain_atlas, top, &binds, &pattern);
        let plan = plan_of(&world, &atlas, top, &binds, &pattern);
        assert_eq!(
            plain_plan.expect("組める"),
            plan.expect("組める"),
            "面 {top}"
        );
    }
}

/// 着せ替え・`always`・`hover`・抽選のコマ（[`a_back_frame_is_drawn_before_the_base_surface_elements`]）の
/// どれでも、`background` があれば背面に描く。
#[test]
fn every_interval_kind_draws_in_the_back() {
    let (world, atlas) = world();
    let mut pattern = PatternState::default();
    pattern.set(40, frame(3, 0, 0));
    let got = planned(&world, &atlas, 7, &BindSet::from_ids([20]), &pattern);
    assert_eq!(
        got,
        [
            ("c.png", 0, 0),
            ("d.png", 0, 0),
            ("e.png", 0, 0),
            ("a.png", 0, 0)
        ]
    );
}

/// 入れ子の面の中の背面は、その面のベースサーフェスの後ろ（親の element より前ではない）に描く。
#[test]
fn a_back_animation_in_a_nested_surface_is_drawn_behind_that_surface() {
    let (world, atlas) = world();
    let none = PatternState::default();
    let got = planned(&world, &atlas, 8, &BindSet::default(), &none);
    assert_eq!(got, [("a.png", 0, 0), ("c.png", 3, 4), ("b.png", 3, 4)]);
}

/// `insert` で差し込まれた animation は、差し込まれた側の `background` でなく差し込んだ側の塊に描く。
#[test]
fn an_inserted_animation_draws_in_the_inserting_cluster() {
    let (world, atlas) = world();
    let binds = BindSet::from_ids([60, 61, 62, 63]);
    let got = planned(&world, &atlas, 10, &binds, &PatternState::default());
    assert_eq!(got, [("d.png", 0, 0), ("a.png", 0, 0), ("e.png", 0, 0)]);
}

/// 予算で入れ子の段の積み荷がどこで切れても、前面の層の開きと閉じは対のまま残る。
#[test]
fn a_cut_nested_stage_keeps_front_open_and_close_paired() {
    let (world, atlas) = world();
    let (binds, pattern) = (BindSet::default(), PatternState::default());
    for limit in 0..12 {
        let mut scratch = PlanScratch::with_limit(limit);
        let mut out = Vec::new();
        derive_ops(&mut out, &mut scratch, &world, &atlas, 8, &binds, &pattern);
        let mut open = 0usize;
        for mark in &scratch.marks {
            match mark {
                Mark::Open { .. } => open += 1,
                Mark::Close { .. } => open = open.checked_sub(1).expect("閉じは開きの後"),
            }
        }
        assert_eq!(open, 0, "予算 {limit}");
    }
}

/// 背面の `base` のコマは静的層を置き換え、背面の塊のほかのコマは残る。
#[test]
fn a_back_base_frame_replaces_the_static_layer_and_keeps_the_back_cluster() {
    let (world, atlas) = world();
    let binds = BindSet::default();
    let mut pattern = PatternState::default();
    pattern.set(70, base_frame(1, 0, 0));
    pattern.set(71, frame(2, 0, 0));
    let got = planned(&world, &atlas, 11, &binds, &pattern);
    assert_eq!(got, [("d.png", 0, 0), ("c.png", 0, 0)]);
    assert_eq!(world.current_base_surface(11, &binds, &pattern), 1);
}

/// 前面と背面の両方に `base` があれば、描く順の後の前面が勝ち、背面の `base` は描かない。
#[test]
fn a_front_base_wins_over_a_back_base() {
    let (world, atlas) = world();
    let binds = BindSet::default();
    let mut pattern = PatternState::default();
    pattern.set(70, base_frame(1, 0, 0));
    pattern.set(71, frame(2, 0, 0));
    pattern.set(72, base_frame(3, 0, 0));
    let got = planned(&world, &atlas, 11, &binds, &pattern);
    assert_eq!(got, [("d.png", 0, 0), ("e.png", 0, 0)]);
    assert_eq!(world.current_base_surface(11, &binds, &pattern), 3);
}

/// 背面の塊が `base` のコマだけなら、置き換えの後に前面の層の開きも残らない。
#[test]
fn a_back_cluster_of_only_base_leaves_no_front_open() {
    let (world, atlas) = world();
    let binds = BindSet::default();
    let mut pattern = PatternState::default();
    pattern.set(70, base_frame(1, 0, 0));
    let got = planned(&world, &atlas, 11, &binds, &pattern);
    assert_eq!(got, [("c.png", 0, 0)]);
    let mut scratch = PlanScratch::default();
    let mut out = Vec::new();
    derive_ops(&mut out, &mut scratch, &world, &atlas, 11, &binds, &pattern);
    assert!(
        !scratch.marks.iter().any(|m| matches!(
            m,
            Mark::Open {
                word: NestWord::Front,
                ..
            }
        )),
        "{:?}",
        scratch.marks
    );
}

/// 基底の外へはみ出す背面のコマも外形に入り、`background` の有無で外形は変わらない。
#[test]
fn a_back_frame_outside_the_base_counts_toward_the_extent() {
    let text = "charset,UTF-8\n\
        surface0\n{\n\
        element0,overlay,a.png,0,0\n\
        animation10.interval,always\n\
        animation10.option,background\n\
        animation10.pattern0,overlay,1,0,20,30\n\
        }\n\
        surface1\n{\nelement0,overlay,c.png,0,0\n}\n";
    let extent_of = |text: &str| {
        let (world, atlas) = world_of(text, None);
        let pattern = PatternState::default();
        let (_, extent) = ops_and_extent(&world, &atlas, 0, &BindSet::default(), &pattern);
        extent.expect("外形を求められる")
    };
    let back = extent_of(text);
    assert_eq!((back.w, back.h), (22, 32));
    assert_eq!(
        back,
        extent_of(&text.replace("option,background", "option,shared-index"))
    );
}
