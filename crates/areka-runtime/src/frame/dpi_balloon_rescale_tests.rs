//! 拡大率の違うモニタへ移ったときの、キャラクターから見たバルーンの位置の決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。150% へ移ると幅 600 と 450×300 になる。

use std::sync::mpsc::channel;

use areka_emo_present::DisplayZoom;
use areka_placement::script_balloon::ScriptAlign;
use areka_placement::spawn::BalloonKeywordBase;
use wintf::ecs::Point;

use super::super::balloon_target;
use super::super::transition_test_support::{set_position, window_pos_of};
use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_rescale_test_support::{PlacedBy, RescaleSeat, Split};
use crate::scaling_write::ScalingChange;

/// 利用者がバルーンを動かした量。
const SHIFT: (i32, i32) = (10, 7);

const SPLITS: [Split; 3] = [Split::SameFrame, Split::SecondHeld, Split::SecondLater];

fn seat(align: &ScriptAlign, by: PlacedBy, moved: bool) -> RescaleSeat {
    let mut seat = RescaleSeat::new(align.clone(), by);
    if moved {
        seat.drag(SHIFT);
    }
    seat
}

/// 台本の値が無いバルーンの、窓の順ごとの位置。
struct Followed {
    align: ScriptAlign,
    moved: bool,
    at_96: (i32, i32),
    /// キャラクターを先に処理して 144 へ移った位置と、同じ順で 96 へ戻った位置。
    char_first: [(i32, i32); 2],
    /// バルーンを先に処理したときの同じ 2 つ。
    balloon_first: [(i32, i32); 2],
}

/// `left`・`right` は比だけで動く。言葉で決めた位置は、キャラクターの大きさが変わったときの
/// バルーンの窓の大きさで出し直すので、窓の順で変わる。
fn followed() -> Vec<Followed> {
    let row = |align, moved, at_96, char_first, balloon_first| Followed {
        align,
        moved,
        at_96,
        char_first,
        balloon_first,
    };
    use ScriptAlign::{Bottom, Center, Left, Right};
    let by_ratio =
        |align, moved, at_96, at_144| row(align, moved, at_96, [at_144, at_96], [at_144, at_96]);
    vec![
        by_ratio(Left, false, (-300, 0), (-450, 0)),
        by_ratio(Left, true, (-290, 7), (-435, 11)),
        by_ratio(Right, false, (400, 0), (600, 0)),
        by_ratio(Right, true, (410, 7), (615, 11)),
        row(
            Center,
            false,
            (50, -200),
            [(150, -200), (100, -133)],
            [(75, -300), (50, -200)],
        ),
        row(
            Center,
            true,
            (60, -193),
            [(150, -200), (100, -133)],
            [(75, -300), (50, -200)],
        ),
        row(
            Bottom,
            false,
            (50, 400),
            [(150, 600), (100, 400)],
            [(75, 600), (50, 400)],
        ),
        row(
            Bottom,
            true,
            (60, 407),
            [(150, 600), (100, 400)],
            [(75, 600), (50, 400)],
        ),
    ]
}

#[test]
fn a_balloon_without_script_value_keeps_its_position_in_every_order() {
    for f in followed() {
        let start = || {
            let s = seat(&f.align, PlacedBy::Descript, f.moved);
            assert_eq!(
                s.offset(),
                f.at_96,
                "{:?} moved={}: 移る前",
                f.align,
                f.moved
            );
            s
        };
        for (first, [at_144, back_at_96]) in [(Char, f.char_first), (Balloon, f.balloon_first)] {
            for split in SPLITS {
                let case = format!("{:?} moved={} {first:?} {split:?}", f.align, f.moved);
                let mut s = start();
                // 位置はキャラクターの窓を処理したフレームで変わる。
                let expected = match (first, split) {
                    (_, Split::SameFrame) => vec![at_144],
                    (Char, _) => vec![at_144, at_144],
                    (Balloon, _) => vec![f.at_96, at_144],
                };

                assert_eq!(s.move_both(144, first, split), expected, "{case}");
                assert_eq!(s.shown_offset(), at_144, "{case}: 窓の位置");
                assert_eq!(
                    s.move_both(96, first, split).last(),
                    Some(&back_at_96),
                    "{case}: 96 へ戻る"
                );
            }
        }
    }
}

#[test]
fn a_balloon_without_script_value_moves_only_with_the_character_window() {
    for f in followed() {
        let case = format!("{:?} moved={}", f.align, f.moved);
        let start = || seat(&f.align, PlacedBy::Descript, f.moved);

        assert_eq!(start().move_one(144, Char), f.char_first[0], "{case}");
        assert_eq!(start().move_one(144, Balloon), f.at_96, "{case}");
    }
}

/// 台本のバルーンを 144 へ移し、処理し終えた位置を返す。
fn scripted_at_144(
    align: &ScriptAlign,
    moved: bool,
    first: GhostWindowKind,
    split: Split,
) -> (i32, i32) {
    let mut s = seat(align, PlacedBy::Script, moved);
    let last = *s
        .move_both(144, first, split)
        .last()
        .expect("1 フレーム以上");
    assert_eq!(
        s.shown_offset(),
        last,
        "{align:?} {first:?} {split:?}: 窓の位置"
    );
    last
}

#[test]
fn an_unmoved_left_script_balloon_touches_the_character_at_the_new_scale() {
    let orders = [
        (Char, Split::SameFrame),
        (Char, Split::SecondHeld),
        (Char, Split::SecondLater),
        (Balloon, Split::SameFrame),
        (Balloon, Split::SecondHeld),
    ];
    for (first, split) in orders {
        assert_eq!(
            scripted_at_144(&ScriptAlign::Left, false, first, split),
            (-450, 0),
            "{first:?} {split:?}"
        );
    }
}

#[test]
fn an_unmoved_left_script_balloon_returns_to_the_start_position() {
    let mut s = seat(&ScriptAlign::Left, PlacedBy::Script, false);
    assert_eq!(s.offset(), (-300, 0), "移る前");
    s.move_both(144, Char, Split::SameFrame);

    assert_eq!(s.move_both(96, Char, Split::SameFrame), [(-300, 0)]);
}

#[test]
fn a_right_script_balloon_follows_the_character_processed_first() {
    for (moved, at_96, at_144) in [(false, (400, 0), (600, 0)), (true, (410, 7), (615, 11))] {
        assert_eq!(
            seat(&ScriptAlign::Right, PlacedBy::Script, moved).offset(),
            at_96,
            "moved={moved}: 移る前"
        );
        for split in SPLITS {
            assert_eq!(
                scripted_at_144(&ScriptAlign::Right, moved, Char, split),
                at_144,
                "moved={moved} {split:?}"
            );
        }
    }
}

#[test]
fn a_script_balloon_scaled_alone_keeps_the_user_shift_unscaled() {
    for (align, moved, at_96, balloon_at_144) in [
        (ScriptAlign::Left, false, (-300, 0), (-450, 0)),
        (ScriptAlign::Left, true, (-290, 7), (-440, 7)),
        (ScriptAlign::Right, false, (400, 0), (400, 0)),
        (ScriptAlign::Right, true, (410, 7), (410, 7)),
    ] {
        let mut s = seat(&align, PlacedBy::Script, moved);
        assert_eq!(s.offset(), at_96, "{align:?} moved={moved}: 移る前");
        assert_eq!(
            s.move_one(144, Balloon),
            balloon_at_144,
            "{align:?} moved={moved}"
        );
    }
}

/// 台本のバルーンの標準の位置（移る前・両方・バルーンだけ・キャラクターだけが 144 へ移った後）。
struct Standards {
    align: ScriptAlign,
    at_96: (i32, i32),
    both: (i32, i32),
    balloon_only: (i32, i32),
    char_only: (i32, i32),
}

fn standards() -> [Standards; 4] {
    let row = |align, at_96, both, balloon_only, char_only| Standards {
        align,
        at_96,
        both,
        balloon_only,
        char_only,
    };
    [
        row(
            ScriptAlign::Left,
            (-300, 0),
            (-450, 0),
            (-450, 0),
            (-300, 0),
        ),
        row(ScriptAlign::Right, (400, 0), (600, 0), (400, 0), (600, 0)),
        row(
            ScriptAlign::Center,
            (50, -200),
            (75, -300),
            (-25, -300),
            (150, -200),
        ),
        row(
            ScriptAlign::Bottom,
            (50, 400),
            (75, 600),
            (-25, 400),
            (150, 600),
        ),
    ]
}

/// 標準の位置に、動かしたときだけ `shift` を足す。
fn plus(at: (i32, i32), moved: bool, shift: (i32, i32)) -> (i32, i32) {
    if moved {
        (at.0 + shift.0, at.1 + shift.1)
    } else {
        at
    }
}

/// [`SHIFT`] を 144 / 96 倍した量。
const SHIFT_AT_144: (i32, i32) = (15, 11);

#[test]
fn a_script_balloon_ends_at_the_same_place_in_every_order_and_returns() {
    for s in standards() {
        for moved in [false, true] {
            let both = plus(s.both, moved, SHIFT_AT_144);
            for (first, alone) in [
                (Char, plus(s.char_only, moved, SHIFT_AT_144)),
                (Balloon, plus(s.balloon_only, moved, SHIFT)),
            ] {
                for split in SPLITS {
                    let case = format!("{:?} moved={moved} {first:?} {split:?}", s.align);
                    let mut seat = seat(&s.align, PlacedBy::Script, moved);
                    let at_96 = plus(s.at_96, moved, SHIFT);
                    assert_eq!(seat.offset(), at_96, "{case}: 移る前");
                    let expected = match split {
                        Split::SameFrame => vec![both],
                        Split::SecondHeld | Split::SecondLater => vec![alone, both],
                    };

                    assert_eq!(seat.move_both(144, first, split), expected, "{case}");
                    assert_eq!(seat.shown_offset(), both, "{case}: 窓の位置");
                    assert_eq!(
                        seat.move_both(96, first, split).last(),
                        Some(&at_96),
                        "{case}: 96 へ戻る"
                    );
                }
            }
        }
    }
}

#[test]
fn an_unmoved_keyword_balloon_keeps_its_keyword_base_in_every_order() {
    for align in [ScriptAlign::Center, ScriptAlign::Bottom] {
        for first in [Char, Balloon] {
            for split in SPLITS {
                let mut s = seat(&align, PlacedBy::Script, false);
                for dpi in [144, 96] {
                    s.move_both(dpi, first, split);
                    assert!(
                        s.harness
                            .world
                            .get::<BalloonKeywordBase>(s.window(Char))
                            .is_some(),
                        "{align:?} {first:?} {split:?} {dpi}"
                    );
                }
            }
        }
    }
}

/// 画面の境目では、先に進む窓の拡大率が 1 フレームごとに揺れ、後の窓は十数フレーム遅れて進む。
#[test]
fn a_scale_flipping_at_the_monitor_edge_ends_at_the_settled_position() {
    for s in standards() {
        for moved in [false, true] {
            for (first, second) in [(Char, Balloon), (Balloon, Char)] {
                let case = format!("{:?} moved={moved} {first:?}", s.align);
                let mut seat = seat(&s.align, PlacedBy::Script, moved);
                let at_192 = *seat
                    .move_both(192, first, Split::SameFrame)
                    .last()
                    .expect("1 フレーム");

                for kind in [first, second] {
                    seat.move_one(144, kind);
                    seat.move_one(192, kind);
                    if kind == first {
                        assert_eq!(seat.offset(), at_192, "{case}: 192 へ揺り戻った");
                    }
                    // 札で 1 フレーム待つ間に、拡大率が元へ戻る。
                    seat.set_dpi(&[kind], 144);
                    seat.run_frame(&[kind], &[kind]);
                    seat.move_one(192, kind);
                    seat.set_dpi(&[kind], 144);
                    seat.run_frame(&[kind], &[kind]);
                    seat.run_frame(&[kind], &[]);
                    let settled = seat.offset();
                    for _ in 0..12 {
                        assert_eq!(seat.run_frame(&[], &[]), settled, "{case}: 進む窓が無い");
                    }
                }

                let both = plus(s.both, moved, SHIFT_AT_144);
                assert_eq!(seat.offset(), both, "{case}");
                assert_eq!(seat.shown_offset(), both, "{case}: 窓の位置");
            }
        }
    }
}

/// 面が替わった大きさを拡大率の相が書いたとき、次の表示倍率の変わりもその面の大きさから解く。
#[test]
fn a_zoom_change_after_the_move_solves_from_the_face_drawn_by_the_move() {
    let mut s = seat(&ScriptAlign::Left, PlacedBy::Script, false);
    let target = balloon_target(0);
    s.fake.target_mut(target).native = (340, 240);
    s.fake.show(&mut s.harness.world, target);
    assert_eq!(s.move_both(144, Char, Split::SameFrame), [(-510, 0)]);

    let (tx, rx) = channel();
    tx.send(ScalingChange::Shell(
        DisplayZoom::new(200).expect("25〜400"),
    ))
    .expect("受け口");
    s.harness.advance_frame();
    s.harness.run_display_scaling_phase(&mut s.fake, &rx);

    assert_eq!(s.offset(), (-1020, 0));
}

/// 画面の左端から少しだけ見えていたバルーンは、組み直した位置が画面の外でも、見える所に留まる。
#[test]
fn a_rebuilt_balloon_is_kept_from_leaving_the_screen() {
    const WORK_AREA_LEFT: i32 = 31;
    for first in [Char, Balloon] {
        let mut s = seat(&ScriptAlign::Left, PlacedBy::Script, true);
        let (c, b) = (s.window(Char), s.window(Balloon));
        let at = Point::new(WORK_AREA_LEFT - 5, window_pos_of(&s.harness, c).y);
        set_position(&mut s.harness, c, at);
        let (x, y) = s.offset();
        set_position(&mut s.harness, b, Point::new(at.x + x, at.y + y));

        assert_eq!(
            s.move_both(144, first, Split::SameFrame),
            [(-435, 11)],
            "{first:?}"
        );

        assert_eq!(window_pos_of(&s.harness, b).x, WORK_AREA_LEFT, "{first:?}");
    }
}
