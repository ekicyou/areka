//! DPI の低い画面へ移ってバルーンが縮んだとき、画面の端で寄せた位置に取り残されない決定論テスト。

use wintf::ecs::WindowPos;

use super::super::display_scaling_boot_test_support::{BootedSeat, Material, boot};

fn balloon_bottom(seat: &BootedSeat, scope: usize) -> i32 {
    let wp = seat
        .world
        .get::<WindowPos>(seat.balloon_window(scope))
        .expect("窓");
    wp.position.expect("窓の位置").y + wp.size.expect("窓の大きさ").height
}

/// バルーンを本体の上端から 440 px 下げ、スコープ 0 のバルーンの下端を作業領域の下端（1040）の手前に置く。
#[test]
fn a_balloon_near_the_screen_edge_returns_after_a_trip_to_a_higher_dpi_screen() {
    let material = Material {
        windowposition: Some((20, 440)),
        ..Material::default()
    };
    for high in [144, 192] {
        let mut seat = boot(&material, 100, 96);
        let before = seat.looks();
        assert_eq!(balloon_bottom(&seat, 0), 1017, "前提: 下端の手前");

        seat.move_to_dpi(high);
        assert_ne!(seat.looks(), before, "{high}: 前提: 見え方が変わる");
        seat.move_to_dpi(96);

        assert_eq!(seat.looks(), before, "{high} の画面から 96 の画面へ戻った");
    }
}
