//! `--scaling` を書いたシェルの画素（広げる・縮める・裏返す・切り抜きと動く絵との組）を WARP で固める。

use areka_emo_compose::{
    BindSet, BlendKind, ComposeMode, ComposedSurface, CompositeRule, PatternState,
};

use super::draw_methods_warp_tests::Scene;

pub(super) type Px = [u8; 4];
pub(super) type Picture = (&'static str, u32, u32, Vec<u8>, bool);

pub(super) const CLEAR: Px = [0; 4];
/// 面の大きさ（[`stills`] の `ground.png` と `clear.png` の大きさ）。
pub(super) const CANVAS: (u32, u32) = (44, 32);
/// 試す絵を置く場所。
pub(super) const AT: (u32, u32) = (3, 4);
/// `solid.png`・`veil.png`・`flat.png` の大きさ。
pub(super) const SIZE: (u32, u32) = (8, 6);
/// `sheet.png` の中で `solid.png` と同じ絵が在る矩形の左上。
const WINDOW: (u32, u32) = (9, 7);

/// 縁まで不透明な絵。1 画素ごとの差が 20 なので、2 倍に補間した値（1/4 刻み）も、その 2/5 も整数になる。
pub(super) fn solid(x: u32, y: u32) -> Px {
    [(155 - 20 * x) as u8, (15 + 20 * y) as u8, 100, 255]
}

/// [`solid`] と同じ乗算済みの色で、右へ行くほど薄い絵。
pub(super) fn veil(x: u32, y: u32) -> Px {
    let [b, g, r, _] = solid(x, y);
    [b, g, r, (255 - 20 * x) as u8]
}

/// 不透明・半透明・透明の 6 画素ごとの縞。
pub(super) fn ground(x: u32, _: u32) -> Px {
    match x / 6 % 3 {
        0 => [180, 75, 155, 255],
        1 => [51, 115, 39, 128],
        _ => CLEAR,
    }
}

pub(super) fn paint(name: &'static str, (w, h): (u32, u32), f: impl Fn(u32, u32) -> Px) -> Picture {
    let pixels = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
    let bytes = pixels.flat_map(|(x, y)| f(x, y)).collect();
    (name, w, h, bytes, true)
}

/// どのテストも使う絵。`sheet.png` は [`WINDOW`] の外が全部鮮やかな緑、`lines.png` は 8 画素に 1 本の黒い縦線。
pub(super) fn stills() -> Vec<Picture> {
    vec![
        paint("ground.png", CANVAS, ground),
        paint("clear.png", CANVAS, |_, _| CLEAR),
        paint("solid.png", SIZE, solid),
        paint("veil.png", SIZE, veil),
        paint("flat.png", SIZE, |x, _| solid(x, 0)),
        paint("lines.png", (64, 8), |x, _| {
            if x % 8 == 3 { [0, 0, 0, 255] } else { [255; 4] }
        }),
        paint("sheet.png", (26, 20), |x, y| {
            let (x, y) = (x.wrapping_sub(WINDOW.0), y.wrapping_sub(WINDOW.1));
            if x < SIZE.0 && y < SIZE.1 {
                solid(x, y)
            } else {
                [0, 255, 0, 255]
            }
        }),
    ]
}

/// element定義の行を番号順に並べた面。
pub(super) fn face(id: u32, rows: &[&str]) -> String {
    let rows: String = rows
        .iter()
        .enumerate()
        .map(|(n, row)| format!("element{n},{row}\n"))
        .collect();
    format!("surface{id}\n{{\n{rows}}}\n")
}

pub(super) fn scene(faces: &[String], pictures: Vec<Picture>) -> Scene {
    let text = format!("charset,UTF-8\n{}", faces.concat());
    Scene::build(&text, pictures, &[])
}

pub(super) fn show(scene: &mut Scene, id: u32) -> ComposedSurface {
    scene.draw(id, &BindSet::default())
}

pub(super) fn at(drawn: &ComposedSurface, x: u32, y: u32) -> Px {
    let i = (y * drawn.stride() + x * 4) as usize;
    drawn.bytes()[i..i + 4].try_into().unwrap()
}

/// `want` と 1 チャネルでも `slack` を超えて違う初めの画素（場所, 描いた値, 期待）。
fn first_difference(
    drawn: &ComposedSurface,
    slack: u8,
    want: impl Fn(u32, u32) -> Px,
) -> Option<((u32, u32), Px, Px)> {
    (0..drawn.height())
        .flat_map(|y| (0..drawn.width()).map(move |x| (x, y)))
        .map(|(x, y)| ((x, y), at(drawn, x, y), want(x, y)))
        .find(|(_, got, want)| got.iter().zip(want).any(|(g, w)| g.abs_diff(*w) > slack))
}

pub(super) fn assert_drawn(
    what: &str,
    drawn: &ComposedSurface,
    slack: u8,
    want: impl Fn(u32, u32) -> Px,
) {
    if let Some((place, got, want)) = first_difference(drawn, slack, want) {
        panic!("{what} {place:?}: 描いた {got:?}・期待 {want:?}");
    }
}

pub(super) fn assert_same(what: &str, a: &ComposedSurface, b: &ComposedSurface) {
    assert_eq!((a.width(), a.height()), (b.width(), b.height()), "{what}");
    assert_drawn(what, a, 1, |x, y| at(b, x, y));
}

/// [`AT`] に置いた大きさ `size` の絵の中の座標（外なら `None`）。
pub(super) fn inside(x: u32, y: u32, (w, h): (u32, u32)) -> Option<(u32, u32)> {
    let (x, y) = (x.wrapping_sub(AT.0), y.wrapping_sub(AT.1));
    (x < w && y < h).then_some((x, y))
}

/// 2 倍に線形で広げ、`flip` で裏返した [`solid`] の (x, y)。
pub(super) fn doubled(x: u32, y: u32, flip: (bool, bool)) -> Px {
    let source = |v: u32, n: u32, flip: bool| {
        let v = if flip { 2 * n - 1 - v } else { v };
        ((f64::from(v) + 0.5) / 2.0 - 0.5).clamp(0.0, f64::from(n - 1))
    };
    let (x, y) = (source(x, SIZE.0, flip.0), source(y, SIZE.1, flip.1));
    [(155.0 - 20.0 * x) as u8, (15.0 + 20.0 * y) as u8, 100, 255]
}

/// element定義で絵を描く語の全部（`d2d-` の正規の名と `asis`・`base`。ほかの語はこのどれかの別名）。
pub(super) fn words() -> Vec<String> {
    let rules = CompositeRule::ALL.map(|rule| format!("d2d-{}", rule.name()));
    let blends = BlendKind::ALL.map(|kind| format!("d2d-{}", kind.name()));
    let atops = BlendKind::ALL
        .iter()
        .filter(|kind| **kind != BlendKind::Dissolve)
        .map(|kind| format!("d2d-{}-source-atop", kind.name()));
    let all: Vec<String> = rules
        .into_iter()
        .chain(blends)
        .chain(atops)
        .chain(["asis", "base"].map(String::from))
        .collect();
    assert_eq!(all.len(), 13 + 26 + 25 + 2);
    all
}

/// 半透明の絵の画素を 1 つずつ比べられる語。散らす語は、行列の在る無しで D2D が粒の並びの原点を変えるので外す
/// （不透明な絵では粒が出ないので外さない。割合は `dissolve_keeps_the_share_of_dots` が見る）。
pub(super) fn words_without_dots() -> Vec<String> {
    let all = words().into_iter();
    all.filter(|word| word != "d2d-dissolve").collect()
}

/// 絵かサーフェス `target` に `options` を書いた絵を、普通に重ねて描いた答えと同じ中身の画像ファイル。
pub(super) fn as_file(
    name: &'static str,
    target: &str,
    options: &str,
    parts: &[String],
) -> Picture {
    let row = format!("overlay,{target},0,0{options}");
    let faces = [parts, &[face(1, &[&row])]].concat();
    let drawn = show(&mut scene(&faces, stills()), 1);
    let (w, h) = (drawn.width(), drawn.height());
    (name, w, h, drawn.into_bytes(), true)
}

/// `words` の語ごとに、縞の上の `one` と `other`（どちらも「絵か番号・オプション」）が 1 以内で同じ絵になる。
pub(super) fn assert_every_word_matches(
    what: &str,
    words: &[String],
    [one, other]: [(&str, &str); 2],
    pictures: Vec<Picture>,
    parts: &[String],
) {
    let mut faces = parts.to_vec();
    for (i, word) in words.iter().enumerate() {
        for (first, (target, options)) in [(1000, one), (2000, other)] {
            let row = format!("{word},{target},{},{}{options}", AT.0, AT.1);
            faces.push(face(first + i as u32, &["overlay,ground.png,0,0", &row]));
        }
    }
    let mut scene = scene(&faces, pictures);
    let mut wrong = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let a = show(&mut scene, 1000 + i as u32);
        let b = show(&mut scene, 2000 + i as u32);
        assert_eq!((a.width(), a.height()), CANVAS, "{what} {word}");
        assert_eq!((b.width(), b.height()), CANVAS, "{what} {word}");
        assert!(
            first_difference(&a, 0, ground).is_some(),
            "{what} {word}: 何も重なっていない"
        );
        if let Some(d) = first_difference(&a, 1, |x, y| at(&b, x, y)) {
            wrong.push(format!("{word}: {d:?}"));
        }
    }
    assert!(wrong.is_empty(), "{what}:\n{}", wrong.join("\n"));
}

#[test]
fn enlarging_interpolates_linearly_and_negative_sizes_flip_in_place() {
    for (options, flip) in [
        ("16,12", (false, false)),
        ("-200%,12px", (true, false)),
        ("16,-200%", (false, true)),
        ("-16,0", (true, false)),
        ("0,-12", (false, true)),
        ("-16,long", (true, true)),
    ] {
        let row = format!("replace,solid.png,3,4,--scaling,{options}");
        let mut scene = scene(&[face(1, &["overlay,ground.png,0,0", &row])], stills());
        assert_drawn(options, &show(&mut scene, 1), 1, |x, y| {
            inside(x, y, (16, 12)).map_or(ground(x, y), |(x, y)| doubled(x, y, flip))
        });
    }
}

#[test]
fn flipping_at_the_original_size_only_reorders_the_pixels() {
    for (options, flip) in [
        ("-100%,100%", (true, false)),
        ("8,-6", (false, true)),
        ("-8,longmax", (true, true)),
    ] {
        let row = format!("replace,veil.png,3,4,--scaling,{options}");
        let mut scene = scene(&[face(1, &["overlay,ground.png,0,0", &row])], stills());
        assert_drawn(options, &show(&mut scene, 1), 0, |x, y| {
            let back = |v: u32, n: u32, flip: bool| if flip { n - 1 - v } else { v };
            inside(x, y, SIZE).map_or(ground(x, y), |(x, y)| {
                veil(back(x, SIZE.0, flip.0), back(y, SIZE.1, flip.1))
            })
        });
    }
}

/// どの大きさでも、絵が占める範囲は縁まで不透明で、範囲の外と切り抜きの外の色は出ない。
#[test]
fn scaled_edges_stay_opaque_and_nothing_leaks_out() {
    let window = "--clipping,9,7,17,13,";
    let cases = [
        ("solid.png", "", "16,12", (16, 12)),
        ("solid.png", "", "150%,150%", (12, 9)),
        ("solid.png", "", "-13,7", (13, 7)),
        ("solid.png", "", "200%,50%", (16, 3)),
        ("solid.png", "", "5,0", (5, 3)),
        ("solid.png", "", "1,1", (1, 1)),
        ("sheet.png", window, "200%,200%", (16, 12)),
        ("sheet.png", window, "-12,0", (12, 9)),
        ("sheet.png", window, "50%,50%", (4, 3)),
        ("sheet.png", window, "3,long", (3, 2)),
    ];
    for compose in [ComposeMode::U8, ComposeMode::F16] {
        for (file, clip, scaling, size) in cases {
            let row = format!("overlay,{file},3,4,{clip}--scaling,{scaling}");
            let mut scene = scene(&[face(1, &["overlay,clear.png,0,0", &row])], stills());
            scene.world.set_compose_mode(compose);
            let drawn = show(&mut scene, 1);
            assert_eq!((drawn.width(), drawn.height()), CANVAS);
            // 赤はどの画素も 100、緑は 115 まで。切り抜きの外の緑（赤 0・緑 255）が混ざれば外れる。
            assert_drawn(
                &format!("{file} {scaling} {compose:?}"),
                &drawn,
                1,
                |x, y| {
                    let [b, g, ..] = at(&drawn, x, y);
                    inside(x, y, size).map_or(CLEAR, |_| [b, g.min(115), 100, 255])
                },
            );
            for (x, y) in [(0, 0), (size.0 - 1, size.1 - 1)] {
                assert_eq!(at(&drawn, 3 + x, 4 + y)[3], 255, "{scaling} {compose:?}");
            }
        }
    }
}

/// 白い地の 8 画素に 1 本の黒い線は、1/8 に縮めると平均（255 の 7/8 ＝ 223）になり、どの線も抜け落ちない。
#[test]
fn shrinking_averages_the_thin_lines() {
    let nest = face(30, &["overlay,lines.png,0,0"]);
    for (target, alpha, white) in [
        ("lines.png", "", 255),
        ("30", "", 255),
        ("lines.png", ",--alpha,102", 102),
        ("30", ",--alpha,102", 102),
    ] {
        let shrink = |scaling: &str| {
            let row = format!("overlay,{target},0,0,--scaling,{scaling}{alpha}");
            show(&mut scene(&[nest.clone(), face(1, &[&row])], stills()), 1)
        };
        // 片方の軸だけを縮める絵も平均する。
        for (scaling, size) in [("8,1", (8, 1)), ("-8,16", (8, 16))] {
            let what = format!("{target} {scaling}{alpha}");
            let drawn = shrink(scaling);
            assert_eq!((drawn.width(), drawn.height()), size, "{what}");
            let mean = (white * 7 / 8) as u8;
            assert_drawn(&what, &drawn, 2, |_, _| [mean, mean, mean, white as u8]);
        }
        let drawn = shrink("33,4");
        for line in 0..8 {
            let x = (8 * line + 3) * 33 / 64;
            let darkest = (x..=x + 1).map(|x| at(&drawn, x, 2)[0]).min().unwrap();
            assert!(
                u32::from(darkest) < white * 3 / 4,
                "{target}{alpha}: {line} 本目の線が薄い {darkest}"
            );
        }
    }
}

/// 百分率と縦横比も切り抜いた後の大きさから求まり、切り抜いた絵だけの画像ファイルと同じ絵になる。
#[test]
fn a_clipped_picture_scales_like_a_file_of_the_clipped_part() {
    // 縮める平均は D2D が頁の中の置き場で格子を決めるので、縮める組は一色の赤だけを見る上のテストに任せる。
    for scaling in [
        "200%,200%",
        "-150%,0",
        "0,-12",
        "20,long",
        "20,shortmin",
        "-100%,100%",
    ] {
        let clipped = format!("overlay,sheet.png,3,4,--scaling,{scaling},--clipping,9,7,17,13");
        let file = format!("overlay,solid.png,3,4,--scaling,{scaling}");
        let faces = [face(1, &[&clipped]), face(2, &[&file])];
        let mut scene = scene(&faces, stills());
        let (a, b) = (show(&mut scene, 1), show(&mut scene, 2));
        assert_same(scaling, &a, &b);
    }
}

#[test]
fn every_word_draws_a_scaled_picture_like_a_file_of_that_size() {
    for (target, options, words) in [
        ("solid.png", ",--scaling,200%,-200%", words()),
        ("veil.png", ",--scaling,-16,12", words_without_dots()),
        ("flat.png", ",--scaling,100%,50%", words()),
        (
            "sheet.png",
            ",--clipping,9,7,17,13,--scaling,200%,200%",
            words(),
        ),
    ] {
        let mut pictures = stills();
        pictures.push(as_file("file.png", target, options, &[]));
        assert_every_word_matches(
            &format!("{target}{options}"),
            &words,
            [(target, options), ("file.png", "")],
            pictures,
            &[],
        );
    }
}

/// 動く絵はどのコマも、そのコマの静止画に同じオプションを書いた絵と同じになり、待ち時間は変わらない。
#[test]
fn every_film_frame_is_scaled_like_a_still_of_that_frame() {
    let frame = |red: u8| {
        move |x: u32, y: u32| {
            let [b, g, _, a] = solid(x, y);
            [b, g, red, a]
        }
    };
    let still = [
        paint("still0.png", SIZE, frame(40)),
        paint("still1.png", SIZE, frame(200)),
    ];
    let frames = still.clone().map(|picture| picture.3);
    for options in [
        "--scaling,-200%,200%",
        "--scaling,50%,50%,--alpha,128",
        "--clipping,2,1,6,5,--scaling,150%,-150%",
        "--alpha,102",
    ] {
        let rows = ["film.png", "still0.png", "still1.png"]
            .map(|file| format!("overlay,{file},3,4,{options}"));
        let faces: String = (1..)
            .zip(&rows)
            .map(|(id, row)| face(id, &["overlay,clear.png,0,0", row]))
            .collect();
        let pictures = [stills(), still.to_vec()].concat();
        let film = ("film.png", SIZE.0, SIZE.1, &frames[..]);
        let mut scene = Scene::with_film(&format!("charset,UTF-8\n{faces}"), pictures, film);
        let sheet = scene.world.film_sheets().next().expect("動く絵").clone();
        assert_eq!(sheet.delays_ms, [100, 100], "{options}");
        assert_eq!(sheet.frames.len(), 2, "{options}");
        for (picture, id) in sheet.frames.iter().zip([2, 3]) {
            let mut pattern = PatternState::default();
            pattern.set_film(sheet.id, *picture);
            let drawn = scene.draw_frame(1, &BindSet::default(), &pattern);
            assert_same(&format!("{options} 面 {id}"), &drawn, &show(&mut scene, id));
        }
    }
}

/// 同じ画像を指す行と `import` が 1 つの面に在っても、それぞれを単独で置いた絵と同じになる。
#[test]
fn rows_and_import_of_one_picture_draw_their_own_values() {
    let clear = "overlay,clear.png,0,0";
    let rows = [
        "overlay,solid.png,0,0,--scaling,200%,200%",
        "overlay,solid.png,17,0,--scaling,-4,3",
        "overlay,solid.png,22,0,--alpha,102",
        "overlay,solid.png,31,0",
    ];
    let import = "animation0.interval,always\nanimation0.pattern0,import,solid.png,0,20,20\n}\n";
    let with_import = |face: String| face.replace("}\n", import);
    let mut faces: Vec<String> = (2..)
        .zip(rows)
        .map(|(id, row)| face(id, &[clear, row]))
        .collect();
    faces.push(with_import(face(6, &[clear])));
    faces.push(with_import(face(
        1,
        &[clear, rows[0], rows[1], rows[2], rows[3]],
    )));
    let mut scene = scene(&faces, stills());
    let alone: Vec<ComposedSurface> = (2..=6).map(|id| show(&mut scene, id)).collect();
    assert_eq!(
        at(&alone[4], 20, 20),
        solid(0, 0),
        "import が描かれていない"
    );
    assert_drawn("並べた面", &show(&mut scene, 1), 0, |x, y| {
        let drawn = alone.iter().map(|one| at(one, x, y));
        drawn.max_by_key(|px| px[3]).unwrap()
    });
}

/// コマ・着せ替え・入れ子・`base` の置き換えとして使っても、単独で表示した面と同じ絵になる。
#[test]
fn a_surface_used_elsewhere_draws_the_same_pixels() {
    let clear = "overlay,clear.png,0,0";
    let used = |id: u32, interval: &str, word: &str| {
        face(id, &[clear]).replace(
            "}\n",
            &format!(
                "animation{id}.interval,{interval}\nanimation{id}.pattern0,{word},10,0,0,0\n}}\n"
            ),
        )
    };
    let faces = [
        face(
            10,
            &[
                clear,
                "overlay,veil.png,3,4,--scaling,-200%,200%",
                "overlay,solid.png,10,8,--scaling,12,3,--alpha,102",
            ],
        ),
        face(1, &[clear, "overlay,10,0,0"]),
        used(2, "always", "overlay"),
        used(3, "bind", "overlay"),
        used(4, "always", "base"),
    ];
    let mut scene = scene(&faces, stills());
    let alone = show(&mut scene, 10);
    assert_ne!(at(&alone, 3, 4), CLEAR);
    for (id, what) in [(1, "入れ子"), (2, "コマ"), (3, "着せ替え"), (4, "base")] {
        let drawn = scene.draw(id, &BindSet::from_ids([3]));
        assert_same(what, &drawn, &alone);
    }
}

/// 散らす語は、広げても絵の色と下の色のどちらかだけを、書いた濃さの割合で置く。
#[test]
fn dissolve_keeps_the_share_of_dots() {
    let mut pictures = stills();
    pictures.push(paint("black.png", CANVAS, |_, _| [0, 0, 0, 255]));
    pictures.push(paint("half.png", (12, 10), |_, _| [0, 0, 128, 128]));
    let size = (24, 20);
    for (options, share) in [
        ("--scaling,-200%,200%", 128.0 / 255.0),
        ("--scaling,200%,200%,--alpha,102", 128.0 / 255.0 * 0.4),
    ] {
        let row = format!("d2d-dissolve,half.png,3,4,{options}");
        let faces = [face(1, &["overlay,black.png,0,0", &row])];
        let drawn = show(&mut scene(&faces, pictures.clone()), 1);
        let mut dots = 0;
        assert_drawn(options, &drawn, 1, |x, y| {
            let dot = inside(x, y, size).is_some() && at(&drawn, x, y)[2] > 127;
            [0, 0, if dot { 255 } else { 0 }, 255]
        });
        for (x, y) in (0..CANVAS.1).flat_map(|y| (0..CANVAS.0).map(move |x| (x, y))) {
            dots += u32::from(at(&drawn, x, y)[2] > 127);
        }
        let got = f64::from(dots) / f64::from(size.0 * size.1);
        assert!((got - share).abs() < 0.08, "{options}: {got} と {share}");
    }
}
