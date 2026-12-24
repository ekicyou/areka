//! 散らす語（`blend-dither`）の点が、絵を動かしてもその場に残ることを WARP で固める。

use areka_emo_compose::{ComposedSurface, Look};

use super::element_fit_warp_tests::{CANVAS, Px, at, face, paint, stills};
use super::look_warp_tests::{Stage, element};

const SIZE: (u32, u32) = (24, 20);
/// 動かす前の左上。
const PLACE: (i32, i32) = (10, 6);
const DOT: Px = [0, 0, 255, 255];
const BARE: Px = [0, 0, 0, 255];

/// 整数の動き。定義（element定義の行・コマ）と後から当てる値の両方で使う。
const WHOLE: [(i32, i32); 4] = [(1, 0), (0, 1), (3, 2), (-5, -4)];
/// 後から当てる値だけが書ける、1 ピクセルに満たない分を持つ動き。
const PARTIAL: [(f32, f32); 4] = [(0.5, 0.0), (0.0, 0.5), (0.5, 0.5), (-1.5, 2.5)];

/// element定義の行で置く物・コマが指す面・覆う所の不透明度。
struct Subject {
    name: &'static str,
    target: &'static str,
    options: &'static str,
    frame: u32,
    share: f64,
}

const SUBJECTS: [Subject; 3] = [
    Subject {
        name: "画像だけ",
        target: "half.png",
        options: "",
        frame: 30,
        share: 128.0 / 255.0,
    },
    Subject {
        name: "--alpha,102",
        target: "full.png",
        options: ",--alpha,102",
        frame: 31,
        share: 0.4,
    },
    // 75/255 の絵を 2 枚重ねた濃さ。
    Subject {
        name: "入れ子の面",
        target: "32",
        options: "",
        frame: 33,
        share: 0.502,
    },
];

/// `subject` 番目の絵を、動き `step`（0 は動かす前）の場所に element定義の行で置く面の番号。
fn row_id(subject: usize, step: usize) -> u32 {
    (100 + 10 * subject + step) as u32
}

/// 同じ場所にコマで置く面の番号。
fn frame_id(subject: usize, step: usize) -> u32 {
    row_id(subject, step) + 100
}

fn stage() -> Stage {
    // 下に何も見えない絵は、散らす語でも普通に重なる。
    let ground = "overlay,black.png,0,0";
    let mut faces = vec![
        face(30, &["overlay,half.png,0,0"]),
        face(31, &["overlay,full.png,0,0,--alpha,102"]),
        face(32, &["overlay,thin.png,0,0", "overlay,thin.png,0,0"]),
        face(33, &["overlay,32,0,0"]),
    ];
    for (i, subject) in SUBJECTS.iter().enumerate() {
        for (step, (dx, dy)) in [(0, 0)].into_iter().chain(WHOLE).enumerate() {
            let (x, y) = (PLACE.0 + dx, PLACE.1 + dy);
            let (target, options) = (subject.target, subject.options);
            let row = format!("blend-dither,{target},{x},{y}{options}");
            faces.push(face(row_id(i, step), &[ground, &row]));
            let frame = format!(
                "animation0.interval,always\nanimation0.pattern0,blend-dither,{},0,{x},{y}\n}}\n",
                subject.frame
            );
            faces.push(face(frame_id(i, step), &[ground]).replace("}\n", &frame));
        }
    }
    let red = |v: u8| move |_, _| [0, 0, v, v];
    let mut pictures = stills();
    pictures.push(paint("black.png", CANVAS, |_, _| BARE));
    pictures.push(paint("half.png", SIZE, red(128)));
    pictures.push(paint("full.png", SIZE, red(255)));
    pictures.push(paint("thin.png", SIZE, red(75)));
    Stage::new(&faces, pictures)
}

/// 動かす前と、`(dx, dy)` 動かした後の両方で絵が覆う画素。端数の動きでは、補間で薄くなる縁の 1 画素を除く。
fn overlap((dx, dy): (f32, f32)) -> Vec<(u32, u32)> {
    let covers = |v: u32, low: i32, size: u32, shift: f32| {
        let edge = if shift.fract() == 0.0 { 0.0 } else { 1.0 };
        let (v, low, size) = (v as f32, low as f32, size as f32);
        let within =
            |shift: f32, edge: f32| v >= low + shift + edge && v + 1.0 <= low + shift + size - edge;
        within(0.0, 0.0) && within(shift, edge)
    };
    (0..CANVAS.1)
        .flat_map(|y| (0..CANVAS.0).map(move |x| (x, y)))
        .filter(|&(x, y)| covers(x, PLACE.0, SIZE.0, dx) && covers(y, PLACE.1, SIZE.1, dy))
        .collect()
}

/// 重なる所の画素が点か下の絵のどちらかで、点が不透明度の割合だけ在り、動かす前と後で並びが同じか。
fn compare(
    before: &ComposedSurface,
    after: &ComposedSurface,
    shift: (f32, f32),
    share: f64,
) -> Result<(), String> {
    let places = overlap(shift);
    assert!(places.len() >= 300, "{shift:?}: 比べる画素が少ない");
    let mut canvas = (0..CANVAS.1).flat_map(|y| (0..CANVAS.0).map(move |x| (x, y)));
    if canvas.all(|(x, y)| at(before, x, y) == at(after, x, y)) {
        return Err("絵が動いていない".into());
    }
    let near = |a: Px, b: Px| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    let (mut dots, mut moved) = (0, 0);
    for &(x, y) in &places {
        let (a, b) = (at(before, x, y), at(after, x, y));
        for px in [a, b] {
            if !near(px, DOT) && px != BARE {
                return Err(format!("({x},{y}): 点でも下の絵でもない {px:?}"));
            }
        }
        dots += usize::from(a != BARE);
        moved += usize::from(!near(a, b));
    }
    let got = dots as f64 / places.len() as f64;
    if (got - share).abs() >= 0.08 {
        return Err(format!("点の割合 {got}・期待 {share}"));
    }
    if moved > 0 {
        return Err(format!("{} 画素のうち {moved} 画素で違う", places.len()));
    }
    Ok(())
}

#[test]
fn a_dithered_picture_keeps_its_dots_when_it_moves() {
    let mut stage = stage();
    let mut wrong = Vec::new();
    for (i, subject) in SUBJECTS.iter().enumerate() {
        let mut check = |way: &str, before: &_, after: &_, shift| {
            if let Err(why) = compare(before, after, shift, subject.share) {
                wrong.push(format!("{} {way} {shift:?}: {why}", subject.name));
            }
        };
        let placed = stage.draw(row_id(i, 0), &[]);
        let framed = stage.draw(frame_id(i, 0), &[]);
        for (step, (dx, dy)) in (1..).zip(WHOLE) {
            let shift = (dx as f32, dy as f32);
            let moved = stage.draw(row_id(i, step), &[]);
            check("element の X・Y", &placed, &moved, shift);
            let moved = stage.draw(frame_id(i, step), &[]);
            check("コマの位置", &framed, &moved, shift);
        }
        let whole = WHOLE.map(|(dx, dy)| (dx as f32, dy as f32));
        for translate in whole.into_iter().chain(PARTIAL) {
            let look = Look {
                translate,
                ..Look::default()
            };
            let moved = stage.draw(row_id(i, 0), &[(&[element(1)], look)]);
            check("後から当てるずれ", &placed, &moved, translate);
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
