//! 表示を命じた面のお座り位置の照会（GPU）。

use areka_emo_compose::{BindSet, ComposeMethod, PatternFrame, PatternState};
use areka_parsers::shell::parse;
use bevy_ecs::world::World;

use crate::presenter::test_support::{
    bake_world, gradient, hide_ok, make_world_with_gpu, show_ok, show_with_ok,
    spawn_window_with_dpi,
};
use crate::presenter::{EmoPresenter, ShownOsuwariPoint};
use crate::{TagScale, TargetId};

const T: TargetId = TargetId(0);
const BOTH_AXES: u32 = 1;
const Y_ONLY: u32 = 2;
const NO_POINT: u32 = 3;

/// 大きさと点が面ごとに違うシェルを 192dpi の窓に装着する（まだ何も表示しない）。
fn attached() -> (World, EmoPresenter) {
    let shell = parse(
        "surface1\n{\nelement0,overlay,a.png,0,0\npoint.osuwaripos.x,3\npoint.osuwaripos.y,-5\n}\n\
         surface2\n{\nelement0,overlay,b.png,0,0\npoint.osuwaripos.y,7\n}\n\
         surface3\n{\nelement0,overlay,b.png,0,0\n}\n",
    );
    let (emo_world, atlas) = bake_world(
        shell,
        vec![
            ("a.png", 8, 6, gradient(8, 6, 0x11)),
            ("b.png", 10, 12, gradient(10, 12, 0x77)),
        ],
    );
    let mut world = make_world_with_gpu();
    let window = spawn_window_with_dpi(&mut world, 192);
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(T, window, emo_world, atlas, 96);
    (world, presenter)
}

fn both_axes(mirrored: (bool, bool)) -> Option<ShownOsuwariPoint> {
    Some(ShownOsuwariPoint {
        native: (8, 6),
        x: Some(3),
        y: Some(-5),
        mirrored,
    })
}

#[test]
fn point_follows_the_commanded_surface_in_native_pixels() {
    let (mut world, mut presenter) = attached();

    show_ok(&mut presenter, &mut world, T, BOTH_AXES);
    assert_eq!(
        presenter.shown_osuwari_point(T),
        both_axes((false, false)),
        "窓の拡大率を掛けない"
    );

    show_ok(&mut presenter, &mut world, T, Y_ONLY);
    assert_eq!(
        presenter.shown_osuwari_point(T),
        Some(ShownOsuwariPoint {
            native: (10, 12),
            x: None,
            y: Some(7),
            mirrored: (false, false),
        }),
        "書いていない軸は無し"
    );
}

#[test]
fn frame_swapping_the_base_keeps_the_commanded_surface_point() {
    for swapped in [Y_ONLY, NO_POINT] {
        let (mut world, mut presenter) = attached();
        let mut pattern = PatternState::default();
        pattern.set(
            0,
            PatternFrame {
                surface_id: swapped,
                method: ComposeMethod::Base,
                x: 0,
                y: 0,
            },
        );
        show_with_ok(
            &mut presenter,
            &mut world,
            T,
            BOTH_AXES,
            BindSet::default(),
            pattern,
        );

        assert_eq!(
            presenter.targets[&T].shown_base,
            Some(swapped),
            "前提: コマが土台の面を替えている"
        );
        assert_eq!(presenter.shown_osuwari_point(T), both_axes((false, false)));
    }
}

#[test]
fn negative_tag_scale_marks_the_mirrored_axis() {
    let (mut world, mut presenter) = attached();
    for (x, y, mirrored) in [
        (-100.0, 100.0, (true, false)),
        (50.0, -200.0, (false, true)),
        (-100.0, -100.0, (true, true)),
        (100.0, 100.0, (false, false)),
    ] {
        presenter.set_target_tag_scale(T, TagScale::from_percent(x, y).expect("有限の値"));
        show_ok(&mut presenter, &mut world, T, BOTH_AXES);
        assert_eq!(
            presenter.shown_osuwari_point(T),
            both_axes(mirrored),
            "{x},{y}"
        );
    }
}

#[test]
fn no_point_without_a_written_point_or_a_shown_surface() {
    let (mut world, mut presenter) = attached();
    assert_eq!(presenter.shown_osuwari_point(TargetId(9)), None, "未登録");
    assert_eq!(presenter.shown_osuwari_point(T), None, "表示の前");

    show_ok(&mut presenter, &mut world, T, NO_POINT);
    assert_eq!(presenter.shown_osuwari_point(T), None, "点を書いていない面");

    show_ok(&mut presenter, &mut world, T, BOTH_AXES);
    assert!(presenter.shown_osuwari_point(T).is_some());
    hide_ok(&mut presenter, &mut world, T);
    assert_eq!(presenter.shown_osuwari_point(T), None, "隠した後");
}
