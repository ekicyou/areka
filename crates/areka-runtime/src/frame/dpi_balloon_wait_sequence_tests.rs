//! 拡大率の処理を待つ間に操作が続き、その間に面の大きさ・バルーン・シェルが替わる場面の決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。150% へ移ると幅 600 と 450×300 になる。

use areka_placement::script_balloon::ScriptAlign::{Bottom, Center, Left, None as Auto, Right};

use super::GhostWindowKind::{Balloon, Char};
use super::balloon_rescale_test_support::{PlacedBy, RescaleSeat};
use super::balloon_wait_tests::{
    AUTO_SHELL, BALLOON_SWITCH_WAITS, FACES, Op, RIGHT_SHELL, SAVED, SHIFT, placed_by_face,
};

type Wait = (&'static str, Op, Op);

/// 左右が自動で、キャラクターの既定の位置が画面の左端・右端に寄るシェル。
const AUTO_AT_10: &[(&str, &str)] = &[
    ("sakura.balloon.alignment", "none"),
    ("sakura.defaultx", "10"),
];
const AUTO_AT_1030: &[(&str, &str)] = &[
    ("sakura.balloon.alignment", "none"),
    ("sakura.defaultx", "1030"),
];

/// 幅 340 の面の絵を出す（大きさは、そのフレームの突合で着く）。
pub(super) const WIDER: Op = |s| s.show_face(Balloon, (340, 240));

/// キャラクターが別の幅の面へ替わる（100% で幅 400 から 500 か 300 へ。大きさは、そのフレームの突合で着く）。
pub(super) const CHAR_FACES: [(&str, Op); 2] = [
    ("広い", |s| s.show_face(Char, (500, 400))),
    ("狭い", |s| s.show_face(Char, (300, 440))),
];

pub(super) type Seat = (PlacedBy, Option<&'static str>, bool);

/// 台本の有無・面の値・動かしたかの組。
pub(super) fn seats() -> impl Iterator<Item = Seat> {
    [PlacedBy::Script, PlacedBy::Descript]
        .into_iter()
        .flat_map(|by| [None, Some("center")].map(|from| (by, from)))
        .flat_map(|(by, from)| [false, true].map(|moved| (by, from, moved)))
}

/// 席の名前・バルーンの面の値・席を組む口。
pub(super) struct Placed {
    pub(super) name: String,
    pub(super) face: Option<&'static str>,
    pub(super) build: Box<dyn Fn() -> RescaleSeat>,
}

/// `seats()` の席と、descript が右に置く席（動かしていない・動かした）。
pub(super) fn seats_and_right() -> Vec<Placed> {
    let mut all: Vec<Placed> = seats()
        .map(|seat @ (by, face, moved)| Placed {
            name: format!("{seat:?}"),
            face,
            build: Box::new(move || placed_by_face(by, face, moved)),
        })
        .collect();
    for moved in [false, true] {
        all.push(Placed {
            name: format!("右の descript 動かした {moved}"),
            face: None,
            build: Box::new(move || {
                let mut s = RescaleSeat::new(Right, PlacedBy::Descript);
                if moved {
                    s.user_moves(SHIFT);
                }
                s
            }),
        });
    }
    all
}

/// 2 つの窓が 150% へ移る待ち方（バルーンの窓だけが移る待ち方を除く）。
fn waits_of_both_windows() -> impl Iterator<Item = Wait> {
    BALLOON_SWITCH_WAITS
        .into_iter()
        .filter(|(wait, ..)| *wait != "バルーンだけ")
}

/// `frames`（1 フレームごとの操作）を待ちの間か、待ちの後に届けた席の、追従の値と窓の位置。
///
/// 待ちの間の大きさの突合は、札で待つ窓があるフレームだけ回す（相がまだ拡大率の変わりを見ていない間は、
/// 同じフレームの相より後に突合が来る）。
fn run(
    seat: &dyn Fn() -> RescaleSeat,
    (wait, begin, end): Wait,
    frames: &[&[Op]],
    during: bool,
) -> ((i32, i32), (i32, i32)) {
    let mut s = seat();
    begin(&mut s);
    if !during {
        end(&mut s);
        s.land();
    }
    for frame in frames {
        for op in *frame {
            op(&mut s);
        }
        if !during || wait.ends_with("札") {
            s.land();
        }
    }
    if during {
        end(&mut s);
        s.land();
    }
    (s.offset(), s.shown_offset())
}

/// 札で待つ窓がある待ち方（待ちの間も、フレームごとに大きさの突合が回る）。
fn held_waits() -> Vec<Wait> {
    let held = |(wait, ..): &Wait| wait.ends_with("札");
    BALLOON_SWITCH_WAITS.into_iter().filter(held).collect()
}

/// 全部の待ち方で、待ちの間に届けた席と待ちの後に届けた席を比べ、違った場面を返す。
fn differences(case: &str, seat: &dyn Fn() -> RescaleSeat, frames: &[&[Op]]) -> Vec<String> {
    differences_in(&BALLOON_SWITCH_WAITS, case, seat, frames, frames)
}

/// `waits` の待ち方で、待ちの間に `frames` を届けた席を、待ちの後に `after` を届けた席と比べる。
fn differences_in(
    waits: &[Wait],
    case: &str,
    seat: &dyn Fn() -> RescaleSeat,
    frames: &[&[Op]],
    after: &[&[Op]],
) -> Vec<String> {
    let mut wrong = Vec::new();
    for &wait in waits {
        let (during, after) = (run(seat, wait, frames, true), run(seat, wait, after, false));
        if during != after {
            wrong.push(format!("{case} {}: {during:?} / {after:?}", wait.0));
        }
    }
    wrong
}

pub(super) fn assert_none(wrong: Vec<String>) {
    assert!(wrong.is_empty(), "{} 件\n{}", wrong.len(), wrong.join("\n"));
}

/// 待ちの間に `frames` を届けた席が、2 つの窓が移るどの待ち方でも `want` に居る。
fn assert_ends_at(seat: &dyn Fn() -> RescaleSeat, frames: &[&[Op]], want: (i32, i32)) {
    for wait in waits_of_both_windows() {
        assert_eq!(run(seat, wait, frames, true), (want, want), "{}", wait.0);
    }
}

/// 札で待つどの待ち方でも、待ちの間に `frames` を届けた席が `want` に居る。
fn assert_ends_at_while_held(seat: &dyn Fn() -> RescaleSeat, frames: &[&[Op]], want: (i32, i32)) {
    for wait in held_waits() {
        assert_eq!(run(seat, wait, frames, true), (want, want), "{}", wait.0);
    }
}

const COMMANDS: [(&str, Op); 5] = [
    ("右", |s| s.align(Right, true)),
    ("ずらし", |s| s.set_offset((8, -6))),
    ("center", |s| s.align(Center, true)),
    ("bottom とずらし", |s| {
        s.align(Bottom, true);
        s.set_offset((8, -6));
    }),
    ("自動", |s| s.align(Auto, true)),
];

/// 面の値 `x` をもう一度届ける（絵だけが替わった面）。
fn same_face(x: Option<&str>) -> Op {
    match x {
        None => |s| s.face(None, None),
        Some("40") => |s| s.face(Some("40"), None),
        Some("center") => |s| s.face(Some("center"), None),
        Some("bottom") => |s| s.face(Some("bottom"), None),
        Some(other) => panic!("この檻に無い面の値: {other}"),
    }
}

#[test]
fn a_command_then_a_face_of_another_size_during_the_wait_ends_where_it_would_after_it() {
    let mut wrong = Vec::new();
    for from in FACES {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                for (name, command) in COMMANDS {
                    let seat = || placed_by_face(by, from, moved);
                    let same = same_face(from);
                    let orders: [(&str, &[&[Op]]); 3] = [
                        ("同じフレーム", &[&[command, WIDER, same]]),
                        ("次のフレーム", &[&[command], &[WIDER, same]]),
                        ("面が先", &[&[WIDER, same, command]]),
                    ];
                    for (order, frames) in orders {
                        let case = format!("{from:?} {by:?} 動かした {moved} {name} {order}");
                        wrong.extend(differences(&case, &seat, frames));
                    }
                }
            }
        }
    }
    assert_none(wrong);
}

#[test]
fn a_moved_balloon_without_a_script_value_keeps_its_shift_through_a_command_and_a_wider_face() {
    let seat = || placed_by_face(PlacedBy::Descript, None, true);
    let same = same_face(None);
    assert_ends_at(
        &seat,
        &[&[|s| s.align(Right, true), WIDER, same]],
        (615, 11),
    );
    assert_ends_at(
        &seat,
        &[&[|s| s.set_offset((8, -6)), WIDER, same]],
        (-483, 2),
    );
}

pub(super) const BALLOON_SWITCHES: [(&str, Op); 3] = [
    ("値なし", |s| s.switch_balloon(192, None)),
    ("40", |s| s.switch_balloon(192, Some("40"))),
    ("center", |s| s.switch_balloon(192, Some("center"))),
];

#[test]
fn an_operation_then_a_balloon_switch_during_the_wait_ends_where_it_would_after_it() {
    let firsts: [(&str, Op); 6] = [
        ("右", |s| s.align(Right, true)),
        ("ずらし", |s| s.set_offset((8, -6))),
        ("自動", |s| s.align(Auto, true)),
        ("右のシェル", |s| s.switch_shell(RIGHT_SHELL, None)),
        ("右のシェルと記憶", |s| {
            s.switch_shell(RIGHT_SHELL, SAVED)
        }),
        ("自動のシェルと記憶", |s| {
            s.switch_shell(AUTO_SHELL, SAVED)
        }),
    ];
    let mut wrong = Vec::new();
    for from in FACES {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                let seat = || placed_by_face(by, from, moved);
                for (name, first) in firsts {
                    for (to, switch) in BALLOON_SWITCHES {
                        let case = format!("{from:?} {by:?} 動かした {moved} {name} → {to}");
                        wrong.extend(differences(&case, &seat, &[&[first, switch]]));
                    }
                }
            }
        }
    }
    assert_none(wrong);
}

#[test]
fn an_operation_before_a_balloon_switch_is_solved_by_the_balloon_it_came_to() {
    let moved_at_bottom = || placed_by_face(PlacedBy::Script, Some("bottom"), true);
    for (_, switch) in BALLOON_SWITCHES {
        let frames: &[&[Op]] = &[&[|s| s.align(Right, true), switch]];
        assert_ends_at(&moved_at_bottom, frames, (615, 11));
    }

    let at_center = || placed_by_face(PlacedBy::Script, Some("center"), false);
    assert_ends_at(
        &at_center,
        &[&[
            |s| s.switch_shell(RIGHT_SHELL, SAVED),
            |s| s.switch_balloon(192, None),
        ]],
        (-335, -53),
    );
}

/// `shell` のシェルで、面の値が `x` のバルーンを置いた席。
fn placed_in_shell(
    shell: Option<&[(&str, &str)]>,
    by: PlacedBy,
    x: Option<&str>,
    moved: bool,
) -> RescaleSeat {
    let mut s = RescaleSeat::new(Left, PlacedBy::Descript);
    if let Some(shell) = shell {
        s.switch_shell(shell, None);
    }
    s.face(x, None);
    if by == PlacedBy::Script {
        s.set_offset((0, 0));
    }
    if moved {
        s.user_moves(SHIFT);
    }
    s
}

#[test]
fn an_operation_then_a_shell_switch_during_the_wait_ends_where_it_would_after_it() {
    let firsts: [(&str, Op); 7] = [
        ("自動", |s| s.align(Auto, true)),
        ("右", |s| s.align(Right, true)),
        ("ずらし", |s| s.set_offset((8, -6))),
        ("数の面", |s| s.face(Some("20"), Some(-10))),
        ("自動のシェルと記憶", |s| {
            s.switch_shell(AUTO_SHELL, SAVED)
        }),
        ("左端のシェルと記憶", |s| {
            s.switch_shell(AUTO_AT_10, SAVED)
        }),
        ("右のシェルと記憶", |s| {
            s.switch_shell(RIGHT_SHELL, SAVED)
        }),
    ];
    let seconds: [(&str, Op); 3] = [
        ("左端", |s| s.switch_shell(AUTO_AT_10, None)),
        ("自動", |s| s.switch_shell(AUTO_SHELL, None)),
        ("右と記憶", |s| s.switch_shell(RIGHT_SHELL, SAVED)),
    ];
    let shells = [("左", None), ("右端", Some(AUTO_AT_1030))];
    // ほかの待ち方は、値を直に見る次のテストが受け持つ。
    let both_held = &BALLOON_SWITCH_WAITS[1..2];
    let differences = |case: &str, seat: &dyn Fn() -> RescaleSeat, frames: &[&[Op]]| {
        differences_in(both_held, case, seat, frames, frames)
    };
    let mut wrong = Vec::new();
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for moved in [false, true] {
            for (start, shell) in shells {
                for x in [None, Some("center")] {
                    let seat = || placed_in_shell(shell, by, x, moved);
                    for (name, first) in firsts {
                        for (to, second) in seconds {
                            let case =
                                format!("{start} {x:?} {by:?} 動かした {moved} {name} → {to}");
                            wrong.extend(differences(&case, &seat, &[&[first, second]]));
                        }
                    }
                    // 初期化の後に記憶のあるシェルは並べない。初期化は記憶を消すので、この檻が渡す記憶は古い値になる。
                    let case = format!("{start} {x:?} {by:?} 動かした {moved} 初期化 → 左端");
                    let frames: &[&[Op]] =
                        &[&[|s| s.reset(), |s| s.switch_shell(AUTO_AT_10, None)]];
                    wrong.extend(differences(&case, &seat, frames));
                }
            }
        }
    }
    assert_none(wrong);
}

#[test]
fn an_operation_before_a_shell_switch_is_solved_by_the_shell_it_came_to() {
    assert_ends_at(
        &|| placed_in_shell(None, PlacedBy::Script, None, true),
        &[&[
            |s| s.align(Auto, true),
            |s| s.switch_shell(AUTO_AT_10, None),
        ]],
        (-450, 0),
    );
    assert_ends_at(
        &|| placed_in_shell(Some(AUTO_AT_1030), PlacedBy::Descript, Some("center"), true),
        &[&[
            |s| s.face(Some("20"), Some(-10)),
            |s| s.switch_shell(AUTO_SHELL, None),
        ]],
        (630, -15),
    );
    assert_ends_at(
        &|| placed_in_shell(None, PlacedBy::Descript, None, false),
        &[&[
            |s| s.switch_shell(AUTO_SHELL, SAVED),
            |s| s.switch_shell(AUTO_AT_10, None),
        ]],
        (-450, 0),
    );
}

const WIDER_FACES: [(&str, Op); 8] = [
    ("値なし", |s| s.face(None, None)),
    ("40", |s| s.face(Some("40"), None)),
    ("center", |s| s.face(Some("center"), None)),
    ("bottom", |s| s.face(Some("bottom"), None)),
    ("値なしのバルーン", |s| s.switch_balloon(192, None)),
    ("40 のバルーン", |s| s.switch_balloon(192, Some("40"))),
    ("center のバルーン", |s| {
        s.switch_balloon(192, Some("center"))
    }),
    ("bottom のバルーン", |s| {
        s.switch_balloon(192, Some("bottom"))
    }),
];

#[test]
fn a_face_of_another_kind_and_size_during_the_wait_ends_where_it_would_after_it() {
    let mut wrong = Vec::new();
    for from in FACES {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                let seat = || placed_by_face(by, from, moved);
                for (to, face) in WIDER_FACES {
                    let case = format!("{from:?} {by:?} 動かした {moved} → {to}");
                    let frames: &[&[Op]] = &[&[WIDER, face]];
                    // 台本が無く動かしていないバルーンは、待ちの間は届いた大きさの標準に置く。
                    // 待ちの後では、大きさが面の値より先に着いたときの位置がそれに当たる。
                    let after: &[&[Op]] = if by == PlacedBy::Descript && !moved {
                        &[&[WIDER], &[face]]
                    } else {
                        frames
                    };
                    wrong.extend(differences_in(
                        &BALLOON_SWITCH_WAITS,
                        &case,
                        &seat,
                        frames,
                        after,
                    ));
                }
            }
        }
    }
    assert_none(wrong);
}

#[test]
fn a_moved_script_balloon_takes_the_size_difference_by_the_kind_of_the_new_face() {
    let seat = || placed_by_face(PlacedBy::Script, None, true);
    assert_ends_at(
        &seat,
        &[&[WIDER, |s| s.face(Some("center"), None)]],
        (-465, -49),
    );
    assert_ends_at(
        &seat,
        &[&[WIDER, |s| s.switch_balloon(192, Some("center"))]],
        (-465, -49),
    );
}

const NEXT_FRAME_OPS: [(&str, Op); 7] = [
    ("値なしの面", |s| s.face(None, None)),
    ("数の面", |s| s.face(Some("20"), None)),
    ("center の面", |s| s.face(Some("center"), None)),
    ("center のバルーン", |s| {
        s.switch_balloon(192, Some("center"))
    }),
    ("右", |s| s.align(Right, true)),
    ("ずらし", |s| s.set_offset((8, -6))),
    ("自動", |s| s.align(Auto, true)),
];

#[test]
fn an_operation_a_frame_after_a_face_of_another_size_ends_where_it_would_after_the_wait() {
    let mut wrong = Vec::new();
    for from in [None, Some("40")] {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                let seat = || placed_by_face(by, from, moved);
                let faces: [(&str, Op); 2] = [
                    ("同じ値", same_face(from)),
                    ("center", |s| s.face(Some("center"), None)),
                ];
                for (to, face) in faces {
                    for (name, next) in NEXT_FRAME_OPS {
                        let case = format!("{from:?} {by:?} 動かした {moved} {to} → {name}");
                        let frames: &[&[Op]] = &[&[WIDER, face], &[next]];
                        // 台本が無く動かしていないバルーンは、待ちの間は届いた大きさの標準に置く。
                        let after: &[&[Op]] = if by == PlacedBy::Descript && !moved {
                            &[&[WIDER], &[face], &[next]]
                        } else {
                            frames
                        };
                        wrong.extend(differences_in(&held_waits(), &case, &seat, frames, after));
                    }
                }
            }
        }
    }
    assert_none(wrong);
}

#[test]
fn an_operation_a_frame_after_a_wider_face_is_solved_by_the_size_that_would_have_landed() {
    let script = || placed_by_face(PlacedBy::Script, None, true);
    assert_ends_at_while_held(
        &script,
        &[
            &[WIDER, |s| s.face(None, None)],
            &[|s| s.face(Some("center"), None)],
        ],
        (-495, 11),
    );
    assert_ends_at_while_held(
        &script,
        &[
            &[WIDER, |s| s.face(Some("center"), None)],
            &[|s| s.face(Some("20"), None)],
        ],
        (-465, -49),
    );
    assert_ends_at_while_held(
        &script,
        &[
            &[WIDER, |s| s.face(None, None)],
            &[|s| s.switch_balloon(192, Some("center"))],
        ],
        (-495, 11),
    );
    assert_ends_at_while_held(
        &|| placed_by_face(PlacedBy::Descript, None, true),
        &[
            &[WIDER, |s| s.face(None, None)],
            &[|s| s.align(Right, true)],
        ],
        (675, 11),
    );
}

#[test]
fn commands_between_faces_of_different_sizes_end_where_they_would_after_the_wait() {
    const NARROWER: Op = |s| s.show_face(Balloon, (300, 200));
    let mut wrong = Vec::new();
    for from in [None, Some("center")] {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                let seat = || placed_by_face(by, from, moved);
                let same = same_face(from);
                for (at, (name, first)) in COMMANDS.into_iter().enumerate() {
                    let (then, second) = COMMANDS[(at + 1) % COMMANDS.len()];
                    let case = format!("{from:?} {by:?} 動かした {moved} {name} → {then}");
                    let frames: &[&[Op]] =
                        &[&[WIDER, same], &[first], &[NARROWER, same], &[second]];
                    wrong.extend(differences_in(&held_waits(), &case, &seat, frames, frames));
                }
            }
        }
    }
    assert_none(wrong);
}

/// キャラクターの面が替わった次のフレームの操作は、札で見送った面の幅で解く。
#[test]
fn an_operation_a_frame_after_a_character_face_of_another_width_ends_where_it_would_after_the_wait()
{
    let ops: [(&str, Op); 4] = [
        ("右", |s| s.align(Right, true)),
        ("center", |s| s.align(Center, true)),
        ("初期化", |s| s.reset()),
        ("右のシェル", |s| s.switch_shell(RIGHT_SHELL, None)),
    ];
    let mut wrong = Vec::new();
    for (seat_at, seat) in seats_and_right().iter().enumerate() {
        for (op_at, (name, op)) in ops.into_iter().enumerate() {
            let (width, face) = CHAR_FACES[(seat_at + op_at) % 2];
            let case = format!("{} {width} → {name}", seat.name);
            let frames: &[&[Op]] = &[&[face], &[op]];
            wrong.extend(differences_in(
                &held_waits(),
                &case,
                &seat.build,
                frames,
                frames,
            ));
        }
    }
    assert_none(wrong);
}

/// 操作の間でキャラクターの面が替わると、後の操作を当てる前に、大きさが着いたときと同じく言葉で決めた位置を出し直す。
#[test]
fn a_character_face_between_two_operations_ends_where_it_would_after_the_wait() {
    let firsts: [(&str, Op); 3] = [
        ("center", |s| s.align(Center, true)),
        ("初期化", |s| s.reset()),
        ("右", |s| s.align(Right, true)),
    ];
    let mut wrong = Vec::new();
    for (seat_at, seat) in seats_and_right().iter().enumerate() {
        for (first_at, (name, first)) in firsts.into_iter().enumerate() {
            let (width, face) = CHAR_FACES[(seat_at + first_at) % 2];
            let case = format!("{} {name} → {width} → 同じ面の値", seat.name);
            let frames: &[&[Op]] = &[&[first], &[face], &[same_face(seat.face)]];
            wrong.extend(differences_in(
                &held_waits(),
                &case,
                &seat.build,
                frames,
                frames,
            ));
        }
    }
    assert_none(wrong);
}

/// 面の大きさの着地は預けない。待ちの終わりには、窓ごとの最後の面だけが、キャラクター・バルーンの順で着く。
/// 同じ待ちの別々のフレームで面が替わると、待ちの後に同じことをした席（(600, 0) と (150, -300)）とは違う位置になる。
#[test]
fn faces_landing_in_separate_frames_of_one_wait_count_only_by_the_last_one_of_each_window() {
    let seat = || placed_by_face(PlacedBy::Script, None, false);
    let [(_, wide), (_, narrow)] = CHAR_FACES;
    assert_ends_at_while_held(
        &seat,
        &[&[|s| s.align(Right, true)], &[WIDER], &[wide]],
        (750, 0),
    );
    assert_ends_at_while_held(
        &seat,
        &[&[|s| s.align(Center, true)], &[wide], &[narrow]],
        (0, -300),
    );
}
