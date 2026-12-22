//! 画面の外の書き出しが、最後の表示を描き直す口でだけ、画面に映せた値を映すこと。

use super::*;
use crate::OffscreenRenderer;
use crate::gpu_atlas::GpuAtlas;
use crate::presenter::ComposedSurface;

use wintf::ecs::warp_d2d_device;

/// 絵のバイト列（乗算済み BGRA）と大きさ。
type Pic = (Vec<u8>, (u32, u32));

const BODY: [u8; 4] = [200, 0, 0, 0xFF];
const DRESSED: [u8; 4] = [90, 90, 90, 0xFF];

fn pic(c: &ComposedSurface) -> Pic {
    (c.bytes().to_vec(), (c.width(), c.height()))
}

/// 面 1000 の絵（8×6）の、部品（3×2）を `(x, y)` に置いたもの。外形の外は出ない。
fn face_with_part_at(x: u32, y: u32) -> Pic {
    let bytes = (0..6)
        .flat_map(|py| (0..8).map(move |px| (px, py)))
        .flat_map(|(px, py)| {
            let on_part = (x..x + 3).contains(&px) && (y..y + 2).contains(&py);
            if on_part { DRESSED } else { BODY }
        })
        .collect();
    (bytes, (8, 6))
}

/// 以後の書き出しを WARP の装置で描かせる（次に値か面を映すと、画面の装置へ戻る）。
fn draw_on_warp(presenter: &EmoPresenter) {
    let t = &presenter.targets[&A];
    let device = warp_d2d_device().expect("WARP の装置");
    *t.gpu.borrow_mut() = Some(GpuAtlas::new(&device, &t.atlas).expect("頁の絵"));
}

fn last(presenter: &EmoPresenter) -> (u32, Option<Pic>) {
    let (id, picture) = presenter.last_shown(A).expect("表示済み");
    (id, picture.map(pic))
}

fn redrawn(presenter: &EmoPresenter) -> Pic {
    draw_on_warp(presenter);
    pic(&presenter
        .compose_last_shown(A)
        .expect("表示済み")
        .expect("描ける"))
}

/// 画面の節が今描いている項を、同じ装置で描いた絵。
fn on_the_screen(presenter: &EmoPresenter) -> Pic {
    draw_on_warp(presenter);
    let t = &presenter.targets[&A];
    let mut plan = empty_plan();
    plan.items = screen(presenter, A).items;
    (plan.extent.w, plan.extent.h) = t.native_size.expect("表示済み");
    let (compose, asset) = (t.emo_world.compose_mode(), t.emo_world.asset_space());
    let mut gpu = t.gpu.borrow_mut();
    let gpu = gpu.as_mut().expect("直前に置いた");
    pic(&OffscreenRenderer::render_plan(gpu, &plan, compose, asset).expect("描ける"))
}

/// 値を映さない口の答え: 面を指定した書き出し（表示中の面・別の面）・縮小の絵・計画の絵。
fn unvalued(presenter: &EmoPresenter) -> [Pic; 4] {
    draw_on_warp(presenter);
    let alone = |id| {
        let picture = presenter.compose_alone(A, id).expect("装着済み");
        pic(&picture.expect("描ける"))
    };
    let small = presenter.compose_last_shown_within(A, (4, 3));
    [
        alone(FACE),
        alone(OTHER),
        pic(&small.expect("表示済み").expect("描ける")),
        (presenter.read_back(A).expect("読み戻せる"), (8, 6)),
    ]
}

fn dressed() -> (World, EmoPresenter) {
    let mut world = make_world_with_gpu();
    let mut presenter = attached(&mut world, &[A]);
    show_dressed(&mut presenter, &mut world, A);
    (world, presenter)
}

fn turned(rotate: f32) -> Look {
    Look {
        rotate,
        ..Look::default()
    }
}

#[test]
fn only_the_redrawn_last_picture_carries_the_values_and_no_size_changes() {
    let (mut world, mut presenter) = dressed();
    let plain = face_with_part_at(2, 1);
    let others = unvalued(&presenter);
    assert_eq!((&others[0], &others[3]), (&plain, &plain));
    assert_eq!(others[2].1, (4, 3));
    assert_eq!(redrawn(&presenter), plain);
    assert_eq!(last(&presenter), (FACE, Some(plain.clone())));

    // 部品は右と下で外形からはみ出す。
    let moved = Look {
        translate: (4.0, 4.0),
        ..Look::default()
    };
    let elsewhere = (path(OTHER, &[ELEMENT]), moved);
    let cases = [
        (vec![(part(), moved), elsewhere.clone()], (6, 5)),
        (vec![(part(), Look::default())], (2, 1)),
        (vec![elsewhere], (2, 1)),
    ];
    for (looks, (x, y)) in cases {
        set(&mut presenter, &mut world, A, &looks);
        assert_eq!(last(&presenter), (FACE, None), "{looks:?}");
        assert_eq!(redrawn(&presenter), face_with_part_at(x, y), "{looks:?}");
        assert_eq!(unvalued(&presenter), others, "{looks:?}");
    }

    set(&mut presenter, &mut world, A, &[]);
    assert_eq!(last(&presenter), (FACE, Some(plain.clone())));
    assert_eq!(redrawn(&presenter), plain);
}

#[test]
fn the_redrawn_last_picture_is_the_one_on_the_screen() {
    let (mut world, mut presenter) = dressed();
    let refuse = |presenter: &mut EmoPresenter, world: &mut World, looks: &[_]| {
        let _armed = arm_display_fault(DisplayFault::CreateCommandList);
        let looks = looks.iter().cloned().collect();
        let outcome = presenter.set_target_looks(world, A, &looks);
        assert!(outcome.is_err(), "{outcome:?}");
    };
    let plain = redrawn(&presenter);

    // 映せなかった値は、書き出しにも出ない。
    refuse(&mut presenter, &mut world, &[(part(), turned(30.0))]);
    assert_eq!(last(&presenter), (FACE, Some(plain.clone())));
    assert_eq!(redrawn(&presenter), plain);

    set(&mut presenter, &mut world, A, &[(part(), turned(30.0))]);
    let shown = on_the_screen(&presenter);
    assert_ne!(shown, plain, "較正: 値で絵が変わる");
    assert_eq!(redrawn(&presenter), shown);

    // 外すのに失敗した値は、画面に残っている。
    refuse(&mut presenter, &mut world, &[]);
    assert_eq!(on_the_screen(&presenter), shown);
    assert_eq!(last(&presenter), (FACE, None));
    assert_eq!(redrawn(&presenter), shown);

    // 隠れている間に置いた値は、次に表示したときから出る。
    hide_ok(&mut presenter, &mut world, A);
    set(&mut presenter, &mut world, A, &[(part(), turned(60.0))]);
    assert_eq!(redrawn(&presenter), shown);
    invalidate_ok(&mut presenter, &mut world, A);
    assert_eq!(last(&presenter), (FACE, None));
    assert_eq!(redrawn(&presenter), shown);
    show_dressed(&mut presenter, &mut world, A);
    let again = on_the_screen(&presenter);
    assert_ne!(again, shown);
    assert_eq!(redrawn(&presenter), again);
}

#[test]
fn redrawing_does_not_record_unusable_values_again() {
    let (mut world, mut presenter) = dressed();
    let flat = Look {
        skew: (90.0, 0.0),
        ..Look::default()
    };
    let looks = [(path(FACE, &[ELEMENT]), turned(f32::NAN)), (part(), flat)];
    let ((), events) = capture(|| set(&mut presenter, &mut world, A, &looks));
    assert_eq!(warnings(&events).len(), 2, "対照: 映したときに出ている");
    let (picture, events) = capture(|| redrawn(&presenter));
    assert_eq!(picture, on_the_screen(&presenter));
    assert_eq!(warnings(&events), []);
}
