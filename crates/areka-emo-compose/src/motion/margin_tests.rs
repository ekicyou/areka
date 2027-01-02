//! 止まった絵と動いた絵の矩形を、数で確かめるテスト。

use std::path::Path;

use areka_emo_atlas::MemoryDecoder;
use areka_parsers::shell::parse;

use super::playback_tests::{TIMES, shortage};
use super::*;
use crate::motion::test_support::Scene;
use crate::origin::PathStep;
use crate::pattern::PatternState;
use crate::plan_test_support::{
    bake_surfaces, bound_world, insert_film_2x2, insert_stills, plan_of,
};

pub(super) const NONE: Edges = [None; 4];

const PICTURES: &[(&str, (u32, u32))] = &[
    ("body.png", (100, 200)),
    ("hair.png", (40, 20)),
    ("arm.png", (40, 10)),
    ("dot.png", (10, 10)),
    ("plate.png", (100, 50)),
    ("photo.png", (100, 80)),
];

const MOTIONS: &[(&str, &str)] = &[
    ("左へ30", "target,translate-x\nframe,100%,-30"),
    ("見えないほど左へ", "target,translate-x\nframe,100%,-0.001"),
    ("左へ4半em", "target,translate-x\nframe,100%,-0.25em"),
    ("左へ1と見えない分", "target,translate-x\nframe,100%,-1.001"),
    ("左へ1と少し", "target,translate-x\nframe,100%,-1.01"),
    ("左へ半分", "target,translate-x\nframe,100%,-50%"),
    ("右へ30", "target,translate-x\nframe,100%,30"),
    ("右へ半分", "target,translate-x\nframe,100%,50%"),
    (
        "戻ってから右へ半分",
        "target,translate-x\nframe,0%,30,cubic-bezier(0.3,-1.5,0.7,1)\nframe,100%,50%",
    ),
    (
        "戻ってから右へ2割",
        "target,translate-x\nframe,0%,30,cubic-bezier(0.3,-1.5,0.7,1)\nframe,100%,20%",
    ),
    ("下へ10", "target,translate-y\nframe,100%,10"),
    ("下へ30", "target,translate-y\nframe,100%,30"),
    ("斜め", "target,translate\nframe,100%,-5 3"),
    ("呼吸", "target,scaling-y\nframe,100%,102%"),
    ("裏返る", "target,scaling-x\nframe,100%,-100%"),
    (
        "左右に揺れる",
        "target,rotate\nframe,0%,-10deg\nframe,100%,10deg",
    ),
    ("10度傾く", "target,rotate\nframe,100%,10deg"),
    ("90度を跨いで傾く", "target,skew-x\nframe,100%,120deg"),
    ("30度傾く", "target,rotate\nframe,100%,30deg"),
    ("消える", "target,alpha\nframe,100%,0%"),
    ("開く", "target,clipping\nframe,100%,-50 0 100% 200%"),
    ("全部開く", "target,clipping\nframe,100%,0 0 100% 100%"),
    ("半分に縮む", "target,scaling\nframe,100%,50%"),
    ("倍に伸びる", "target,scaling\nframe,100%,200%"),
    (
        "始められない",
        "rate,2000%\niteration-count,infinite\ntarget,translate-x\nframe,100%,-30",
    ),
    (
        "狭める",
        "target,clipping\nframe,0%,40 0 60 50\nframe,100%,40 0 60 50",
    ),
];

pub(super) fn scene(surfaces: &str) -> Scene {
    let motions = MOTIONS.iter();
    let braces = motions.map(|(name, rows)| format!("keyframe.{name}\n{{\ntime,1s\n{rows}\n}}\n"));
    let text = braces.collect::<String>() + surfaces;
    let scene = Scene::new(&text, PICTURES);
    assert_eq!(scene.issues, [], "{text}");
    scene
}

/// サーフェス `surface` の矩形（1em は 20 画素）。
fn reach(surfaces: &str, surface: u32) -> Reach {
    let scene = scene(surfaces);
    Walk::new(&scene.world, &scene.atlas, 20.0).reach(surface)
}

#[track_caller]
pub(super) fn assert_moved(got: Reach, expected: Edges) {
    let near = |(got, want): (&Option<f64>, Option<f64>)| match (got, want) {
        (Some(got), Some(want)) => (got - want).abs() < 1e-4,
        (got, want) => got.is_none() && want.is_none(),
    };
    let near = got.moved.iter().zip(expected).all(near);
    assert!(near, "got: {:?}\nwant: {expected:?}", got.moved);
}

/// 動いた絵が、大きさ `outline` の外形からはみ出す幅。
fn overflow(reach: Reach, (width, height): (f64, f64)) -> [f64; 4] {
    let [left, top, right, bottom] = reach.moved;
    let beyond = [
        left.map(|v| -v),
        top.map(|v| -v),
        right.map(|v| v - width),
        bottom.map(|v| v - height),
    ];
    beyond.map(|v| v.unwrap_or(0.0).max(0.0).round())
}

#[test]
fn an_arm_inside_a_wider_still_picture_is_still_counted() {
    let text = "\
surface0
{
element0,overlay,1,0,0
}
surface1
{
element0,overlay,body.png,0,0
element1,overlay,hair.png,-50,10
element2,overlay,arm.png,0,50,--keyframe,左へ30
keyframe,呼吸
}
";
    let part = reach(text, 1);
    assert_eq!(part.rest, Some([-50, 0, 100, 200]));
    assert_moved(part, [Some(-30.0), None, None, None]);

    let whole = reach(text, 0);
    assert_eq!(whole.rest, Some([-50, 0, 100, 200]));
    assert_moved(whole, [Some(-30.0), Some(-4.0), None, None]);
    assert_eq!(overflow(whole, (100.0, 200.0)), [30.0, 4.0, 0.0, 0.0]);
}

#[test]
fn a_picture_already_outside_counts_only_the_edges_a_motion_pushes() {
    let hair = |motion: &str| {
        let text = format!(
            "surface0\n{{\nelement0,overlay,body.png,0,0\n\
             element1,overlay,hair.png,-50,10,--keyframe,{motion}\n}}\n"
        );
        reach(&text, 0)
    };
    let down = hair("下へ10");
    assert_eq!(down.rest, Some([-50, 0, 100, 200]));
    assert_moved(down, [None, None, None, Some(40.0)]);
    assert_eq!(overflow(down, (100.0, 200.0)), [0.0; 4]);

    // 512 分の 1 画素より薄いはみ出しは見えない。
    assert_moved(hair("見えないほど左へ"), NONE);
    let left = hair("左へ4半em");
    assert_moved(left, [Some(-55.0), None, None, None]);
    assert_eq!(overflow(left, (100.0, 200.0)), [55.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_motion_two_levels_down_passes_through_flips_and_the_motion_above() {
    let text = "\
surface0
{
element0,overlay,1,100,200,--keyframe,右へ半分
}
surface1
{
element0,overlay,2,20,30,--scaling,-200%,-300%
}
surface2
{
element0,overlay,dot.png,0,0,--keyframe,斜め
}
";
    let inner = reach(text, 2);
    assert_eq!(inner.rest, Some([0, 0, 10, 10]));
    assert_moved(inner, [Some(-5.0), None, None, Some(13.0)]);

    let flipped = reach(text, 1);
    assert_eq!(flipped.rest, Some([20, 30, 40, 60]));
    assert_moved(flipped, [None, Some(21.0), Some(50.0), None]);

    let outer = reach(text, 0);
    assert_eq!(outer.rest, Some([120, 230, 140, 260]));
    assert_moved(outer, [None, Some(221.0), Some(170.0), None]);
}

#[test]
fn a_rotated_picture_grows_on_every_edge_it_pushes() {
    let plate = |options: &str| {
        let text = format!("surface0\n{{\nelement0,overlay,plate.png,0,0,{options}\n}}\n");
        reach(&text, 0)
    };
    let swinging = [-4.341_204, -8.682_409, 104.341_204, 58.682_409].map(Some);
    assert_moved(plate("--keyframe,左右に揺れる"), swinging);
    assert_moved(
        plate("--keyframe,10度傾く,--transform-origin,100%,0%"),
        [Some(-8.682_409), Some(-17.364_818), None, None],
    );
}

#[test]
fn a_part_that_turns_or_flips_counts_all_four_edges_of_everything_inside() {
    let part = |motion: &str| {
        let text = format!(
            "surface0\n{{\nelement0,overlay,1,0,0,--transform-origin,0,0,--keyframe,{motion}\n}}\n\
             surface1\n{{\nelement0,overlay,plate.png,0,0,--scaling,100,20\n\
             element1,overlay,hair.png,-50,0,--keyframe,下へ30\n\
             element2,overlay,hair.png,0,0,--keyframe,左へ30\n}}\n"
        );
        let part = reach(&text, 1);
        assert_eq!(part.rest, Some([-50, 0, 100, 20]));
        assert_moved(part, [Some(-30.0), None, None, Some(50.0)]);
        reach(&text, 0)
    };
    // 下がった髪の左下 (-50, 50) も回る。30 度で x は -68.3 になる。
    assert_moved(part("30度傾く"), [-75.0, -25.0, 100.0, 100.0].map(Some));
    assert_moved(part("裏返る"), [-100.0, 0.0, 100.0, 50.0].map(Some));
}

#[test]
fn a_motion_on_the_placed_surface_moves_it_before_the_element_does() {
    let text = "\
surface0
{
element0,overlay,1,0,0,--scaling,-200%,100%,--keyframe,右へ30
}
surface1
{
element0,overlay,plate.png,0,0
keyframe,左へ30,左右に揺れる
}
";
    // 中心は下の真ん中 (50, 50)。cos 10° = 0.984808・sin 10° = 0.173648。
    let turned = [-8.682_409, -8.682_409, 108.682_409, 58.682_409];
    let [left, top, right, bottom] = turned;
    let expected = [
        200.0 - 2.0 * right,
        top,
        200.0 - 2.0 * (left - 30.0) + 30.0,
        bottom,
    ];
    let got = reach(text, 0);
    assert_eq!(got.rest, Some([0, 0, 200, 50]));
    assert_moved(got, expected.map(Some));
}

#[test]
fn a_cut_picture_counts_what_opens_only_while_it_also_moves() {
    let photo = |options: &str| {
        let text = format!(
            "surface0\n{{\nelement0,overlay,photo.png,5,5,--clipping,10,20,50,60,{options}\n}}\n"
        );
        reach(&text, 0)
    };
    let opening = photo("--keyframe,開く,消える");
    assert_eq!(opening.rest, Some([5, 5, 45, 45]));
    assert_moved(opening, NONE);

    let moving = photo("--keyframe,開く,右へ30");
    assert_eq!(moving.rest, Some([5, 5, 45, 45]));
    assert_moved(moving, [-5.0, -15.0, 125.0, 65.0].map(Some));
    assert_moved(
        photo("--scaling,-200%,100%,--keyframe,開く,右へ30"),
        [-95.0, -15.0, 135.0, 65.0].map(Some),
    );
}

/// 部品の中で開いた辺は、部品が動かない向きでは、開いただけのままである。
#[test]
fn a_cut_that_opens_sideways_inside_a_part_moving_down_is_not_counted_on_that_side() {
    let text = "\
surface0
{
element0,overlay,1,60,20,--keyframe,下へ30
}
surface1
{
element0,overlay,photo.png,0,0,--clipping,50,0,100,80,--keyframe,全部開く
}
";
    let part = reach(text, 1);
    assert_eq!(part.rest, Some([0, 0, 50, 80]));
    assert_eq!(part.open, [-50.0, 0.0, 50.0, 80.0].map(Some));
    assert_moved(part, NONE);

    let whole = reach(text, 0);
    assert_eq!(whole.rest, Some([60, 20, 110, 100]));
    assert_moved(whole, [None, None, None, Some(130.0)]);
    assert_eq!(shortage(&scene(text), 0, &TIMES), None);
}

#[test]
fn a_cut_on_a_part_opens_nothing() {
    let text = "\
surface0
{
element0,overlay,1,0,0,--keyframe,開く,左へ30
}
surface1
{
element0,overlay,photo.png,0,0
}
";
    assert_moved(reach(text, 0), [Some(-30.0), None, None, None]);
}

#[test]
fn a_surface_that_places_itself_skips_the_branch_that_returns() {
    let text = "\
surface0
{
element0,overlay,1,0,0
}
surface1
{
element0,overlay,arm.png,0,0,--keyframe,左へ30
element1,overlay,2,-10,0
}
surface2
{
element0,overlay,arm.png,0,0,--keyframe,左へ30
element1,overlay,1,-100,0
element2,overlay,2,-200,0
element3,overlay,77,-300,0
}
";
    let whole = reach(text, 0);
    assert_eq!(whole.rest, Some([-10, 0, 40, 10]));
    assert_moved(whole, [Some(-40.0), None, None, None]);
}

/// 段ごとに 2 つずつ置くので、置く側ごとに求め直すと 2 の 40 乗回になる。
#[test]
fn a_surface_placed_from_many_places_is_measured_once() {
    let mut text = String::new();
    for surface in 0..40 {
        let next = surface + 1;
        text += &format!(
            "surface{surface}\n{{\nelement0,overlay,{next},0,0\nelement1,overlay,{next},1,0\n}}\n"
        );
    }
    text += "surface40\n{\nelement0,overlay,arm.png,0,0,--keyframe,左へ30\n}\n";
    let whole = reach(&text, 0);
    assert_eq!(whole.rest, Some([0, 0, 80, 10]));
    assert_moved(whole, [Some(-30.0), None, None, None]);
}

#[test]
fn rows_with_the_same_number_keep_their_own_motion() {
    let text = "\
surface0
{
element1,overlay,arm.png,0,0
element1,overlay,arm.png,60,0,--keyframe,左へ30
element2,overlay,arm.png,70,0
}
";
    assert_moved(reach(text, 0), [Some(30.0), None, None, None]);
}

#[test]
fn a_part_placed_by_asis_moves_its_black_outline_too() {
    let part = |method: &str| {
        let text = format!(
            "surface0\n{{\nelement0,{method},1,0,0,--keyframe,左へ30\n}}\n\
             surface1\n{{\nelement0,overlay,arm.png,2,3\n}}\n"
        );
        reach(&text, 0)
    };
    let (plain, black) = (part("overlay"), part("asis"));
    assert_eq!(plain.rest, Some([2, 3, 42, 13]));
    assert_moved(plain, [Some(-28.0), None, None, None]);
    assert_eq!(black.rest, Some([0, 0, 42, 13]));
    assert_moved(black, [Some(-30.0), None, None, None]);
}

#[test]
fn sizes_are_the_ones_the_playback_uses() {
    let base = Path::new("shell");
    let mut dec = MemoryDecoder::default();
    insert_stills(&mut dec, base, [("a.png", 8, 6), ("b.png", 10, 4)]);
    insert_film_2x2(&mut dec, base.join("film.png"), &[100, 100], None);
    let shell = parse(
        "\
charset,UTF-8
surface0
{
element0,overlay,a.png,10,20
element1,overlay,a.png,10,20,--clipping,3,-1,7,5,--scaling,-200%,50%
element1,overlay,film.png,1,1,--clipping,1,0,2,2,--scaling,300%,300%
element2,overlay,7,40,50
element3,overlay,7,40,50,--scaling,-22,10
element4,asis,7,40,50,--scaling,33,20
element5,overlay,8,60,70
}
surface7
{
element0,overlay,a.png,-3,-2
element1,overlay,b.png,1,1
}
surface8
{
element0,overlay,a.png,2,3
element1,overlay,7,20,30,--scaling,-50%,70%
}
",
    );
    let atlas = bake_surfaces(&shell.surfaces, base, &dec).table;
    let world = bound_world(&shell, &[], &atlas);
    let binds = Default::default();
    let plan = plan_of(&world, &atlas, 0, &binds, &PatternState::default()).expect("計画を組める");
    let mut walk = Walk::new(&world, &atlas, 20.0);
    walk.reach(0);

    let mut compared = 0;
    for facts in plan.picture_facts(&atlas) {
        let steps = &facts.path.steps;
        let Some(&last) = steps.last() else {
            continue;
        };
        let mut parts = steps[..steps.len() - 1].iter().rev();
        let holder = parts.find_map(|step| match *step {
            PathStep::Surface { id, .. } => Some(id),
            _ => None,
        });
        let holder = holder.unwrap_or(0);
        let frame = match last {
            PathStep::Element { number, nth } => {
                let elements = &world.surface(holder).expect("在る面").elements;
                let first = elements.iter().position(|one| one.layer == number);
                walk.row(holder, first.expect("在る行") + nth as usize)
            }
            PathStep::Surface { id, .. } => walk.part(id, false),
            PathStep::Animation(_) => unreachable!("アニメーションは無い"),
        };
        let (frame, _) = frame.expect("描いている");
        let got = (frame.size, frame.source, frame.shown);
        assert_eq!(got, (facts.size, facts.source, facts.shown), "{steps:?}");
        compared += 1;
    }
    assert_eq!(compared, plan.pictures().count() - 1, "根のほかの全部");
}

#[test]
fn a_cut_that_opens_inside_a_moving_part_is_counted_only_with_the_motion() {
    let part = |motion: &str| {
        format!(
            "surface0\n{{\nelement0,overlay,body.png,0,0\nelement1,overlay,1,0,20{motion}\n}}\n\
             surface1\n{{\nelement0,overlay,photo.png,0,0,--clipping,0,0,10,80,--keyframe,全部開く\n}}\n"
        )
    };
    let still = part("");
    assert_moved(reach(&still, 1), NONE);
    assert_moved(reach(&still, 0), NONE);
    assert_eq!(shortage(&scene(&still), 0, &TIMES), None);

    let moving = part(",--keyframe,右へ30");
    let whole = reach(&moving, 0);
    assert_eq!(whole.rest, Some([0, 0, 100, 200]));
    assert_moved(whole, [None, None, Some(130.0), None]);
    assert_eq!(overflow(whole, (100.0, 200.0)), [0.0, 0.0, 30.0, 0.0]);
    assert_eq!(shortage(&scene(&moving), 0, &TIMES), None);

    // 回る部品は、開いた分も含めた矩形を回す。真ん中 (5, 40) から左へ 5・右へ 95・上下へ 40 の矩形を
    // 10 度まで回すと、左右へ 40 × sin 10° = 6.9 ずつ出る。
    let turning = part(",--keyframe,左右に揺れる");
    let whole = reach(&turning, 0);
    assert_eq!(overflow(whole, (100.0, 200.0)), [7.0, 0.0, 7.0, 0.0]);
    assert_eq!(shortage(&scene(&turning), 0, &TIMES), None);
}

#[test]
fn the_outline_of_a_cut_or_blackened_part_is_an_edge_that_shrinking_pulls() {
    let part = |method: &str| {
        let text = format!(
            "surface0\n{{\nelement0,overlay,body.png,0,0\n\
             element1,{method},1,0,0,--transform-origin,-10,0,--keyframe,半分に縮む\n}}\n\
             surface1\n{{\nelement0,overlay,plate.png,-30,0\n}}\n"
        );
        assert_eq!(shortage(&scene(&text), 0, &TIMES), None, "{method}");
        reach(&text, 0)
    };
    // 外形で切れた辺 0 は、中心 -10 へ寄って -5 まで出る。切れていなければ、絵の辺 -30 は -20 へ寄るだけである。
    assert_moved(part("replace"), [Some(-10.0), None, None, None]);
    assert_moved(part("overlay"), NONE);
    // 黒い下地の辺 0 も、同じように寄る。
    assert_moved(part("asis"), [Some(-10.0), None, None, None]);
}

/// 部品の切り抜きは隠すだけなので、残った所は、止まった絵が縮んだ姿の中に在る。
#[test]
fn a_part_that_is_cut_and_shrinks_stays_inside_its_still_picture() {
    let text = "\
surface0
{
element0,overlay,body.png,0,0
element1,overlay,1,-40,0,--transform-origin,20,0,--keyframe,狭める,半分に縮む
}
surface1
{
element0,overlay,plate.png,0,0
}
";
    // 見えている 0〜20 は中心 -20 へ寄って -10〜0 に来るが、止まった絵 -40〜60 の中である。
    assert_moved(reach(text, 0), NONE);
    assert_eq!(shortage(&scene(text), 0, &TIMES), None);
}

#[test]
fn a_part_that_shrinks_counts_its_center_only_between_the_pictures_inside() {
    let part = |dot: &str| {
        format!(
            "surface0\n{{\nelement0,overlay,body.png,0,0\n\
             element1,overlay,1,-60,0,--keyframe,半分に縮む\n}}\n\
             surface1\n{{\nelement0,overlay,photo.png,0,0\n{dot}}}\n"
        )
    };
    // 中心は部品の真ん中 (50, 40) で、根では x = -10。点は 0〜10 から -5〜0 へ寄る。
    let two = part("element1,overlay,dot.png,60,35\n");
    let whole = reach(&two, 0);
    assert_eq!(whole.rest, Some([-60, 0, 100, 200]));
    assert_moved(whole, [Some(-10.0), None, None, None]);
    assert_eq!(overflow(whole, (100.0, 200.0)), [10.0, 0.0, 0.0, 0.0]);
    assert_eq!(shortage(&scene(&two), 0, &TIMES), None);

    let one = part("");
    assert_moved(reach(&one, 0), NONE);
    assert_eq!(shortage(&scene(&one), 0, &TIMES), None);
}
