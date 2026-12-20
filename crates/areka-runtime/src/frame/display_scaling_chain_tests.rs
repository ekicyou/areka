//! 表示倍率の変わりで、隣り合う 2 体の詰めと下端の中央が保たれ、`\![move]` の量に表示倍率の入った倍率が掛かる筋書き。

use areka_emo_present::{DEFAULT_AUTHOR_DPI, DisplayZoom, ScalePolicy, derive_scale};
use areka_placement::persist::char_pos_to_origin_x;
use areka_placement::resolver::{Anchor, PointPx};
use areka_placement::scale_signed;
use wintf::ecs::DPI;

use super::super::display_scaling_boot_test_support::{BootedSeat, Material, Partner, boot};
use super::super::shared_test_support::wiring;
use super::shell_target;
use crate::move_cue::{PositionCue, parse_move_directive};

const DPIS: [u16; 2] = [96, 144];
const ZOOM: u16 = 150;
/// 2 体を並べる筋書きの DPI と値。DPI 144 で大きくすると 2 体の幅の和と本体の高さが作業領域を超え、
/// 今の決まりの画面の中への寄せが並びを崩すので、144 では縮める向きを見る。
const PAIR_CASES: [(u16, u16); 3] = [(96, 150), (96, 75), (144, 75)];

/// 相方（スコープ 1）の右端から本体（スコープ 0）の左端まで（負は重なり）。
fn gap(seat: &BootedSeat) -> i32 {
    let (p0, _) = seat.char_rect(0);
    let (p1, s1) = seat.char_rect(1);
    p0.x - (p1.x + s1.w)
}

/// 下端に付く窓の下端の中央（x は覚える形と同じ丸め）。
fn bottom_center(seat: &BootedSeat, scope: usize) -> PointPx {
    let (pos, size) = seat.char_rect(scope);
    PointPx {
        x: char_pos_to_origin_x(Anchor::Bottom, pos, size).x,
        y: pos.y + size.h,
    }
}

fn booted_pair(partner: Partner, zoom: u16, dpi: u16) -> BootedSeat {
    let mut seat = boot(
        &Material {
            partner,
            ..Material::default()
        },
        zoom,
        dpi,
    );
    seat.finalize_chain();
    seat
}

#[test]
fn a_pair_side_by_side_stays_side_by_side_after_the_change_and_the_next_boot() {
    for (dpi, zoom) in PAIR_CASES {
        let case = format!("dpi={dpi} zoom={zoom}");
        let mut seat = booted_pair(Partner::Beside, 100, dpi);
        assert_eq!(gap(&seat), 0, "{case}: 前提: 隙間なく隣り合う");
        let center = bottom_center(&seat, 0);

        seat.change_zoom(zoom);
        assert_ne!(
            gap(&seat),
            0,
            "{case}: 前提: 大きさの変わりで隙間か重なりが出る"
        );
        seat.realign_chain();

        assert_eq!(gap(&seat), 0, "{case}: その場の変わり");
        assert_eq!(bottom_center(&seat, 0), center, "{case}: その場の変わり");

        let next = booted_pair(Partner::Beside, zoom, dpi);
        assert_eq!(gap(&next), 0, "{case}: 次の起動");
        assert_eq!(bottom_center(&next, 0), center, "{case}: 次の起動");
        assert_eq!(
            (next.char_rect(0), next.char_rect(1)),
            (seat.char_rect(0), seat.char_rect(1)),
            "{case}: その場の変わりと次の起動が同じ所に並ぶ"
        );
    }
}

#[test]
fn a_pair_that_was_apart_does_not_move() {
    for (dpi, zoom) in PAIR_CASES {
        let case = format!("dpi={dpi} zoom={zoom}");
        let mut seat = booted_pair(Partner::Apart, 100, dpi);
        assert!(gap(&seat) > 0, "{case}: 前提: 離れている");
        let centers = (bottom_center(&seat, 0), bottom_center(&seat, 1));

        seat.change_zoom(zoom);
        seat.realign_chain();

        assert_eq!(
            (bottom_center(&seat, 0), bottom_center(&seat, 1)),
            centers,
            "{case}"
        );
    }
}

fn move_tokens(tokens: &[&str]) -> PositionCue {
    let tokens: Vec<String> = tokens.iter().map(|s| s.to_string()).collect();
    PositionCue::instant_move(parse_move_directive(1, &tokens).directive)
}

#[test]
fn a_script_move_in_pixels_is_multiplied_by_the_scale_with_the_display_zoom() {
    for dpi in DPIS {
        let case = format!("dpi={dpi}");
        let mut seat = boot(&Material::default(), 100, dpi);
        seat.change_zoom(ZOOM);
        let k = seat.presenter.target(shell_target(1)).applied;
        let dpi_only = derive_scale(
            ScalePolicy::new(DEFAULT_AUTHOR_DPI, DisplayZoom::FULL),
            Some((dpi, dpi)),
        );
        assert_ne!(k, dpi_only, "{case}: 前提: 描く倍率に表示倍率が入る");
        assert_eq!(
            seat.world.get::<DPI>(seat.char_window(1)).map(|d| d.dpi_x),
            Some(dpi)
        );
        let (before, _) = seat.char_rect(1);

        let (tx, wiring) = wiring();
        tx.send(move_tokens(&["--X=40", "--Y=-20", "--base=me"]))
            .expect("送れる");
        seat.drain_moves(&wiring);

        let (after, _) = seat.char_rect(1);
        assert_eq!(
            (after.x - before.x, after.y - before.y),
            (scale_signed(40, k), scale_signed(-20, k)),
            "{case}: k={k:?}"
        );
    }
}
