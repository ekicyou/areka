//! `build` の不透明度の層の純粋なテスト（工場だけ・装置なし）。

use super::super::*;
use super::builder_tests::*;
use crate::bindings::{
    D2D1_COMPOSITE_MODE_DESTINATION_IN, D2D1_INTERPOLATION_MODE,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_LINEAR,
};
use crate::numerics::*;

/// 不透明度つき・切り抜きなしの節。
fn faded(opacity: f32) -> Visual {
    let mut v = Visual::default();
    v.set_opacity(opacity);
    v
}

fn push_opacity(opacity: f32, l: f32, t: f32, r: f32, b: f32) -> String {
    format!("push_opacity {} {:?}", opacity, Aabb::new(l, t, r, b))
}

#[test]
fn opacity_layer_wraps_clip_draw_and_pops_in_reverse() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let mut v = clipped();
    v.set_opacity(0.5);
    let g = group(&mut world, root, v, at(10.0, 10.0, 20.0, 20.0));
    let c = leaf(&mut world, g, 0.0, 0.0);
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(
        shape(&out),
        vec![
            push_opacity(0.5, 10.0, 10.0, 14.0, 14.0),
            push_rect(10.0, 10.0, 30.0, 30.0),
            draw(c, 10.0, 10.0, 14.0, 14.0),
            "pop_rect".into(),
            "pop_opacity".into(),
        ]
    );
}

#[test]
fn opaque_node_emits_no_layer() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let g = group(&mut world, root, faded(1.0), at(0.0, 0.0, 0.0, 0.0));
    let c = leaf(&mut world, g, 0.0, 0.0);
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(shape(&out), vec![draw(c, 0.0, 0.0, 4.0, 4.0)]);
}

#[test]
fn root_opacity_emits_no_layer() {
    let mut world = World::new();
    let root = world.spawn(faded(0.5)).id();
    let c = leaf(&mut world, root, 0.0, 0.0);
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(shape(&out), vec![draw(c, 0.0, 0.0, 4.0, 4.0)]);
}

#[test]
fn nested_and_sibling_layers_close_at_depth_returns() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let g = group(&mut world, root, faded(0.5), at(0.0, 0.0, 0.0, 0.0));
    let a = group(&mut world, g, faded(0.25), at(0.0, 0.0, 0.0, 0.0));
    let ca = leaf(&mut world, a, 0.0, 0.0);
    let b = group(&mut world, g, faded(0.75), at(10.0, 0.0, 0.0, 0.0));
    let cb = leaf(&mut world, b, 0.0, 0.0);
    let after = leaf(&mut world, root, 20.0, 0.0); // 深さが 3 → 1 へ戻る
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(
        shape(&out),
        vec![
            push_opacity(0.5, 0.0, 0.0, 14.0, 4.0),
            push_opacity(0.25, 0.0, 0.0, 4.0, 4.0),
            draw(ca, 0.0, 0.0, 4.0, 4.0),
            "pop_opacity".into(),
            push_opacity(0.75, 10.0, 0.0, 14.0, 4.0),
            draw(cb, 10.0, 0.0, 14.0, 4.0),
            "pop_opacity".into(),
            "pop_opacity".into(),
            draw(after, 20.0, 0.0, 24.0, 4.0),
        ]
    );
}

#[test]
fn layer_range_is_subtree_bounds_within_outer_clip() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let clip = group(&mut world, root, clipped(), at(0.0, 0.0, 10.0, 10.0));
    let g = group(&mut world, clip, faded(0.5), at(0.0, 0.0, 0.0, 0.0));
    let c = leaf(&mut world, g, 8.0, 0.0);
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(
        shape(&out),
        vec![
            push_rect(0.0, 0.0, 10.0, 10.0),
            push_opacity(0.5, 8.0, 0.0, 10.0, 4.0),
            draw(c, 8.0, 0.0, 12.0, 4.0),
            "pop_opacity".into(),
            "pop_rect".into(),
        ]
    );
}

#[test]
fn empty_layer_range_culls_the_subtree() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    // 部分木が viewport の外。
    let out_of_view = group(&mut world, root, faded(0.5), at(100.0, 0.0, 0.0, 0.0));
    leaf(&mut world, out_of_view, 0.0, 0.0);
    // 中身の無い部分木（外接矩形が空）。
    let g = group(&mut world, root, faded(0.5), at(0.0, 0.0, 0.0, 0.0));
    group(&mut world, g, Visual::default(), at(0.0, 0.0, 0.0, 0.0));
    let kept = leaf(&mut world, root, 0.0, 0.0);
    let out = flatten(&mut world, root, Aabb::new(0.0, 0.0, 50.0, 50.0));
    assert_eq!(shape(&out), vec![draw(kept, 0.0, 0.0, 4.0, 4.0)]);
}

/// `parent` の下の、`mix`・`opacity` のまとめの節。
fn sheet(world: &mut World, parent: Entity, mix: MixMode, opacity: f32) -> Entity {
    let e = group(world, parent, Visual::default(), at(0.0, 0.0, 0.0, 0.0));
    world.entity_mut(e).insert(VisualGroup {
        opacity,
        ..VisualGroup::new(mix)
    });
    e
}

const CUT: MixMode = MixMode::Composite(D2D1_COMPOSITE_MODE_DESTINATION_IN);

#[test]
fn transparent_source_over_group_is_skipped_but_keeps_its_range_in_the_parent() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let outer = sheet(&mut world, root, CUT, 1.0);
    let hidden = sheet(&mut world, outer, MixMode::default(), 0.0);
    leaf(&mut world, hidden, 10.0, 0.0);
    let kept = leaf(&mut world, outer, 0.0, 0.0);
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(
        shape(&out),
        vec![
            format!("push_group {CUT:?} {:?}", Aabb::new(0.0, 0.0, 14.0, 4.0)),
            draw(kept, 0.0, 0.0, 4.0, 4.0),
            "pop_group".into(),
        ]
    );
}

#[test]
fn transparent_group_of_another_mix_is_not_skipped() {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let g = sheet(&mut world, root, CUT, 0.0);
    let c = leaf(&mut world, g, 0.0, 0.0);
    let out = flatten(&mut world, root, INFINITE);
    assert_eq!(
        shape(&out),
        vec![
            format!("push_group {CUT:?} {:?}", Aabb::new(0.0, 0.0, 4.0, 4.0)),
            draw(c, 0.0, 0.0, 4.0, 4.0),
            "pop_group".into(),
        ]
    );
}

#[test]
fn group_command_carries_the_clamped_opacity_and_the_sampling() {
    for (given, expected) in [(f32::NAN, 1.0), (2.0, 1.0), (-1.0, 0.0), (0.25, 0.25)] {
        let mut world = World::new();
        let root = world.spawn(Visual::default()).id();
        let g = sheet(&mut world, root, CUT, given);
        world.get_mut::<VisualGroup>(g).unwrap().sampling =
            Some(D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
        leaf(&mut world, g, 0.0, 0.0);
        let out = flatten(&mut world, root, INFINITE);
        let Some(DrawCommand::PushGroup(layer)) = out.first() else {
            panic!("まとめの命令が要る: {out:?}");
        };
        assert_eq!(layer.opacity, expected, "{given}");
        assert_eq!(
            layer.sampling,
            Some(D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC)
        );
    }
}

/// 根の下の `(x, 0)` に横 `scale` 倍で置き、中身を `clip_x` の幅で切ったまとめの 1 枚の横の範囲。
fn sheet_x(
    sampling: Option<D2D1_INTERPOLATION_MODE>,
    x: f32,
    scale: f32,
    clip_x: (f32, f32),
) -> (f32, f32) {
    let mut world = World::new();
    let root = world.spawn(Visual::default()).id();
    let g = sheet(&mut world, root, MixMode::default(), 1.0);
    world.entity_mut(g).insert((
        at(x, 0.0, 0.0, 0.0),
        VisualTransform(Transform2D {
            scale: windows_numerics::Vector2 { x: scale, y: 1.0 },
            ..Transform2D::identity()
        }),
    ));
    world.get_mut::<VisualGroup>(g).unwrap().sampling = sampling;
    leaf(&mut world, g, 0.0, 0.0);
    let out = flatten(&mut world, root, Aabb::new(clip_x.0, 0.0, clip_x.1, 4.0));
    let Some(DrawCommand::PushGroup(layer)) = out.first() else {
        panic!("まとめの命令が要る: {out:?}");
    };
    (layer.local_aabb.left(), layer.local_aabb.right())
}

#[test]
fn sampled_sheet_gains_no_column_from_rounding_errors() {
    let linear = Some(D2D1_INTERPOLATION_MODE_LINEAR);
    let all = (-1000.0, 1000.0);
    let mut widened = 0;
    for (x, to) in [0.0, 1.0, 13.0]
        .into_iter()
        .flat_map(|x| (1..=12).map(move |to| (x, to as f32)))
    {
        assert_eq!(sheet_x(linear, x, to / 4.0, all), (0.0, 4.0), "{x} {to}");
        // 較正: 補間の指定の無いまとめは外向きに丸めたまま。
        widened += usize::from(sheet_x(None, x, to / 4.0, all) != (0.0, 4.0));
    }
    assert!(widened > 0);
}

#[test]
fn sampled_sheet_snaps_only_edges_within_the_tolerance_and_never_becomes_empty() {
    let linear = Some(D2D1_INTERPOLATION_MODE_LINEAR);
    let e = 1.0 / 512.0;
    let cases = [
        ((1.0 - e, 3.0 + e), (0.0, 4.0), (1.0, 3.0)),
        ((1.0 - 4.0 * e, 3.0 + 4.0 * e), (0.0, 4.0), (0.0, 4.0)),
        // 両方の辺が同じ整数に寄る細い切れ端は、大きさ 0 の 1 枚にしない。
        ((1.0 - e, 1.0 + e), (0.0, 2.0), (0.0, 2.0)),
    ];
    for (clip, plain, sampled) in cases {
        assert_eq!(sheet_x(None, 0.0, 1.0, clip), plain, "{clip:?}");
        assert_eq!(sheet_x(linear, 0.0, 1.0, clip), sampled, "{clip:?}");
    }
}
