//! 見えていないシェルとバルーンの表示倍率が変わったとき、出さず、窓の大きさを先に変え、表示したときに新しい倍率で出る筋書き。

use areka_emo_present::TargetId;
use wintf::ecs::WindowPos;

use super::super::display_scaling_boot_test_support::{
    BIG_SHELL_FACE, BootedSeat, Material, add_big_shell, assert_same_looks, boot,
};
use super::shell_target;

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

fn assert_hidden(seat: &BootedSeat, targets: &[TargetId], case: &str) {
    for &target in targets {
        assert!(
            !seat.presenter.target(target).visible,
            "{case}: {target:?} を出さない"
        );
        assert!(
            !seat.presenter.redraws.contains(&target),
            "{case}: {target:?} を描き直さない"
        );
        assert!(
            !seat
                .presenter
                .scale_changes
                .iter()
                .any(|c| c.target == target),
            "{case}: {target:?} の倍率の記録は表示の時まで積まない"
        );
    }
}

/// 表示した後の描く倍率が、起動した席と同じことを見る。
fn assert_same_applied(seat: &BootedSeat, booted: &BootedSeat, case: &str) {
    for target in booted.all_targets() {
        assert_eq!(
            seat.presenter.target(target).applied,
            booted.presenter.target(target).applied,
            "{case}: {target:?} の描く倍率"
        );
    }
}

#[test]
fn hidden_windows_stay_hidden_keep_the_new_size_and_show_at_the_new_scale() {
    for balloon_sync in [true, false] {
        let case = format!("sync={balloon_sync}");
        let material = Material {
            balloon_sync,
            ..Material::default()
        };
        let mut seat = boot(&material, 100, 96);
        let targets = seat.all_targets();
        seat.hide(&targets);
        let booted = boot(&material, 150, 96);

        seat.change_zoom(150);

        assert_hidden(&seat, &targets, &case);
        let resized = sizes(&seat);
        assert_eq!(resized, sizes(&booted), "{case}: 窓の大きさは先に変える");
        seat.run_later_phases();
        assert_hidden(&seat, &targets, &case);
        assert_eq!(sizes(&seat), resized, "{case}: 後の相で戻らない");

        seat.show(&targets);
        assert_same_applied(&seat, &booted, &case);
        assert_same_looks(&seat, &booted, &case);
    }
}

/// 窓を移った後のバルーンの位置は、移る前の位置からの比で決まる（起動し直した位置と丸めが違いうる）ので、
/// 見えたまま同じ順に動かした席と比べ、大きさと描く倍率はその画面で起動した席と比べる。
#[test]
fn hidden_windows_changed_then_shown_on_a_screen_of_another_dpi_match_the_visible_seat() {
    for balloon_sync in [true, false] {
        let case = format!("sync={balloon_sync}");
        let material = Material {
            balloon_sync,
            ..Material::default()
        };
        let mut seat = boot(&material, 100, 96);
        let targets = seat.all_targets();
        seat.hide(&targets);
        seat.change_zoom(150);

        seat.move_to_dpi(144);
        assert_hidden(&seat, &targets, &case);
        seat.show(&targets);

        let mut visible = boot(&material, 100, 96);
        visible.change_zoom(150);
        visible.move_to_dpi(144);
        assert_same_looks(&seat, &visible, &case);
        let booted = boot(&material, 150, 144);
        assert_same_applied(&seat, &booted, &case);
        assert_eq!(sizes(&seat), sizes(&booted), "{case}");
    }
}

#[test]
fn a_hidden_shell_swapped_after_the_change_shows_at_the_new_scale() {
    for balloon_sync in [true, false] {
        let case = format!("sync={balloon_sync}");
        let material = Material {
            keyword: true,
            balloon_sync,
            ..Material::default()
        };
        let mut seat = boot(&material, 100, 96);
        let shells: Vec<TargetId> = seat
            .windows
            .scopes()
            .map(|s| shell_target(s as u32))
            .collect();
        seat.hide(&shells);
        seat.change_zoom(150);
        add_big_shell(&seat);

        seat.swap_shell("big");
        assert_hidden(&seat, &shells, &case);
        seat.show(&shells);

        let booted = boot(
            &Material {
                shell_face: Some(BIG_SHELL_FACE),
                ..material
            },
            150,
            96,
        );
        assert_same_applied(&seat, &booted, &case);
        assert_same_looks(&seat, &booted, &case);
    }
}
