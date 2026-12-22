//! 計画の項ごとの出どころの檻。項を「種類 根からの親の列」の 1 行にして比べる
//! （S=面・E=element定義の行・A=animation・`#n` は 0 でない `nth`）。

use std::path::Path;

use areka_emo_atlas::{AtlasTable, MemoryDecoder, SetId};

use super::{OriginId, OriginKind};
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
