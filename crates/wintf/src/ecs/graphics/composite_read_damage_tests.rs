//! 描き先を読む件と範囲の外へ効く重ね方の、範囲だけの描き直しの答え（WARP）。範囲だけで合成した
//! 入れ物と、全部合成した入れ物がバイトで一致する。

use super::color::ComposeMode;
use super::composite_damage_tests::{
    BOTH, Change, GREEN, Want, YELLOW, assert_same, check_frames, composite_in, full_bytes, item,
    partial, rotated, with_clip,
};
use super::visual::Visual;
use super::visual::emit_test_support::*;
use super::visual::*;
use crate::bindings::*;
use crate::ecs::ClipShape;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;

const ATOP: MixMode = MixMode::BlendAtop(D2D1_BLEND_MODE_MULTIPLY);
const DISSOLVE: MixMode = MixMode::Blend(D2D1_BLEND_MODE_DISSOLVE);
const DISSOLVE_ATOP: MixMode = MixMode::BlendAtop(D2D1_BLEND_MODE_DISSOLVE);
/// 半透明の赤（`DISSOLVE` は α を模様の割合にするので、不透明だと模様が出ない）。
const HALF_RED: [u8; 4] = [0, 0, 255, 128];

/// `parent` の下に `(x, y)` の 8×8 の単色の件を `mix` で。
fn mixed(world: &mut World, parent: Entity, x: f32, y: f32, bgra: [u8; 4], mix: MixMode) -> Entity {
    let content = VisualDrawContent {
        mix_mode: mix,
        ..solid(rect(0.0, 0.0, 8.0, 8.0), bgra)
    };
    world
        .spawn((
            Visual::default(),
            at(x, y, 8.0, 8.0),
            content,
            ChildOf(parent),
        ))
        .id()
}

fn node(world: &mut World, parent: Entity, visual: Visual, x: f32, y: f32, w: f32) -> Entity {
    let parts = (visual, at(x, y, w, w), rotated(0.0), ChildOf(parent));
    world.spawn(parts).id()
}

/// 下の青 (4,4)、`mix` の赤 (8,8)、離れた黄 (26,26)。返すのは [青, 赤, 黄]。
fn over_blue(world: &mut World, root: Entity, mix: MixMode, bgra: [u8; 4]) -> Vec<Entity> {
    vec![
        item(world, root, 4.0, 4.0, BLUE),
        mixed(world, root, 8.0, 8.0, bgra, mix),
        item(world, root, 26.0, 26.0, YELLOW),
    ]
}

/// `n[2]` を読む件・`n[1]` をその下の件とする回。
const READ_STEPS: &[(&str, Want, Change)] = &[
    (
        "読む件を小数の位置へ動かす",
        Want::Partial,
        |w, n| {
            w.entity_mut(n[2]).insert(at(9.5, 7.25, 8.0, 8.0));
        },
    ),
    ("読む件を整数で動かす", Want::Partial, |w, n| {
        w.entity_mut(n[2]).insert(at(10.0, 6.0, 8.0, 8.0));
    }),
    ("下の件の中身を変える", Want::Partial, |w, n| {
        w.entity_mut(n[1])
            .insert(solid(rect(0.0, 0.0, 8.0, 8.0), GREEN));
    }),
    ("離れた件を動かす", Want::Partial, |w, n| {
        w.entity_mut(n[3]).insert(at(27.0, 25.0, 8.0, 8.0));
    }),
];

#[test]
fn blend_atop_item_matches_full_bytes() {
    check_frames(BOTH, false, &|w, r| over_blue(w, r, ATOP, RED), READ_STEPS);
}

#[test]
fn dissolve_items_match_full_bytes() {
    for mix in [DISSOLVE, DISSOLVE_ATOP] {
        check_frames(
            BOTH,
            false,
            &|w, r| over_blue(w, r, mix, HALF_RED),
            READ_STEPS,
        );
    }
}

/// 矩形の切り抜き (4,4)-(28,28) の中の青 (2,2) と `mix` の赤 (6,6)、切り抜きの外の黄 (30,30)。
/// 返すのは [青, 赤, 黄]（切り抜きは `n` に入れない）。
fn clipped(world: &mut World, root: Entity, mix: MixMode) -> Vec<Entity> {
    let clip = with_clip(Some(ClipShape::Rectangle));
    let c = node(world, root, clip, 4.0, 4.0, 24.0);
    vec![
        item(world, c, 2.0, 2.0, BLUE),
        mixed(world, c, 6.0, 6.0, RED, mix),
        item(world, root, 30.0, 30.0, YELLOW),
    ]
}

#[test]
fn composites_acting_outside_their_range_match_full_bytes() {
    // 切り抜きの中の下の画素は消されるので、下の件を変えても絵は変わらない
    let mut steps = READ_STEPS.to_vec();
    steps[2].1 = Want::Hidden;
    for mode in [
        D2D1_COMPOSITE_MODE_SOURCE_IN,
        D2D1_COMPOSITE_MODE_SOURCE_COPY,
    ] {
        let mix = MixMode::Composite(mode);
        check_frames(BOTH, false, &|w, r| clipped(w, r, mix), &steps);
    }
}

/// 層の節 `layer` (4,4)-(28,28) の中の青 (2,2) と `BlendAtop` の赤 (6,6)、層の外の黄 (30,30)。
fn atop_in(world: &mut World, root: Entity, layer: impl Bundle) -> Vec<Entity> {
    let l = node(world, root, Visual::default(), 4.0, 4.0, 24.0);
    world.entity_mut(l).insert(layer);
    vec![
        item(world, l, 2.0, 2.0, BLUE),
        mixed(world, l, 6.0, 6.0, RED, ATOP),
        item(world, root, 30.0, 30.0, YELLOW),
    ]
}

#[test]
fn blend_atop_inside_an_opacity_layer_matches_full_bytes() {
    let faded = || Visual {
        opacity: 0.5,
        ..Default::default()
    };
    check_frames(BOTH, false, &|w, r| atop_in(w, r, faded()), READ_STEPS);
}

#[test]
fn blend_atop_inside_a_geometry_clip_matches_full_bytes() {
    let clip = || with_clip(Some(ClipShape::rounded_rectangle(5.0)));
    check_frames(BOTH, false, &|w, r| atop_in(w, r, clip()), READ_STEPS);
}

/// 拡大 1 で整数の位置の `SOURCE_OVER` のまとめは近道（不透明度 1 の層）を通る。
#[test]
fn blend_atop_inside_a_shortcut_group_matches_full_bytes() {
    let group = || VisualGroup::new(MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_OVER));
    check_frames(BOTH, false, &|w, r| atop_in(w, r, group()), READ_STEPS);
}

/// 下の青 (4,4) と、`BlendAtop` で重ねるまとめ (8,8)-(24,24) の中の赤 (0,0)・緑 (6,6)、離れた黄 (30,30)。
/// 返すのは [青, まとめ, 黄, 赤]。
fn atop_group(world: &mut World, root: Entity) -> Vec<Entity> {
    let blue = item(world, root, 4.0, 4.0, BLUE);
    let g = node(world, root, Visual::default(), 8.0, 8.0, 16.0);
    world.entity_mut(g).insert(VisualGroup::new(ATOP));
    let red = item(world, g, 0.0, 0.0, RED);
    item(world, g, 6.0, 6.0, GREEN);
    let yellow = item(world, root, 30.0, 30.0, YELLOW);
    vec![blue, g, yellow, red]
}

#[test]
fn group_composited_with_blend_atop_matches_full_bytes() {
    let mut steps = READ_STEPS.to_vec();
    steps.push((
        "まとめの中の子の中身を変える",
        Want::Partial,
        |w, n| {
            w.entity_mut(n[4])
                .insert(solid(rect(0.0, 0.0, 8.0, 8.0), YELLOW));
        },
    ));
    check_frames(BOTH, false, &atop_group, &steps);
}

/// 矩形の切り抜き (8,8)-(32,32) の中の動かす中身に、青 (2,2) と `mix` の半透明の赤 (6,6)。
/// 返すのは [切り抜き, 中身]。
fn scroll_box(world: &mut World, root: Entity, mix: MixMode) -> Vec<Entity> {
    let clip = node(
        world,
        root,
        with_clip(Some(ClipShape::Rectangle)),
        8.0,
        8.0,
        24.0,
    );
    let content = node(world, clip, Visual::default(), 0.0, 0.0, 24.0);
    item(world, content, 2.0, 2.0, BLUE);
    mixed(world, content, 6.0, 6.0, HALF_RED, mix);
    vec![clip, content]
}

fn scroll_up(want: Want) -> [(&'static str, Want, Change); 1] {
    [("中身を上へ 4 動かす", want, |w, n| {
        w.entity_mut(n[2]).insert(at(0.0, -4.0, 24.0, 24.0));
    })]
}

#[test]
fn integer_move_of_a_dissolve_subtree_is_redrawn_without_copy() {
    for mix in [DISSOLVE, DISSOLVE_ATOP] {
        check_frames(
            BOTH,
            false,
            &|w, r| scroll_box(w, r, mix),
            &scroll_up(Want::Partial),
        );
    }
    // 較正: ほかのブレンドは下の画素を読んでも写しの道を取る
    let multiply = MixMode::Blend(D2D1_BLEND_MODE_MULTIPLY);
    for mix in [multiply, ATOP] {
        check_frames(
            BOTH,
            false,
            &|w, r| scroll_box(w, r, mix),
            &scroll_up(Want::Shift(1)),
        );
    }
}

/// `parent` の下に `(x, y)` の `side` 四方の半透明の `DISSOLVE` の件。
fn dotted(world: &mut World, parent: Entity, x: f32, y: f32, side: f32) -> Entity {
    let content = VisualDrawContent {
        mix_mode: DISSOLVE,
        ..solid(rect(0.0, 0.0, side, side), HALF_RED)
    };
    let parts = (Visual::default(), at(x, y, side, side), content);
    world.spawn((parts, ChildOf(parent))).id()
}

/// まとめ (8,8) の中の、左端の青 (0,8) と、それが一部に掛かる `DISSOLVE` の絵 (4,4)。返すのは [まとめ, 青]。
fn edge_group(world: &mut World, root: Entity, mix: MixMode) -> Vec<Entity> {
    let g = node(world, root, Visual::default(), 8.0, 8.0, 24.0);
    world.entity_mut(g).insert(VisualGroup::new(mix));
    let edge = item(world, g, 0.0, 8.0, BLUE);
    dotted(world, g, 4.0, 4.0, 16.0);
    vec![g, edge]
}

#[test]
fn dissolve_in_a_group_whose_corner_moves_matches_full_bytes() {
    // 100% の `SOURCE_OVER` は近道を通る。乗算はどの倍率でも 1 枚へ描く
    for mix in [
        MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_OVER),
        MixMode::Blend(D2D1_BLEND_MODE_MULTIPLY),
    ] {
        check_frames(
            BOTH,
            false,
            &|w, r| edge_group(w, r, mix),
            &[
                ("左端の絵を左へ動かす", Want::Partial, |w, n| {
                    w.entity_mut(n[2]).insert(at(-3.0, 8.0, 8.0, 8.0));
                }),
                (
                    "左端の絵を小数の位置へ動かす",
                    Want::Partial,
                    |w, n| {
                        w.entity_mut(n[2]).insert(at(-1.5, 6.25, 8.0, 8.0));
                    },
                ),
                ("左端の絵を隠す", Want::Partial, |w, n| {
                    w.entity_mut(n[2]).insert(Visual {
                        is_visible: false,
                        ..Default::default()
                    });
                }),
            ],
        );
    }
}

/// 小数の位置の `DISSOLVE` の絵と回転した `DISSOLVE` の絵と、上に重ねる青。返すのは [小数, 回転, 青]。
fn slanted(world: &mut World, root: Entity) -> Vec<Entity> {
    let fractional = dotted(world, root, 3.5, 5.25, 16.0);
    let turned = dotted(world, root, 19.0, 17.0, 16.0);
    world.entity_mut(turned).insert(rotated(0.4));
    vec![fractional, turned, item(world, root, 30.0, 2.0, BLUE)]
}

#[test]
fn partly_redrawn_fractional_and_rotated_dissolve_matches_full_bytes() {
    check_frames(
        BOTH,
        false,
        &slanted,
        &[
            (
                "小数の位置の絵の一部に掛ける",
                Want::Partial,
                |w, n| {
                    w.entity_mut(n[3]).insert(at(11.0, 9.0, 8.0, 8.0));
                },
            ),
            ("掛けたまま動かす", Want::Partial, |w, n| {
                w.entity_mut(n[3]).insert(at(6.5, 13.5, 8.0, 8.0));
            }),
            (
                "回転した絵の一部へ動かす",
                Want::Partial,
                |w, n| {
                    w.entity_mut(n[3]).insert(at(22.0, 20.0, 8.0, 8.0));
                },
            ),
            ("離す", Want::Partial, |w, n| {
                w.entity_mut(n[3]).insert(at(30.0, 2.0, 8.0, 8.0));
            }),
        ],
    );
}

/// 描き直しの計画は `DISSOLVE` の絵を丸ごと囲むので、絵を途中で切る矩形は手で渡す。
#[test]
fn redrawing_a_part_of_a_dissolve_picture_matches_full_bytes() {
    let mut world = World::new();
    let root = world
        .spawn((Visual::default(), at(0.0, 0.0, 40.0, 40.0)))
        .id();
    slanted(&mut world, root);
    let commands = tree_commands(&mut world, root, None);
    let cuts = vec![px(7, 9, 18, 20), px(22, 25, 29, 34)];
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        for &s in BOTH {
            let size = (40.0 * s).ceil() as u32;
            let scale = windows_numerics::Matrix3x2::scale(s, s);
            let dc = warp_dc();
            let mut comp = composite_in(&dc, (size, size), mode);
            comp.compose(&dc, scale, None, &commands).unwrap();
            let entries = entries(&commands, scale, (size, size)).expect("項の列");
            let plan = partial(cuts.clone(), vec![]);
            comp.compose_partial(&dc, scale, None, &commands, &entries, &plan)
                .unwrap();
            let got = comp.read_all(warp_device()).unwrap();
            let want = full_bytes(mode, size, s, None, &commands);
            assert_same(&got, &want, size, &format!("{mode:?}・拡大 {s}"));
        }
    }
}
