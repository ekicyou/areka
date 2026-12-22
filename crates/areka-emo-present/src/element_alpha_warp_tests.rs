//! `--alpha` と、入れ子の面の `--scaling`・`--alpha` を書いたシェルの画素を WARP で固める。

use std::path::Path;

use areka_emo_atlas::WicDecoderArm;
use areka_emo_compose::{BindSet, CompositeRule, PatternState};
use temp_path_kit::TempPath;

use super::draw_methods_warp_tests::Scene;
use super::element_fit_warp_tests::{
    CANVAS, CLEAR, Px, SIZE, as_file, assert_drawn, assert_every_word_matches, assert_same, at,
    doubled, face, ground, inside, paint, scene, show, solid, stills, veil, words,
    words_without_dots,
};
use crate::shell_target::load_shell_target;
use crate::shell_target::test_support::with_com_initialized;

/// `--alpha` の値 `alpha` を掛けた画素。
fn faded(px: Px, alpha: u32) -> Px {
    px.map(|v| ((u32::from(v) * alpha * 2 + 255) / 510) as u8)
}

/// `px` を `below` の上に普通に重ねた画素。
fn over(px: Px, below: Px) -> Px {
    let left = below.map(|v| f64::from(v) * f64::from(255 - px[3]) / 255.0);
    std::array::from_fn(|i| (f64::from(px[i]) + left[i]).round() as u8)
}

#[test]
fn alpha_multiplies_the_alpha_of_every_pixel() {
    for alpha in [0, 1, 64, 127, 128, 254, 255] {
        let row = format!("overlay,veil.png,3,4,--alpha,{alpha}");
        let faces = [
            face(1, &["overlay,clear.png,0,0", &row]),
            face(2, &["overlay,clear.png,0,0", "overlay,veil.png,3,4"]),
        ];
        let mut scene = scene(&faces, stills());
        let drawn = show(&mut scene, 1);
        assert_drawn(&format!("{alpha}"), &drawn, 1, |x, y| {
            inside(x, y, SIZE).map_or(CLEAR, |(x, y)| faded(veil(x, y), alpha))
        });
        if alpha == 255 {
            assert!(drawn.bytes() == show(&mut scene, 2).bytes());
        }
    }
}

/// 不透明度を掛けた絵は、初めからその濃さの画像ファイルと同じに重なる（`asis` はファイルの α を読まないので外す）。
#[test]
fn every_word_draws_a_faded_picture_like_a_file_of_that_alpha() {
    let words: Vec<String> = words().into_iter().filter(|w| w != "asis").collect();
    let mut pictures = stills();
    pictures.push(paint("file.png", SIZE, |x, y| faded(veil(x, y), 102)));
    let pair = [("veil.png", ",--alpha,102"), ("file.png", "")];
    assert_every_word_matches("veil.png", &words, pair, pictures, &[]);
}

#[test]
fn every_word_draws_a_scaled_and_faded_picture_like_a_file_of_that_size() {
    for (target, scaling) in [
        ("solid.png", ",--scaling,200%,-200%"),
        ("veil.png", ",--scaling,-16,12"),
        ("flat.png", ",--scaling,100%,50%"),
    ] {
        let mut pictures = stills();
        pictures.push(as_file("file.png", target, scaling, &[]));
        let options = format!("{scaling},--alpha,102");
        let pair = [(target, &options[..]), ("file.png", ",--alpha,102")];
        assert_every_word_matches(target, &words_without_dots(), pair, pictures, &[]);
    }
}

/// `asis` は不透明な絵を、書かれた不透明度で普通に重ねる。
#[test]
fn asis_is_faded_over_the_ground() {
    let row = "asis,solid.png,3,4,--alpha,102";
    let mut scene = scene(&[face(1, &["overlay,ground.png,0,0", row])], stills());
    assert_drawn("asis", &show(&mut scene, 1), 1, |x, y| {
        inside(x, y, SIZE).map_or(ground(x, y), |(px, py)| {
            over(faded(solid(px, py), 102), ground(x, y))
        })
    });
}

/// 不透明度 0 の絵も全部の画素が透明な 1 枚として重なる。下を残さない重ね方は下を消し、`replace` は範囲だけを消す。
#[test]
fn a_fully_faded_picture_still_follows_its_word() {
    use CompositeRule::*;
    let wipes = [
        SourceIn,
        DestinationIn,
        SourceOut,
        DestinationAtop,
        SourceCopy,
    ];
    let wipes = wipes.map(|rule| format!("d2d-{}", rule.name()));
    let nest = face(30, &["overlay,solid.png,0,0"]);
    for (target, scaling, size) in [
        ("solid.png", "", SIZE),
        ("solid.png", ",--scaling,200%,200%", (16, 12)),
        ("solid.png", ",--scaling,4,3", (4, 3)),
        ("30", "", SIZE),
        ("30", ",--scaling,200%,200%", (16, 12)),
    ] {
        let mut faces = vec![nest.clone()];
        let words = words();
        for (i, word) in (1000..).zip(&words) {
            let row = format!("{word},{target},3,4{scaling},--alpha,0");
            faces.push(face(i, &["overlay,ground.png,0,0", &row]));
        }
        let mut scene = scene(&faces, stills());
        for (i, word) in (1000..).zip(&words) {
            let what = format!("{word} {target}{scaling}");
            assert_drawn(&what, &show(&mut scene, i), 0, |x, y| {
                let copied = word == "d2d-bounded-source-copy" && inside(x, y, size).is_some();
                if wipes.contains(word) || copied {
                    CLEAR
                } else {
                    ground(x, y)
                }
            });
        }
    }
}

/// `reduce` の入れ子は、中の絵か自分の不透明度のとおりに下の絵を薄くし、0 でも途切れずに全部を消す。
#[test]
fn a_nested_reduce_fades_the_ground_down_to_nothing() {
    let cover = paint("cover.png", CANVAS, |_, _| [255; 4]);
    for alpha in [255, 128, 2, 1, 0] {
        let faded_row = format!("overlay,cover.png,0,0,--alpha,{alpha}");
        let nest_row = format!("reduce,31,0,0,--alpha,{alpha}");
        let flip_row = "reduce,30,0,0,--scaling,-100%,100%";
        let faces = [
            face(30, &[&faded_row]),
            face(31, &["overlay,cover.png,0,0"]),
            face(32, &["overlay,30,0,0"]),
            face(1, &["overlay,ground.png,0,0", "reduce,30,0,0"]),
            face(2, &["overlay,ground.png,0,0", &nest_row]),
            face(3, &["overlay,ground.png,0,0", flip_row]),
            face(4, &["overlay,ground.png,0,0", "reduce,32,0,0"]),
        ];
        let mut scene = scene(&faces, [stills(), vec![cover.clone()]].concat());
        for id in 1..=4 {
            let what = format!("面 {id} --alpha,{alpha}");
            assert_drawn(&what, &show(&mut scene, id), 1, |x, y| {
                faded(ground(x, y), alpha)
            });
        }
        if alpha == 0 {
            assert_drawn("0", &show(&mut scene, 1), 0, |_, _| CLEAR);
        }
    }
}

/// 入れ子の面は、中を 1 枚に重ねた画像ファイルと同じに、どの語でも広がり・縮み・薄くなる。
#[test]
fn every_word_draws_a_valued_nested_surface_like_a_file() {
    for (file, scaling) in [
        ("solid.png", ",--scaling,-200%,200%"),
        ("veil.png", ",--scaling,16,12"),
        ("flat.png", ",--scaling,100%,50%"),
        ("solid.png", ""),
    ] {
        let parts = [face(30, &[&format!("overlay,{file},0,0")])];
        for alpha in ["", ",--alpha,102"] {
            let mut pictures = stills();
            pictures.push(as_file("file.png", file, scaling, &[]));
            let options = format!("{scaling}{alpha}");
            // `asis` の入れ子は透明な所が黒くなるので、画像ファイルと比べるのは不透明な絵だけにする。
            let see_through = file == "veil.png";
            let mut words = if see_through || !alpha.is_empty() {
                words_without_dots()
            } else {
                words()
            };
            words.retain(|word| !(see_through && word == "asis"));
            let pair = [("30", &options[..]), ("file.png", alpha)];
            assert_every_word_matches(&format!("{file}{options}"), &words, pair, pictures, &parts);
        }
    }
}

/// 入れ子の面は中を先に 1 枚に重ねてから薄くなり、原点より左上に出た絵も切れずに外形の幅で裏返る。
#[test]
fn a_nested_surface_flips_and_fades_as_one_picture() {
    // 面 30 の外形は原点から右下の (10, 7) まで。(-3, -2) の絵の右下は (2, 1) の絵の下に重なる。
    let nest = face(30, &["overlay,flat.png,-3,-2", "overlay,solid.png,2,1"]);
    let composed = |x: i32, y: i32| {
        let part = |x: i32, y: i32| {
            let within = (0..8).contains(&x) && (0..6).contains(&y);
            within.then_some((x as u32, y as u32))
        };
        let back = part(x + 3, y + 2).map(|(x, _)| solid(x, 0));
        part(x - 2, y - 1).map(|(x, y)| solid(x, y)).or(back)
    };
    let row = "overlay,30,20,15,--scaling,-100%,-100%,--alpha,102";
    let mut scene = scene(&[nest, face(1, &["overlay,clear.png,0,0", row])], stills());
    let drawn = show(&mut scene, 1);
    assert_eq!((drawn.width(), drawn.height()), CANVAS);
    assert_drawn("裏返した入れ子", &drawn, 0, |x, y| {
        let (x, y) = (9 - (x as i32 - 20), 6 - (y as i32 - 15));
        composed(x, y).map_or(CLEAR, |px| faded(px, 102))
    });
    assert_eq!(at(&drawn, 32, 23), faded(solid(0, 0), 102), "原点の外の絵");
}

/// 2 段の入れ子では、外側の大きさ・反転・不透明度が内側の物に掛け合わさる。
#[test]
fn nested_values_multiply_through_two_levels() {
    let faces = [
        face(30, &["overlay,solid.png,0,0,--scaling,100%,-100%"]),
        face(31, &["overlay,30,0,0,--scaling,200%,100%,--alpha,153"]),
        face(
            1,
            &[
                "overlay,clear.png,0,0",
                "overlay,31,3,4,--scaling,-100%,200%,--alpha,170",
            ],
        ),
    ];
    let mut scene = scene(&faces, stills());
    // 153/255 × 170/255 = 102/255。
    assert_drawn("2 段", &show(&mut scene, 1), 1, |x, y| {
        inside(x, y, (16, 12)).map_or(CLEAR, |(x, y)| faded(doubled(x, y, (true, true)), 102))
    });
}

/// フォルダに置いたシェルを本物の読み手で読んでも、動く PNG のコマが裏返り・広がり・薄くなる。
#[test]
fn a_shell_folder_on_disk_draws_its_values() {
    with_com_initialized(|| {
        let dir = TempPath::under_target("element-values");
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../areka-emo-compose/tests/fixtures/animated-playback/shell");
        for name in ["descript.txt", "rgb.apng"] {
            std::fs::copy(source.join(name), dir.child(name)).expect("検体を写す");
        }
        let text = [
            String::from("charset,UTF-8\n"),
            face(0, &["overlay,rgb.apng,0,0"]),
            face(1, &["overlay,rgb.apng,0,0,--scaling,-100%,-8"]),
            face(2, &["overlay,rgb.apng,0,0,--scaling,24,long,--alpha,102"]),
        ];
        std::fs::write(dir.child("surfaces.txt"), text.concat()).expect("surfaces.txt を書く");
        let arm = WicDecoderArm::new().expect("WIC の工場が作れる");
        let target = load_shell_target(dir.path(), &arm).expect("シェルを読む");
        let mut scene = Scene::from_parts(target.build_world(), target.atlas().clone());
        let sheet = scene.world.film_sheets().next().expect("動く絵").clone();
        let mut seen = Vec::new();
        for picture in &sheet.frames {
            let mut pattern = PatternState::default();
            pattern.set_film(sheet.id, *picture);
            let [plain, flipped, wide] =
                [0, 1, 2].map(|id| scene.draw_frame(id, &BindSet::default(), &pattern));
            assert_eq!((plain.width(), plain.height()), (8, 8));
            assert_drawn("裏返し", &flipped, 0, |x, y| at(&plain, 7 - x, 7 - y));
            assert_eq!((wide.width(), wide.height()), (24, 24));
            for (x, y) in (0..8).flat_map(|y| (0..8).map(move |x| (x, y))) {
                // 3 倍にした画素の真ん中は元の画素の色のまま。
                let (got, want) = (at(&wide, 3 * x + 1, 3 * y + 1), at(&plain, x, y));
                let near = got
                    .iter()
                    .zip(faded(want, 102))
                    .all(|(g, w)| g.abs_diff(w) <= 1);
                assert!(near, "({x},{y}): {got:?} {want:?}");
            }
            seen.push(plain.into_bytes());
        }
        assert_eq!(seen.len(), 2);
        assert!(seen[0] != seen[1], "コマが同じ絵になっている");
    });
}

/// 値の無い入れ子と `--alpha,255`・元の大きさの指定は、書かないときと同じ画素になる。
#[test]
fn values_that_change_nothing_keep_the_pixels() {
    let nest = face(30, &["overlay,flat.png,0,0", "overlay,veil.png,2,1"]);
    for target in ["veil.png", "30"] {
        let plain = format!("overlay,{target},3,4");
        let valued = format!("{plain},--scaling,100%,100%,--alpha,255");
        let faces = [
            nest.clone(),
            face(1, &["overlay,ground.png,0,0", &plain]),
            face(2, &["overlay,ground.png,0,0", &valued]),
        ];
        let mut scene = scene(&faces, stills());
        let (a, b) = (show(&mut scene, 1), show(&mut scene, 2));
        assert_same(target, &a, &b);
        assert!(a.bytes() == b.bytes(), "{target}");
    }
}
