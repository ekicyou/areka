//! `tests/` の描画の木の足場（wintf の段を回し、記録の行と入れ物を読む）。

#[path = "support/mod.rs"]
mod support;

use bevy_ecs::hierarchy::ChildOf;
use dola::time::testing::at_ms;
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::{GraphicsCore, Visual, VisualDrawContent};
use wintf::numerics::Aabb;

use support::bindings::{
    D2D_RECT_F, D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1Device,
};
use support::{
    damage_row, field, make_ecs_world_with_gpu, read_container, render_frame, set_frame_time,
    spawn_region_owner,
};

const SIZE: (u32, u32) = (24, 16);
const FILL: D2D_RECT_F = D2D_RECT_F {
    left: 2.0,
    top: 3.0,
    right: 10.0,
    bottom: 9.0,
};

fn filled(core: &GraphicsCore) -> D2D1CommandList {
    let device = core
        .d2d_device()
        .expect("d2d device")
        .as_interface::<ID2D1Device>();
    // SAFETY: 記録用の DC で命令の列を 1 本記録して閉じる。DC は列より先に落ちるが、塗りだけの列は WARP でも安全。
    unsafe {
        let dc = device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("記録の DC");
        let list = dc.CreateCommandList().expect("命令の列");
        dc.SetTarget(&list);
        dc.BeginDraw();
        let blue = D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        };
        let brush = dc.CreateSolidColorBrush(&blue, None).expect("筆");
        dc.FillRectangle(&FILL, &brush);
        dc.EndDraw(None, None).ok().expect("EndDraw");
        list.Close().ok().expect("Close");
        D2D1CommandList::new(list)
    }
}

#[test]
fn one_node_is_logged_and_read_back_from_the_container() {
    let mut ecs = make_ecs_world_with_gpu();
    let world = ecs.world_mut();
    let (_, owner, scroll) = spawn_region_owner(world, "support-region", SIZE);
    let list = filled(world.resource::<GraphicsCore>());
    world.spawn((
        Visual::default(),
        VisualDrawContent::new_ex(
            Aabb::new(FILL.left, FILL.top, FILL.right, FILL.bottom),
            list,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        ),
        ChildOf(scroll),
    ));
    world.flush();

    set_frame_time(world, at_ms(50));
    let events = render_frame(world);
    let row = damage_row(world, &events, owner).expect("区画の持ち主の記録の行");
    assert_eq!(row.field_str("mode"), Some("full"), "{row:?}");
    assert_eq!(field(row, "surface_area"), (SIZE.0 * SIZE.1) as u64);

    let px = read_container(world, owner);
    assert_eq!(px.len(), (SIZE.0 * SIZE.1 * 4) as usize);
    let px = px.as_chunks::<4>().0;
    let blue = px.iter().filter(|p| **p == [255, 0, 0, 255]).count();
    let ink = px.iter().filter(|p| p[3] != 0).count();
    assert_eq!((blue, ink), (8 * 6, 8 * 6), "塗りの矩形だけが青");
}
