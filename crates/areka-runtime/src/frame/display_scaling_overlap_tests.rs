//! 表示倍率の変わりが途中の動き（差し替えの準備・後から足す窓の採寸・整合待ち・ドラッグ）や 2 つ目の席と重なる筋書き。
//!
//! どれも途中の動きが終わった時点で、窓の描く倍率と大きさが、その値で同じ画面に起動した席と同じになることを見る。

use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::{DisplayZoom, TargetId};
use areka_placement::display_scaling::seat_display_scaling;
use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::follow::BalloonFollow;
use areka_placement::reseed_scaling::scaling_reseed_scopes;
use areka_placement::resolver::{ScopeInput, SizePx};
use areka_placement::scope_add::AddedScope;
use areka_placement::seat::GhostSeatId;
use areka_placement::spawn::ScopeOrigin;
use wintf::ecs::{Point, WindowPos};

use super::super::display_scaling_boot_test_support::{
    BIG_SHELL_FACE, BootedSeat, Material, add_big_shell, assert_same_looks, boot,
};
use crate::scaling_write::ScalingChange;

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const DPIS: [u16; 2] = [96, 144];
const ZOOM: u16 = 150;

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("25〜400")
}

fn sizes(seat: &BootedSeat) -> Vec<(TargetId, (i32, i32))> {
    seat.all_targets()
        .into_iter()
        .map(|target| {
            let window = seat.presenter.target(target).window;
            let size = seat
                .world
                .get::<WindowPos>(window)
                .and_then(|wp| wp.size)
                .expect("窓の大きさ");
            (target, (size.width, size.height))
        })
        .collect()
}

/// どの窓も、絵と同じ大きさで、起動した席と同じ描く倍率・同じ窓の大きさであることを見る。
fn assert_at_booted_scale(seat: &BootedSeat, booted: &BootedSeat, case: &str) {
    for (target, size) in sizes(seat) {
        let shown = seat.presenter.target(target).shown_size;
        assert_eq!(
            size,
            (shown.0 as i32, shown.1 as i32),
            "{case}: {target:?} の窓と絵の大きさ"
        );
    }
    for target in booted.all_targets() {
        assert_eq!(
            seat.presenter.target(target).applied,
            booted.presenter.target(target).applied,
            "{case}: {target:?} の描く倍率"
        );
    }
    assert_eq!(sizes(seat), sizes(booted), "{case}: 窓の大きさ");
}

#[test]
fn a_change_while_the_shell_swap_is_being_built_lands_at_the_new_scale() {
    for dpi in DPIS {
        let case = format!("dpi={dpi}");
        let material = Material {
            keyword: true,
            ..Material::default()
        };
        let mut seat = boot(&material, 100, dpi);
        add_big_shell(&seat);

        let built = seat.build_shell_swap("big");
        seat.change_zoom(ZOOM);
        seat.finish_shell_swap(built);

        let booted = boot(
            &Material {
                shell_face: Some(BIG_SHELL_FACE),
                ..material
            },
            ZOOM,
            dpi,
        );
        assert_at_booted_scale(&seat, &booted, &case);
        assert_same_looks(&seat, &booted, &case);
    }
}

/// 裏の採寸の結果（スコープ 1 と同じ元の大きさのスコープ 2）。
fn measured_scope2(seat: &BootedSeat) -> AddedScope {
    let native = |window| {
        let n = *seat.world.get::<NativeExtent>(window).expect("元の大きさ");
        SizePx {
            w: n.w as i32,
            h: n.h as i32,
        }
    };
    AddedScope {
        scope: 2,
        origin: ScopeOrigin::Named,
        sizes: ScopeInput {
            scope: 2,
            char_size: native(seat.char_window(1)),
            balloon_size: native(seat.balloon_window(1)),
        },
        windowposition: None,
        restored: Vec::new(),
    }
}

#[test]
fn a_change_while_an_added_window_is_measured_creates_it_at_the_new_scale() {
    for dpi in DPIS {
        let case = format!("dpi={dpi}");
        let material = Material::default();
        let mut seat = boot(&material, 100, dpi);

        let measured = measured_scope2(&seat);
        seat.change_zoom(ZOOM);
        seat.add_scope(measured, dpi);

        let mut booted = boot(&material, ZOOM, dpi);
        let measured = measured_scope2(&booted);
        booted.add_scope(measured, dpi);
        assert_eq!(booted.looks().len(), 3, "{case}: 前提: スコープ 2 を足した");
        assert_at_booted_scale(&seat, &booted, &case);
        assert_same_looks(&seat, &booted, &case);
    }
}

fn held(seat: &BootedSeat) -> bool {
    seat.all_targets().into_iter().any(|target| {
        let window = seat.presenter.target(target).window;
        seat.world.get::<DpiSyncHold>(window).is_some()
    })
}

#[test]
fn a_change_during_the_dpi_reconcile_wait_lands_when_the_wait_resolves() {
    for (from, to) in [(96, 144), (144, 96)] {
        let case = format!("dpi {from} -> {to}");
        let material = Material::default();
        let mut seat = boot(&material, 100, from);

        seat.begin_dpi_move(from, to);
        assert!(held(&seat), "{case}: 前提: 整合待ちに入った");
        seat.change_zoom(ZOOM);
        assert_eq!(
            seat_display_scaling(&seat.world, SEAT).shell,
            DisplayZoom::FULL,
            "{case}: 待ちの間は値を取り出さない"
        );

        seat.finish_dpi_move(to);

        assert!(!held(&seat), "{case}: 待ちが解けた");
        assert_eq!(seat_display_scaling(&seat.world, SEAT).shell, zoom(ZOOM));
        let booted = boot(&material, ZOOM, to);
        assert_at_booted_scale(&seat, &booted, &case);
    }
}

#[test]
fn a_change_while_a_character_is_dragged_keeps_the_grab_point_and_ends_at_the_new_scale() {
    for dpi in DPIS {
        let case = format!("dpi={dpi}");
        let material = Material::default();
        let mut seat = boot(&material, 100, dpi);
        let (_, size) = seat.char_rect(0);
        let start = seat.grab_char(0, (size.w / 2, size.h / 2));

        seat.change_zoom(ZOOM);
        // バルーンと窓が作業領域の端で寄せられない向きと量で動かす。
        let cursor = Point::new(start.x + 30, start.y);
        seat.drop_char(0, cursor);

        let booted = boot(&material, ZOOM, dpi);
        assert_at_booted_scale(&seat, &booted, &case);
        assert_same_looks(&seat, &booted, &case);
        let (pos, size) = seat.char_rect(0);
        let grab_x = cursor.x - pos.x;
        assert!(
            (grab_x - size.w / 2).abs() <= 1,
            "{case}: 掴んだ点が新しい大きさの中央に残る（{grab_x} / {}）",
            size.w
        );
    }
}

const SHIFT: (i32, i32) = (-150, -23);

#[test]
fn a_change_while_a_balloon_is_dragged_ends_at_the_new_scale_with_the_user_offset() {
    for dpi in DPIS {
        let case = format!("dpi={dpi}");
        let material = Material::default();
        let mut seat = boot(&material, 100, dpi);

        seat.hold_balloon(0, SHIFT);
        seat.change_zoom(ZOOM);
        seat.release_balloon(0);
        seat.run_later_phases();

        let booted = boot(&material, ZOOM, dpi);
        assert_at_booted_scale(&seat, &booted, &case);
        let c0 = seat.char_window(0);
        assert!(
            scaling_reseed_scopes(&seat.world, SEAT, &[0].into()).is_empty(),
            "{case}: 利用者が動かしたバルーンは標準の位置を解き直さない"
        );
        let follow = seat.world.get::<BalloonFollow>(c0).expect("追従");
        assert_eq!(
            follow.base().zoom,
            zoom(ZOOM),
            "{case}: 今の表示倍率で測った"
        );
        let look = seat.looks()[0];
        assert_eq!(
            (look.offset.x, look.offset.y),
            look.balloon_from_char,
            "{case}: 追従のずれと窓の位置が合う"
        );
    }
}

#[test]
fn changing_one_of_two_seats_leaves_the_other_unchanged() {
    for dpi in DPIS {
        let case = format!("dpi={dpi}");
        let material = Material::default();
        let mut seat = boot(&material, 100, dpi);
        let mut other = seat.add_seat(&material, 100, dpi);
        let other_looks = seat.other_looks(&other);
        let other_scaling = seat_display_scaling(&seat.world, other.seat);

        seat.change_zoom(ZOOM);

        assert_eq!(seat.other_looks(&other), other_looks, "{case}");
        assert_eq!(seat_display_scaling(&seat.world, other.seat), other_scaling);
        assert!(other.presenter.redraws.is_empty(), "{case}");
        let booted = boot(&material, ZOOM, dpi);
        assert_at_booted_scale(&seat, &booted, &case);
        assert_same_looks(&seat, &booted, &case);

        let first_looks = seat.looks();
        seat.change_other(&mut other, &[ScalingChange::Shell(zoom(200))]);

        assert_eq!(seat.looks(), first_looks, "{case}: 2 つ目の席の変わり");
        assert_eq!(seat_display_scaling(&seat.world, SEAT).shell, zoom(ZOOM));
        assert_eq!(
            seat_display_scaling(&seat.world, other.seat).shell,
            zoom(200)
        );
        assert_ne!(
            seat.other_looks(&other),
            other_looks,
            "{case}: 前提: 変わった"
        );
    }
}
