//! 重ね方の語の画素を、節を D2D の合成モードで直に組んで WARP で描き比べる檻。

use areka_emo_compose::{BindSet, Composer, CompositeRule, Mix, PatternState, PlanItem};
use bevy_ecs::prelude::*;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COMPOSITE_MODE, D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY, D2D1_COMPOSITE_MODE_SOURCE_COPY,
};
use windows_numerics::Matrix3x2;
use wintf::ecs::{MixMode, Visual, VisualDrawContent, render_tree_offscreen, warp_d2d_device};

use crate::draw_nodes::{DrawNodes, place};
use crate::gpu_atlas::GpuAtlas;
use crate::offscreen::draw_methods_warp_tests::Scene;

/// `replace` の面（番号）と着せ替え。全域・範囲・コマ・着せ替え（最初の element の `replace` は新しい層に読み替わるので外す）。
const REPLACE_SURFACES: [(u32, Option<u32>); 6] = [
    (1003, None),
    (1103, None),
    (2003, None),
    (2103, None),
    (3003, Some(135)),
    (3103, Some(136)),
];

const SCALES: [f32; 3] = [1.0, 1.25, 1.5];

/// 計画を節へ写し、`BOUNDED_SOURCE_COPY` の葉を `mode` に差し替えて拡大 `s` で描いた乗算済み BGRA。
fn draw_with(
    gpu: &mut GpuAtlas,
    plan: &areka_emo_compose::DrawPlan,
    s: f32,
    mode: D2D1_COMPOSITE_MODE,
) -> Vec<u8> {
    let (w, h) = (plan.extent.w, plan.extent.h);
    let mut world = World::new();
    let root = world.spawn((Visual::default(), place(0, 0, w, h))).id();
    DrawNodes::new(root)
        .sync(&mut world, gpu, plan)
        .expect("節へ写す");
    let mut q = world.query::<&mut VisualDrawContent>();
    for mut c in q.iter_mut(&mut world) {
        if c.mix_mode == MixMode::Composite(D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY) {
            c.mix_mode = MixMode::Composite(mode);
        }
    }
    let size = ((w as f32 * s).ceil() as u32, (h as f32 * s).ceil() as u32);
    render_tree_offscreen(gpu.device(), &mut world, root, size, Matrix3x2::scale(s, s))
        .expect("画面の外へ描く")
        .bytes
}

#[test]
fn draw_methods_replace_equals_bounded_source_copy_with_range_clip_on_warp() {
    let scene = Scene::new();
    let device = warp_d2d_device().expect("WARP の装置");
    let mut gpu = GpuAtlas::new(&device, &scene.atlas).expect("GPU の絵");
    let mut composer = Composer::new();
    let mut ranged = 0;
    for (surface, bind) in REPLACE_SURFACES {
        let binds = bind.map_or_else(BindSet::default, |b| BindSet::from_ids([b]));
        let plan = composer
            .plan(
                &scene.world,
                &scene.atlas,
                surface,
                &binds,
                &PatternState::default(),
            )
            .expect("計画");
        assert!(
            plan.items.iter().any(|i| matches!(
                i,
                PlanItem::Image {
                    mix: Mix::Composite(CompositeRule::BoundedSourceCopy),
                    ..
                } | PlanItem::GroupBegin {
                    mix: Mix::Composite(CompositeRule::BoundedSourceCopy),
                    ..
                }
            )),
            "面 {surface} は replace を持つ"
        );
        ranged += plan
            .items
            .iter()
            .filter(|i| {
                matches!(
                    i,
                    PlanItem::Image {
                        mix: Mix::Composite(CompositeRule::BoundedSourceCopy),
                        range: Some(_),
                        ..
                    }
                )
            })
            .count();
        for s in SCALES {
            let today = draw_with(&mut gpu, &plan, s, D2D1_COMPOSITE_MODE_SOURCE_COPY);
            let bounded = draw_with(&mut gpu, &plan, s, D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY);
            assert!(
                today == bounded,
                "面 {surface} 拡大 {s}: 違う画素 {} 個",
                today
                    .chunks(4)
                    .zip(bounded.chunks(4))
                    .filter(|(a, b)| a != b)
                    .count()
            );
        }
    }
    assert!(ranged > 0, "範囲の切り抜きを持つ replace を描いていない");
}
