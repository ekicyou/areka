//! 左右が自動の 2 つのスコープが、別のフレームで拡大率の違うモニタへ移る場面の決定論テスト。
//!
//! 作業領域は x が 31〜2574（中央 1302）。キャラクターは右端からスコープの順に左へ並ぶので、スコープ 1 の
//! 中心は 2574 − 幅 0 − 幅 1 ÷ 2 で、中央より左ならバルーンは右に出る。バルーンは 100% で 300×200。

use areka_placement::script_balloon::{ScriptAlign, apply_script_balloon_align};
use areka_placement::seat::GhostSeatId;

use super::super::transition_test_support::offset_of;
use super::super::{balloon_target, shell_target};
use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_rescale_test_support::{RescaleSeat, user_moves_balloon};

type Window = (usize, GhostWindowKind);

const ALL: [Window; 4] = [(0, Char), (0, Balloon), (1, Char), (1, Balloon)];

/// 利用者がバルーンを動かした量。
const SHIFT: (i32, i32) = (10, 7);

/// 100% ではスコープ 1 の中心が 1624 で左に出て、150% では 1149 で右に出る幅。
const WIDTHS: [i32; 2] = [700, 500];

fn at(s: &RescaleSeat, scope: usize) -> (i32, i32) {
    let offset = offset_of(&s.harness, scope);
    (offset.x, offset.y)
}

fn both(s: &RescaleSeat) -> [(i32, i32); 2] {
    [at(s, 0), at(s, 1)]
}

fn pair(widths: [i32; 2], moved: bool) -> RescaleSeat {
    let mut s = RescaleSeat::auto_pair(widths);
    assert_eq!(both(&s), [(-300, 0); 2], "前提: どちらも左に出る");
    if moved {
        for scope in [0, 1] {
            user_moves_balloon(&mut s.harness, scope, SHIFT);
        }
    }
    s
}

fn orders() -> Vec<[Window; 4]> {
    let mut all = Vec::new();
    for a in ALL {
        for b in ALL {
            for c in ALL {
                for d in ALL {
                    let order = [a, b, c, d];
                    if ALL.iter().all(|window| order.contains(window)) {
                        all.push(order);
                    }
                }
            }
        }
    }
    all
}

/// 4 つの窓を `order` の順に 1 フレームに 1 つずつ進める。`held` なら拡大率は初めに全部変わり、後の窓は札で待つ。
fn move_one_by_one(s: &mut RescaleSeat, to: u16, order: &[Window; 4], held: bool) {
    if held {
        s.harness.set_window_dpi(to);
        for done in 0..order.len() {
            s.run_frame_of(&order[done..], &order[done + 1..]);
        }
    } else {
        for &(scope, kind) in order {
            let window = s.window_of(scope, kind);
            s.harness
                .world
                .entity_mut(window)
                .insert(wintf::ecs::DPI::from_dpi(to, to));
            s.run_frame_of(&[(scope, kind)], &[]);
        }
    }
}

#[test]
fn automatic_sides_end_at_the_standard_in_every_order_of_the_windows() {
    let orders = orders();
    assert_eq!(orders.len(), 24);
    for (moved, at_96, at_144) in [
        (false, [(-300, 0); 2], [(-450, 0), (750, 0)]),
        (true, [(-290, 7); 2], [(-435, 11); 2]),
    ] {
        for order in &orders {
            for held in [false, true] {
                let case = format!("moved={moved} held={held} {order:?}");
                let mut s = pair(WIDTHS, moved);

                move_one_by_one(&mut s, 144, order, held);
                assert_eq!(both(&s), at_144, "{case}");

                move_one_by_one(&mut s, 96, order, held);
                assert_eq!(both(&s), at_96, "{case}: 96 へ戻る");
            }
        }
    }
}

#[test]
fn an_unmoved_automatic_side_is_decided_again_when_the_other_scope_moves() {
    for (first, moved, halfway, end) in [
        // スコープ 0 だけが広がると中心は 1274 で、右は自分の幅 500。
        (0, false, (500, 0), (750, 0)),
        // スコープ 1 だけが広がっても中心は 1499 で、左は自分のバルーンの幅 450。
        (1, false, (-450, 0), (750, 0)),
        (0, true, (-290, 7), (-435, 11)),
        (1, true, (-435, 11), (-435, 11)),
    ] {
        let case = format!("スコープ {first} が先 moved={moved}");
        let mut s = pair(WIDTHS, moved);
        for (scope, want) in [(first, halfway), (1 - first, end)] {
            s.harness.set_scope_dpi(scope, 144);
            s.run_frame_of(&[(scope, Char), (scope, Balloon)], &[]);
            assert_eq!(at(&s, 1), want, "{case}");
        }
    }
}

type Op = fn(&mut RescaleSeat);

const OPS: [(&str, Op); 4] = [
    ("操作なし", |_| {}),
    ("スコープ 0 のずらし", |s| s.set_offset((8, -6))),
    ("全部のスコープの初期化", |s| s.reset()),
    ("スコープ 1 の自動", |s| {
        assert!(apply_script_balloon_align(
            &mut s.harness.world,
            GhostSeatId::FIRST,
            1,
            ScriptAlign::None,
            true
        ));
    }),
];

/// スコープ 1 が 150% へ進み、スコープ 0 の `held` の窓が札で待つ間に、`op` と、スコープ 0 のキャラクターが
/// 幅 700 の面へ替わることと、`lands` ならスコープ 1 のバルーンが幅 340 の面へ替わることが起きた席。
///
/// 幅 0 が 750 のままならスコープ 1 の中心は 1449 で左、面が替わって 1050 になれば 1149 で右に出る。
fn face_during_the_wait(
    held: &[Window],
    moved: bool,
    op: Op,
    op_first: bool,
    lands: bool,
) -> RescaleSeat {
    let mut s = pair([500, 500], moved);
    s.harness.set_window_dpi(144);
    s.run_frame_of(&ALL, held);
    let left = if moved { (-435, 11) } else { (-450, 0) };
    assert_eq!(at(&s, 1), left, "前提: 幅 0 が 750 以下なら左に出る");
    if op_first {
        op(&mut s);
    }
    s.fake.target_mut(shell_target(0)).native = (700, 400);
    s.show(Char);
    s.land();
    if !op_first {
        op(&mut s);
    }
    if lands {
        s.fake.target_mut(balloon_target(1)).native = (340, 240);
        s.fake.show(&mut s.harness.world, balloon_target(1));
        s.land();
    }
    s.run_frame_of(held, &[]);
    s.land();
    s
}

#[test]
fn a_character_face_changed_while_its_scope_waits_decides_the_side_of_the_other_scope() {
    let mut wrong = Vec::new();
    for held in [&[(0, Char), (0, Balloon)][..], &[(0, Char)][..]] {
        for (name, op) in OPS {
            for op_first in [true, false] {
                for lands in [false, true] {
                    let s = face_during_the_wait(held, false, op, op_first, lands);
                    if at(&s, 1) != (750, 0) {
                        let end = at(&s, 1);
                        wrong.push(format!(
                            "{held:?} {name} 先={op_first} 着地={lands}: {end:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// キャラクターが先に進んでいれば、面が替わるだけではほかのスコープの側は決め直されない（待っていないときと
/// 同じ）。その後にスコープ 1 のバルーンの大きさが着けば、今の幅で決め直す。
#[test]
fn a_balloon_size_landing_during_the_wait_decides_the_side_by_the_width_shown_now() {
    for (name, op) in OPS {
        for op_first in [true, false] {
            let s = face_during_the_wait(&[(0, Balloon)], false, op, op_first, true);
            assert_eq!(at(&s, 1), (750, 0), "{name} 先={op_first}");
        }
    }
}

/// 操作を預けたスコープ自身のバルーンは、操作が届いたときの幅で解いた位置に着き、ほかのスコープの動かした
/// バルーンは側とずらしを保つ。
#[test]
fn a_moved_automatic_balloon_keeps_its_side_through_an_operation_on_the_waiting_scope() {
    let (_, offset) = OPS[1];
    for held in [&[(0, Char), (0, Balloon)][..], &[(0, Balloon)][..]] {
        for (lands, want) in [(false, (-435, 11)), (true, (-495, 11))] {
            let s = face_during_the_wait(held, true, offset, true, lands);
            // スコープ 0 は −450 ＋ ずらし 12 ＋ 利用者の 15、縦は −9 ＋ 11。
            assert_eq!(both(&s), [(-423, 2), want], "{held:?} 着地={lands}");
        }
    }
}
