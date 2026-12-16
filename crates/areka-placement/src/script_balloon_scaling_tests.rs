//! 台本の面が着地する前に表示倍率が変わったときの、仮の標準の直しの決定論テスト。

use areka_emo_present::DisplayZoom;
use wintf::ecs::{DPI, SizeI, WindowPos};

use super::test_support::{CHAR_SIZES, script_world};
use super::*;
use crate::display_scaling::DisplayScaling;
use crate::follow::{BalloonFollow, OffsetRescale, rescale_follow_offset};
use crate::seat_windows::SeatStateForTest as _;

const SHIFT: PointPx = PointPx { x: 30, y: 20 };
const LANDED_W: i32 = 600;

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("範囲の内の％")
}

#[test]
fn a_change_before_landing_lands_on_the_position_of_the_new_zoom() {
    let mut w = script_world(&[]);
    let seat = GhostSeatId::FIRST;
    let c = w.windows.char_window(0).unwrap();
    let b = w.windows.balloon_window(0).unwrap();
    // 利用者が SHIFT だけ動かしたバルーンに、着地の前に台本が向きを右にした。
    let moved = w.world.get::<BalloonFollow>(c).unwrap().offset();
    w.world.entity_mut(c).insert(BalloonFollow::new(
        b,
        OffsetBase {
            offset: PointPx {
                x: moved.x + SHIFT.x,
                y: moved.y + SHIFT.y,
            },
            dpi: None,
            zoom: DisplayZoom::FULL,
        },
    ));
    mark_user_moved(&mut w.world, c);
    apply_script_balloon_align(&mut w.world, seat, 0, ScriptAlign::Right, false);
    assert!(w.world.entity(c).contains::<ScriptBalloonUnsettled>());

    // 100% → 150%: 席の値を替え、ずれを描く倍率の比で付け直し、窓を 1.5 倍にする（表示倍率の相の段）。
    w.world.put_first_seat_state(DisplayScaling {
        shell: zoom(150),
        ..DisplayScaling::default()
    });
    let dpi = DPI::from_dpi(96, 96);
    let base = w.world.get::<BalloonFollow>(c).unwrap().base();
    let OffsetRescale::Rescaled { offset, .. } = rescale_follow_offset(&base, dpi, zoom(150))
    else {
        panic!("100% → 150% は比で付け直す");
    };
    w.world
        .get_mut::<BalloonFollow>(c)
        .unwrap()
        .apply_rescaled(offset);
    rescale_unsettled_standard(&mut w.world, c, DisplayZoom::FULL, zoom(150));

    // 着地した面の大きさ（新しい倍率で描いた大きさ）。
    w.world.get_mut::<WindowPos>(c).unwrap().size = Some(SizeI {
        width: LANDED_W * 3 / 2,
        height: CHAR_SIZES[0].h * 3 / 2,
    });
    resettle_script_balloons(&mut w.world, seat, &|s| s == 0);

    // 右に接する標準の位置に、利用者のずらしを 1.5 倍したもの。
    assert_eq!(
        w.world.get::<BalloonFollow>(c).unwrap().offset(),
        PointPx {
            x: LANDED_W * 3 / 2 + SHIFT.x * 3 / 2,
            y: SHIFT.y * 3 / 2,
        }
    );
}
