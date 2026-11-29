//! ブレンドの語と `-source-atop` の語の画素を、シェルを WARP の画面の外の描き手で描いて固める檻。

use areka_emo_compose::{BindSet, BlendKind};

use crate::offscreen::draw_methods_warp_tests::{Scene, assert_px, px};

/// 新規レイヤの色 F（BGRA・straight）。
pub(super) const F: [u8; 3] = [204, 102, 51];
/// 不透明なベース B1（BGRA・straight）。
pub(super) const B1: [u8; 3] = [179, 77, 153];
/// 半透明なベース B2 の乗算済み（BGRA）と α。
pub(super) const B2_PREMUL: [u8; 3] = [51, 115, 39];
pub(super) const B2_ALPHA: u8 = 128;
/// 半透明な新規レイヤの α（F の各成分の乗算済みが割り切れ、straight へ戻して F に一致する値）。
pub(super) const F_HALF: u8 = 130;
/// 半透明な B2 の上に載せる半透明な新規レイヤの α。合成の α は 2 つの α について対称なので、
/// 「40% と 50% で 70%」を F の量子化を避けた 100（39%）と B2 の 128（50%）で当てる。
const F_FORTY: u8 = 100;

/// 26 種の見本（BGRA・乗算済み）: `(F を不透明な B1 の上へ, F を B2 の上へ)`。wintf の
/// `emit_blend_tests.rs` と同じ値（D2D の Blend effect の文書の式で手計算・F は不透明）。
#[rustfmt::skip] // 1 種 1 行の表のまま読む
const SAMPLES: [([u8; 3], [u8; 3]); 26] = [
    ([143, 31, 31], [142, 97, 33]),
    ([240, 148, 173], [214, 171, 82]),
    ([179, 77, 51], [153, 102, 51]),
    ([204, 102, 153], [204, 166, 64]),
    ([204, 102, 51], [204, 102, 51]),
    ([160, 0, 0], [133, 146, 25]),
    ([128, 0, 0], [127, 89, 25]),
    ([204, 102, 51], [204, 102, 51]),
    ([179, 77, 153], [153, 166, 64]),
    ([255, 128, 191], [230, 179, 74]),
    ([255, 179, 204], [230, 179, 90]),
    ([225, 62, 92], [183, 163, 41]),
    ([200, 66, 116], [170, 163, 48]),
    ([225, 62, 61], [199, 143, 41]),
    ([255, 33, 0], [229, 163, 25]),
    ([255, 26, 0], [229, 140, 25]),
    ([179, 77, 102], [178, 153, 64]),
    ([255, 0, 0], [230, 179, 25]),
    ([25, 25, 102], [153, 115, 39]),
    ([97, 117, 143], [173, 125, 74]),
    ([182, 114, 80], [230, 138, 92]),
    ([213, 60, 174], [152, 166, 64]),
    ([217, 115, 64], [230, 138, 92]),
    ([166, 64, 140], [117, 130, 28]),
    ([0, 0, 102], [102, 115, 39]),
    ([224, 192, 255], [165, 179, 153]),
];

/// 見る点の x（y=5）。ベースは 10 幅の列で B1・B2・透明・B1・B1・B1、新規レイヤは 50 幅で
/// F・F・F・α130 の F・透明。x=55 は新規レイヤの範囲の外。
pub(super) const XS: [u32; 6] = [5, 15, 25, 35, 45, 55];

const BLEND_SURFACE: u32 = 10000;
const ATOP_SURFACE: u32 = 11000;
/// B2 の列（x=10〜20）にだけ α100 の F を載せる面。
const BOTH_HALF_BLEND_SURFACE: u32 = 12000;
const BOTH_HALF_ATOP_SURFACE: u32 = 13000;

pub(super) fn columns(w: u32, cols: &[[u8; 4]]) -> Vec<u8> {
    (0..10)
        .flat_map(|_| (0..w).flat_map(|x| cols[(x / 10) as usize]))
        .collect()
}

pub(super) fn premul(c: [u8; 3], a: u8) -> [u8; 4] {
    let m = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
    [m(c[0]), m(c[1]), m(c[2]), a]
}

fn scene() -> Scene {
    let b1 = premul(B1, 255);
    let b2 = [B2_PREMUL[0], B2_PREMUL[1], B2_PREMUL[2], B2_ALPHA];
    let f = premul(F, 255);
    let pictures = vec![
        (
            "base.png",
            60,
            10,
            columns(60, &[b1, b2, [0; 4], b1, b1, b1]),
            true,
        ),
        (
            "new.png",
            50,
            10,
            columns(50, &[f, f, f, premul(F, F_HALF), [0; 4]]),
            true,
        ),
        ("half.png", 10, 10, columns(10, &[premul(F, F_FORTY)]), true),
    ];
    let mut text = String::from("charset,UTF-8\n");
    for (i, kind) in BlendKind::ALL.iter().enumerate() {
        let blend = format!("d2d-{}", kind.name());
        let mut words = vec![
            (BLEND_SURFACE, blend.clone(), "new.png", 0),
            (BOTH_HALF_BLEND_SURFACE, blend, "half.png", 10),
        ];
        if *kind != BlendKind::Dissolve {
            let atop = format!("d2d-{}-source-atop", kind.name());
            words.push((ATOP_SURFACE, atop.clone(), "new.png", 0));
            words.push((BOTH_HALF_ATOP_SURFACE, atop, "half.png", 10));
        }
        for (first, word, file, x) in words {
            text += &format!(
                "surface{}\n{{\nelement0,overlay,base.png,0,0\nelement1,{word},{file},{x},0\n}}\n",
                first + i as u32
            );
        }
    }
    Scene::build(&text, pictures, &[])
}

fn unit(c: [u8; 3]) -> [f64; 3] {
    c.map(|v| v as f64 / 255.0)
}

/// 種類 `i` の f(F, B1) と f(F, B2)（straight・0〜1）を見本から引く。B1 の上は見本そのもの、
/// B2 の上は見本 = f·BA + F·(1−BA) を解く。
fn f_of(i: usize) -> ([f64; 3], [f64; 3]) {
    let (on_b1, on_b2) = SAMPLES[i];
    let ba = B2_ALPHA as f64 / 255.0;
    let (fs, s2) = (unit(F), unit(on_b2));
    let f2 = std::array::from_fn(|c| (s2[c] - fs[c] * (1.0 - ba)) / ba);
    (unit(on_b1), f2)
}

/// 1 点の合成の入力: f(F, B)・新規レイヤの α・ベースの straight と α。
pub(super) struct Point {
    pub(super) f: [f64; 3],
    pub(super) fa: f64,
    pub(super) b: [f64; 3],
    pub(super) ba: f64,
}

fn to_px(c: [f64; 3], a: f64) -> [u8; 4] {
    let q = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    [q(c[0]), q(c[1]), q(c[2]), q(a)]
}

/// D2D の基本の式: f·FA·BA + F·FA·(1−BA) + B·BA·(1−FA)、α = FA + BA − FA·BA。
pub(super) fn basic(p: &Point) -> [u8; 4] {
    let fs = unit(F);
    let c = std::array::from_fn(|k| {
        p.f[k] * p.fa * p.ba + fs[k] * p.fa * (1.0 - p.ba) + p.b[k] * p.ba * (1.0 - p.fa)
    });
    to_px(c, p.fa + p.ba - p.fa * p.ba)
}

/// F2（W3C の source-atop とブレンドの一般式）: FA·BA·(1−BA)·F + FA·BA²·f + (1−FA)·B·BA、α = BA。
pub(super) fn f2(p: &Point) -> [u8; 4] {
    let fs = unit(F);
    let c = std::array::from_fn(|k| {
        p.fa * p.ba * (1.0 - p.ba) * fs[k]
            + p.fa * p.ba * p.ba * p.f[k]
            + (1.0 - p.fa) * p.b[k] * p.ba
    });
    to_px(c, p.ba)
}

/// `XS` の 6 点の入力。範囲の外は新規レイヤの α を 0 とみなす。
pub(super) fn points(i: usize) -> [Point; 6] {
    let (f1, f2) = f_of(i);
    let (b1, ba2) = (unit(B1), B2_ALPHA as f64 / 255.0);
    let b2 = unit(B2_PREMUL).map(|c| c / ba2);
    let half = F_HALF as f64 / 255.0;
    let p = |f, fa, b, ba| Point { f, fa, b, ba };
    [
        p(f1, 1.0, b1, 1.0),
        p(f2, 1.0, b2, ba2),
        p(f1, 1.0, [0.0; 3], 0.0),
        p(f1, half, b1, 1.0),
        p(f1, 0.0, b1, 1.0),
        p(f1, 0.0, b1, 1.0),
    ]
}

/// B2 の上の α100 の F（x=15）の入力。
fn both_half_point(i: usize) -> Point {
    let ba = B2_ALPHA as f64 / 255.0;
    Point {
        f: f_of(i).1,
        fa: F_FORTY as f64 / 255.0,
        b: unit(B2_PREMUL).map(|c| c / ba),
        ba,
    }
}

fn check(first: u32, both_half: u32, formula: fn(&Point) -> [u8; 4], suffix: &str) {
    let mut scene = scene();
    let mut drawn = 0;
    for (i, kind) in BlendKind::ALL.iter().enumerate() {
        if *kind == BlendKind::Dissolve {
            continue;
        }
        let got = scene.draw(first + i as u32, &BindSet::default());
        for (x, p) in XS.into_iter().zip(points(i)) {
            let what = format!("d2d-{}{suffix} x={x}", kind.name());
            assert_px(&what, px(&got, x), formula(&p));
        }
        let got = scene.draw(both_half + i as u32, &BindSet::default());
        let what = format!("d2d-{}{suffix} B2 の上の α{F_FORTY}", kind.name());
        assert_px(&what, px(&got, 15), formula(&both_half_point(i)));
        drawn += 1;
    }
    assert_eq!(drawn, 25);
}

#[test]
fn draw_methods_blend_words_follow_the_d2d_formula_on_warp() {
    check(BLEND_SURFACE, BOTH_HALF_BLEND_SURFACE, basic, "");
}

#[test]
fn draw_methods_source_atop_words_follow_f2_on_warp() {
    check(ATOP_SURFACE, BOTH_HALF_ATOP_SURFACE, f2, "-source-atop");
}

#[test]
fn draw_methods_dissolve_is_deterministic_and_keeps_opaque_and_clear_on_warp() {
    let mut scene = scene();
    let i = BlendKind::ALL
        .iter()
        .position(|k| *k == BlendKind::Dissolve)
        .unwrap();
    let surface = BLEND_SURFACE + i as u32;
    let first = scene.draw(surface, &BindSet::default());
    let second = scene.draw(surface, &BindSet::default());
    assert!(first.bytes() == second.bytes(), "2 回の画素が違う");
    let pts = points(i);
    for k in [0, 1, 2, 4, 5] {
        let x = XS[k];
        assert_px(
            &format!("d2d-dissolve x={x}"),
            px(&first, x),
            basic(&pts[k]),
        );
    }
}
