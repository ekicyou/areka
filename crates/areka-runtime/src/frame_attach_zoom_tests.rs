use crate::assets::build_boot_assets;
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use areka_emo_present::DisplayZoom;
use areka_emo_text::state::TextLayerConfig;
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::seat_windows::SeatStateForTest;

use super::shared_test_support::wiring_with;
use super::test_support::gpu_attach_world;
use super::*;

fn attach_at(scaling: DisplayScaling) -> RuntimeWiring {
    let (_gpu, mut world, _gw) = gpu_attach_world();
    world.put_first_seat_state(scaling);
    let assets = build_boot_assets(&emo2_root(), &emo2_balloon_root(), &[0, 1], 96, 96)
        .expect("emo2 fixture の BootAssets 組立は成功する");
    let mut wiring = wiring_with(
        assets,
        Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        ))),
        EmoPresenter::new(),
    );
    run_attach_phase(&mut wiring, GhostSeatId::FIRST, &mut world);
    assert!(wiring.attached, "前提: 装着が走った");
    wiring
}

fn zoom_150() -> DisplayScaling {
    DisplayScaling {
        shell: DisplayZoom::new(150).expect("150%"),
        ..DisplayScaling::default()
    }
}

#[test]
fn a_remembered_zoom_reaches_every_target_at_attach() {
    let wiring = attach_at(zoom_150());
    for scope in [0, 1] {
        for target in [shell_target(scope), balloon_target(scope)] {
            assert_eq!(
                wiring.presenter.target_zoom(target),
                DisplayZoom::new(150),
                "scope{scope} {target:?}"
            );
        }
    }
}

#[test]
fn an_unsynced_balloon_stays_at_full_while_the_shell_takes_the_zoom() {
    let wiring = attach_at(DisplayScaling {
        balloon_sync: false,
        ..zoom_150()
    });
    assert_eq!(
        wiring.presenter.target_zoom(shell_target(0)),
        DisplayZoom::new(150)
    );
    assert_eq!(
        wiring.presenter.target_zoom(balloon_target(0)),
        Some(DisplayZoom::FULL)
    );
}

#[test]
fn the_first_balloon_picture_is_drawn_at_the_remembered_zoom_with_no_scaling_event() {
    let mut wiring = attach_at(zoom_150());
    let changes = wiring.presenter.take_scale_changes();
    assert!(!changes.is_empty(), "前提: バルーンの最初の絵が成立した");
    for change in &changes {
        assert_eq!(change.before, None, "{change:?}");
        assert!(
            (change.after.ratio.as_f32() - 1.5).abs() < 1e-6,
            "最初の絵から 150%: {change:?}"
        );
    }
    let plan = scale_notice::plan_scale_notices(&changes);
    assert!(plan.events.is_empty(), "{:?}", plan.events);
}

#[test]
fn the_balloon_window_size_at_attach_is_the_remembered_zoom_times_full() {
    let full = attach_at(DisplayScaling::default());
    let zoomed = attach_at(zoom_150());
    let target = balloon_target(0);
    let (fw, fh) = full.presenter.target_physical_size(target).expect("100%");
    let (zw, zh) = zoomed.presenter.target_physical_size(target).expect("150%");
    assert_eq!((zw, zh), (fw * 3 / 2, fh * 3 / 2));
}
