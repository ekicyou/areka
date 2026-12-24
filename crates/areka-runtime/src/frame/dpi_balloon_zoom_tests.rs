//! 表示倍率と合計の上限が、拡大率の違うモニタへの移りに重なる場面の決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。シェルとバルーンの表示倍率は連携しない。

use areka_placement::script_balloon::ScriptAlign::{self, Left, Right};
use areka_placement::script_balloon::resettle_script_balloons;
use areka_placement::seat::GhostSeatId;
use wintf::ecs::Point;

use super::super::transition_test_support::{set_position, window_pos_of};
use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_rescale_test_support::{PlacedBy, RescaleSeat, Split};

/// 利用者がバルーンを動かした量。
const SHIFT: (i32, i32) = (10, 7);

const SPLITS: [Split; 3] = [Split::SameFrame, Split::SecondHeld, Split::SecondLater];

/// 標準から離れた分（−580 は標準 −300 から 280）は、次の移りで利用者のずらしに入る。
#[test]
fn a_shell_only_zoom_moves_by_the_ratio_and_the_gap_joins_the_shift_of_the_next_move() {
    for (moved, zoomed, both, char_only, balloon_only) in [
        (true, (-580, 14), (-870, 21), (-720, 21), (-730, 14)),
        (false, (-300, 0), (-450, 0), (-300, 0), (-450, 0)),
    ] {
        for (first, alone) in [(Char, char_only), (Balloon, balloon_only)] {
            for split in SPLITS {
                let case = format!("moved={moved} {first:?} {split:?}");
                let mut s = RescaleSeat::new(Left, PlacedBy::Script);
                if moved {
                    s.user_moves(SHIFT);
                }
                s.harness.advance_frame();
                s.scale_shell(200);
                assert_eq!(
                    (s.offset(), s.shown_offset()),
                    (zoomed, zoomed),
                    "{case}: 変えた直後"
                );
                assert_eq!((s.size(Char).0, s.size(Balloon).0), (800, 300), "{case}");

                let expected = match split {
                    Split::SameFrame => vec![both],
                    Split::SecondHeld | Split::SecondLater => vec![alone, both],
                };
                assert_eq!(s.move_both(144, first, split), expected, "{case}");
                assert_eq!(s.shown_offset(), both, "{case}: 窓の位置");
                assert_eq!(
                    s.move_both(96, first, split).last(),
                    Some(&zoomed),
                    "{case}: 96 へ戻る"
                );
            }
        }
    }
}

/// シェルを 400% にした席。192 の画面では上限で 200% に下がり、キャラクターは幅 1600 のまま、バルーンだけ 2 倍になる。
pub(super) fn capped_after_a_move(align: ScriptAlign, by: PlacedBy, moved: bool) -> RescaleSeat {
    let mut s = RescaleSeat::new(align, by);
    s.harness.advance_frame();
    s.scale_shell(400);
    if moved {
        s.user_moves(SHIFT);
    }
    s
}

/// キャラクターの描く倍率が変わらないので、ずらしには比が掛からない。台本の値が無く動かしたバルーンは、
/// 比だけで動くので標準の差が入らない。
#[test]
fn a_move_into_the_total_limit_ends_at_the_size_drawn_there() {
    for (align, by, moved, before, after) in [
        (Left, PlacedBy::Script, false, (-300, 0), (-600, 0)),
        (Left, PlacedBy::Script, true, (-290, 7), (-590, 7)),
        (Right, PlacedBy::Script, false, (1600, 0), (1600, 0)),
        (Right, PlacedBy::Script, true, (1610, 7), (1610, 7)),
        (Left, PlacedBy::Descript, false, (-300, 0), (-600, 0)),
        (Left, PlacedBy::Descript, true, (-290, 7), (-290, 7)),
    ] {
        for first in [Char, Balloon] {
            for split in SPLITS {
                let case = format!("{align:?} {by:?} moved={moved} {first:?} {split:?}");
                let mut s = capped_after_a_move(align.clone(), by, moved);
                assert_eq!(s.offset(), before, "{case}: 移る前");
                let last = s.move_both(192, first, split).last().copied();

                assert_eq!(last, Some(after), "{case}");
                assert_eq!(s.shown_offset(), after, "{case}: 窓の位置");
                assert_eq!(
                    (s.size(Char).0, s.size(Balloon).0),
                    (1600, 600),
                    "{case}: 前提"
                );
                assert_eq!(
                    s.move_both(96, first, split).last(),
                    Some(&before),
                    "{case}: 96 へ戻る"
                );
            }
        }
    }
}

/// 300% は 192 の画面で 200% に下がり、キャラクターの幅は 1200 から 1600 になる。バルーンは組み直しが
/// 画面の外へ出るのを防いで置くので、上限の解き直しがもう一度据えると、画面の外の標準の位置へ出てしまう。
#[test]
fn the_total_limit_does_not_place_a_rebuilt_script_balloon_again() {
    const WORK_AREA_LEFT: i32 = 31;
    for first in [Char, Balloon] {
        let mut s = RescaleSeat::new(Left, PlacedBy::Script);
        s.harness.advance_frame();
        s.scale_shell(300);
        let (c, b) = (s.window(Char), s.window(Balloon));
        let at = Point::new(WORK_AREA_LEFT + 100, window_pos_of(&s.harness, c).y);
        set_position(&mut s.harness, c, at);
        set_position(&mut s.harness, b, Point::new(at.x - 300, at.y));

        assert_eq!(
            s.move_both(192, first, Split::SameFrame),
            [(-600, 0)],
            "{first:?}"
        );

        assert_eq!((s.size(Char).0, s.size(Balloon).0), (1600, 600), "前提");
        let char_x = window_pos_of(&s.harness, c).x;
        assert!(
            char_x < WORK_AREA_LEFT,
            "前提: 標準の位置は画面の外 {char_x}"
        );
        assert_eq!(window_pos_of(&s.harness, b).x, WORK_AREA_LEFT, "{first:?}");
    }
}

/// 出る前は窓の大きさが替わらないので、上限に掛かる移りでは仮の標準のまま残り、出たときの大きさの差が 1 度だけ入る。
#[test]
fn a_command_before_the_first_show_lands_once_on_a_screen_at_the_total_limit() {
    // 初めて出る面は幅 500（描くと 2000）と 300（描くと 600）。
    const SHOWN: [(GhostWindowKind, (u32, u32)); 2] = [(Char, (500, 400)), (Balloon, (300, 200))];
    for (align, moved, waiting, landed) in [
        (Left, false, (-300, 0), (-600, 0)),
        (Left, true, (-290, 7), (-590, 7)),
        (Right, false, (1600, 0), (2000, 0)),
        (Right, true, (1610, 7), (2010, 7)),
    ] {
        for frames in [
            &[&SHOWN[..]][..],
            &[&SHOWN[..1], &SHOWN[1..]][..],
            &[&SHOWN[1..], &SHOWN[..1]][..],
        ] {
            for first in [Char, Balloon] {
                for split in SPLITS {
                    let case = format!("{align:?} moved={moved} {frames:?} {first:?} {split:?}");
                    let mut s = capped_after_a_move(Left, PlacedBy::Descript, moved);
                    s.unshow();
                    s.align(align.clone(), false);
                    assert!(s.is_unsettled(), "{case}: 前提: 着地の前");

                    assert_eq!(
                        s.move_both(192, first, split).last(),
                        Some(&waiting),
                        "{case}: 出る前"
                    );
                    assert!(s.is_unsettled(), "{case}: 前提: まだ着地の前");
                    let ends: Vec<_> = frames.iter().map(|shown| s.first_show(shown)).collect();

                    assert_eq!(ends.last(), Some(&landed), "{case}");
                    assert!(!s.is_unsettled(), "{case}");
                    assert_eq!(s.shown_offset(), landed, "{case}: 窓の位置");
                }
            }
        }
    }
}

/// 大きさの分かっている窓では、着地の前でも移りがバルーンの大きさを替える。仮の標準も一緒に替わらないと、
/// 着地のときに標準の差 −300 がもう一度入る。
#[test]
fn a_provisional_standard_follows_the_balloon_resized_at_the_total_limit() {
    for (align, moved, after, landed) in [
        (Left, false, (-600, 0), (-600, 0)),
        (Left, true, (-590, 7), (-590, 7)),
        (Right, false, (1600, 0), (2000, 0)),
        (Right, true, (1610, 7), (2010, 7)),
    ] {
        for first in [Char, Balloon] {
            for split in SPLITS {
                let case = format!("{align:?} moved={moved} {first:?} {split:?}");
                let mut s = capped_after_a_move(Left, PlacedBy::Descript, moved);
                s.align(align.clone(), false);

                assert_eq!(
                    s.move_both(192, first, split).last(),
                    Some(&after),
                    "{case}"
                );
                assert!(s.is_unsettled(), "{case}: 前提: 着地の前");
                s.show_face(Char, (500, 400));
                s.land();
                resettle_script_balloons(&mut s.harness.world, GhostSeatId::FIRST, &|scope| {
                    scope == 0
                });

                assert_eq!(s.offset(), landed, "{case}: 着地の後");
                assert!(!s.is_unsettled(), "{case}");
            }
        }
    }
}
