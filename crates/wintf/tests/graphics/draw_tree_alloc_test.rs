//! 描画の木が変わらないフレーム（実の装置で 13 本を回す 1 フレーム）が、温まりの後に確保しないこと。
//!
//! 窓は HWND の無い `Window` の部品だけ（画面に出さない）。持ち主の下に中身を持つ節を 2 つ置く。

use alloc_count_kit::{AllocSession, AllocTally};
use bevy_ecs::prelude::*;
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::layout::{Arrangement, Size as LayoutSize};
use wintf::ecs::world::EcsWorld;
use wintf::ecs::{DrawTree, GraphicsCore, Visual, VisualDrawContent, Window, WucGraphicsResource};
use wintf::numerics::{Aabb, RectF};

use crate::bindings::{ID2D1Device, ID2D1DeviceContext};

const WARM_UP: usize = 8;
const COUNTED: usize = 16;

fn content(core: &GraphicsCore) -> VisualDrawContent {
    let dc: &ID2D1DeviceContext = core
        .device_context()
        .expect("device context")
        .as_interface();
    // SAFETY: COM 境界。`dc` はこのテストが持つ生きた D2D の装置の文脈で、`CreateCommandList` はポインタを取らず新しいリストを返すだけ。
    let list = D2D1CommandList::new(unsafe { dc.CreateCommandList() }.expect("command list"));
    list.close().expect("close");
    VisualDrawContent::new(
        Aabb(RectF {
            left: 0.0,
            top: 0.0,
            right: 4.0,
            bottom: 4.0,
        }),
        list,
    )
}

fn stage() -> (EcsWorld, Entity) {
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    let core = GraphicsCore::new().expect("GraphicsCore");
    let wuc = WucGraphicsResource::new(
        core.d2d_device()
            .expect("d2d")
            .as_interface::<ID2D1Device>(),
    )
    .expect("WUC");
    let nodes = [content(&core), content(&core)];
    world.insert_resource(core);
    world.insert_resource(wuc);
    let window = world.spawn(Window::default()).id();
    let owner = world
        .spawn((
            Visual::default(),
            Arrangement {
                size: LayoutSize {
                    width: 32.0,
                    height: 32.0,
                },
                ..Default::default()
            },
            ChildOf(window),
        ))
        .id();
    for c in nodes {
        world.spawn((Visual::default(), c, ChildOf(owner)));
    }
    (ecs, owner)
}

fn count_frames(extra_at: Option<usize>) -> Vec<AllocTally> {
    crate::common::on_gpu_owner_thread(move || {
        let session = AllocSession::begin();
        let _diag_off = crate::diag_channels_off::DiagChannelsOff::install();
        let (mut ecs, owner) = stage();
        for _ in 0..WARM_UP {
            ecs.try_tick_world();
        }
        assert!(
            ecs.world().get::<DrawTree>(owner).is_some(),
            "温まりの後に持ち主が描画の木を持つ"
        );
        let tallies = (0..COUNTED)
            .map(|i| {
                let ((), tally) = session.window(|| {
                    ecs.try_tick_world();
                    if extra_at == Some(i) {
                        drop(std::hint::black_box(Box::new(0u64)));
                    }
                });
                tally
            })
            .collect::<Vec<_>>();
        let bad: Vec<usize> = (0..COUNTED)
            .filter(|i| tallies[*i].allocs != 0 || tallies[*i].reallocs != 0)
            .collect();
        if extra_at.is_none() && !bad.is_empty() {
            let mut sites = String::new();
            for i in 0..COUNTED {
                let budget = if bad.contains(&i) { 3 } else { 0 };
                let (_, _, taken) = session.window_with_sites(budget, || ecs.try_tick_world());
                for site in taken {
                    sites.push_str(&format!(
                        "\n--- フレーム {i}・{} バイト・{}\n{}",
                        site.size, site.thread, site.backtrace
                    ));
                }
            }
            panic!("描画の木が変わらないフレームの確保: {bad:?} {tallies:?}{sites}");
        }
        ecs.world_mut().clear_entities();
        tallies
    })
}

#[test]
fn unchanged_draw_tree_frames_do_not_allocate_after_warm_up_on_real_gpu() {
    for (i, tally) in count_frames(None).iter().enumerate() {
        assert_eq!(tally.allocs, 0, "フレーム {i} の確保");
        assert_eq!(tally.reallocs, 0, "フレーム {i} の再確保");
    }
}

#[test]
fn one_added_allocation_in_an_unchanged_draw_tree_frame_turns_the_cage_red() {
    let bad: Vec<(usize, u64)> = count_frames(Some(4))
        .iter()
        .enumerate()
        .filter(|(_, t)| t.allocs != 0 || t.reallocs != 0)
        .map(|(i, t)| (i, t.allocs))
        .collect();
    assert_eq!(bad, [(4, 1)]);
}
