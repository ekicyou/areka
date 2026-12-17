//! 後から足す窓が、組み立てを頼んだ時でなく窓を作る時の席の表示倍率で作られる檻。

use areka_emo_present::DisplayZoom;
use areka_emo_present::presenter::NativeExtent;
use areka_placement::display_scaling::{DisplayScaling, StandardSizes};
use wintf::ecs::WindowPos;

use super::*;

fn set_primary_dpi(world: &mut World, dpi: u32) {
    for mut monitor in world.query::<&mut Monitor>().iter_mut(world) {
        monitor.dpi = dpi;
    }
}

fn window_size(world: &World, entity: bevy_ecs::entity::Entity) -> SizePx {
    let size = world
        .get::<WindowPos>(entity)
        .and_then(|wp| wp.size)
        .expect("窓の大きさ");
    SizePx {
        w: size.width,
        h: size.height,
    }
}

fn a_change_during_the_build_takes_the_new_zoom(dpi: u32, char: SizePx, balloon: SizePx) {
    let mut rig = Rig::new();
    set_primary_dpi(&mut rig.world, dpi);
    rig.name(3);
    rig.phase();
    assert_eq!(
        rig.requested(),
        vec![3],
        "前提: 100% の席で組み立てを頼んだ"
    );

    rig.world.put_first_seat_state(DisplayScaling {
        shell: DisplayZoom::new(150).expect("150%"),
        ..DisplayScaling::default()
    });
    rig.deliver(0, Ok(built(3)));
    rig.phase();

    let gw = seat_windows(&rig.world, SEAT).expect("席の窓の表");
    let (char_window, balloon_window) = (
        gw.char_window(3).expect("足した窓"),
        gw.balloon_window(3).expect("足したバルーン"),
    );
    assert_eq!(
        (
            window_size(&rig.world, char_window),
            window_size(&rig.world, balloon_window)
        ),
        (char, balloon),
        "窓を作る時の 150% で作られる"
    );
    for target in [shell_target(3), balloon_target(3)] {
        assert_eq!(
            rig.wiring.presenter.target_zoom(target),
            DisplayZoom::new(150),
            "足した窓の表示対象も装着の直後に 150% を受ける"
        );
    }
    let natives = built(3).sizes;
    let extent = |size: SizePx| NativeExtent {
        w: size.w as u32,
        h: size.h as u32,
    };
    assert_eq!(
        rig.world.get::<StandardSizes>(char_window).copied(),
        Some(StandardSizes {
            char: extent(natives.char_size),
            balloon: extent(natives.balloon_size),
        }),
        "標準の位置の材料は元の大きさ"
    );
}

#[test]
fn a_zoom_change_while_building_makes_the_window_at_the_new_zoom_at_dpi_96() {
    a_change_during_the_build_takes_the_new_zoom(
        96,
        SizePx { w: 450, h: 600 },
        SizePx { w: 335, h: 237 },
    );
}

#[test]
fn a_zoom_change_while_building_makes_the_window_at_the_new_zoom_at_dpi_144() {
    a_change_during_the_build_takes_the_new_zoom(
        144,
        SizePx { w: 675, h: 900 },
        SizePx { w: 502, h: 356 },
    );
}
