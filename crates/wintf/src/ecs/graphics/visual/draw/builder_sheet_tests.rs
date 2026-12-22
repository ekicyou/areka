//! `build` が決めるまとめの 1 枚の範囲（`GroupLayer::local_aabb`）の純粋なテスト（工場だけ・装置なし）。

use super::super::*;
use super::builder::*;
use super::builder_tests::*;
use crate::bindings::{D2D1_COMPOSITE_MODE_DESTINATION_IN, D2D1_INTERPOLATION_MODE_LINEAR};
use crate::ecs::graphics::ClipShape;
use crate::ecs::graphics::visual::placement::invert;
use crate::numerics::*;
use bevy_ecs::system::SystemState;
use windows_numerics::{Matrix3x2, Vector2};

const CUT: MixMode = MixMode::Composite(D2D1_COMPOSITE_MODE_DESTINATION_IN);

/// 横に `degrees` 度のせん断（`x' = x + y·tan`）。
fn shear(degrees: f32) -> Transform2D {
    Transform2D {
        mat: Matrix3x2 {
            m21: degrees.to_radians().tan(),
            ..Matrix3x2::identity()
        },
        ..Transform2D::identity()
    }
}

fn scale(x: f32, y: f32) -> Transform2D {
    Transform2D {
        scale: Vector2 { x, y },
        ..Transform2D::identity()
    }
}

fn rotation(degrees: f32) -> Transform2D {
    Transform2D {
        rotation: degrees.to_radians(),
        ..Transform2D::identity()
    }
}

/// `parent` の下の `(x, y)` に、`transform` で変形したまとめの節。
fn sheet(
    world: &mut World,
    parent: Entity,
    (x, y): (f32, f32),
    transform: Transform2D,
    group_: VisualGroup,
) -> Entity {
    let e = group(world, parent, Visual::default(), at(x, y, 0.0, 0.0));
    world
        .entity_mut(e)
        .insert((VisualTransform(transform), group_));
    e
}

fn plain() -> VisualGroup {
    VisualGroup::new(MixMode::default())
}

/// 節 `e` のまとめの命令。
fn layer_of(out: &[DrawCommand], e: Entity) -> &GroupLayer {
    out.iter()
        .find_map(|c| match c {
            DrawCommand::PushGroup(g) if g.entity == e => Some(g),
            _ => None,
        })
        .unwrap_or_else(|| panic!("まとめの命令が要る: {:?}", shape(out)))
}

/// `sheet` が `contents` を全部含み、外向きの丸めの 1 画素より大きくない。
fn assert_fits(sheet: Aabb, contents: Aabb, what: &str) {
    let outset = [
        contents.left() - sheet.left(),
        contents.top() - sheet.top(),
        sheet.right() - contents.right(),
        sheet.bottom() - contents.bottom(),
    ];
    assert!(
        outset.iter().all(|d| (-0.05..=1.0).contains(d)),
        "{what}: 1 枚 {sheet:?}, 中身 {contents:?}"
    );
}

#[test]
fn sheared_or_rotated_sheet_is_no_larger_than_its_contents() {
    let viewport = Aabb::new(0.0, 0.0, 4000.0, 1000.0);
    for (what, transform) in [
        ("30 度の回転", rotation(30.0)),
        ("81 度のせん断", shear(81.0)),
        ("89 度のせん断", shear(89.0)),
        ("89.9 度のせん断", shear(89.9)),
    ] {
        let mut world = World::new();
        let root = world.spawn(Visual::default()).id();
        let g = sheet(&mut world, root, (100.0, 0.0), transform, plain());
        leaf(&mut world, g, 0.0, 0.0);
        // 自分の変形（2 倍）を持つ子の下の節: まとめの局所では (30, 10)-(38, 18)。
        let child = group(&mut world, g, Visual::default(), at(20.0, 10.0, 0.0, 0.0));
        world
            .entity_mut(child)
            .insert(VisualTransform(scale(2.0, 2.0)));
        leaf(&mut world, child, 5.0, 0.0);
        // まとめの後ろの節は 1 枚に入らない。
        leaf(&mut world, root, 3000.0, 500.0);
        let out = flatten(&mut world, root, viewport);
        let layer = layer_of(&out, g);
        assert_fits(layer.local_aabb, Aabb::new(0.0, 0.0, 38.0, 18.0), what);
        assert_eq!(
            layer.world_aabb,
            world
                .get::<WorldVisual>(g)
                .unwrap()
                .subtree_world_aabb
                .intersect(viewport),
            "{what}: 中身の範囲は変えない"
        );
    }
}

#[test]
fn the_sheet_counts_the_groups_own_content() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let g = leaf(&mut world, root, 0.0, 0.0);
    world
        .entity_mut(g)
        .insert((VisualTransform(shear(85.0)), plain()));
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(layer_of(&out, g).local_aabb, Aabb::new(0.0, 0.0, 4.0, 4.0));
}

#[test]
fn the_visible_range_still_cuts_a_sheared_sheet() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let g = sheet(&mut world, root, (0.0, 0.0), rotation(45.0), plain());
    leaf(&mut world, g, 0.0, 0.0);
    leaf(&mut world, g, 1000.0, 0.0);
    let viewport = Aabb::new(0.0, 0.0, 50.0, 50.0);
    let layer = layer_of(&flatten(&mut world, root, viewport), g).local_aabb;
    // 見える範囲の対角線の長さ（約 70.7）まで。
    assert_fits(layer, Aabb::new(0.0, 0.0, 70.710_68, 4.0), "見える範囲");
}

#[test]
fn a_sampled_sheared_sheet_ends_exactly_at_the_edges_of_its_contents() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let group_ = VisualGroup {
        sampling: Some(D2D1_INTERPOLATION_MODE_LINEAR),
        ..plain()
    };
    let g = sheet(&mut world, root, (13.3, 7.7), shear(60.0), group_);
    leaf(&mut world, g, 0.0, 0.0);
    leaf(&mut world, g, 60.0, 30.0);
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(
        layer_of(&out, g).local_aabb,
        Aabb::new(0.0, 0.0, 64.0, 34.0)
    );
}

#[test]
fn nested_sheets_are_cut_each_in_its_own_space() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let outer = sheet(&mut world, root, (0.0, 0.0), shear(80.0), plain());
    leaf(&mut world, outer, 0.0, 0.0);
    let inner = sheet(&mut world, outer, (10.0, 20.0), scale(0.5, 0.5), plain());
    leaf(&mut world, inner, 6.0, 0.0);
    leaf(&mut world, outer, 50.0, 0.0);
    let out = flatten(&mut world, root, INFINITE);
    let outer = layer_of(&out, outer).local_aabb;
    assert_fits(outer, Aabb::new(0.0, 0.0, 54.0, 22.0), "外");
    let inner = layer_of(&out, inner).local_aabb;
    assert_fits(inner, Aabb::new(6.0, 0.0, 10.0, 4.0), "中");
}

#[test]
fn a_transparent_child_group_keeps_its_range_in_a_sheared_sheet() {
    for with_visible in [true, false] {
        let mut world = World::new();
        let root = world.spawn(Visual::default()).id();
        let g = sheet(
            &mut world,
            root,
            (0.0, 0.0),
            shear(85.0),
            VisualGroup::new(CUT),
        );
        let hidden = VisualGroup {
            opacity: 0.0,
            ..plain()
        };
        let hidden = sheet(&mut world, g, (0.0, 0.0), Transform2D::identity(), hidden);
        leaf(&mut world, hidden, 10.0, 0.0);
        if with_visible {
            leaf(&mut world, g, 0.0, 0.0);
        }
        let out = flatten(&mut world, root, INFINITE);
        let left = if with_visible { 0.0 } else { 10.0 };
        assert_fits(
            layer_of(&out, g).local_aabb,
            Aabb::new(left, 0.0, 14.0, 4.0),
            "透明な子",
        );
    }
}

#[test]
fn an_erasing_sheet_without_visible_contents_stays_as_one_small_sheet() {
    // 外接矩形は見える範囲に掛かるが、せん断した中身そのものは掛からない。
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let cut = VisualGroup::new(CUT);
    let g = sheet(&mut world, root, (0.0, 0.0), shear(89.9), cut);
    leaf(&mut world, g, 0.0, 0.0);
    leaf(&mut world, g, 0.0, 96.0);
    let out = flatten(&mut world, root, Aabb::new(0.0, 50.0, 40.0, 90.0));
    assert_eq!(layer_of(&out, g).local_aabb, Aabb::new(0.0, 0.0, 1.0, 1.0));

    // 線に潰れた子だけを持つ。
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let g = sheet(&mut world, root, (0.0, 0.0), shear(89.9), cut);
    let flat = group(&mut world, g, Visual::default(), at(0.0, 0.0, 0.0, 0.0));
    world
        .entity_mut(flat)
        .insert(VisualTransform(scale(0.0, 1.0)));
    leaf(&mut world, flat, 0.0, 0.0);
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(layer_of(&out, g).local_aabb, Aabb::new(0.0, 0.0, 1.0, 1.0));
}

#[test]
fn contents_without_a_finite_range_leave_the_sheet_at_the_visible_range() {
    let sheet_with = |range: Option<Aabb>| {
        let mut world = World::new();
        let root = world.spawn(Visual::default()).id();
        let g = sheet(&mut world, root, (0.0, 0.0), rotation(45.0), plain());
        leaf(&mut world, g, 0.0, 0.0);
        let wide = leaf(&mut world, g, 0.0, 0.0);
        if let Some(range) = range {
            world.get_mut::<VisualDrawContent>(wide).unwrap().local_aabb = range;
        }
        let viewport = Aabb::new(-100.0, -100.0, 100.0, 100.0);
        layer_of(&flatten(&mut world, root, viewport), g).local_aabb
    };
    assert_fits(
        sheet_with(None),
        Aabb::new(0.0, 0.0, 4.0, 4.0),
        "較正: 有限の中身",
    );
    let half = 200.0 * std::f32::consts::FRAC_1_SQRT_2;
    assert_fits(
        sheet_with(Some(INFINITE)),
        Aabb::new(-half, -half, half, half),
        "無限の中身",
    );
}

#[test]
fn a_collapsed_sheared_group_is_culled() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let mut transform = shear(85.0);
    transform.scale.x = 0.0;
    let g = sheet(&mut world, root, (0.0, 0.0), transform, plain());
    leaf(&mut world, g, 0.0, 0.0);
    assert!(flatten(&mut world, root, INFINITE).is_empty());
}

#[test]
fn an_axis_aligned_sheet_is_the_outward_visible_range_without_looking_at_its_contents() {
    let mut wider = 0;
    for (transform, x) in [
        (Transform2D::identity(), 0.0),
        (Transform2D::identity(), 10.3),
        (scale(0.7, 1.3), 13.0),
        (scale(-1.1, 0.9), 13.0),
        (rotation(90.0), 13.0),
        (rotation(180.0), 7.7),
    ] {
        let mut world = World::new();
        let root = world.spawn(Visual::default()).id();
        let g = sheet(&mut world, root, (x, 5.1), transform, plain());
        let a = leaf(&mut world, g, 0.0, 0.0);
        let b = leaf(&mut world, g, 7.0, 3.0);
        let out = flatten(&mut world, root, INFINITE);
        let of = |e| *world.get::<WorldVisual>(e).unwrap();
        let (gw, aw, bw) = (of(g), of(a), of(b));
        let visible = gw
            .subtree_world_aabb
            .transform(invert(gw.world_mat).unwrap());
        let range = Aabb::new(
            visible.left().floor(),
            visible.top().floor(),
            visible.right().ceil(),
            visible.bottom().ceil(),
        );
        let boxed = |e, w: WorldVisual| {
            let r = w.content_world_aabb;
            draw(e, r.left(), r.top(), r.right(), r.bottom())
        };
        assert_eq!(
            shape(&out),
            vec![
                format!("push_group {:?} {range:?}", MixMode::default()),
                boxed(a, aw),
                boxed(b, bw),
                "pop_group".into(),
            ]
        );
        // 較正: 中身の大きさで切ると、誤差で足された 1 列が消えて違う範囲になる形を含む。
        wider += usize::from(range != Aabb::new(0.0, 0.0, 11.0, 7.0));
    }
    assert!(wider > 0);
}

#[test]
fn a_segment_cuts_its_sheet_the_same_as_the_root_does() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let g = sheet(&mut world, root, (300.5, 200.25), shear(80.0), plain());
    leaf(&mut world, g, 0.0, 0.0);
    leaf(&mut world, g, 20.0, 10.0);
    let visited = fill(&mut world, root);
    let mut state: SystemState<Query<NodeData>> = SystemState::new(&mut world);
    let nodes = state.get(&world).unwrap();
    let mut out = Vec::new();
    build(
        &mut out,
        &factory(),
        &unit_rect(),
        INFINITE,
        &nodes,
        &TreeFrame::Segment {
            owner: g,
            owner_name: None,
            origin_px: (450, 300),
            to_px: Matrix3x2::scale(1.5, 1.5),
        },
        &visited,
    );
    assert_fits(
        layer_of(&out, g).local_aabb,
        Aabb::new(0.0, 0.0, 24.0, 14.0),
        "部分の列",
    );
}

fn sampled() -> VisualGroup {
    VisualGroup {
        sampling: Some(D2D1_INTERPOLATION_MODE_LINEAR),
        ..plain()
    }
}

#[test]
fn a_sampled_sheet_takes_over_the_one_crop_of_everything_inside() {
    let quarter = rotation(90.0);
    for transform in [scale(3.0, 3.0), scale(-3.0, 2.0), rotation(30.0), quarter] {
        let mut world = World::new();
        let root = world.spawn(Visual::default()).id();
        let g = sheet(&mut world, root, (50.5, 40.25), transform, sampled());
        let clip = group(&mut world, g, clipped(), at(1.25, 1.0, 10.0, 2.5));
        let a = leaf(&mut world, clip, -1.25, -1.0);
        let b = leaf(&mut world, clip, 4.0, 0.0);
        let visited = fill(&mut world, root);
        let mut state: SystemState<Query<NodeData>> = SystemState::new(&mut world);
        let nodes = state.get(&world).unwrap();
        for frame in [
            TreeFrame::Root {
                root,
                root_name: None,
            },
            TreeFrame::Segment {
                owner: g,
                owner_name: None,
                origin_px: (30, 20),
                to_px: Matrix3x2::scale(1.5, 1.5),
            },
        ] {
            let mut out = Vec::new();
            build(
                &mut out,
                &factory(),
                &unit_rect(),
                INFINITE,
                &nodes,
                &frame,
                &visited,
            );
            let drawn: Vec<Entity> = out
                .iter()
                .filter_map(|c| match c {
                    DrawCommand::Draw(d) => Some(d.entity),
                    _ => None,
                })
                .collect();
            assert_eq!(drawn, [a, b]);
            assert_eq!(out.len(), 4, "切り抜きの命令は出ない: {:?}", shape(&out));
            let layer = layer_of(&out, g);
            assert_eq!(layer.local_aabb, Aabb::new(1.0, 1.0, 10.0, 4.0));
            let (crop, want) = (layer.crop.unwrap(), Aabb::new(1.25, 1.0, 10.0, 3.5));
            let off = [
                crop.left() - want.left(),
                crop.top() - want.top(),
                crop.right() - want.right(),
                crop.bottom() - want.bottom(),
            ];
            assert!(off.iter().all(|d| d.abs() < 1e-3), "{crop:?}");
        }
    }
}

#[test]
fn a_clip_that_does_not_frame_the_whole_sampled_sheet_stays_a_clip() {
    type Change = fn(&mut World, Entity, Entity);
    let build_with = |group_: VisualGroup, change: Change| {
        let mut world = World::new();
        let root = world.spawn(Visual::default()).id();
        let g = sheet(&mut world, root, (0.0, 0.0), scale(2.0, 2.0), group_);
        let clip = group(&mut world, g, clipped(), at(1.0, 1.0, 2.0, 2.0));
        leaf(&mut world, clip, -1.0, -1.0);
        change(&mut world, g, clip);
        let out = flatten(&mut world, root, INFINITE);
        let clips = out.iter().filter(|c| {
            matches!(
                c,
                DrawCommand::PushClipRect(_) | DrawCommand::PushClipGeometry(_)
            )
        });
        let layer = layer_of(&out, g);
        (clips.count(), layer.crop.is_some(), layer.local_aabb)
    };
    let (cut, whole) = (Aabb::new(1.0, 1.0, 3.0, 3.0), Aabb::new(0.0, 0.0, 4.0, 4.0));
    let nothing: Change = |_, _, _| {};
    assert_eq!(build_with(sampled(), nothing), (0, true, cut), "較正");
    assert_eq!(build_with(plain(), nothing), (1, false, whole), "補間なし");
    let changes: [(&str, Change); 4] = [
        ("兄弟が在る", |world, g, _| {
            leaf(world, g, 0.0, 0.0);
        }),
        ("まとめが自分の中身を持つ", |world, g, clip| {
            let picture = world.get::<Children>(clip).unwrap()[0];
            let content = world.get::<VisualDrawContent>(picture).unwrap().clone();
            world.entity_mut(g).insert(content);
        }),
        ("傾いた切り抜き", |world, _, clip| {
            let tilted = VisualTransform(rotation(10.0));
            world.entity_mut(clip).insert(tilted);
        }),
        ("角丸の切り抜き", |world, _, clip| {
            world.get_mut::<Visual>(clip).unwrap().clip =
                Some(ClipShape::RoundedRectangle { radius: 1.0 });
        }),
    ];
    for (what, change) in changes {
        let (clips, lifted, _) = build_with(sampled(), change);
        assert_eq!((clips, lifted), (1, false), "{what}");
    }
}
