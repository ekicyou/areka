//! 利用者がバルーンをドラッグしている間・離したときに、拡大率や大きさの変わりが重なる場面の決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。150% へ移ると幅 600 と 450×300 になる。

use areka_placement::follow::{MonitorSnapshot, move_window_to};
use areka_placement::script_balloon::ScriptAlign::{Center, Left, Right};
use areka_placement::spawn::BalloonLimit;

use super::super::shared_test_support::{
    boot_remembered_at_high, char_x, low_sizes, lower_the_scale,
};
use super::super::test_support::{FakeReports, FrameHarness, size_of};
use super::super::transition_test_support::{offset_of, window_pos_of};
use super::GhostWindowKind::{Balloon, Char};
use super::balloon_rescale_test_support::{
    PlacedBy, RescaleSeat, Split, grab_balloon, release_balloon, user_moves_balloon,
};

const SHIFT: (i32, i32) = (10, 7);
const PLACED_BY: [PlacedBy; 2] = [PlacedBy::Script, PlacedBy::Descript];

fn balloon_at(s: &RescaleSeat) -> (i32, i32) {
    let at = window_pos_of(&s.harness, s.window(Balloon));
    (at.x, at.y)
}

#[test]
fn a_balloon_released_while_waiting_gets_the_ratio_after_the_wait() {
    for by in PLACED_BY {
        for order in [[Char, Balloon], [Balloon, Char]] {
            for held in [false, true] {
                let case = format!("{by:?} {order:?} 札 {held}");
                let mut s = RescaleSeat::new(Left, by);
                s.set_dpi(&order, 144);
                if held {
                    s.run_frame(&order, &order);
                }
                s.grab(true);
                s.drag((10, 0));
                s.release();
                assert_eq!(s.offset(), (-290, 0), "{case}: 離した位置");

                s.run_frame(&order, &[]);

                assert_eq!(s.offset(), (-435, 0), "{case}");
                assert_eq!(s.shown_offset(), (-435, 0), "{case}: 窓の位置");
            }
        }
    }
}

#[test]
fn a_scale_change_during_a_drag_leaves_the_balloon_where_the_user_holds_it() {
    for by in PLACED_BY {
        for align in [Left, Center] {
            for first in [Char, Balloon] {
                for split in [Split::SameFrame, Split::SecondHeld, Split::SecondLater] {
                    let case = format!("{by:?} {align:?} {first:?} {split:?}");
                    let mut s = RescaleSeat::new(align.clone(), by);
                    s.grab(true);
                    s.drag(SHIFT);
                    let at = balloon_at(&s);

                    s.move_both(144, first, split);
                    assert_eq!(balloon_at(&s), at, "{case}: ドラッグ中");

                    s.release();
                    assert_eq!(balloon_at(&s), at, "{case}: 離した位置");
                    assert_eq!(s.offset(), s.shown_offset(), "{case}: 追従の値");
                }
            }
        }
    }
}

type Op = (&'static str, fn(&mut RescaleSeat));

/// 待ちの間に届く操作と、その後に位置を初期化したときに 150% で居る所。
const KEPT_OPS: [(Op, (i32, i32)); 6] = [
    (("右", |s| s.align(Right, true)), (600, 0)),
    (("ずらし", |s| s.set_offset((8, -6))), (-438, -9)),
    (("center", |s| s.align(Center, true)), (75, -300)),
    (("初期化", |s| s.reset()), (-450, 0)),
    (
        ("右のシェル", |s| {
            s.switch_shell(&[("sakura.balloon.alignment", "right")], Some((-290, 7)));
        }),
        (600, 0),
    ),
    (
        ("バルーン", |s| s.switch_balloon(192, Some("center"))),
        (75, -300),
    ),
];

/// 2 つの窓が 150% へ移る途中で待つ形。
const DRAG_WAITS: [Op; 3] = [
    ("拡大率だけ", |s| s.set_dpi(&[Char, Balloon], 144)),
    ("バルーンが札", |s| {
        s.set_dpi(&[Char, Balloon], 144);
        s.run_frame(&[Char, Balloon], &[Balloon]);
    }),
    ("両方が札", |s| {
        s.set_dpi(&[Char, Balloon], 144);
        s.run_frame(&[Char, Balloon], &[Char, Balloon]);
    }),
];

#[test]
fn a_balloon_dragged_after_a_kept_operation_stays_where_it_was_released() {
    const RELEASED: (i32, i32) = (-290, 0);
    for by in PLACED_BY {
        for (wait, begin) in DRAG_WAITS {
            for ((name, op), _) in KEPT_OPS {
                let case = format!("{by:?} {wait} {name}");
                let run = |steps: [fn(&mut RescaleSeat); 2]| {
                    let mut s = RescaleSeat::new(Left, by);
                    for step in steps {
                        step(&mut s);
                    }
                    s.grab(true);
                    let at = s.shown_offset();
                    s.drag((RELEASED.0 - at.0, RELEASED.1 - at.1));
                    s.release();
                    assert_eq!(s.offset(), RELEASED, "{case}: 離した位置");
                    s.run_frame(&[Char, Balloon], &[]);
                    s.land();
                    assert_eq!(s.offset(), s.shown_offset(), "{case}: 窓の位置");
                    s.offset()
                };
                let during = run([begin, op]);
                assert_eq!(during, run([op, begin]), "{case}: 待つ前の操作と同じ");
                if wait != "バルーンが札" {
                    assert_eq!(during, (-435, 0), "{case}");
                }
            }
        }
    }
}

#[test]
fn a_kept_operation_leaves_its_value_after_a_release_without_moving() {
    for by in PLACED_BY {
        for (wait, begin) in DRAG_WAITS {
            for ((name, op), standard) in KEPT_OPS {
                let case = format!("{by:?} {wait} {name}");
                let mut s = RescaleSeat::new(Left, by);
                begin(&mut s);
                op(&mut s);
                s.grab(true);
                s.release();

                s.run_frame(&[Char, Balloon], &[]);
                s.land();
                assert_eq!(s.offset(), s.shown_offset(), "{case}: 窓の位置");
                if wait != "バルーンが札" {
                    assert_eq!(s.offset(), (-450, 0), "{case}: 離した位置");
                }

                s.reset();
                let standard = standard_after(by, name, standard);
                assert_eq!(s.offset(), standard, "{case}: 効いている値");
            }
        }
    }
}

/// 操作 `name` の後に、150% で位置を初期化したバルーンが居る所。シェルと面の向きは、台本の向きに隠れる。
fn standard_after(by: PlacedBy, name: &str, standard: (i32, i32)) -> (i32, i32) {
    if by == PlacedBy::Script && matches!(name, "右のシェル" | "バルーン") {
        (-450, 0)
    } else {
        standard
    }
}

#[test]
fn a_wait_that_ends_while_the_balloon_is_held_still_leaves_it_in_the_hand() {
    let double = |(x, y): (i32, i32)| (x * 2, y * 2);
    let mut jumped = Vec::new();
    for by in PLACED_BY {
        for (wait, begin) in DRAG_WAITS {
            for ((name, op), standard) in KEPT_OPS {
                let case = format!("{by:?} {wait} {name}");
                let mut s = RescaleSeat::new(Left, by);
                begin(&mut s);
                op(&mut s);
                s.grab(true);
                let at = balloon_at(&s);

                s.run_frame(&[Char, Balloon], &[]);
                s.land();
                if balloon_at(&s) != at {
                    jumped.push(format!("{case}: {at:?} -> {:?}", balloon_at(&s)));
                    continue;
                }

                s.release();
                assert_eq!(balloon_at(&s), at, "{case}: 離した位置");
                let released = s.offset();
                assert_eq!(released, s.shown_offset(), "{case}: 追従の値");

                s.move_both(288, Char, Split::SameFrame);
                assert_eq!(s.offset(), double(released), "{case}: 離した後の比");

                s.reset();
                let standard = double(standard_after(by, name, standard));
                assert_eq!(s.offset(), standard, "{case}: 効いている値");
            }
        }
    }
    assert!(
        jumped.is_empty(),
        "{} 件\n{}",
        jumped.len(),
        jumped.join("\n")
    );
}

/// バルーンの窓が、どれかの画面の作業領域に収まっているか。
fn is_inside_a_work_area(s: &RescaleSeat) -> bool {
    let (x, y) = balloon_at(s);
    let size = size_of(&s.harness.world, s.window(Balloon)).expect("窓の大きさ");
    let snapshot = s.harness.world.resource::<MonitorSnapshot>();
    snapshot.work_areas.iter().any(|a| {
        a.left <= x && a.top <= y && x + size.width <= a.right && y + size.height <= a.bottom
    })
}

#[test]
fn a_scale_change_does_not_pull_a_held_balloon_back_into_the_screen() {
    for by in PLACED_BY {
        for first in [Char, Balloon] {
            let case = format!("{by:?} {first:?}");
            let mut s = RescaleSeat::new(Left, by);
            let balloon = s.window(Balloon);
            s.harness
                .world
                .entity_mut(balloon)
                .insert(BalloonLimit(true));
            s.grab(true);
            let from = balloon_at(&s);
            s.drag((-100 - from.0, 0));
            let at = balloon_at(&s);

            s.move_both(144, first, Split::SameFrame);
            assert_eq!(balloon_at(&s), at, "{case}: ドラッグ中");
            assert!(
                !is_inside_a_work_area(&s),
                "{case}: 前提: 画面の外に出ている"
            );

            s.release();
            let c = window_pos_of(&s.harness, s.window(Char));
            assert_eq!(s.offset(), (at.0 - c.x, at.1 - c.y), "{case}: 追従の値");
            assert!(is_inside_a_work_area(&s), "{case}: 離した後は画面の内");
        }
    }
}

#[test]
fn a_drag_that_cannot_move_the_balloon_does_not_stop_the_rebuild() {
    for first in [Char, Balloon] {
        let mut s = RescaleSeat::new(Left, PlacedBy::Script);
        s.user_moves(SHIFT);
        s.grab(false);

        s.move_both(144, first, Split::SameFrame);

        assert_eq!(s.offset(), (-435, 11), "{first:?}");
        assert_eq!(s.shown_offset(), (-435, 11), "{first:?}: 窓の位置");
        s.release();
        assert_eq!(s.offset(), (-435, 11), "{first:?}: 離した後");
    }
}

#[test]
fn a_script_command_during_a_drag_that_cannot_move_still_places_the_balloon() {
    let mut s = RescaleSeat::new(Left, PlacedBy::Script);
    s.user_moves(SHIFT);
    s.grab(false);

    s.align(Right, true);
    assert_eq!(s.offset(), (410, 7), "掴んだまま");

    s.release();
    assert_eq!(s.offset(), (410, 7), "離した後");
    assert_eq!(s.shown_offset(), (410, 7), "窓の位置");
}

#[test]
fn a_face_of_another_size_during_a_drag_moves_only_a_balloon_out_of_the_hand() {
    // 掴んで動かしている間は手の位置に残り、動かせない指定なら幅の差の 40 px だけ動く。
    for (movable, expected) in [(true, (-290, 7)), (false, (-330, 7))] {
        let mut s = RescaleSeat::new(Left, PlacedBy::Script);
        s.user_moves(SHIFT);
        s.grab(movable);

        s.harness.advance_frame();
        s.show_face(Balloon, (340, 240));

        assert_eq!(s.land(), expected, "movable={movable}: 掴んだまま");
        s.release();
        assert_eq!(s.shown_offset(), expected, "movable={movable}: 離した後");
    }
}

#[test]
fn a_zoom_during_a_drag_that_cannot_move_still_places_the_balloon_at_the_standard() {
    for by in PLACED_BY {
        let mut s = RescaleSeat::new(Left, by);
        s.harness.advance_frame();
        s.scale_shell(200);
        s.grab(false);
        s.harness.advance_frame();
        s.scale_shell(100);
        assert_eq!(s.offset(), (-300, 0), "{by:?}: 掴んだまま");
        s.release();
        assert_eq!(s.shown_offset(), (-300, 0), "{by:?}: 離した後");
    }
}

#[test]
fn a_shrunk_balloon_whose_drag_cannot_move_it_leaves_the_place_forced_by_its_old_size() {
    // 作業領域の右端は 2574。縮む前の幅 450 なら x は 2124 まで、縮んだ幅 300 なら標準の 2200 に収まる。
    let mut s = RescaleSeat::new(Right, PlacedBy::Descript);
    let (c, b) = (s.window(Char), s.window(Balloon));
    s.harness.world.entity_mut(b).insert(BalloonLimit(true));
    s.move_both(144, Char, Split::SameFrame);
    let at = window_pos_of(&s.harness, c);
    assert!(move_window_to(&mut s.harness.world, c, 1700, at.y));
    s.grab(false);

    s.move_both(96, Char, Split::SameFrame);

    assert_eq!(window_pos_of(&s.harness, c).x, 1800, "前提");
    assert_eq!(s.shown_offset(), (400, 0));
}

#[test]
fn releasing_at_the_same_place_decides_the_shift_again() {
    for (released, at_288) in [(false, (-900 + 3, 0)), (true, (-900 + 4, 0))] {
        let mut s = RescaleSeat::new(Left, PlacedBy::Script);
        s.user_moves((1, 0));
        s.move_both(144, Char, Split::SameFrame);
        assert_eq!(s.offset(), (-450 + 2, 0));
        if released {
            s.grab(true);
            s.release();
            assert_eq!(s.offset(), (-450 + 2, 0));
        }

        s.move_both(288, Char, Split::SameFrame);

        assert_eq!(s.offset(), at_288, "離し直した {released}");
    }
}

/// 離した後に 100% の大きさのキャラクターが出ても、バルーンが離した位置に残ることを見る。
fn lands_where_released(mut s: RescaleSeat) {
    s.release();
    let released = s.offset();
    assert_eq!(released, s.shown_offset(), "離した位置");
    assert!(s.is_unsettled(), "着地の前");

    s.first_show(&[(Char, (400, 400))]);

    assert_eq!(s.offset(), released);
    assert!(!s.is_unsettled(), "着地した");
}

#[test]
fn a_balloon_size_arriving_during_a_drag_is_not_added_at_the_landing() {
    let mut s = RescaleSeat::restored_before_first_show(Left, SHIFT);
    s.grab(true);
    s.drag((5, 0));
    s.first_show(&[(Balloon, (340, 240))]);
    assert_eq!(s.size(Balloon), (340, 240));
    lands_where_released(s);
}

#[test]
fn a_scale_change_during_a_drag_is_not_added_at_the_landing() {
    let mut s = RescaleSeat::restored_before_first_show(Left, SHIFT);
    s.first_show(&[(Balloon, (300, 200))]);
    s.grab(true);
    s.drag((5, 0));
    s.move_both(144, Char, Split::SameFrame);
    assert_eq!(s.size(Balloon), (450, 300));
    lands_where_released(s);
}

#[test]
fn a_script_align_during_a_drag_is_not_added_at_the_landing() {
    let mut s = RescaleSeat::restored_before_first_show(Left, SHIFT);
    s.grab(true);
    s.drag((5, 0));
    s.align(Right, false);
    lands_where_released(s);
}

#[test]
fn the_character_landing_during_a_drag_leaves_the_balloon_in_the_hand() {
    let mut s = RescaleSeat::restored_before_first_show(Right, SHIFT);
    s.grab(true);
    s.drag((5, 0));
    let at = balloon_at(&s);

    s.first_show(&[(Char, (500, 400))]);
    assert_eq!(balloon_at(&s), at, "ドラッグ中");

    s.release();
    s.first_show(&[]);
    assert_eq!(balloon_at(&s), at, "離した後");
    assert_eq!(s.offset(), s.shown_offset(), "追従の値");
    assert!(!s.is_unsettled());
}

#[test]
fn the_character_landing_during_a_drag_that_cannot_move_still_settles_the_balloon() {
    let mut s = RescaleSeat::restored_before_first_show(Right, SHIFT);
    s.grab(false);

    s.first_show(&[(Char, (500, 400))]);

    assert_eq!(s.offset(), (510, 7));
    assert!(!s.is_unsettled());
}

/// 200% で隣り合う 2 体の片方のバルーンを、画面の内でずらした席。
fn pair_with_a_shifted_balloon(scope: usize, limit: bool) -> (FrameHarness, FakeReports) {
    let mut harness = FrameHarness::new();
    let mut source = FakeReports::default();
    boot_remembered_at_high(&mut harness, &mut source);
    let balloon = harness.balloon_window(scope);
    harness
        .world
        .entity_mut(balloon)
        .insert(BalloonLimit(limit));
    user_moves_balloon(&mut harness, scope, SHIFT);
    (harness, source)
}

fn at_of(harness: &FrameHarness, scope: usize) -> (i32, i32) {
    let at = window_pos_of(harness, harness.balloon_window(scope));
    (at.x, at.y)
}

/// 100% へ移し、同じフレームの隣り合いの詰め直しまで進める。
fn lower_and_realign(harness: &mut FrameHarness, source: &mut FakeReports) {
    lower_the_scale(harness, source);
    let before = char_x(harness, 1);
    harness.run_chain_realign(&low_sizes());
    assert_ne!(char_x(harness, 1), before, "前提: 詰め直しが動いた");
}

#[test]
fn closing_the_gap_after_a_scale_change_leaves_the_held_balloon_in_the_hand() {
    for scope in [0, 1] {
        for limit in [true, false] {
            let case = format!("scope {scope} limit {limit}");
            let (mut harness, mut source) = pair_with_a_shifted_balloon(scope, limit);
            grab_balloon(&mut harness, scope, true);
            let at = at_of(&harness, scope);

            lower_and_realign(&mut harness, &mut source);
            assert_eq!(at_of(&harness, scope), at, "{case}: ドラッグ中");

            release_balloon(&mut harness, scope);
            assert_eq!(at_of(&harness, scope), at, "{case}: 離した位置");
            let c = window_pos_of(&harness, harness.char_window(scope));
            let follow = offset_of(&harness, scope);
            assert_eq!(
                (follow.x, follow.y),
                (at.0 - c.x, at.1 - c.y),
                "{case}: 追従の値"
            );
        }
    }
}

#[test]
fn closing_the_gap_still_moves_a_balloon_whose_drag_cannot_move_it() {
    for scope in [0, 1] {
        for limit in [true, false] {
            let case = format!("scope {scope} limit {limit}");
            let (mut free, mut source) = pair_with_a_shifted_balloon(scope, limit);
            let start = at_of(&free, scope);
            lower_and_realign(&mut free, &mut source);
            assert_ne!(at_of(&free, scope), start, "{case}: 前提");

            let (mut held, mut source) = pair_with_a_shifted_balloon(scope, limit);
            grab_balloon(&mut held, scope, false);
            lower_and_realign(&mut held, &mut source);

            assert_eq!(at_of(&held, scope), at_of(&free, scope), "{case}");
        }
    }
}

#[test]
fn a_character_moved_after_a_scale_change_leaves_the_held_balloon_in_the_hand() {
    type Move = fn(&mut RescaleSeat);
    let moves: [(&str, Move); 2] = [
        (
            "隠れていたキャラクターの大きさが届く",
            |s| {
                s.show(Char);
                s.land();
            },
        ),
        ("台本がキャラクターを動かす", |s| {
            let c = s.window(Char);
            let at = window_pos_of(&s.harness, c);
            assert!(move_window_to(&mut s.harness.world, c, at.x - 30, at.y));
        }),
    ];
    for by in PLACED_BY {
        for (name, act) in moves {
            let case = format!("{by:?} {name}");
            let mut s = RescaleSeat::new(Left, by);
            s.hide(&[Char]);
            s.grab(true);
            s.drag(SHIFT);
            let at = balloon_at(&s);
            s.move_both(144, Char, Split::SameFrame);

            act(&mut s);
            assert_eq!(balloon_at(&s), at, "{case}: ドラッグ中");

            s.release();
            assert_eq!(balloon_at(&s), at, "{case}: 離した位置");
            assert_eq!(s.offset(), s.shown_offset(), "{case}: 追従の値");
        }
    }
}
