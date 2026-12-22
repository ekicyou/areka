//! 1 枚の絵へ後から当てた値の画素を WARP で固める。期待の画素は、面の画素の真ん中を掛ける順の逆にたどって絵から拾う。

use areka_emo_compose::{
    BindSet, ComposedSurface, Composer, Crop, DrawPlan, Look, LookScratch, Looks, PathStep,
    PatternState, PicturePath, apply_looks,
};

use super::OffscreenRenderer;
use super::draw_methods_warp_tests::Scene;
use super::element_fit_warp_tests::{
    AT, CANVAS, CLEAR, Picture, Px, SIZE, assert_drawn, at, face, ground, paint, scene, solid,
    stills, words, words_without_dots,
};
use crate::gpu_atlas::GpuAtlas;
use crate::gpu_atlas::tests::warp;

/// 左・上・右・下。
pub(super) type Sides = [f64; 4];

/// 面に値を当てて描く場面。
pub(super) struct Stage {
    scene: Scene,
    gpu: GpuAtlas,
}

impl Stage {
    pub(super) fn new(faces: &[String], pictures: Vec<Picture>) -> Self {
        let scene = scene(faces, pictures);
        let gpu = GpuAtlas::new(&warp(), &scene.atlas).expect("GpuAtlas");
        Self { scene, gpu }
    }

    /// 着せ替え 5・6 を着た面 `id` の対象（根からの段）に値を当てて描く。
    pub(super) fn draw(&mut self, id: u32, looks: &[(&[PathStep], Look)]) -> ComposedSurface {
        let world = &self.scene.world;
        let plan = Composer::new()
            .plan(
                world,
                &self.scene.atlas,
                id,
                &BindSet::from_ids([5, 6]),
                &PatternState::default(),
            )
            .expect("計画");
        let looks: Looks = looks
            .iter()
            .map(|&(steps, look)| {
                let path = PicturePath {
                    root: id,
                    steps: steps.to_vec(),
                };
                assert!(plan.size_of(&self.scene.atlas, &path).is_some(), "{path:?}");
                (path, look)
            })
            .collect();
        let (mut out, mut issues) = (DrawPlan::clone(&plan), Vec::new());
        let scratch = &mut LookScratch::default();
        apply_looks(
            &plan,
            &self.scene.atlas,
            &looks,
            &mut out,
            scratch,
            &mut issues,
        );
        assert_eq!(issues, []);
        let (compose, asset) = (world.compose_mode(), world.asset_space());
        let drawn = OffscreenRenderer::render_plan(&mut self.gpu, &out, compose, asset);
        let drawn = drawn.expect("画面の外へ描く");
        assert_eq!((drawn.width(), drawn.height()), CANVAS, "外形は変わらない");
        drawn
    }
}

pub(super) fn element(number: u32) -> PathStep {
    PathStep::Element { number, nth: 0 }
}

pub(super) fn crop([left, top, right, bottom]: Sides) -> Option<Crop> {
    let [left, top, right, bottom] = [left, top, right, bottom].map(|v| v as f32);
    Some(Crop {
        left,
        top,
        right,
        bottom,
    })
}

/// 不透明度を掛けた画素。
pub(super) fn faded(px: Px, opacity: f64) -> Px {
    px.map(|v| (f64::from(v) * opacity).round() as u8)
}

/// `px` を `below` の上に普通に重ねた画素。
pub(super) fn over(px: Px, below: Px) -> Px {
    let left = f64::from(255 - px[3]) / 255.0;
    std::array::from_fn(|i| (f64::from(px[i]) + f64::from(below[i]) * left).round() as u8)
}

/// 絵 `picture` の点 (u, v) を線形に補間した画素。`sides` の外の画素は混ぜず、縁の画素を延ばす。
pub(super) fn sample(
    picture: impl Fn(u32, u32) -> Px,
    [l, t, r, b]: Sides,
    (u, v): (f64, f64),
) -> Px {
    let axis = |v: f64, low: f64, high: f64| {
        let (low, high) = (low.floor(), high.ceil() - 1.0);
        let v = (v - 0.5).clamp(low, high);
        let first = v.floor();
        (first as u32, (first + 1.0).min(high) as u32, v - first)
    };
    let ((x0, x1, fx), (y0, y1, fy)) = (axis(u, l, r), axis(v, t, b));
    let rows = [y0, y1].map(|y| [x0, x1].map(|x| picture(x, y)));
    std::array::from_fn(|i| {
        let [top, bottom] = rows.map(|[a, b]| f64::from(a[i]) * (1.0 - fx) + f64::from(b[i]) * fx);
        (top * (1.0 - fy) + bottom * fy).round() as u8
    })
}

/// 値 `look` を当てた後の点を、当てる前の点へ戻す（どちらも、大きさ `size` の範囲の左上から数える）。
/// ずれ → 回転 → せん断 → 倍率 の順に、中心のまわりで 1 つずつ解く。
pub(super) fn undo(look: &Look, size: (u32, u32), (x, y): (f64, f64)) -> (f64, f64) {
    let wide = |(x, y): (f32, f32)| (f64::from(x), f64::from(y));
    let middle = (f64::from(size.0) / 2.0, f64::from(size.1) / 2.0);
    let (cx, cy) = look.center.map_or(middle, wide);
    let (tx, ty) = wide(look.translate);
    let (x, y) = (x - cx - tx, y - cy - ty);
    let (sin, cos) = f64::from(look.rotate).to_radians().sin_cos();
    let (x, y) = (x * cos + y * sin, y * cos - x * sin);
    let (kx, ky) = wide(look.skew);
    let (kx, ky) = (kx.to_radians().tan(), ky.to_radians().tan());
    let (x, y) = (
        (x - y * kx) / (1.0 - kx * ky),
        (y - x * ky) / (1.0 - kx * ky),
    );
    let (sx, sy) = wide(look.scale);
    (x / sx + cx, y / sy + cy)
}

/// 辺が画素の境に揃う絵の、[`assert_moved`] の余白。
pub(super) const EXACT: f64 = 0.49;
/// 斜めの辺の余白。
pub(super) const OBLIQUE: f64 = 1.0;

/// 戻した点が `sides` の中なら `inside` の画素、外なら `outside` の画素。真ん中から上下左右に `margin` の点が中と外に
/// 分かれる画素（縁）だけは見ない。中の画素の数を返す。
pub(super) fn assert_moved(
    what: &str,
    drawn: &ComposedSurface,
    margin: f64,
    [l, t, r, b]: Sides,
    back: impl Fn((f64, f64)) -> (f64, f64),
    inside: impl Fn(u32, u32, (f64, f64)) -> Px,
    outside: impl Fn(u32, u32) -> Px,
) -> usize {
    let mut count = 0;
    for (x, y) in (0..CANVAS.1).flat_map(|y| (0..CANVAS.0).map(move |x| (x, y))) {
        let middle = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        let around = [-margin, 0.0, margin];
        let held = around
            .iter()
            .flat_map(|dy| around.map(|dx| back((middle.0 + dx, middle.1 + dy))))
            .filter(|&(u, v)| (l..r).contains(&u) && (t..b).contains(&v))
            .count();
        let want = match held {
            9 => inside(x, y, back(middle)),
            0 => outside(x, y),
            _ => continue,
        };
        count += usize::from(held == 9);
        let got = at(drawn, x, y);
        let near = got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2);
        assert!(near, "{what} ({x},{y}): 描いた {got:?}・期待 {want:?}");
    }
    count
}

/// 絵を置く場所（真ん中の近く）。
const PLACE: (u32, u32) = (18, 12);
const WHOLE: Sides = [0.0, 0.0, SIZE.0 as f64, SIZE.1 as f64];

/// 面 1 は `below` の上の [`PLACE`] に `picture` を `word` で置き、面 2 は `below` だけ。
fn stage(below: &str, word: &str, picture: &str) -> Stage {
    let row = format!("{word},{picture},{},{}", PLACE.0, PLACE.1);
    let below = format!("overlay,{below},0,0");
    Stage::new(&[face(1, &[&below, &row]), face(2, &[&below])], stills())
}

/// 面の点 → [`PLACE`] からの点。
fn local((x, y): (f64, f64)) -> (f64, f64) {
    (x - f64::from(PLACE.0), y - f64::from(PLACE.1))
}

/// 倍率 → せん断 → 回転 → ずれ の順に、1 つの中心のまわりで動く。
#[test]
fn a_picture_is_scaled_skewed_turned_then_shifted_around_one_point() {
    let mut stage = stage("clear.png", "overlay", "solid.png");
    let plain = Look::default();
    let cases = [
        (
            OBLIQUE,
            Look {
                translate: (3.0, -2.0),
                scale: (2.0, 1.0),
                skew: (30.0, 0.0),
                rotate: 90.0,
                ..plain
            },
        ),
        (
            EXACT,
            Look {
                translate: (-1.0, 1.0),
                scale: (2.0, -2.0),
                rotate: 90.0,
                center: Some((0.0, 0.0)),
                ..plain
            },
        ),
        (
            EXACT,
            Look {
                scale: (-1.0, 3.0),
                center: Some((7.0, 2.0)),
                ..plain
            },
        ),
        (
            OBLIQUE,
            Look {
                scale: (1.5, 2.0),
                skew: (20.0, -15.0),
                rotate: 200.0,
                ..plain
            },
        ),
        (
            OBLIQUE,
            Look {
                scale: (2.0, -2.0),
                rotate: 30.0,
                center: Some((1.0, 5.0)),
                ..plain
            },
        ),
    ];
    for (margin, look) in cases {
        let drawn = stage.draw(1, &[(&[element(1)], look)]);
        let inside = |_, _, p| sample(solid, WHOLE, p);
        let back = |p| undo(&look, SIZE, local(p));
        let clear = |_, _| CLEAR;
        let seen = assert_moved(
            &format!("{look:?}"),
            &drawn,
            margin,
            WHOLE,
            back,
            inside,
            clear,
        );
        assert!(seen > 40, "{look:?}: {seen}");
    }
}

/// 後から当てた値は、静的な大きさ・反転・不透明度を掛けた絵に掛かる（中心もその絵の真ん中）。
#[test]
fn a_look_multiplies_onto_the_written_size_flip_and_opacity() {
    let options = "14,10,--scaling,-200%,200%,--alpha,153";
    let row = format!("overlay,solid.png,{options}");
    let mut stage = Stage::new(&[face(1, &["overlay,clear.png,0,0", &row])], stills());
    let size = (16, 12);
    for (margin, rotate) in [(EXACT, 90.0), (OBLIQUE, -40.0)] {
        let look = Look {
            translate: (1.0, 1.0),
            rotate,
            opacity: 0.5,
            ..Look::default()
        };
        let drawn = stage.draw(1, &[(&[element(1)], look)]);
        let back = |(x, y)| {
            let (u, v) = undo(&look, size, (x - 14.0, y - 10.0));
            (8.0 - u / 2.0, v / 2.0)
        };
        // 153/255 × 0.5。
        let inside = |_, _, p| faded(sample(solid, WHOLE, p), 0.3);
        let clear = |_, _| CLEAR;
        let seen = assert_moved("静的な値", &drawn, margin, WHOLE, back, inside, clear);
        assert!(seen > 120, "{seen}");
    }
}

/// 後から当てた不透明度・倍率・切り抜きは、どの語でも、その濃さ・大きさ・絵柄をはじめから書いた行と同じに重なる。
#[test]
fn every_word_draws_a_look_like_the_same_picture_written_in_the_shell() {
    let plain = Look::default();
    let corner = Some((0.0, 0.0));
    let part = [2.0, 1.0, 6.0, 5.0];
    let part_file = paint("part.png", (4, 4), |x, y| solid(x + 2, y + 1));
    let twice = Look {
        scale: (2.0, 2.0),
        center: corner,
        ..plain
    };
    let cases = [
        (
            Look {
                opacity: 0.4,
                ..plain
            },
            "solid.png",
            AT,
            "--alpha,102",
        ),
        (
            Look {
                opacity: 3.0,
                ..plain
            },
            "solid.png",
            AT,
            "--alpha,255",
        ),
        (
            Look {
                opacity: -1.0,
                ..plain
            },
            "solid.png",
            AT,
            "--alpha,0",
        ),
        (twice, "solid.png", AT, "--scaling,200%,200%"),
        (
            Look {
                crop: crop(part),
                ..plain
            },
            "part.png",
            (AT.0 + 2, AT.1 + 1),
            "--alpha,255",
        ),
        (
            Look {
                crop: crop(part),
                opacity: 0.4,
                ..twice
            },
            "part.png",
            (AT.0 + 4, AT.1 + 2),
            "--scaling,200%,200%,--alpha,102",
        ),
        (
            Look {
                crop: crop(part),
                ..twice
            },
            "part.png",
            (AT.0 + 4, AT.1 + 2),
            "--scaling,200%,200%",
        ),
    ];
    let mut pictures = stills();
    pictures.push(part_file);
    for (look, file, (x, y), options) in cases {
        // 半透明の絵を散らす語は、粒の並びが描き方で変わるので外す。
        let words = if look.opacity == 0.4 {
            words_without_dots()
        } else {
            words()
        };
        let mut faces = Vec::new();
        for (i, word) in (0..).zip(&words) {
            let moved = format!("{word},solid.png,{},{}", AT.0, AT.1);
            let written = format!("{word},{file},{x},{y},{options}");
            faces.push(face(1000 + i, &["overlay,ground.png,0,0", &moved]));
            faces.push(face(2000 + i, &["overlay,ground.png,0,0", &written]));
        }
        let mut stage = Stage::new(&faces, pictures.clone());
        for (i, word) in (0..).zip(&words) {
            let moved = stage.draw(1000 + i, &[(&[element(1)], look)]);
            let written = stage.draw(2000 + i, &[]);
            let what = format!("{word} {look:?}");
            assert_drawn(&what, &moved, 1, |x, y| at(&written, x, y));
        }
    }
}

/// 切り抜きは絵の場所を動かさず、中心も切り抜く前の絵で決まり、斜めでも端数でも中だけが見える。
#[test]
fn a_crop_keeps_its_place_and_shows_nothing_outside_at_any_angle() {
    for word in ["overlay", "replace", "d2d-destination-over"] {
        let mut stage = stage("clear.png", word, "solid.png");
        for (sides, held) in [
            ([2.0, 1.0, 6.0, 5.0], [2.0, 1.0, 6.0, 5.0]),
            ([1.25, 1.5, 6.75, 5.25], [1.25, 1.5, 6.75, 5.25]),
            ([-4.0, 2.0, 5.0, 40.0], [0.0, 2.0, 5.0, 6.0]),
        ] {
            for (margin, scale, rotate) in [
                (EXACT, (1.0, 1.0), 0.0),
                (EXACT, (4.0, 4.0), 0.0),
                (EXACT, (-4.0, 4.0), 180.0),
                (OBLIQUE, (3.0, 3.0), 30.0),
                (OBLIQUE, (-3.0, 2.0), 105.0),
            ] {
                let look = Look {
                    scale,
                    rotate,
                    crop: crop(sides),
                    ..Look::default()
                };
                let what = format!("{word} {look:?}");
                let drawn = stage.draw(1, &[(&[element(1)], look)]);
                let back = |p| undo(&look, SIZE, local(p));
                let inside = |_, _, p| sample(solid, held, p);
                let clear = |_, _| CLEAR;
                let seen = assert_moved(&what, &drawn, margin, held, back, inside, clear);
                assert!(seen >= 12, "{what}: {seen}");
            }
        }
    }
}

/// 切り抜いて広げた `reduce` は、切り抜きの中だけに下の絵を残し、1 枚を小さく切っても外の全部を消す。
#[test]
fn a_cropped_reduce_erases_everything_outside_the_crop() {
    let mut stage = stage("ground.png", "reduce", "solid.png");
    for (margin, scale, rotate) in [(EXACT, 1.0, 0.0), (EXACT, 4.0, 90.0), (OBLIQUE, 3.0, 30.0)] {
        let sides = [2.0, 1.0, 7.0, 4.0];
        let look = Look {
            scale: (scale, scale),
            rotate,
            center: Some((4.0, 2.0)),
            crop: crop(sides),
            ..Look::default()
        };
        let drawn = stage.draw(1, &[(&[element(1)], look)]);
        let back = |p| undo(&look, SIZE, local(p));
        let what = format!("{look:?}");
        let kept = |x, y, _| ground(x, y);
        let seen = assert_moved(&what, &drawn, margin, sides, back, kept, |_, _| CLEAR);
        assert!(seen >= 15, "{what}: {seen}");
    }
}

/// 切り抜きは `--clipping` の代わりに切り抜く前の画像の座標で効き、`--clipping` の外の画素は元の場所に見える。
#[test]
fn a_crop_uncovers_the_pixels_outside_the_written_clipping_in_place() {
    // `sheet.png` は (9, 7)〜(17, 13) が `solid.png` と同じ絵で、外は緑。
    let sheet = |x: u32, y: u32| {
        if (9..17).contains(&x) && (7..13).contains(&y) {
            solid(x - 9, y - 7)
        } else {
            [0, 255, 0, 255]
        }
    };
    let row = format!(
        "replace,sheet.png,{},{},--clipping,9,7,17,13",
        PLACE.0, PLACE.1
    );
    let mut stage = Stage::new(&[face(1, &["overlay,ground.png,0,0", &row])], stills());
    for sides in [[6.0, 5.0, 20.0, 15.0], [0.0, 8.0, 12.0, 12.0]] {
        for (margin, scale, rotate) in [(EXACT, 1.0, 0.0), (EXACT, 2.0, 0.0), (OBLIQUE, 1.5, 30.0)]
        {
            let look = Look {
                scale: (scale, scale),
                rotate,
                crop: crop(sides),
                ..Look::default()
            };
            let drawn = stage.draw(1, &[(&[element(1)], look)]);
            let back = |p| {
                let (u, v) = undo(&look, SIZE, local(p));
                (u + 9.0, v + 7.0)
            };
            let inside = |_, _, p| sample(sheet, sides, p);
            let what = format!("{look:?}");
            let seen = assert_moved(&what, &drawn, margin, sides, back, inside, ground);
            assert!(seen >= 20, "{what}: {seen}");
        }
    }
}

/// 動きながら薄くなる `replace` は、透明になる場所が絵と一緒に動き、0 に着いたコマでも跳ばない。
#[test]
fn a_replace_that_moves_while_fading_clears_only_where_it_is() {
    let mut stage = stage("ground.png", "replace", "solid.png");
    let part = [2.0, 1.0, 6.0, 5.0];
    for (sides, cut) in [(WHOLE, None), (part, crop(part))] {
        for (step, opacity) in [1.0, 0.5, 0.1, 0.002, 0.0].into_iter().enumerate() {
            let step = step as f32;
            for (margin, rotate) in [(EXACT, 90.0), (OBLIQUE, 20.0 + step)] {
                let look = Look {
                    translate: (3.0 * step - 7.0, step),
                    scale: (2.0, 2.0),
                    rotate,
                    opacity,
                    crop: cut,
                    ..Look::default()
                };
                let what = format!("{look:?}");
                let drawn = stage.draw(1, &[(&[element(1)], look)]);
                let back = |p| undo(&look, SIZE, local(p));
                let inside = |_, _, p| faded(sample(solid, sides, p), f64::from(opacity));
                let seen = assert_moved(&what, &drawn, margin, sides, back, inside, ground);
                assert!(seen > 25, "{what}: {seen}");
            }
        }
    }
}

/// 倍率 0 へ縮む `replace` は、透明になる場所も一緒に縮んで消え、0 のコマは絵の無い面と同じになる。
#[test]
fn a_replace_that_shrinks_to_nothing_takes_its_hole_along() {
    let mut stage = stage("ground.png", "replace", "solid.png");
    let bare = stage.draw(2, &[]);
    for opacity in [1.0, 0.0] {
        for scale in [1.0, 0.75, 0.5, 0.25, 0.1, 0.01] {
            let look = Look {
                scale: (scale, scale),
                opacity,
                ..Look::default()
            };
            let what = format!("{look:?}");
            let drawn = stage.draw(1, &[(&[element(1)], look)]);
            let back = |p| undo(&look, SIZE, local(p));
            // 縮めた色は見ない。赤と α は絵のどこも同じ。
            let inside = |x, y, _| {
                let [b, g, ..] = at(&drawn, x, y);
                if opacity == 0.0 {
                    CLEAR
                } else {
                    [b, g, 100, 255]
                }
            };
            let seen = assert_moved(&what, &drawn, EXACT, WHOLE, back, inside, ground);
            assert!(seen > 0 || scale < 0.5, "{what}: {seen}");
        }
        let gone = [
            Look {
                scale: (0.0, 0.0),
                opacity,
                ..Look::default()
            },
            Look {
                scale: (1.0, 0.0),
                rotate: 30.0,
                opacity,
                ..Look::default()
            },
        ];
        for look in gone {
            let drawn = stage.draw(1, &[(&[element(1)], look)]);
            assert_drawn(&format!("{look:?}"), &drawn, 0, |x, y| at(&bare, x, y));
        }
    }
}

/// 倍率 0 と空の切り抜きの絵は、全部の画素が透明な 1 枚として重なる: 下を残さない語は下を消し、ほかは何も変えない。
#[test]
fn an_emptied_picture_is_one_transparent_picture() {
    let empties = [
        Look {
            scale: (0.0, 1.0),
            ..Look::default()
        },
        Look {
            crop: crop([3.0, 1.0, 3.0, 5.0]),
            ..Look::default()
        },
        Look {
            crop: crop([5.0, 1.0, 3.0, 5.0]),
            scale: (2.0, 2.0),
            ..Look::default()
        },
        Look {
            crop: crop([20.0, 1.0, 30.0, 5.0]),
            scale: (2.0, 2.0),
            ..Look::default()
        },
    ];
    for (word, erases) in [("overlay", false), ("replace", false), ("reduce", true)] {
        let mut stage = stage("ground.png", word, "solid.png");
        for look in empties {
            let drawn = stage.draw(1, &[(&[element(1)], look)]);
            assert_drawn(&format!("{word} {look:?}"), &drawn, 0, |x, y| {
                if erases { CLEAR } else { ground(x, y) }
            });
        }
    }
}
