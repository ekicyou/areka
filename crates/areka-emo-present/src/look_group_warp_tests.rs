//! まとまり・入れ子の面・サーフェス全体・親子へ後から当てた値の画素を WARP で固める。

use areka_emo_compose::{Look, PathStep};

use super::element_fit_warp_tests::{
    CANVAS, CLEAR, Px, SIZE, assert_drawn, at, face, ground, paint, solid, stills,
};
use super::look_warp_tests::{
    EXACT, OBLIQUE, Stage, assert_moved, crop, element, faded, over, sample, undo,
};

/// 重なる 2 枚（`solid.png` を (0, 0)、`flat.png` を (4, 4)）を持つ部品（面 30）の大きさと、置く場所。
const PART: (u32, u32) = (12, 10);
const PLACE: (u32, u32) = (14, 9);

/// 部品の中の画素。
fn part(x: u32, y: u32) -> Px {
    stacked(x, y, |px| px)
}

/// 下の `solid.png` にだけ `under` を掛けた部品の画素。
fn stacked(x: u32, y: u32, under: impl Fn(Px) -> Px) -> Px {
    let within = |x: u32, y: u32| x < SIZE.0 && y < SIZE.1;
    let (right, down) = (x.wrapping_sub(4), y.wrapping_sub(4));
    if within(right, down) {
        solid(right, 0)
    } else if within(x, y) {
        under(solid(x, y))
    } else {
        CLEAR
    }
}

fn dress(id: u32, patterns: &[&str]) -> String {
    let rows: String = patterns
        .iter()
        .enumerate()
        .map(|(n, row)| format!("animation{id}.pattern{n},{row}\n"))
        .collect();
    format!("animation{id}.interval,bind\n{rows}")
}

/// element定義の行の後に着せ替えを足した面。
fn dressed(id: u32, rows: &[&str], dresses: &[String]) -> String {
    let face = face(id, rows);
    let open = face.strip_suffix("}\n").expect("面の閉じ");
    format!("{open}{}}}\n", dresses.concat())
}

/// 面 1: 着せ替え 5 が部品を置き、6 がその上に `solid.png` を置く。面 2: 着せ替え 5 が `solid.png` と、ずらした `flat.png` の
/// `reduce` を続けて描く。面 3: 着せ替え 6 が土台を不透明な絵に替え、5 の絵を挟んで後のコマも描く。面 4: 部品を element定義の
/// 行で置く。面 5: 1 枚だけの部品を element定義の行で置く。
fn stage() -> Stage {
    let base = "overlay,ground.png,0,0";
    let faces = [
        face(30, &["overlay,solid.png,0,0", "overlay,flat.png,4,4"]),
        face(31, &["overlay,solid.png,0,0"]),
        face(32, &["overlay,flat.png,0,0"]),
        face(33, &["overlay,back.png,0,0"]),
        dressed(
            1,
            &[base],
            &[
                dress(5, &["overlay,30,0,14,9"]),
                dress(6, &["overlay,31,0,20,12"]),
            ],
        ),
        dressed(
            2,
            &[base],
            &[dress(5, &["overlay,31,0,14,9", "reduce,32,0,18,12"])],
        ),
        dressed(
            3,
            &[base],
            &[
                dress(5, &["overlay,32,0,16,10"]),
                dress(6, &["base,33,0,0,0", "overlay,31,0,20,12"]),
            ],
        ),
        face(4, &[base, "overlay,30,14,9"]),
        face(5, &[base, "overlay,31,14,9"]),
    ];
    let mut pictures = stills();
    pictures.push(paint("back.png", CANVAS, back));
    Stage::new(&faces, pictures)
}

fn back(x: u32, _: u32) -> Px {
    [(10 + 5 * x) as u8, 200, 60, 255]
}

/// 大きさ `size` の絵を `(left, top)` に置いたときの、面の画素の絵の中の座標（外なら `None`）。
fn placed(x: u32, y: u32, (left, top): (u32, u32), (w, h): (u32, u32)) -> Option<(u32, u32)> {
    let (x, y) = (x.wrapping_sub(left), y.wrapping_sub(top));
    (x < w && y < h).then_some((x, y))
}

fn local((x, y): (f64, f64)) -> (f64, f64) {
    (x - f64::from(PLACE.0), y - f64::from(PLACE.1))
}

/// 部品はその全部を囲む矩形の真ん中のまわりで 1 枚の絵として回り、先に重ねてから薄くなり、上の絵の下に残る。
#[test]
fn a_part_turns_and_fades_as_one_picture_below_the_next_one() {
    let mut stage = stage();
    let look = Look {
        translate: (1.0, -2.0),
        rotate: 90.0,
        opacity: 0.4,
        ..Look::default()
    };
    for (id, target, covered) in [(1, PathStep::Animation(5), true), (4, element(1), false)] {
        let drawn = stage.draw(id, &[(&[target], look)]);
        assert_drawn(&format!("面 {id}"), &drawn, 1, |x, y| {
            if covered && let Some((u, v)) = placed(x, y, (20, 12), SIZE) {
                return solid(u, v);
            }
            // 部品の (u, v) は、中心 (6, 5) のまわりの 90 度で (10 - v, u - 1) へ移り、そこから (1, -2) ずれる。
            let (u, v) = (y.wrapping_sub(9 - 2 - 1), (14 + 1 + 10u32).wrapping_sub(x));
            let px = if u < PART.0 && v < PART.1 {
                part(u, v)
            } else {
                CLEAR
            };
            over(faded(px, 0.4), ground(x, y))
        });
    }
}

/// 部品への切り抜きは部品の範囲の左上から数え、切り抜いた後の 1 枚が広がり、回る。
#[test]
fn a_cropped_part_grows_and_turns_without_leaking() {
    let mut stage = stage();
    for sides in [[3.0, 2.0, 9.0, 8.0], [4.5, 1.0, 10.25, 8.5]] {
        for (margin, scale, rotate) in [
            (EXACT, 1.0, 0.0),
            (EXACT, 2.0, 180.0),
            (EXACT, 4.0, 90.0),
            (OBLIQUE, 2.0, 40.0),
        ] {
            // 端数を 4 倍すると画素の境に揃う。揃わない組は縁を見ない。
            let look = Look {
                scale: (scale, scale),
                rotate,
                crop: crop(sides),
                ..Look::default()
            };
            let drawn = stage.draw(4, &[(&[element(1)], look)]);
            let back = |p| undo(&look, PART, local(p));
            let inside = |x, y, p| over(sample(part, sides, p), ground(x, y));
            let what = format!("{look:?}");
            let seen = assert_moved(&what, &drawn, margin, sides, back, inside, ground);
            assert!(seen >= 20, "{what}: {seen}");
        }
    }
}

/// 変形だけのまとまりの中の `reduce` は下の絵の全部に効き続け、薄いか切り抜いたまとまりでは中だけで効く。
#[test]
fn a_reduce_inside_a_group_reaches_below_only_while_the_group_just_moves() {
    let mut stage = stage();
    let animation: &[PathStep] = &[PathStep::Animation(5)];
    // 2 枚の `solid.png` と `reduce` の絵の、ずらした後の画素。
    let pair = |x, y, (dx, dy): (u32, u32)| {
        let solid = placed(x, y, (14 + dx, 9 + dy), SIZE).map(|(x, y)| solid(x, y));
        (solid, placed(x, y, (18 + dx, 12 + dy), SIZE).is_some())
    };
    for shift in [(0, 0), (3, 2)] {
        let moved = Look {
            translate: (shift.0 as f32, shift.1 as f32),
            ..Look::default()
        };
        let drawn = stage.draw(2, &[(animation, moved)]);
        assert_drawn("変形だけ", &drawn, 0, |x, y| match pair(x, y, shift) {
            (Some(px), true) => px,
            (None, true) => ground(x, y),
            (_, false) => CLEAR,
        });
        for (opacity, cut) in [
            (0.4, None),
            (1.0, crop([0.0, 0.0, 12.0, 9.0])),
            (0.4, crop([5.0, 0.0, 12.0, 5.0])),
        ] {
            let look = Look {
                opacity: opacity as f32,
                crop: cut,
                ..moved
            };
            let drawn = stage.draw(2, &[(animation, look)]);
            assert_drawn(&format!("{look:?}"), &drawn, 1, |x, y| {
                let kept = cut.is_none_or(|c| {
                    let sides = [c.left, c.top, c.right, c.bottom].map(|v| v as u32);
                    let corner = (14 + shift.0 + sides[0], 9 + shift.1 + sides[1]);
                    let size = (sides[2] - sides[0], sides[3] - sides[1]);
                    placed(x, y, corner, size).is_some()
                });
                match pair(x, y, shift) {
                    (Some(px), true) if kept => over(faded(px, opacity), ground(x, y)),
                    _ => ground(x, y),
                }
            });
        }
    }
}

/// 間に別の絵を挟んだまとまりは続きごとに薄くなり、切り抜かれ、挟まれた絵は間に残る。
#[test]
fn a_group_parted_by_another_picture_fades_run_by_run_in_order() {
    let mut stage = stage();
    for sides in [[0.0, 0.0, 44.0, 32.0], [6.0, 3.0, 24.0, 30.0]] {
        let look = Look {
            opacity: 0.4,
            crop: crop(sides),
            ..Look::default()
        };
        let drawn = stage.draw(3, &[(&[PathStep::Animation(6)], look)]);
        assert_drawn(&format!("{look:?}"), &drawn, 1, |x, y| {
            let [l, t, r, b] = sides.map(|v| v as u32);
            let kept = (l..r).contains(&x) && (t..b).contains(&y);
            let below = if kept { faded(back(x, y), 0.4) } else { CLEAR };
            let between = placed(x, y, (16, 10), SIZE).map_or(below, |(x, _)| solid(x, 0));
            match placed(x, y, (20, 12), SIZE) {
                Some((x, y)) if kept => over(faded(solid(x, y), 0.4), between),
                _ => between,
            }
        });
    }
}

/// サーフェス全体は 1 枚の絵のように動き・薄くなり・切り抜かれ、外形の大きさは変わらず、はみ出した分は出ない。
#[test]
fn a_whole_surface_changes_as_one_picture_inside_its_outline() {
    let mut stage = stage();
    let plain = Look::default();
    for id in [1, 2, 3, 4] {
        let still = stage.draw(id, &[]);
        let whole = |stage: &mut Stage, look| stage.draw(id, &[(&[], look)]);
        let turned = Look {
            rotate: 180.0,
            opacity: 0.4,
            ..plain
        };
        assert_drawn("180 度", &whole(&mut stage, turned), 1, |x, y| {
            faded(at(&still, CANVAS.0 - 1 - x, CANVAS.1 - 1 - y), 0.4)
        });
        let shifted = Look {
            translate: (10.0, -5.0),
            ..plain
        };
        assert_drawn("ずれ", &whole(&mut stage, shifted), 0, |x, y| {
            if x >= 10 && y + 5 < CANVAS.1 {
                at(&still, x - 10, y + 5)
            } else {
                CLEAR
            }
        });
        for (margin, scale, rotate) in [(EXACT, 1.0, 0.0), (EXACT, 3.0, 0.0), (OBLIQUE, 1.5, 45.0)]
        {
            let sides = [15.0, 9.0, 27.0, 21.0];
            let look = Look {
                scale: (scale, scale),
                rotate,
                crop: crop(sides),
                ..plain
            };
            let drawn = whole(&mut stage, look);
            let inside = |_, _, p| sample(|x, y| at(&still, x, y), sides, p);
            let back = |p| undo(&look, CANVAS, p);
            let what = format!("面 {id} {look:?}");
            let seen = assert_moved(&what, &drawn, margin, sides, back, inside, |_, _| CLEAR);
            assert!(seen > 100, "{what}: {seen}");
        }
    }
}

/// 子の値が先に、親の値が後に掛かり、不透明度は掛け合わさる。親は入れ子の行でもまとまりでも、その上の全体でも同じ。
#[test]
fn a_child_moves_first_and_its_parent_carries_it() {
    let mut stage = stage();
    // 中心を同じに揃えても、子のずれは親の回転で向きが変わるので、掛ける順で答えが変わる。
    let child = Look {
        translate: (3.0, 0.0),
        opacity: 0.5,
        ..Look::default()
    };
    let parent = Look {
        rotate: 90.0,
        opacity: 0.8,
        ..Look::default()
    };
    let inner = [PathStep::Surface { id: 30, nth: 0 }, element(0)];
    for (id, outer) in [(1, PathStep::Animation(5)), (4, element(1))] {
        let path = [&[outer][..], &inner].concat();
        let want = |x: u32, y: u32| {
            let (u, v) = (y.wrapping_sub(9 - 1), (14 + 10u32).wrapping_sub(x));
            let within = |x: u32, y: u32| x < SIZE.0 && y < SIZE.1;
            let (right, down) = (u.wrapping_sub(4), v.wrapping_sub(4));
            let moved = u.wrapping_sub(3);
            let px = if within(right, down) {
                solid(right, 0)
            } else if within(moved, v) {
                faded(solid(moved, v), 0.5)
            } else {
                CLEAR
            };
            let below = over(faded(px, 0.8), ground(x, y));
            match placed(x, y, (20, 12), SIZE) {
                Some((x, y)) if id == 1 => solid(x, y),
                _ => below,
            }
        };
        let drawn = stage.draw(id, &[(&path, child), (&[outer], parent)]);
        assert_drawn(&format!("面 {id}"), &drawn, 1, want);

        let whole = Look {
            translate: (0.0, 4.0),
            opacity: 0.5,
            ..Look::default()
        };
        let looks = [(&path[..], child), (&[outer][..], parent), (&[][..], whole)];
        let drawn = stage.draw(id, &looks);
        assert_drawn(&format!("面 {id} の全体"), &drawn, 2, |x, y| {
            if y < 4 {
                CLEAR
            } else {
                faded(want(x, y - 4), 0.5)
            }
        });
    }
}

/// 部品が 1 枚の絵だけなら 1 枚の絵に両方が載るが、掛かる順は同じ。
#[test]
fn a_lone_picture_takes_its_own_value_before_that_of_its_part() {
    let child = Look {
        translate: (3.0, 0.0),
        opacity: 0.5,
        ..Look::default()
    };
    let parent = Look {
        rotate: 90.0,
        opacity: 0.8,
        ..Look::default()
    };
    let path = [element(1), PathStep::Surface { id: 31, nth: 0 }, element(0)];
    let drawn = stage().draw(5, &[(&path, child), (&path[..1], parent)]);
    assert_drawn("1 枚の部品", &drawn, 1, |x, y| {
        // 部品の (u, v) は、中心 (4, 3) のまわりの 90 度で (6 - v, u - 1) へ移る。
        let (u, v) = (y.wrapping_sub(9 - 1), (14 + 6u32).wrapping_sub(x));
        let px = placed(u, v, (3, 0), SIZE).map_or(CLEAR, |(x, y)| solid(x, y));
        over(faded(px, 0.4), ground(x, y))
    });
}

/// 部品の中の 1 枚だけに当てた値は、部品のほかの絵を変えない。
#[test]
fn a_value_on_one_picture_leaves_its_neighbours() {
    let mut stage = stage();
    let path = [element(1), PathStep::Surface { id: 30, nth: 0 }, element(0)];
    let look = Look {
        scale: (-1.0, 1.0),
        opacity: 0.4,
        ..Look::default()
    };
    assert_drawn(
        "中の 1 枚",
        &stage.draw(4, &[(&path, look)]),
        1,
        |x, y| {
            let px = placed(x, y, PLACE, PART).map_or(CLEAR, |(x, y)| {
                stacked(x, y, |_| faded(solid(SIZE.0 - 1 - x, y), 0.4))
            });
            over(px, ground(x, y))
        },
    );
}

/// 何も変えない値の画素は、どの対象に当てても値の無いときと同じ。
#[test]
fn values_that_change_nothing_draw_the_same_pixels() {
    let mut stage = stage();
    let plain = Look::default();
    let same = [
        plain,
        Look {
            center: Some((3.0, -40.0)),
            ..plain
        },
        Look {
            opacity: 2.0,
            ..plain
        },
    ];
    let inner = [PathStep::Surface { id: 30, nth: 0 }, element(0)];
    let deep = [&[element(1)][..], &inner].concat();
    let paths: [(u32, &[PathStep]); 9] = [
        (1, &[]),
        (1, &[element(0)]),
        (1, &[PathStep::Animation(5)]),
        (2, &[PathStep::Animation(5)]),
        (3, &[PathStep::Animation(6)]),
        (3, &[]),
        (4, &[]),
        (4, &[element(1)]),
        (4, &deep),
    ];
    for (id, path) in paths {
        let still = stage.draw(id, &[]);
        for look in same {
            let drawn = stage.draw(id, &[(path, look)]);
            assert!(drawn.bytes() == still.bytes(), "面 {id} {path:?} {look:?}");
        }
        let faint = Look {
            opacity: 0.9,
            ..plain
        };
        let drawn = stage.draw(id, &[(path, faint)]);
        assert!(drawn.bytes() != still.bytes(), "較正: 面 {id} {path:?}");
    }
}
