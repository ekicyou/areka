//! 計画の項ごとの出どころの檻。項を「種類 根からの親の列」の 1 行にして比べる
//! （S=面・E=element定義の行・A=animation・`#n` は 0 でない `nth`）。
//! 後半は、描いている対象の道筋と番号の行き来の檻。

use std::path::Path;

use areka_emo_atlas::{AtlasTable, MemoryDecoder, SetId};

use super::{OriginId, OriginKind, PathStep, PicturePath};
use crate::bind::BindSet;
use crate::draw_plan::{DrawPlan, PlanItem};
use crate::method::ComposeMethod;
use crate::pattern::{ImportFrame, PatternFrame, PatternState};
use crate::plan_test_support::{
    bake_films_and_bind, frame, insert_film_2x2, insert_stills, plan_of,
};
use crate::world::EmoWorld;
use crate::{ComposeError, Composer};

const BASE: &str = "shell";
const STILLS: &[&str] = &["a.png", "b.png", "c.png", "s7.png"];
const FILM: &str = "film.apng";
const PARTS: &str = "surface5\n{\nelement0,overlay,b.png,0,0\n}\n\
                     surface6\n{\nelement0,overlay,c.png,1,1\n}\n";

/// 面 0 の中身 `body` と部品の面 5・6（面 7 はファイル名の慣習だけで建つ）。
fn build(body: &str) -> (EmoWorld, AtlasTable) {
    let mut dec = MemoryDecoder::default();
    let base = Path::new(BASE);
    insert_stills(&mut dec, base, STILLS.iter().map(|&rel| (rel, 2, 2)));
    insert_film_2x2(&mut dec, base.join(FILM), &[100, 100], None);
    let rels = STILLS.iter().copied().chain([FILM]);
    let text = format!("charset,UTF-8\nsurface0\n{{\n{body}}}\n{PARTS}");
    bake_films_and_bind(&dec, base, rels, &text, &[(7, "s7.png")])
}

fn chain(plan: &DrawPlan, id: OriginId) -> String {
    let origin = plan.origins[id.0 as usize];
    let (name, nth) = match origin.kind {
        OriginKind::Surface { id, nth, .. } => (format!("S{id}"), nth),
        OriginKind::Element { number, nth } => (format!("E{number}"), nth),
        OriginKind::Animation { id } => (format!("A{id}"), 0),
    };
    let nth = if nth == 0 {
        String::new()
    } else {
        format!("#{nth}")
    };
    match origin.parent {
        Some(parent) => format!("{}/{name}{nth}", chain(plan, parent)),
        None => format!("{name}{nth}"),
    }
}

fn rows_of(plan: &DrawPlan) -> Vec<String> {
    assert_eq!(plan.items.len(), plan.item_origins.len(), "2 列の長さ");
    plan.items
        .iter()
        .zip(&plan.item_origins)
        .map(|(item, &id)| {
            let kind = match item {
                PlanItem::Image { .. } => "img",
                PlanItem::Fill { .. } => "fill",
                PlanItem::GroupBegin { .. } => "begin",
                PlanItem::GroupEnd => "end",
            };
            format!("{kind} {}", chain(plan, id))
        })
        .collect()
}

fn plan(body: &str, binds: &[u32], pattern: &PatternState) -> DrawPlan {
    let (world, atlas) = build(body);
    let binds = BindSet::from_ids(binds.iter().copied());
    plan_of(&world, &atlas, 0, &binds, pattern).expect("計画を組める")
}

fn rows(body: &str, binds: &[u32], pattern: &PatternState) -> Vec<String> {
    rows_of(&plan(body, binds, pattern))
}

fn still(body: &str) -> Vec<String> {
    rows(body, &[], &PatternState::default())
}

fn with(method: ComposeMethod, surface: u32) -> PatternFrame {
    PatternFrame {
        method,
        ..frame(surface, 0, 0)
    }
}

/// 同じ番号の行は `nth` で分かれ、描けない行も何行目かに数える。動く絵の行も自分の行。
#[test]
fn rows_with_the_same_number_are_told_apart_by_their_position() {
    assert_eq!(
        still(
            "element0,overlay,a.png,0,0\nelement1,overlay,a.png,0,0\n\
             element1,overlay,missing.png,0,0\nelement1,overlay,film.apng,0,0\n\
             element2,overlay,b.png,0,0\n"
        ),
        ["img S0/E0", "img S0/E1", "img S0/E1#2", "img S0/E2"]
    );
}

/// 2 か所に置いた同じ部品は置いた行で分かれ、置いた面は根の原点からの位置と外形の大きさを持つ。
#[test]
fn a_part_placed_twice_has_one_surface_origin_per_place() {
    let plan = plan(
        "element0,overlay,a.png,0,0\nelement1,overlay,6,10,20\nelement2,overlay,6,30,40\n",
        &[],
        &PatternState::default(),
    );
    assert_eq!(
        rows_of(&plan),
        ["img S0/E0", "img S0/E1/S6/E0", "img S0/E2/S6/E0"]
    );
    let surfaces: Vec<_> = plan
        .origins
        .iter()
        .filter(|o| matches!(o.kind, OriginKind::Surface { .. }))
        .map(|o| o.kind)
        .collect();
    let surface = |id, at, size| OriginKind::Surface {
        id,
        nth: 0,
        at,
        size,
    };
    assert_eq!(
        surfaces,
        [
            surface(0, (0, 0), (33, 43)),
            surface(6, (10, 20), (3, 3)),
            surface(6, (30, 40), (3, 3)),
        ]
    );
}

/// ファイル名の慣習で置いた土台の絵は、element0 の 1 行目。
#[test]
fn the_picture_placed_by_file_name_is_the_first_row_of_element0() {
    assert_eq!(
        still("element0,overlay,7,0,0\nelement1,overlay,a.png,0,0\n"),
        ["img S0/E0/S7/E0", "img S0/E1"]
    );
}

/// 今のコマと `always` の経過 0 は自分の animation の下に付き、置いた面の `nth` は 0。
#[test]
fn frames_and_always_belong_to_their_animation() {
    let mut pattern = PatternState::default();
    pattern.set(3, frame(5, 0, 0));
    assert_eq!(
        rows(
            "element0,overlay,a.png,0,0\nanimation2.interval,always\n\
             animation2.pattern0,overlay,6,0,0,0\nanimation3.interval,random,2\n\
             animation3.pattern0,overlay,6,0,0,0\nanimation3.pattern1,overlay,5,100,0,0\n",
            &[],
            &pattern
        ),
        ["img S0/E0", "img S0/A2/S6/E0", "img S0/A3/S5/E0"]
    );
}

/// 着せ替えが置いた面の `nth` は手順の中の位置。同じ面を 2 度置いても分かれる。
#[test]
fn dress_up_surfaces_carry_their_position_in_the_steps() {
    let anims = "animation1.interval,bind\nanimation1.pattern0,overlay,5,0,0,0\n\
                 animation1.pattern1,overlay,6,0,0,0\nanimation1.pattern2,overlay,5,0,4,4\n";
    assert_eq!(
        rows(anims, &[1], &PatternState::default()),
        ["img S0/A1/S5/E0", "img S0/A1/S6#1/E0", "img S0/A1/S5#2/E0"]
    );
    let mut pattern = PatternState::default();
    pattern.set(1, frame(6, 0, 0));
    assert_eq!(
        rows(anims, &[1], &pattern),
        ["img S0/A1/S6/E0"],
        "コマは手順を置き換える"
    );
}

/// 1 が 2 を、2 が 3 を差し込む。差し込みから戻った後の手順は差し込んだ側に戻る。
const INSERTS: &str = "animation1.interval,bind\nanimation1.pattern0,insert,2\n\
                       animation1.pattern1,overlay,5,0,0,0\n\
                       animation2.interval,bind\nanimation2.pattern0,insert,3\n\
                       animation2.pattern1,overlay,6,0,0,0\n\
                       animation3.interval,bind\nanimation3.pattern0,overlay,5,0,0,0\n";

/// 差し込まれた animation の親は、差し込んだ animation。差し込まれた側が今のコマを描いていても同じ。
#[test]
fn an_inserted_animation_is_a_child_of_the_one_that_inserted_it() {
    assert_eq!(
        rows(INSERTS, &[1, 2, 3], &PatternState::default()),
        [
            "img S0/A1/A2/A3/S5/E0",
            "img S0/A1/A2/S6#1/E0",
            "img S0/A1/S5#1/E0",
        ]
    );
    let mut pattern = PatternState::default();
    pattern.set(2, frame(5, 0, 0));
    assert_eq!(
        rows(INSERTS, &[1, 2, 3], &pattern),
        ["img S0/A1/A2/S5/E0", "img S0/A1/S5#1/E0", "img S0/A3/S5/E0"],
        "手順を展開しない 2 は 3 を差し込まない"
    );
    assert_eq!(
        rows(INSERTS, &[2, 3], &PatternState::default()),
        ["img S0/A2/A3/S5/E0", "img S0/A2/S6#1/E0"],
        "差し込む 1 が無効なら 2 は面の下"
    );
}

/// `base` で土台を置き換えた面は、そのコマを持つ animation の下。着せ替えの手順（同じ番号の 2 行目）なら位置も残る。
#[test]
fn a_replaced_base_belongs_to_the_animation_that_holds_it() {
    let body = "element0,overlay,a.png,0,0\nanimation1.interval,random,2\n\
                animation1.pattern0,overlay,6,0,0,0\nanimation2.interval,bind\n\
                animation2.pattern0,overlay,6,0,0,0\nanimation2.pattern0,base,5,0,0,0\n";
    let mut pattern = PatternState::default();
    pattern.set(1, with(ComposeMethod::Base, 5));
    assert_eq!(rows(body, &[], &pattern), ["img S0/A1/S5/E0"]);
    assert_eq!(
        rows(body, &[2], &PatternState::default()),
        ["img S0/A2/S5#1/E0", "img S0/A2/S6/E0"]
    );
}

/// 取り込んだ絵（今のコマ・`always` の経過 0・着せ替えの手順）は element の行を持たず、animation が出どころ。
#[test]
fn imported_pictures_belong_to_their_animation() {
    let body = "element0,overlay,a.png,0,0\n\
                animation1.interval,bind\nanimation1.pattern0,import,film.apng,0,0,0\n\
                animation2.interval,always\nanimation2.pattern0,import,film.apng,0,0,0\n\
                animation3.interval,random,2\nanimation3.pattern0,import,film.apng,0,0,0\n";
    let (world, atlas) = build(body);
    let film = atlas.resolve(SetId(0), FILM).expect("焼いてある");
    let picture = atlas.animation(film).expect("動く絵").frames[1].0;
    let mut pattern = PatternState::default();
    pattern.set_import(
        3,
        ImportFrame {
            picture,
            x: 0,
            y: 0,
        },
    );
    let plan = plan_of(&world, &atlas, 0, &BindSet::from_ids([1]), &pattern).expect("計画");
    assert_eq!(
        rows_of(&plan),
        ["img S0/E0", "img S0/A1", "img S0/A2", "img S0/A3"]
    );
}

/// 重ね方を運ぶまとめは置いた側、中身を隔てるだけのまとめ（`asis`・`base`・前面の層）と黒の塗りは
/// 置かれた面。閉じは開きと同じ。
#[test]
fn groups_belong_to_the_placer_only_when_they_carry_its_mix() {
    let nested = |surface: &str| {
        format!(
            "element0,overlay,a.png,0,0\n{surface}surface8\n{{\n\
             element0,overlay,b.png,0,0\nelement1,overlayfast,c.png,0,0\n"
        )
    };
    assert_eq!(
        still(&nested("element1,reduce,5,0,0\n}\n")),
        ["img S0/E0", "begin S0/E1", "img S0/E1/S5/E0", "end S0/E1"]
    );
    let inside = |begin: &str, placed: &str| {
        [
            format!("begin {begin}"),
            format!("img {placed}/E0"),
            format!("img {placed}/E1"),
            format!("end {begin}"),
        ]
    };
    let got = still(&nested("element1,overlay,8,0,0\n}\n"));
    assert_eq!(got[1..], inside("S0/E1", "S0/E1/S8"));

    let got = still(&nested("element1,asis,8,0,0\n}\n"));
    assert_eq!(got[1], "fill S0/E1/S8");
    assert_eq!(got[2..], inside("S0/E1/S8", "S0/E1/S8"));

    let mut pattern = PatternState::default();
    pattern.set(1, with(ComposeMethod::Base, 8));
    let got = rows(&nested("}\n"), &[], &pattern);
    assert_eq!(got, inside("S0/A1/S8", "S0/A1/S8"));

    let mut pattern = PatternState::default();
    pattern.set(1, frame(5, 0, 0));
    let got = rows(
        "element0,overlay,b.png,0,0\nelement1,overlayfast,c.png,0,0\n\
         animation1.interval,random,2\nanimation1.option,background\n\
         animation1.pattern0,overlay,5,0,0,0\n",
        &[],
        &pattern,
    );
    assert_eq!(got[0], "img S0/A1/S5/E0");
    assert_eq!(got[1..], inside("S0", "S0"));
}

/// 出どころの 2 列は組み直すたびに今の面のものだけになり、容量を使い回す。失敗した面では空になる。
#[test]
fn replanning_replaces_both_columns_and_reuses_their_capacity() {
    let (world, atlas) = build("element0,overlay,a.png,0,0\nelement1,overlay,6,0,0\n");
    let (binds, pattern) = (BindSet::default(), PatternState::default());
    let mut composer = Composer::new();
    let first = composer
        .plan(&world, &atlas, 0, &binds, &pattern)
        .expect("計画");
    let mut out = first.clone();
    let mut run = |surface, out: &mut DrawPlan| {
        composer.plan_into(out, &world, &atlas, surface, &binds, &pattern)
    };
    run(0, &mut out).expect("計画");
    let capacities = |p: &DrawPlan| (p.origins.capacity(), p.item_origins.capacity());
    let warm = capacities(&out);
    for _ in 0..3 {
        run(5, &mut out).expect("計画");
        assert_eq!(rows_of(&out), ["img S5/E0"]);
        assert_eq!(out.origins.len(), 2);
        run(0, &mut out).expect("計画");
        assert_eq!(out, first);
        assert_eq!(capacities(&out), warm);
    }
    assert_eq!(run(99, &mut out), Err(ComposeError::SurfaceNotFound(99)));
    assert!(out.origins.is_empty() && out.item_origins.is_empty());
}

fn e(number: u32, nth: u32) -> PathStep {
    PathStep::Element { number, nth }
}

fn a(id: u32) -> PathStep {
    PathStep::Animation(id)
}

fn s(id: u32, nth: u32) -> PathStep {
    PathStep::Surface { id, nth }
}

fn path(steps: &[PathStep]) -> PicturePath {
    PicturePath {
        root: 0,
        steps: steps.to_vec(),
    }
}

/// `plan` が描いている対象が `want`（根の全体のほか・順は問わない）と過不足なく一致し、1 つずつの道筋と
/// 番号の行き来も一致する。
fn assert_pictures(plan: &DrawPlan, want: &[&[PathStep]]) {
    let mut want: Vec<_> = want.iter().map(|steps| path(steps)).collect();
    want.push(path(&[]));
    want.sort();
    let mut got: Vec<_> = plan.pictures().collect();
    got.sort();
    assert_eq!(got, want);
    for path in &want {
        let id = plan.find(path).expect("描いている対象は引ける");
        assert_eq!(&plan.path_of(id), path);
    }
    for &id in &plan.item_origins {
        assert_eq!(plan.find(&plan.path_of(id)), Some(id), "項の出どころ");
    }
}

/// 根の全体・行・行が置いた面・その中の行・animation・animation が置いた面を、それぞれの道筋で指せる。
#[test]
fn every_kind_of_target_has_its_own_path() {
    let mut pattern = PatternState::default();
    pattern.set(10, frame(6, 0, 0));
    let plan = plan(
        "element0,overlay,a.png,0,0\nelement2,overlay,5,0,0\n\
         animation10.interval,random,2\nanimation10.pattern0,overlay,6,0,0,0\n",
        &[],
        &pattern,
    );
    assert_pictures(
        &plan,
        &[
            &[e(0, 0)],
            &[e(2, 0)],
            &[e(2, 0), s(5, 0)],
            &[e(2, 0), s(5, 0), e(0, 0)],
            &[a(10)],
            &[a(10), s(6, 0)],
            &[a(10), s(6, 0), e(0, 0)],
        ],
    );
    let kind = |steps: &[PathStep]| {
        let id = plan.find(&path(steps)).expect("描いている");
        plan.origins[id.0 as usize].kind
    };
    assert!(matches!(kind(&[]), OriginKind::Surface { id: 0, .. }));
    assert_eq!(kind(&[a(10)]), OriginKind::Animation { id: 10 });
    assert!(matches!(
        kind(&[a(10), s(6, 0)]),
        OriginKind::Surface { id: 6, .. }
    ));
}

/// 同じ番号の行は別の対象。描けない行は番号を使うが、描いている対象には入らず、道筋から引けない。
#[test]
fn rows_with_the_same_number_are_separate_targets() {
    let plan = plan(
        "element1,overlay,a.png,0,0\nelement1,overlay,missing.png,0,0\n\
         element1,overlay,b.png,0,0\n",
        &[],
        &PatternState::default(),
    );
    assert_pictures(&plan, &[&[e(1, 0)], &[e(1, 2)]]);
    let missing = plan
        .origins
        .iter()
        .position(|o| o.kind == OriginKind::Element { number: 1, nth: 1 })
        .expect("描けない行も表には在る");
    let missing = plan.path_of(OriginId(missing as u32));
    assert_eq!(missing, path(&[e(1, 1)]));
    assert_eq!(plan.find(&missing), None);
}

/// 2 か所に置いた同じ部品は、面も中の行も別の対象。
#[test]
fn a_part_placed_twice_is_two_targets() {
    let plan = plan(
        "element1,overlay,6,10,20\nelement2,overlay,6,30,40\n",
        &[],
        &PatternState::default(),
    );
    assert_pictures(
        &plan,
        &[
            &[e(1, 0)],
            &[e(1, 0), s(6, 0)],
            &[e(1, 0), s(6, 0), e(0, 0)],
            &[e(2, 0)],
            &[e(2, 0), s(6, 0)],
            &[e(2, 0), s(6, 0), e(0, 0)],
        ],
    );
}

/// 着せ替えが置いた面は手順の中の位置で指す。1 度だけ置いた面 6 も、2 番目の手順なら 1。
#[test]
fn dress_up_surfaces_are_targets_by_their_position_in_the_steps() {
    let plan = plan(
        "animation1.interval,bind\nanimation1.pattern0,overlay,5,0,0,0\n\
         animation1.pattern1,overlay,6,0,0,0\nanimation1.pattern2,overlay,5,0,4,4\n",
        &[1],
        &PatternState::default(),
    );
    assert_pictures(
        &plan,
        &[
            &[a(1)],
            &[a(1), s(5, 0)],
            &[a(1), s(5, 0), e(0, 0)],
            &[a(1), s(6, 1)],
            &[a(1), s(6, 1), e(0, 0)],
            &[a(1), s(5, 2)],
            &[a(1), s(5, 2), e(0, 0)],
        ],
    );
    assert_eq!(plan.find(&path(&[a(1), s(6, 0)])), None);
}

/// 差し込まれた animation の道筋は、単独で描くときと同じ。差し込んだ側は道筋に出ない。
#[test]
fn an_inserted_animation_keeps_its_stand_alone_path() {
    let one: [&[PathStep]; 3] = [&[a(1)], &[a(1), s(5, 1)], &[a(1), s(5, 1), e(0, 0)]];
    let two: [&[PathStep]; 3] = [&[a(2)], &[a(2), s(6, 1)], &[a(2), s(6, 1), e(0, 0)]];
    let three: [&[PathStep]; 3] = [&[a(3)], &[a(3), s(5, 0)], &[a(3), s(5, 0), e(0, 0)]];
    let of = |binds: &[u32]| plan(INSERTS, binds, &PatternState::default());
    assert_pictures(&of(&[1, 2, 3]), &[one, two, three].concat());
    assert_pictures(&of(&[2, 3]), &[two, three].concat());
    assert_pictures(&of(&[3]), &three);
    assert_eq!(of(&[1, 2, 3]).find(&path(&[a(1), a(2)])), None);
}

/// 同じ animation を何度差し込んでも、描くのは 1 度なので対象も 1 つ。自分では何も置かない差し込み手は、
/// 差し込んだ絵を持つときだけ描いている。
#[test]
fn an_animation_inserted_repeatedly_is_one_target() {
    let plan = plan(
        "animation1.interval,bind\nanimation1.pattern0,insert,3\n\
         animation1.pattern1,insert,3\n\
         animation2.interval,bind\nanimation2.pattern0,insert,3\n\
         animation3.interval,bind\nanimation3.pattern0,overlay,5,0,0,0\n",
        &[1, 2, 3],
        &PatternState::default(),
    );
    assert_pictures(
        &plan,
        &[
            &[a(1)],
            &[a(3)],
            &[a(3), s(5, 0)],
            &[a(3), s(5, 0), e(0, 0)],
        ],
    );
    assert_eq!(plan.find(&path(&[a(2)])), None);
}

/// `base` で置き換えた土台はコマを持つ animation の下で指し、置き換えられた行は描いていない。
#[test]
fn a_replaced_base_is_a_target_under_its_animation() {
    let mut pattern = PatternState::default();
    pattern.set(1, with(ComposeMethod::Base, 5));
    let plan = plan(
        "element0,overlay,a.png,0,0\nanimation1.interval,random,2\n\
         animation1.pattern0,overlay,6,0,0,0\n",
        &[],
        &pattern,
    );
    assert_pictures(
        &plan,
        &[&[a(1)], &[a(1), s(5, 0)], &[a(1), s(5, 0), e(0, 0)]],
    );
    assert_eq!(plan.find(&path(&[e(0, 0)])), None);
}

/// ファイル名の慣習で置いた土台の絵は element0 の 1 行目、取り込んだ絵は animation までを指す。
#[test]
fn pictures_without_an_element_row_have_targets_too() {
    let plan = plan(
        "element1,overlay,7,0,0\nanimation1.interval,always\n\
         animation1.pattern0,import,film.apng,0,0,0\n",
        &[],
        &PatternState::default(),
    );
    assert_pictures(
        &plan,
        &[
            &[e(1, 0)],
            &[e(1, 0), s(7, 0)],
            &[e(1, 0), s(7, 0), e(0, 0)],
            &[a(1)],
        ],
    );
}

/// 面に無い対象・途中までしか合わない道筋・別の根は引けない。項の無い計画は根の全体も描いていない。
#[test]
fn paths_that_match_nothing_drawn_are_not_found() {
    let still = |body: &str| plan(body, &[], &PatternState::default());
    let drawn = still("element0,overlay,a.png,0,0\nelement1,overlay,5,0,0\n");
    let missing: [&[PathStep]; 5] = [
        &[e(9, 0)],
        &[a(1)],
        &[s(5, 0)],
        &[e(0, 0), s(5, 0)],
        &[e(1, 0), s(5, 0), e(0, 0), e(0, 0)],
    ];
    for steps in missing {
        assert_eq!(drawn.find(&path(steps)), None, "{steps:?}");
    }
    let other_root = PicturePath {
        root: 5,
        steps: vec![e(0, 0)],
    };
    assert_eq!(drawn.find(&other_root), None);

    let empty = still("animation1.interval,bind\nanimation1.pattern0,overlay,5,0,0,0\n");
    assert!(empty.items.is_empty() && !empty.origins.is_empty());
    assert_eq!(empty.pictures().count(), 0);
    assert_eq!(empty.find(&path(&[])), None);
}
