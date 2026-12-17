//! 表示倍率を変えてから元の値へ戻すと、窓の大きさとバルーンの位置が 1 px も変わらない筋書き。

use areka_placement::script_balloon::{
    ScriptAlign, ScriptBalloonUnsettled, apply_script_balloon_align, resettle_script_balloons,
};
use areka_placement::seat::GhostSeatId;

use super::super::display_scaling_boot_test_support::{BootedSeat, Material, boot};

const SEAT: GhostSeatId = GhostSeatId::FIRST;
/// 画面の内に収まる向きのずらし（画面の端で寄せられた位置は戻す前と比べられない）。
const SHIFT: (i32, i32) = (-150, -23);

#[derive(Clone, Copy, Debug)]
enum Kind {
    Standard,
    Dragged,
    Script,
    ScriptThenDragged,
}

fn align(seat: &mut BootedSeat, align: ScriptAlign, landed: bool) {
    assert!(apply_script_balloon_align(
        &mut seat.world,
        SEAT,
        0,
        align,
        landed
    ));
}

fn place(seat: &mut BootedSeat, kind: Kind) {
    match kind {
        Kind::Standard => {}
        Kind::Dragged => seat.drag_balloon(0, SHIFT),
        Kind::Script => align(seat, ScriptAlign::Right, true),
        Kind::ScriptThenDragged => {
            align(seat, ScriptAlign::Right, true);
            seat.drag_balloon(0, SHIFT);
        }
    }
}

#[test]
fn changing_to_150_and_back_to_100_restores_every_kind_of_balloon_to_the_pixel() {
    for kind in [
        Kind::Standard,
        Kind::Dragged,
        Kind::Script,
        Kind::ScriptThenDragged,
    ] {
        for balloon_sync in [true, false] {
            let case = format!("{kind:?} sync={balloon_sync}");
            let material = Material {
                balloon_sync,
                ..Material::default()
            };
            let mut seat = boot(&material, 100, 96);
            place(&mut seat, kind);
            let before = seat.looks();

            seat.change_zoom(150);
            assert_ne!(seat.looks(), before, "{case}: 前提: 150% で見え方が変わる");
            seat.change_zoom(100);

            assert_eq!(seat.looks(), before, "{case}");
        }
    }
}

#[test]
fn a_script_balloon_touching_on_the_left_stays_without_a_gap_with_sync_off() {
    let material = Material {
        windowposition: None,
        balloon_sync: false,
        ..Material::default()
    };
    let mut seat = boot(&material, 100, 96);
    align(&mut seat, ScriptAlign::Left, true);

    for zoom in [150, 100] {
        seat.change_zoom(zoom);
        let look = seat.looks()[0];
        assert_eq!(
            look.balloon_from_char.0 + look.balloon_size.0,
            0,
            "{zoom}%: バルーンの右端が本体の左端に接する: {look:?}"
        );
    }
}

const LANDED_FACE: (u32, u32) = (517, 733);

/// 着地の前に台本が向きを右にし、`round_trip` なら 150% へ変えて 100% へ戻してから着地した見え方。
fn landed_looks(
    balloon_sync: bool,
    round_trip: bool,
) -> Vec<super::super::display_scaling_boot_test_support::ScopeLook> {
    let material = Material {
        balloon_sync,
        ..Material::default()
    };
    let mut seat = boot(&material, 100, 96);
    align(&mut seat, ScriptAlign::Right, false);
    let c0 = seat.char_window(0);
    assert!(
        seat.world.get::<ScriptBalloonUnsettled>(c0).is_some(),
        "前提: 着地の前"
    );
    if round_trip {
        seat.change_zoom(150);
        seat.change_zoom(100);
    }
    seat.show_char_face(0, LANDED_FACE);
    resettle_script_balloons(&mut seat.world, SEAT, &|s| s == 0);
    seat.looks()
}

#[test]
fn a_change_before_the_script_face_lands_round_trips() {
    for balloon_sync in [true, false] {
        assert_eq!(
            landed_looks(balloon_sync, true),
            landed_looks(balloon_sync, false),
            "sync={balloon_sync}"
        );
    }
}
