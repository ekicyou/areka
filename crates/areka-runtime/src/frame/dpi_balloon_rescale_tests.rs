//! 拡大率の違うモニタへ移ったときの、キャラクターから見たバルーンの位置の決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。150% へ移ると幅 600 と 450×300 になる。

use areka_placement::script_balloon::ScriptAlign;

use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_rescale_test_support::{PlacedBy, RescaleSeat, Split};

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
