//! 本物の表示の層に余白を渡し、毎フレームの系をそのまま回しても、窓の立つ矩形が余白の有無と幅で
//! 変わらないこと（窓は出さない・GPU の装置を使う）。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::{EmoPresenter, OverflowMargin, PresentCommand};
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat_windows::SeatStateForTest as _;
use bevy_ecs::world::World;
use wintf::ecs::{DPI, InsetsPx};

use crate::assets::build_boot_assets;
use crate::frame::shared_test_support::wiring_with;
use crate::frame::test_support::{gpu_attach_world, placement_basis};
use crate::frame::{RuntimeWiring, frame_system};
use crate::overflow_parity_test_support::{Desk, margin_of, same_with_every_margin, step};
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use crate::target_map::shell_target;

/// 席の表示の層へ触る（毎フレームの系と同じく、結線を取り出して戻す）。
fn with_presenter(world: &mut World, touch: impl FnOnce(&mut EmoPresenter, &mut World)) {
    let mut wiring = world
        .take_first_seat_map::<RuntimeWiring>()
        .expect("席の結線");
    touch(&mut wiring.presenter, world);
    world.put_first_seat_map(wiring);
}

fn show(world: &mut World, scope: u32, surface_id: u32) {
    with_presenter(world, |presenter, world| {
        presenter.apply(
            world,
            PresentCommand::ShowSurface {
                target: shell_target(scope),
                surface_id,
                binds: BindSet::default(),
                pattern: PatternState::default(),
                reply: None,
            },
        );
    });
}

/// 両方のキャラクターへ、原寸の余白 `margin` の `times` 倍を渡す。
fn pass_margin(world: &mut World, margin: InsetsPx, times: u32) {
    let side = |px: i32| px as u32 * times;
    let margin = OverflowMargin {
        left: side(margin.left),
        top: side(margin.top),
        right: side(margin.right),
        bottom: side(margin.bottom),
    };
    with_presenter(world, |presenter, world| {
        for scope in [0, 1] {
            presenter
                .set_target_overflow(world, shell_target(scope), margin)
                .expect("装着済み");
        }
    });
}

#[test]
fn a_ghost_drawn_by_the_real_presenter_stands_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let (_gpu, mut world, windows) = gpu_attach_world();
        world.put_first_seat_state(placement_basis(BTreeMap::new(), 2));
        let assets = build_boot_assets(&emo2_root(), &emo2_balloon_root(), &[0, 1], 96, 96)
            .expect("emo2 の資産");
        let faces = [0, 1].map(|i| assets.shells[i].initial_surface_id);
        world.put_first_seat_map(wiring_with(
            assets,
            Rc::new(RefCell::new(TextLayerRuntime::new(
                TextLayerConfig::default(),
            ))),
            EmoPresenter::new(),
        ));
        let mut desk = Desk::adopt(&mut world, InsetsPx::default());
        let mut frame = |world: &mut World, name: &str| {
            frame_system(world);
            desk.settle(world, name);
        };
        let body = windows.char_window(0).expect("本体の窓");
        let written = |world: &World| margin_of(world, body);

        frame(&mut world, "装着");
        pass_margin(&mut world, margin, 1);
        assert_eq!(written(&world), InsetsPx::default(), "表示の前は 0");
        for scope in [0, 1] {
            show(&mut world, scope, faces[scope as usize]);
        }
        frame(&mut world, "初めの表示と並べ");
        assert_eq!(written(&world), margin, "表示で窓へ届いた");
        pass_margin(&mut world, margin, 2);
        frame(&mut world, "余白だけを替える");
        assert_eq!(written(&world).left, margin.left * 2);
        pass_margin(&mut world, margin, 1);
        for scope in windows.scopes() {
            for window in [windows.char_window(scope), windows.balloon_window(scope)] {
                world
                    .entity_mut(window.expect("窓"))
                    .insert(DPI::from_dpi(192, 192));
            }
        }
        frame(&mut world, "モニタの倍率 200%");
        assert_eq!(written(&world).left, margin.left * 2, "新しい倍率の余白");
        show(&mut world, 0, faces[1]);
        frame(&mut world, "別の大きさの面");
        with_presenter(&mut world, |presenter, world| {
            let target = shell_target(0);
            presenter.apply(
                world,
                PresentCommand::MoveShift {
                    target,
                    x: -37,
                    y: 0,
                },
            );
        });
        frame(&mut world, "面の move");
        desk.finish()
    });
    let size = |name: &str| {
        let at = step(&steps, name).character(0);
        (at.right - at.left, at.bottom - at.top)
    };
    let (w, h) = size("初めの表示と並べ");
    assert_eq!(size("モニタの倍率 200%"), (w * 2, h * 2));
    assert_ne!(size("別の大きさの面"), size("モニタの倍率 200%"));
    assert_eq!(
        step(&steps, "余白だけを替える").character(0),
        step(&steps, "初めの表示と並べ").character(0)
    );
    assert_eq!(
        step(&steps, "面の move").character(0).left,
        step(&steps, "別の大きさの面").character(0).left - 37 * 2
    );
    let first = step(&steps, "初めの表示と並べ");
    assert_eq!(first.character(1).right, first.character(0).left);
}
