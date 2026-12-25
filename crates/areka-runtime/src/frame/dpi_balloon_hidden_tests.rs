//! 拡大率が変わったときに見えておらず、大きさが後から届く窓の、バルーンの位置の決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。150% へ移ると幅 600 と 450×300 になる。

use std::sync::mpsc::channel;

use areka_emo_present::DisplayZoom;
use areka_placement::script_balloon::ScriptAlign::{self, Bottom, Center, Left, Right};

use super::super::balloon_target;
use super::super::test_support::FakeReports;
use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_rescale_test_support::{PlacedBy, RescaleSeat, Split};
use crate::scaling_write::ScalingChange;

const SHIFT: (i32, i32) = (10, 7);

const SPLITS: [Split; 3] = [Split::SameFrame, Split::SecondHeld, Split::SecondLater];

/// 見えていない窓と、それを出す順。
pub(super) const HIDDEN: [&[GhostWindowKind]; 4] =
    [&[Balloon], &[Char], &[Char, Balloon], &[Balloon, Char]];

fn seat(align: ScriptAlign, by: PlacedBy, moved: bool) -> RescaleSeat {
    let mut seat = RescaleSeat::new(align, by);
    if moved {
        seat.user_moves(SHIFT);
    }
    seat
}

/// 台本のバルーンの位置（移る前・両方が移った後・キャラクターだけ・バルーンだけ）。
struct Row {
    align: ScriptAlign,
    moved: bool,
    at_96: (i32, i32),
    both: (i32, i32),
    char_only: (i32, i32),
    balloon_only: (i32, i32),
}

fn rows() -> [Row; 4] {
    let row = |align, moved, at_96, both, char_only, balloon_only| Row {
        align,
        moved,
        at_96,
        both,
        char_only,
        balloon_only,
    };
    [
        row(Left, false, (-300, 0), (-450, 0), (-300, 0), (-450, 0)),
        row(Left, true, (-290, 7), (-435, 11), (-285, 11), (-440, 7)),
        row(Right, false, (400, 0), (600, 0), (600, 0), (400, 0)),
        row(Right, true, (410, 7), (615, 11), (615, 11), (410, 7)),
    ]
}

/// 隠れた窓を 1 つずつ出し、出すたびに位置が `at` のままで、控えが外れることを確かめる。
fn show_each_in_place(s: &mut RescaleSeat, hidden: &[GhostWindowKind], at: (i32, i32), case: &str) {
    assert_eq!(s.land(), at, "{case}: 出る前の突合");
    for &kind in hidden {
        assert!(s.is_late(kind), "{case}: {kind:?} は届いていない");
        s.show(kind);
        assert_eq!(s.land(), at, "{case}: {kind:?} が出た");
        assert_eq!(s.shown_offset(), at, "{case}: {kind:?} が出た窓の位置");
        assert!(!s.is_late(kind), "{case}: {kind:?} は届いた");
    }
    assert_eq!(
        (s.size(Char).0, s.size(Balloon)),
        (600, (450, 300)),
        "{case}"
    );
}

#[test]
fn a_hidden_window_ends_where_it_would_have_been_if_visible() {
    for r in rows() {
        for hidden in HIDDEN {
            for (first, alone) in [(Char, r.char_only), (Balloon, r.balloon_only)] {
                for split in SPLITS {
                    let case = format!(
                        "{:?} moved={} hidden={hidden:?} {first:?} {split:?}",
                        r.align, r.moved
                    );
                    let mut s = seat(r.align.clone(), PlacedBy::Script, r.moved);
                    s.hide(hidden);
                    let expected = match split {
                        Split::SameFrame => vec![r.both],
                        Split::SecondHeld | Split::SecondLater => vec![alone, r.both],
                    };

                    assert_eq!(s.move_both(144, first, split), expected, "{case}");
                    assert_eq!(s.shown_offset(), r.both, "{case}: 窓の位置");
                    show_each_in_place(&mut s, hidden, r.both, &case);
                }
            }
        }
    }
}

#[test]
fn hidden_windows_shown_in_the_same_frame_keep_the_settled_position() {
    for r in rows() {
        let mut s = seat(r.align.clone(), PlacedBy::Script, r.moved);
        s.hide(&[Char, Balloon]);
        s.move_both(144, Char, Split::SameFrame);
        s.show(Char);
        s.show(Balloon);

        assert_eq!(s.land(), r.both, "{:?} moved={}", r.align, r.moved);
        assert_eq!(s.shown_offset(), r.both, "{:?} moved={}", r.align, r.moved);
    }
}

#[test]
fn a_hidden_balloon_returns_to_the_start_without_ever_being_shown() {
    for r in rows() {
        for hidden in HIDDEN {
            let case = format!("{:?} moved={} hidden={hidden:?}", r.align, r.moved);
            let mut s = seat(r.align.clone(), PlacedBy::Script, r.moved);
            s.hide(hidden);
            s.move_both(144, Char, Split::SameFrame);
            s.land();

            assert_eq!(
                s.move_both(96, Balloon, Split::SameFrame),
                [r.at_96],
                "{case}"
            );
            for &kind in hidden {
                assert!(!s.is_late(kind), "{case}: {kind:?} は元の大きさに戻った");
                s.show(kind);
            }
            assert_eq!(s.land(), r.at_96, "{case}: 出た後");
        }
    }
}

/// 台本の値が無いバルーンは比だけで動き、大きさが届いても動かない。
#[test]
fn a_hidden_balloon_without_script_value_keeps_the_ratio_position() {
    for r in rows() {
        for hidden in HIDDEN {
            for first in [Char, Balloon] {
                let case = format!(
                    "{:?} moved={} hidden={hidden:?} {first:?}",
                    r.align, r.moved
                );
                let mut s = seat(r.align.clone(), PlacedBy::Descript, r.moved);
                s.hide(hidden);

                assert_eq!(
                    s.move_both(144, first, Split::SameFrame),
                    [r.both],
                    "{case}"
                );
                for &kind in hidden {
                    s.show(kind);
                    assert_eq!(s.land(), r.both, "{case}: {kind:?} が出た");
                }
            }
        }
    }
}

#[test]
fn a_face_changed_while_hidden_lands_at_the_standard_of_the_delivered_size() {
    // 100% の元の大きさと、150% での位置。(200, 133) は 150% で移る前の窓と同じ 300×200 になり、
    // 表示は大きさの報告を出さない。
    for (native, landed, left) in [
        ((340, 240), (510, 360), -510),
        ((200, 133), (300, 200), -300),
        ((300, 200), (450, 300), -450),
    ] {
        for (moved, shift) in [(false, (0, 0)), (true, (15, 11))] {
            for (align, x) in [(Left, left), (Right, 600)] {
                for hidden in HIDDEN {
                    let case = format!("{native:?} {align:?} moved={moved} hidden={hidden:?}");
                    let mut s = seat(align.clone(), PlacedBy::Script, moved);
                    s.hide(hidden);
                    s.move_both(144, Char, Split::SameFrame);
                    s.land();
                    s.show(Char);
                    s.show_face(Balloon, native);

                    let at = (x + shift.0, shift.1);
                    assert_eq!(s.land(), at, "{case}");
                    assert_eq!(s.shown_offset(), at, "{case}: 窓の位置");
                    assert_eq!(s.size(Balloon), landed, "{case}");
                    assert!(!s.is_late(Balloon), "{case}");
                    assert_eq!(s.land(), at, "{case}: 次のフレーム");
                }
            }
        }
    }
}

/// 待つ間に出た面の大きさの報告は、待ちが終わったフレームの突合で届く。相はその大きさで解き終えている。
#[test]
fn a_face_changed_while_the_balloon_waits_is_solved_in_the_phase() {
    for hidden in [false, true] {
        for (align, moved, waiting, settled) in [
            (Left, false, (-300, 0), (-510, 0)),
            (Left, true, (-285, 11), (-495, 11)),
            (Right, false, (600, 0), (600, 0)),
            (Right, true, (615, 11), (615, 11)),
        ] {
            let case = format!("{align:?} moved={moved} hidden={hidden}");
            let mut s = seat(align, PlacedBy::Script, moved);
            if hidden {
                s.hide(&[Balloon]);
            }
            s.set_dpi(&[Char, Balloon], 144);
            assert_eq!(s.run_frame(&[Char, Balloon], &[Balloon]), waiting, "{case}");
            s.show_face(Balloon, (340, 240));
            assert_eq!(s.land(), waiting, "{case}: 待つ窓には届かない");
            assert_eq!(s.size(Balloon), (300, 200), "{case}");

            assert_eq!(s.run_frame(&[Balloon], &[]), settled, "{case}: 相");
            assert_eq!(s.land(), settled, "{case}: 着地");
            assert_eq!(s.size(Balloon), (510, 360), "{case}");
            assert!(!s.is_late(Balloon), "{case}");
        }
    }
}

/// 控えのある窓がもう一度移って待つ間は、突合が控えを外さず、ずらしは控えの大きさから求まる。
#[test]
fn a_late_size_survives_the_wait_of_the_next_move() {
    for (moved, at_144, char_at_192, at_192) in [
        (false, (-450, 0), (-450, 0), (-600, 0)),
        (true, (-435, 11), (-430, 14), (-580, 14)),
    ] {
        let mut s = seat(Left, PlacedBy::Script, moved);
        s.hide(&[Balloon]);
        assert_eq!(s.move_both(144, Char, Split::SameFrame), [at_144]);
        s.set_dpi(&[Char, Balloon], 192);
        assert_eq!(s.run_frame(&[Char, Balloon], &[Balloon]), char_at_192);
        s.show(Balloon);
        assert_eq!(s.land(), char_at_192, "moved={moved}: 待つ間");
        assert!(s.is_late(Balloon), "moved={moved}: 待つ間");

        assert_eq!(s.run_frame(&[Balloon], &[]), at_192, "moved={moved}");
        assert_eq!(s.land(), at_192, "moved={moved}: 着地");
        assert!(!s.is_late(Balloon), "moved={moved}: 着地");
    }
}

/// 表示倍率の相は見えない窓の大きさもその場で書くので、控えは残らない。
#[test]
fn a_zoom_change_delivers_the_late_size() {
    let mut s = seat(Left, PlacedBy::Script, false);
    s.hide(&[Balloon]);
    s.move_both(144, Char, Split::SameFrame);
    assert!(s.is_late(Balloon));

    let (tx, rx) = channel();
    tx.send(ScalingChange::Shell(
        DisplayZoom::new(200).expect("25〜400"),
    ))
    .expect("受け口");
    s.harness.advance_frame();
    s.harness.run_display_scaling_phase(&mut s.fake, &rx);

    assert_eq!((s.offset(), s.size(Balloon)), ((-900, 0), (900, 600)));
    assert!(!s.is_late(Balloon));
    s.show(Balloon);
    assert_eq!(s.land(), (-900, 0));
}

/// 大きさを出せない表示層では窓の今の大きさで解き、届いたときに差を足す。
#[test]
fn an_unknown_late_size_is_added_when_it_lands() {
    for (moved, in_phase, landed) in [
        (false, (-300, 0), (-450, 0)),
        (true, (-285, 11), (-435, 11)),
    ] {
        let mut s = seat(Left, PlacedBy::Script, moved);
        let mut reports = FakeReports::default();
        s.set_dpi(&[Char, Balloon], 144);
        s.harness.advance_frame();
        s.harness.run_dpi_phase(&mut reports);
        assert_eq!(s.offset(), in_phase, "moved={moved}");
        assert!(!s.is_late(Balloon), "moved={moved}");

        reports.pending.insert(balloon_target(0).0, (450, 300));
        s.harness.run_reconcile(&mut reports);
        assert_eq!(s.offset(), landed, "moved={moved}");
    }
}

#[test]
fn a_face_change_at_the_same_scale_moves_only_by_the_balloon_size() {
    let change = |s: &mut RescaleSeat, kind, native| {
        s.harness.advance_frame();
        s.show_face(kind, native);
        s.land()
    };
    for (align, moved, by_balloon, by_char) in [
        (Left, false, (-340, 0), (-340, 0)),
        (Left, true, (-330, 7), (-330, 7)),
        (Right, false, (400, 0), (400, 0)),
        (Right, true, (410, 7), (410, 7)),
    ] {
        let case = format!("{align:?} moved={moved}");
        let mut s = seat(align, PlacedBy::Script, moved);
        assert_eq!(change(&mut s, Balloon, (340, 240)), by_balloon, "{case}");
        assert_eq!(change(&mut s, Char, (500, 400)), by_char, "{case}");
        assert!(!s.is_late(Balloon) && !s.is_late(Char), "{case}");
    }
}

type At = (i32, i32);

/// 言葉で決めた位置（両方が 144 へ移った後と、続けてキャラクターが幅 750 の面へ替わった後）。
const KEYWORDS: [(ScriptAlign, At, At); 2] = [
    (Center, (75, -300), (150, -300)),
    (Bottom, (75, 600), (150, 600)),
];

/// 144 で幅 750・高さ 600 になる面の元の大きさ。
const WIDE_FACE: (u32, u32) = (500, 400);

#[test]
fn a_character_face_changed_under_a_hidden_keyword_balloon_uses_the_size_to_come() {
    for (align, both, wide) in KEYWORDS {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for first in [Char, Balloon] {
                for split in SPLITS {
                    let case = format!("{align:?} {by:?} {first:?} {split:?}");
                    let mut s = seat(align.clone(), by, false);
                    s.hide(&[Balloon]);
                    s.move_both(144, first, split);
                    if by == PlacedBy::Descript {
                        s.reset();
                    }
                    assert_eq!(s.offset(), both, "{case}: 移った後");

                    s.show_face(Char, WIDE_FACE);
                    assert_eq!(s.land(), wide, "{case}: 面が替わった");
                    s.show(Balloon);
                    assert_eq!(s.land(), wide, "{case}: バルーンが出た");
                    assert_eq!(s.shown_offset(), wide, "{case}: 窓の位置");
                }
            }
        }
    }
}

#[test]
fn a_hidden_keyword_seat_ends_where_it_would_have_been_if_visible() {
    for (align, both, wide) in KEYWORDS {
        for hidden in HIDDEN {
            for first in [Char, Balloon] {
                for split in SPLITS {
                    let case = format!("{align:?} hidden={hidden:?} {first:?} {split:?}");
                    let mut s = seat(align.clone(), PlacedBy::Script, false);
                    s.hide(hidden);

                    assert_eq!(s.move_both(144, first, split).last(), Some(&both), "{case}");
                    show_each_in_place(&mut s, hidden, both, &case);
                    assert!(s.keyword_pending(), "{case}: 材料は残る");

                    s.show_face(Char, WIDE_FACE);
                    assert_eq!(s.land(), wide, "{case}: 次の面");
                    assert!(!s.keyword_pending(), "{case}: 材料は 1 度だけ");
                }
            }
        }
    }
}

/// 192 で描いた大きさが 96 の窓の大きさと同じになる面は、表示が大きさの報告を出さない。
#[test]
fn a_character_face_landing_at_the_old_window_size_is_solved_like_a_visible_one() {
    for (align, both, landed) in [
        (Center, (100, -400), (-100, -400)),
        (Bottom, (100, 800), (-100, 400)),
    ] {
        for hidden in [&[][..], &[Char], &[Char, Balloon]] {
            let case = format!("{align:?} hidden={hidden:?}");
            let mut s = seat(align.clone(), PlacedBy::Script, false);
            s.hide(hidden);
            assert_eq!(
                s.move_both(192, Char, Split::SameFrame),
                [both],
                "{case}: 移った後"
            );
            s.show_face(Char, (200, 200));

            assert_eq!(s.land(), landed, "{case}");
            assert_eq!(s.shown_offset(), landed, "{case}: 窓の位置");
            assert_eq!(s.size(Char), (400, 400), "{case}");
            assert!(!s.keyword_pending(), "{case}: 材料は 1 度だけ");
        }
    }
}

/// 台本の値も操作も無いスコープは、窓が書かれないまま着いた大きさでは出し直さない。
#[test]
fn an_untouched_keyword_balloon_is_not_solved_by_a_landing_that_writes_no_window() {
    let mut s = seat(Center, PlacedBy::Descript, false);
    s.hide(&[Char]);
    let after_move = s.move_both(192, Char, Split::SameFrame);
    s.show_face(Char, (200, 200));

    assert_eq!([s.land()][..], after_move);
    assert_eq!(s.size(Char), (400, 400), "窓の大きさは前と同じ");
    assert!(s.keyword_pending(), "材料は残る");
}

/// 隠れたまま初期化した後にもう一度移ると、控えはその拡大率の大きさに替わるが、位置は前の拡大率のままである。
#[test]
fn a_keyword_balloon_reset_while_hidden_is_solved_again_after_the_next_move() {
    for (align, at_192) in [(Center, (100, -400)), (Bottom, (100, 800))] {
        let mut s = seat(align.clone(), PlacedBy::Descript, false);
        s.hide(&[Char, Balloon]);
        s.move_both(144, Char, Split::SameFrame);
        s.reset();
        s.move_both(192, Char, Split::SameFrame);
        s.show(Char);
        s.show(Balloon);

        assert_eq!(s.land(), at_192, "{align:?}");
    }
}

/// 台本の値も操作も無いスコープは、バルーンの窓の今の大きさで 1 度だけ出し直す。
#[test]
fn an_untouched_keyword_balloon_is_solved_from_the_window_size() {
    for (hidden, after_move, landed) in [
        (&[Balloon][..], (150, -200), &[(150, -200)][..]),
        (&[Char], (50, -200), &[(75, -300)]),
        (&[Char, Balloon], (50, -200), &[(150, -200), (150, -200)]),
        (&[Balloon, Char], (50, -200), &[(50, -200), (75, -300)]),
    ] {
        for split in SPLITS {
            let case = format!("hidden={hidden:?} {split:?}");
            let mut s = seat(Center, PlacedBy::Descript, false);
            s.hide(hidden);
            assert_eq!(
                s.move_both(144, Char, split).last(),
                Some(&after_move),
                "{case}"
            );
            for (&kind, &at) in hidden.iter().zip(landed) {
                s.show(kind);
                assert_eq!(s.land(), at, "{case}: {kind:?} が出た");
            }
            assert!(!s.keyword_pending(), "{case}");
        }
    }
}
