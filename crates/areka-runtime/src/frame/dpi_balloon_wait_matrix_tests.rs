//! 拡大率の処理を待つ間の操作に、隠れた窓・待ちの間の表示・もう一度変わる拡大率・初めての表示が重なる場面の決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。150% へ移ると幅 600 と 450×300 になる。

use areka_placement::script_balloon::ScriptAlign::{Bottom, Center, Left, Right};

use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_hidden_tests::HIDDEN;
use super::balloon_rescale_test_support::{PlacedBy, RescaleSeat, Split};
use super::balloon_wait_sequence_tests::{
    BALLOON_SWITCHES, CHAR_FACES, Placed, Seat, WIDER, assert_none, seats, seats_and_right,
};
use super::balloon_wait_tests::{
    AUTO_SHELL, BALLOON_SWITCH_WAITS, Op, RIGHT_SHELL, SAVED, SHIFT, placed_by_face,
};

/// 操作と、それを済ませたバルーンが、台本の値も利用者のずらしも持たないか（引数は前に動かしたか）。
type Named = (&'static str, Op, fn(bool) -> bool);

const OPS: [Named; 8] = [
    (
        "右のシェルと記憶",
        |s| s.switch_shell(RIGHT_SHELL, SAVED),
        |_| false,
    ),
    ("初期化", |s| s.reset(), |_| true),
    ("ずらし", |s| s.set_offset((8, -6)), |_| false),
    ("数の面", |s| s.face(Some("20"), Some(-10)), |moved| !moved),
    ("右", |s| s.align(Right, true), |_| false),
    (
        "自動のシェル",
        |s| s.switch_shell(AUTO_SHELL, None),
        |_| true,
    ),
    ("center", |s| s.align(Center, true), |_| false),
    (
        "center の面",
        |s| s.face(Some("center"), Some(-10)),
        |moved| !moved,
    ),
];

/// 追従の値と、窓の位置。
type Ends = ((i32, i32), (i32, i32));

fn ends(mut s: RescaleSeat) -> Ends {
    s.land();
    (s.offset(), s.shown_offset())
}

fn compare(wrong: &mut Vec<String>, case: String, during: Ends, after: Ends) {
    if during != after {
        wrong.push(format!("{case}: {during:?} / {after:?}"));
    }
}

/// `hidden` の窓が隠れたまま、`ops` を 1 フレームに 1 つずつ待ちの間か待ちの後に届け、待ちの後に窓を出す。
fn hidden_through(
    (by, from, moved): Seat,
    hidden: &[GhostWindowKind],
    (wait, begin, end): (&str, Op, Op),
    ops: &[Op],
    during: bool,
) -> Ends {
    let mut s = placed_by_face(by, from, moved);
    s.hide(hidden);
    begin(&mut s);
    if !during {
        end(&mut s);
        s.land();
    }
    for op in ops {
        op(&mut s);
        if !during || wait.ends_with("札") {
            s.land();
        }
    }
    if during {
        end(&mut s);
        s.land();
    }
    for &kind in hidden {
        s.show(kind);
        s.land();
    }
    ends(s)
}

fn assert_hidden_same_as_after_the_wait(sequences: &[(&str, &[Op])]) {
    let mut wrong = Vec::new();
    for seat in seats() {
        for hidden in &HIDDEN[..3] {
            for wait in BALLOON_SWITCH_WAITS {
                for (name, ops) in sequences {
                    let run = |during| hidden_through(seat, hidden, wait, ops, during);
                    let case = format!("{seat:?} {hidden:?} {} {name}", wait.0);
                    compare(&mut wrong, case, run(true), run(false));
                }
            }
        }
    }
    assert_none(wrong);
}

#[test]
fn script_commands_and_a_reset_on_hidden_windows_end_where_they_would_after_the_wait() {
    assert_hidden_same_as_after_the_wait(&[
        ("右", &[|s| s.align(Right, true)]),
        ("ずらし", &[|s| s.set_offset((8, -6))]),
        ("初期化", &[|s| s.reset()]),
    ]);
}

#[test]
fn faces_and_switches_on_hidden_windows_end_where_they_would_after_the_wait() {
    assert_hidden_same_as_after_the_wait(&[
        ("数の面", &[|s| s.face(Some("20"), Some(-10))]),
        ("シェル", &[|s| s.switch_shell(RIGHT_SHELL, SAVED)]),
        ("バルーン", &[|s| s.switch_balloon(192, Some("40"))]),
    ]);
}

#[test]
fn two_operations_on_hidden_windows_end_where_they_would_after_the_wait() {
    let mut wrong = Vec::new();
    // 隣どうしの組（最後の次は最初）を、席と待ち方へ順に割り当てる。
    let mut ops: Vec<_> = OPS.iter().map(|&(name, op, _)| (name, op)).collect();
    ops.push(BALLOON_SWITCHES[2]);
    let mut next = (0..ops.len()).cycle();
    for seat in seats() {
        for hidden in HIDDEN {
            for wait in BALLOON_SWITCH_WAITS {
                for at in next.by_ref().take(2) {
                    let ((first, a), (second, b)) = (ops[at], ops[(at + 1) % ops.len()]);
                    let run = |during| hidden_through(seat, hidden, wait, &[a, b], during);
                    let case = format!("{seat:?} {hidden:?} {} {first} → {second}", wait.0);
                    compare(&mut wrong, case, run(true), run(false));
                }
            }
        }
    }
    assert_none(wrong);
}

#[test]
fn a_reset_on_hidden_windows_ends_at_the_keyword_standard_of_the_new_sizes() {
    for (from, both, balloon_only) in [
        ("center", (75, -300), (-25, -300)),
        ("bottom", (75, 600), (-25, 400)),
    ] {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                for hidden in HIDDEN {
                    for wait in BALLOON_SWITCH_WAITS {
                        let seat = (by, Some(from), moved);
                        let at = hidden_through(seat, hidden, wait, &[|s| s.reset()], true);
                        let want = if wait.0 == "バルーンだけ" {
                            balloon_only
                        } else {
                            both
                        };
                        assert_eq!(at, (want, want), "{seat:?} {hidden:?} {}", wait.0);
                    }
                }
            }
        }
    }
}

/// `hidden` の窓が隠れたまま、`steps` を 1 フレームに 1 つずつ、待ちの間か待ちの後に届ける。
fn shown_after(
    (by, from, moved): Seat,
    hidden: GhostWindowKind,
    (wait, begin, end): (&str, Op, Op),
    steps: [Op; 2],
    during: bool,
) -> Ends {
    let mut s = placed_by_face(by, from, moved);
    s.hide(&[hidden]);
    begin(&mut s);
    if !during {
        end(&mut s);
        s.land();
    }
    for step in steps {
        step(&mut s);
        if !during || wait.ends_with("札") {
            s.land();
        }
    }
    if during {
        end(&mut s);
    }
    ends(s)
}

#[test]
fn a_hidden_balloon_shown_wider_after_an_operation_ends_where_it_would_after_the_wait() {
    let (mut wrong, mut compared) = (Vec::new(), 0);
    for seat in seats() {
        let (by, _, moved) = seat;
        for wait in BALLOON_SWITCH_WAITS {
            for (name, op, leaves_no_shift) in OPS {
                // 台本の値もずらしも無くなるバルーンは、待ちの間は届いた大きさの標準に置く。
                // 待ちの後では、大きさが操作より先に着いたときの位置がそれに当たる。
                let to_delivered = by == PlacedBy::Descript && leaves_no_shift(moved);
                compared += 1;
                let case = format!("{seat:?} {} {name}", wait.0);
                let during = shown_after(seat, Balloon, wait, [op, WIDER], true);
                let after_steps = if to_delivered {
                    [WIDER, op]
                } else {
                    [op, WIDER]
                };
                let after = shown_after(seat, Balloon, wait, after_steps, false);
                compare(&mut wrong, case, during, after);
            }
        }
    }
    assert_none(wrong);
    assert_eq!(compared, 320, "比べた組");
}

/// 離したときに言葉で決めた位置の材料が外れるので、キャラクターが札で待つ間に出ても、ずらしに比が掛かるだけになる。
#[test]
fn a_moved_keyword_balloon_shown_wider_while_the_character_waits_keeps_the_ratio_position() {
    let character_held = BALLOON_SWITCH_WAITS[3];
    assert_eq!(character_held.0, "キャラクターが札", "前提");
    let seat = (PlacedBy::Descript, Some("center"), true);
    let op: Op = |s| s.face(Some("center"), None);
    for during in [true, false] {
        let at = shown_after(seat, Balloon, character_held, [op, WIDER], during);
        assert_eq!(at, ((90, -290), (90, -290)), "待ちの間 {during}");
    }
}

/// 操作が届いた次のフレームで、隠れていたキャラクターが、待ちの間か待ちの後に同じ面のまま出る。
#[test]
fn a_hidden_character_shown_after_an_operation_ends_where_it_would_after_the_wait() {
    let mut wrong = Vec::new();
    for seat in seats() {
        for wait in BALLOON_SWITCH_WAITS {
            for (name, op, _) in OPS {
                let show: Op = |s| s.show(Char);
                let run = |during| shown_after(seat, Char, wait, [op, show], during);
                compare(
                    &mut wrong,
                    format!("{seat:?} {} {name}", wait.0),
                    run(true),
                    run(false),
                );
            }
        }
    }
    assert_none(wrong);
}

/// 操作が届き、同じフレームか次のフレームでキャラクターの面が替わる。どちらも待ちの間か、待ちの後に届く。
fn char_face_after(
    seat: &dyn Fn() -> RescaleSeat,
    hidden: bool,
    (wait, begin, end): (&str, Op, Op),
    steps: [Op; 2],
    same_frame: bool,
    during: bool,
) -> Ends {
    let mut s = seat();
    if hidden {
        s.hide(&[Char]);
    }
    begin(&mut s);
    if !during {
        end(&mut s);
        s.land();
    }
    // 札の無い待ちは、拡大率が変わったフレームの相より前なので、突合を挟めない。
    let frames = !during || wait.ends_with("札");
    let [op, face] = steps;
    op(&mut s);
    if frames && !same_frame {
        s.land();
    }
    face(&mut s);
    if frames {
        s.land();
    }
    if during {
        end(&mut s);
    }
    ends(s)
}

/// 面の幅・隠れているか・同じフレームかの 8 通りを、席と待ち方と操作へ順に割り当てて比べ、8 通りごとの比べた組の数を返す。
fn compare_with_a_character_face(seats: &[Placed], ops: &[(&str, Op)]) -> [usize; 8] {
    let (mut wrong, mut compared) = (Vec::new(), [0; 8]);
    for (seat_at, seat) in seats.iter().enumerate() {
        for (wait_at, wait) in BALLOON_SWITCH_WAITS.into_iter().enumerate() {
            for (op_at, &(name, op)) in ops.iter().enumerate() {
                let way = (seat_at + wait_at + op_at) % 8;
                let (width, face) = CHAR_FACES[way % 2];
                let (hidden, same_frame) = (way / 2 % 2 == 1, way / 4 == 1);
                compared[way] += 1;
                let run = |during| {
                    char_face_after(&seat.build, hidden, wait, [op, face], same_frame, during)
                };
                let case = format!(
                    "{} {} {name} {width} 隠れ {hidden} 同じフレーム {same_frame}",
                    seat.name, wait.0
                );
                compare(&mut wrong, case, run(true), run(false));
            }
        }
    }
    assert_none(wrong);
    compared
}

#[test]
fn a_character_face_of_another_width_after_an_operation_ends_where_it_would_after_the_wait() {
    let ops = OPS.map(|(name, op, _)| (name, op));
    let compared = compare_with_a_character_face(&seats_and_right()[..8], &ops);
    assert_eq!(compared, [40; 8], "8 通りのそれぞれで比べた組");
}

/// 台本の値の無いバルーンを据える操作も、届いたときのキャラクターの幅で解く（右に置くと、幅がそのまま位置になる）。
#[test]
fn a_character_face_after_an_operation_without_a_script_value_ends_where_it_would_after_the_wait() {
    let ops: [(&str, Op); 3] = [
        ("右のシェル", |s| s.switch_shell(RIGHT_SHELL, None)),
        ("初期化", |s| s.reset()),
        ("数の面", |s| s.face(Some("20"), Some(-10))),
    ];
    let compared = compare_with_a_character_face(&seats_and_right(), &ops);
    assert_eq!(compared.iter().sum::<usize>(), 150, "比べた組");
}

const BOTH_AT_144: Op = |s| s.set_dpi(&[Char, Balloon], 144);
const BOTH_HELD: Op = |s| {
    s.run_frame(&[Char, Balloon], &[Char, Balloon]);
};
const BALLOON_HELD: Op = |s| {
    s.run_frame(&[Char, Balloon], &[Balloon]);
};
const CHAR_HELD: Op = |s| {
    s.run_frame(&[Balloon, Char], &[Char]);
};
const SETTLE: Op = |s| {
    s.run_frame(&[Char, Balloon], &[]);
};

/// 待ちの間に拡大率がもう一度変わり、その前・変わった直後・次のフレームの後に、操作が 1 つずつ届く。
fn assert_same_when_the_scale_changes_again(again: Op) {
    let mut wrong = Vec::new();
    for seat in seats() {
        let (by, from, moved) = seat;
        for (wait, frame) in [
            ("相の前", None),
            ("両方が札", Some(BOTH_HELD)),
            ("バルーンが札", Some(BALLOON_HELD)),
            ("キャラクターが札", Some(CHAR_HELD)),
        ] {
            for at in 0..OPS.len() {
                let ops = [0, 1, 2].map(|next| OPS[(at + next) % OPS.len()]);
                let run = |during: bool| {
                    let mut s = placed_by_face(by, from, moved);
                    let mut arrive = ops.iter().map(|(_, op, _)| op);
                    let mut arrive_during = |s: &mut RescaleSeat| {
                        if during {
                            arrive.next().expect("操作は 3 つ")(s);
                        }
                    };
                    BOTH_AT_144(&mut s);
                    if let Some(frame) = frame {
                        frame(&mut s);
                    }
                    arrive_during(&mut s);
                    again(&mut s);
                    arrive_during(&mut s);
                    if let Some(frame) = frame {
                        frame(&mut s);
                    }
                    arrive_during(&mut s);
                    SETTLE(&mut s);
                    s.land();
                    for op in arrive {
                        op(&mut s);
                        s.land();
                    }
                    ends(s)
                };
                let case = format!("{seat:?} {wait} {:?}", ops.map(|(name, ..)| name));
                compare(&mut wrong, case, run(true), run(false));
            }
        }
    }
    assert_none(wrong);
}

#[test]
fn operations_around_a_second_scale_change_end_where_they_would_after_the_wait() {
    assert_same_when_the_scale_changes_again(|s| s.set_dpi(&[Char, Balloon], 192));
}

#[test]
fn operations_around_a_return_to_the_first_scale_end_where_they_would_after_the_wait() {
    assert_same_when_the_scale_changes_again(|s| s.set_dpi(&[Char, Balloon], 96));
}

#[test]
fn operations_around_a_second_scale_change_of_one_window_end_where_they_would_after_the_wait() {
    assert_same_when_the_scale_changes_again(|s| s.set_dpi(&[Balloon], 192));
    assert_same_when_the_scale_changes_again(|s| s.set_dpi(&[Char], 192));
}

#[test]
fn a_reset_during_the_wait_before_the_first_show_lands_where_it_would_after_it() {
    let (char, balloon) = ((Char, (420, 400)), (Balloon, (340, 240)));
    let arrivals = [
        vec![vec![balloon], vec![char]],
        vec![vec![char, balloon]],
        vec![vec![char], vec![balloon]],
    ];
    let mut wrong = Vec::new();
    for (align, both, balloon_only) in [
        (Left, (-510, 0), (-510, 0)),
        (Center, (60, -360), (-45, -360)),
        (Bottom, (60, 600), (-45, 400)),
    ] {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                for (wait, begin, end) in BALLOON_SWITCH_WAITS {
                    for frames in &arrivals {
                        let run = |during: bool| {
                            let mut s = RescaleSeat::new(align.clone(), by);
                            if moved {
                                s.user_moves(SHIFT);
                            }
                            s.unshow();
                            if by == PlacedBy::Script {
                                s.align(align.clone(), false);
                            }
                            begin(&mut s);
                            if during {
                                s.reset();
                            }
                            end(&mut s);
                            if !during {
                                s.reset();
                            }
                            for frame in frames {
                                s.first_show(frame);
                            }
                            ends(s)
                        };
                        let case = format!("{align:?} {by:?} 動かした {moved} {wait} {frames:?}");
                        let during = run(true);
                        if by == PlacedBy::Script {
                            let want = if wait == "バルーンだけ" {
                                balloon_only
                            } else {
                                both
                            };
                            assert_eq!(during, (want, want), "{case}");
                        }
                        compare(&mut wrong, case, during, run(false));
                    }
                }
            }
        }
    }
    assert_none(wrong);
}

/// 台本の無いキーワードのバルーンは、初期化が残した材料を次の移りで使う。見えている席は、キャラクターが
/// 先に移ると、バルーンの窓の前の大きさで解く。
#[test]
fn a_visible_keyword_balloon_reset_before_the_next_move_is_solved_from_the_window_size() {
    let mut s = RescaleSeat::new(Center, PlacedBy::Descript);
    s.move_both(144, Char, Split::SameFrame);
    s.reset();
    s.move_both(192, Char, Split::SameFrame);
    assert_eq!(ends(s), ((175, -300), (175, -300)));
}
