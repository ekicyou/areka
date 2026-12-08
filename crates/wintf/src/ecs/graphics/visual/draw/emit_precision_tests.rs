//! f16 の合成で差が出る場面の答えの画素（WARP）。線形の値で実数で計算し最後に 1 回だけガンマをかけて丸めた値と比べる。
//!
//! 素材は sRGB の 8 ビットの頁。`F16` の木には本番の葉（`LeafTone::Degamma`）と同じく、頁を等倍で記録した列を
//! `degamma_image` に通して記録し直した列を入れる（木へ入る値は線形）。`U8` の木には頁の列をそのまま入れる。
//! どの場面も、線形の値で重ねるたびに 8 ビットへ丸めた模型が正確な値から 1 段より離れることを先に確かめ、
//! 丸めが 1 回で済む弱い場面を題にしない。

use super::super::*;
use super::emit_test_support::*;
use crate::bindings::DXGI_FORMAT_B8G8R8A8_UNORM;
use crate::bindings::{
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_COLOR_F,
    D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_INTERPOLATION_MODE_LINEAR, ID2D1Bitmap1,
    ID2D1CommandList, ID2D1DeviceContext, ID2D1Image,
};
use crate::com::shared::{D2D1CommandList, D2D1Image};
use crate::ecs::graphics::color::{
    ComposeMode, intermediate_format, linear_to_srgb, srgb_to_linear,
};
use crate::ecs::graphics::color_effects::degamma_image;
use crate::numerics::{Aabb, Transform2D};
use bevy_ecs::hierarchy::ChildOf;
use windows_core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

/// α 掛け済みの線形の値（BGRA の順・0〜1）。
type Lin = [f64; 4];

/// 薄い部品の 1 画素（BGRA・α 掛け済みの sRGB）。R は c=a=3/255、G と B は色を外すと 2/3・1/3。
const THIN: [u8; 4] = [1, 2, 3, 3];

fn lin(px: [u8; 4]) -> Lin {
    let a = px[3] as f64 / 255.0;
    let c = |v: u8| {
        if px[3] == 0 {
            0.0
        } else {
            srgb_to_linear((v as f64 / px[3] as f64) as f32) as f64 * a
        }
    };
    [c(px[0]), c(px[1]), c(px[2]), a]
}

fn over(s: Lin, d: Lin) -> Lin {
    std::array::from_fn(|i| s[i] + d[i] * (1.0 - s[3]))
}

fn q8(l: Lin) -> Lin {
    l.map(|v| (v * 255.0).round() / 255.0)
}

/// 線形の値にガンマをかけて 8 ビットへ 1 回だけ丸める（読み戻しと同じ決まり）。
fn to8(l: Lin) -> [u8; 4] {
    let a = l[3].clamp(0.0, 1.0);
    let c = |v: f64| {
        if a <= 0.0 {
            0
        } else {
            let g = linear_to_srgb((v / a).clamp(0.0, 1.0) as f32) as f64;
            ((g * a).clamp(0.0, 1.0) * 255.0).round() as u8
        }
    };
    [c(l[0]), c(l[1]), c(l[2]), (a * 255.0).round() as u8]
}

fn dev(a: [u8; 4], b: [u8; 4]) -> u8 {
    a.iter().zip(b).map(|(&x, y)| x.abs_diff(y)).max().unwrap()
}

/// `n` 枚の `src` を `dst` へ重ねた正確な値と、重ねるたびに 8 ビットへ丸めた模型の値。
fn stack(src: Lin, n: usize, dst: (Lin, Lin)) -> (Lin, Lin) {
    (0..n).fold(dst, |(e, r), _| (over(src, e), q8(over(src, r))))
}

const NONE: (Lin, Lin) = ([0.0; 4], [0.0; 4]);

fn page(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Pixels {
    let bytes = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .flat_map(|(x, y)| f(x, y));
    Pixels {
        width: w,
        bytes: bytes.collect(),
    }
}

fn record(dc: &ID2D1DeviceContext, draw: impl FnOnce(&ID2D1DeviceContext)) -> ID2D1CommandList {
    // SAFETY: Windows API 境界。`BeginDraw`／`EndDraw` はこの中で対になり、的は閉じる前に外す。
    unsafe {
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        draw(dc);
        dc.EndDraw(None, None).unwrap();
        dc.SetTarget(None);
        list.Close().unwrap();
        list
    }
}

/// 絵 `bitmap` を等倍で記録した葉（`degamma` なら sRGB のガンマを外す効果を通して記録し直す）。
fn leaf(bitmap: &ID2D1Bitmap1, (w, h): (u32, u32), degamma: bool) -> VisualDrawContent {
    let dc = warp_dc();
    let dest = rect(0.0, 0.0, w as f32, h as f32);
    // SAFETY: Windows API 境界。同じ WARP の装置の絵を記録の中で描くだけ。
    let list = record(&dc, |dc| unsafe {
        dc.DrawBitmap(
            bitmap,
            Some(&dest),
            1.0,
            D2D1_INTERPOLATION_MODE_LINEAR,
            None,
            None,
        )
    });
    let list = if degamma {
        let list: ID2D1Image = list.cast().unwrap();
        let image = degamma_image(&dc, D2D1Image::from_ref(&list)).expect("ガンマを外す列");
        // SAFETY: Windows API 境界。生きている効果の出力を記録の中で描くだけ。
        record(&dc, |dc| unsafe {
            dc.DrawImage(
                image.get(),
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            )
        })
    } else {
        list
    };
    VisualDrawContent::new_ex(
        Aabb::new(0.0, 0.0, w as f32, h as f32),
        D2D1CommandList::new(list),
        D2D1_INTERPOLATION_MODE_LINEAR,
        D2D1_COMPOSITE_MODE_SOURCE_OVER,
    )
}

/// sRGB の頁 `p` の葉を合成の色空間 `mode` の木に入れる形にする。
fn srgb_leaf(p: &Pixels, mode: ComposeMode) -> VisualDrawContent {
    let h = (p.bytes.len() / (p.width as usize * 4)) as u32;
    let bitmap = make_bitmap_as(
        &warp_dc(),
        p.width,
        h,
        D2D1_BITMAP_OPTIONS_NONE,
        Some(p),
        DXGI_FORMAT_B8G8R8A8_UNORM,
    );
    leaf(&bitmap, (p.width, h), mode == ComposeMode::F16)
}

fn root(world: &mut World, w: u32, h: u32, mode: ComposeMode) -> Entity {
    world
        .spawn((Visual::default(), at(0.0, 0.0, w as f32, h as f32), mode))
        .id()
}

fn part(world: &mut World, parent: Entity, c: &VisualDrawContent, t: Transform2D) {
    let a = c.local_aabb;
    world.spawn((
        Visual::default(),
        at(0.0, 0.0, a.right(), a.bottom()),
        c.clone(),
        VisualTransform(t),
        ChildOf(parent),
    ));
}

fn moved(x: f32, y: f32) -> Transform2D {
    Transform2D {
        offset: Vector2 { x, y },
        ..Transform2D::identity()
    }
}

fn faded(opacity: f32) -> Visual {
    let mut v = Visual::default();
    v.set_opacity(opacity);
    v
}

fn render(world: &mut World, root: Entity, w: u32, h: u32) -> Pixels {
    render_tree_to_pixels(world, root, w, h, Matrix3x2::identity())
}

/// 場面を `F16` と `U8` で描いた読み戻し。
fn both(w: u32, h: u32, scene: impl Fn(&mut World, Entity, ComposeMode)) -> (Pixels, Pixels) {
    let draw = |mode| {
        let mut world = World::new();
        let r = root(&mut world, w, h, mode);
        scene(&mut world, r, mode);
        render(&mut world, r, w, h)
    };
    (draw(ComposeMode::F16), draw(ComposeMode::U8))
}

/// 確かめる画素と、その正確な値・重ねるたびに 8 ビットへ丸めた模型の値。
struct Probe {
    x: u32,
    y: u32,
    exact: Lin,
    rounded: Lin,
}

/// 測った値を 1 行出してから、模型が離れること・`F16` が 1 段以内・`U8` と違う画素があることを確かめる。
fn check(scene: &str, f16: &Pixels, u8: &Pixels, probes: &[Probe]) {
    let max = |f: &dyn Fn(&Probe) -> u8| probes.iter().map(f).max().unwrap();
    let f16_dev = max(&|p| dev(f16.at(p.x, p.y), to8(p.exact)));
    let model_dev = max(&|p| dev(to8(p.rounded), to8(p.exact)));
    let u8_diff = probes
        .iter()
        .filter(|p| u8.at(p.x, p.y) != f16.at(p.x, p.y))
        .count();
    println!(
        "precision scene={scene} pixels={} f16_max_dev={f16_dev} u8_model_max_dev={model_dev} u8_tree_diff_px={u8_diff}",
        probes.len()
    );
    assert!(
        model_dev > 1,
        "{scene}: the 8-bit model must leave the exact value by more than 1"
    );
    let worst = probes
        .iter()
        .max_by_key(|p| dev(f16.at(p.x, p.y), to8(p.exact)))
        .unwrap();
    assert!(
        f16_dev <= 1,
        "{scene}: ({}, {}) got {:?}, exact {:?}",
        worst.x,
        worst.y,
        f16.at(worst.x, worst.y),
        to8(worst.exact)
    );
    assert!(u8_diff > 0, "{scene}: the U8 tree must differ somewhere");
}

#[test]
fn sixteen_thin_parts_stay_within_one_step_of_the_exact_value() {
    let thin = page(4, 4, |_, _| THIN);
    let (f16, u8) = both(4, 4, |world, r, mode| {
        let c = srgb_leaf(&thin, mode);
        for _ in 0..16 {
            part(world, r, &c, Transform2D::identity());
        }
    });
    let (exact, rounded) = stack(lin(THIN), 16, NONE);
    let probes: Vec<_> = (0..16)
        .map(|i| Probe {
            x: i % 4,
            y: i / 4,
            exact,
            rounded,
        })
        .collect();
    check("A", &f16, &u8, &probes);
}

/// 不透明度 k/255 の段を列 x=k-1 に並べる。行 0 は入れ子のまとめ、行 1 は不透明度の層の中で 16 枚を作る。
#[test]
fn opacity_steps_through_nested_groups_and_layers_stay_within_one_step() {
    const STEPS: u32 = 254;
    let thin = page(1, 1, |_, _| THIN);
    let (f16, u8) = both(STEPS, 2, |world, r, mode| {
        let c = srgb_leaf(&thin, mode);
        let group = || VisualGroup {
            mix: MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_OVER),
        };
        for k in 1..=STEPS {
            let (x, o) = ((k - 1) as f32, k as f32 / 255.0);
            let outer = world
                .spawn((faded(o), at(x, 0.0, 1.0, 1.0), group(), ChildOf(r)))
                .id();
            let inner = world
                .spawn((
                    Visual::default(),
                    at(0.0, 0.0, 1.0, 1.0),
                    group(),
                    ChildOf(outer),
                ))
                .id();
            for _ in 0..16 {
                part(world, inner, &c, Transform2D::identity());
            }
            for _ in 0..4 {
                part(world, r, &c, moved(x, 0.0));
            }
            let layer = world
                .spawn((
                    faded(o),
                    at(x, 1.0, 1.0, 1.0),
                    VisualTransform(Transform2D::identity()),
                    ChildOf(r),
                ))
                .id();
            for _ in 0..16 {
                part(world, layer, &c, Transform2D::identity());
            }
            for _ in 0..4 {
                part(world, r, &c, moved(x, 1.0));
            }
        }
    });
    let src = lin(THIN);
    let (inner, inner_r) = stack(src, 16, NONE);
    let probes: Vec<_> = (1..=STEPS)
        .flat_map(|k| {
            let o = k as f64 / 255.0;
            let faded = (inner.map(|v| v * o), q8(inner_r.map(|v| v * o)));
            let (exact, rounded) = stack(src, 4, faded);
            (0..2).map(move |y| Probe {
                x: k - 1,
                y,
                exact,
                rounded,
            })
        })
        .collect();
    check("B", &f16, &u8, &probes);
}

/// 拡大 1.5 の節の葉の頁（6×6・α は 3〜9/255）。
fn scaled_page() -> Pixels {
    page(6, 6, |x, y| {
        let a = 3 * (1 + (x + 2 * y) % 3) as u8;
        [(x as u8 * 5 + y as u8) % (a + 1), a / 2, a, a]
    })
}

/// 物理の画素 `(px, py)` の中心を、拡大 `k`・平行移動 `(ox, oy)` の節の頁へ戻して線形に補間した値
/// （補間の 4 点がどれも頁の中にある画素だけ）。
fn bilinear(p: &Pixels, k: f64, (ox, oy): (f64, f64), (px, py): (u32, u32)) -> Option<Lin> {
    let h = (p.bytes.len() / (p.width as usize * 4)) as i64;
    let u = (px as f64 + 0.5 - ox) / k - 0.5;
    let v = (py as f64 + 0.5 - oy) / k - 0.5;
    let (i, j) = (u.floor() as i64, v.floor() as i64);
    if i < 0 || j < 0 || i + 1 >= p.width as i64 || j + 1 >= h {
        return None;
    }
    let (fx, fy) = (u - i as f64, v - j as f64);
    let at = |x: i64, y: i64| lin(p.at(x as u32, y as u32));
    let taps = [
        (at(i, j), (1.0 - fx) * (1.0 - fy)),
        (at(i + 1, j), fx * (1.0 - fy)),
        (at(i, j + 1), (1.0 - fx) * fy),
        (at(i + 1, j + 1), fx * fy),
    ];
    Some(std::array::from_fn(|c| {
        taps.iter().map(|(l, w)| l[c] * w).sum()
    }))
}

#[test]
fn sixteen_parts_scaled_by_one_and_a_half_stay_within_one_step() {
    const K: f32 = 1.5;
    let p = scaled_page();
    let t = Transform2D {
        scale: Vector2 { x: K, y: K },
        ..moved(2.0, 2.0)
    };
    let (f16, u8) = both(12, 12, |world, r, mode| {
        let c = srgb_leaf(&p, mode);
        for _ in 0..16 {
            part(world, r, &c, t);
        }
    });
    let probes: Vec<_> = (0..12)
        .flat_map(|y| (0..12).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let src = bilinear(&p, K as f64, (2.0, 2.0), (x, y))?;
            let (exact, rounded) = stack(src, 16, NONE);
            Some(Probe {
                x,
                y,
                exact,
                rounded,
            })
        })
        .collect();
    assert!(probes.len() >= 16, "interior pixels: {}", probes.len());
    check("C", &f16, &u8, &probes);
}

/// 不透明な灰色の 8×8 の頁（隣どうしの段が大きく跳ぶ）。
fn gray(x: u32, y: u32) -> u8 {
    ((x * 37 + y * 91 + 13) % 256) as u8
}

/// 頁の灰色を線形の値で 1 画素ずつ塗った f16 の絵（線形の素材の頁）。
fn linear_gray_bitmap() -> ID2D1Bitmap1 {
    let dc = warp_dc();
    let bitmap = make_bitmap_as(
        &dc,
        8,
        8,
        D2D1_BITMAP_OPTIONS_TARGET,
        None,
        intermediate_format(ComposeMode::F16),
    );
    // SAFETY: Windows API 境界。`BeginDraw`／`EndDraw` はこの中で対になり、的は終わりに外す。
    unsafe {
        dc.SetTarget(&bitmap);
        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        for (x, y) in (0..8).flat_map(|y| (0..8).map(move |x| (x, y))) {
            let v = srgb_to_linear(gray(x, y) as f32 / 255.0);
            let color = D2D1_COLOR_F {
                r: v,
                g: v,
                b: v,
                a: 1.0,
            };
            let brush = dc.CreateSolidColorBrush(&color, None).unwrap();
            let r = rect(x as f32, y as f32, x as f32 + 1.0, y as f32 + 1.0);
            dc.FillRectangle(&r, &brush);
        }
        dc.EndDraw(None, None).unwrap();
        dc.SetTarget(None);
    }
    bitmap
}

#[test]
fn scaled_and_rotated_node_interpolates_once_on_linear_values() {
    let t = Transform2D {
        scale: Vector2 { x: 1.5, y: 1.5 },
        rotation: 0.5,
        ..moved(9.0, 2.0)
    };
    let srgb = page(8, 8, |x, y| {
        let g = gray(x, y);
        [g, g, g, 255]
    });
    let draw = |mode, c: VisualDrawContent| {
        let mut world = World::new();
        let r = root(&mut world, 24, 24, mode);
        part(&mut world, r, &c, t);
        render(&mut world, r, 24, 24)
    };
    let f16 = draw(ComposeMode::F16, srgb_leaf(&srgb, ComposeMode::F16));
    let gamma = draw(ComposeMode::U8, srgb_leaf(&srgb, ComposeMode::U8));
    let linear = draw(ComposeMode::F16, leaf(&linear_gray_bitmap(), (8, 8), false));
    let opaque: Vec<_> = (0..24)
        .flat_map(|y| (0..24).map(move |x| (x, y)))
        .filter(|&(x, y)| f16.at(x, y)[3] == 255 && linear.at(x, y)[3] == 255)
        .collect();
    let max = |px: &Pixels| {
        opaque
            .iter()
            .map(|&(x, y)| dev(px.at(x, y), linear.at(x, y)))
            .max()
            .unwrap()
    };
    let (f16_dev, gamma_dev) = (max(&f16), max(&gamma));
    println!(
        "precision scene=rotate pixels={} f16_max_dev={f16_dev} gamma_interp_max_dev={gamma_dev}",
        opaque.len()
    );
    assert!(opaque.len() >= 64, "opaque pixels: {}", opaque.len());
    assert!(
        gamma_dev > 1,
        "interpolating gamma values must leave the linear sample"
    );
    assert!(f16_dev <= 1);
}

#[test]
fn opaque_and_clear_pixels_copied_at_an_integer_offset_keep_their_bytes() {
    let p = page(16, 17, |x, y| {
        let i = y * 16 + x;
        if y == 16 {
            CLEAR
        } else {
            [i as u8, 255 - i as u8, (i * 37 % 256) as u8, 255]
        }
    });
    let mut world = World::new();
    let r = root(&mut world, 22, 20, ComposeMode::F16);
    part(
        &mut world,
        r,
        &srgb_leaf(&p, ComposeMode::F16),
        moved(3.0, 1.0),
    );
    let got = render(&mut world, r, 22, 20);
    let expected = page(22, 20, |x, y| {
        let (u, v) = (x.wrapping_sub(3), y.wrapping_sub(1));
        if u < 16 && v < 17 { p.at(u, v) } else { CLEAR }
    });
    let diff = (0..20)
        .flat_map(|y| (0..22).map(move |x| (x, y)))
        .filter(|&(x, y)| got.at(x, y) != expected.at(x, y))
        .collect::<Vec<_>>();
    println!(
        "precision scene=copy pixels={} diff_px={}",
        22 * 20,
        diff.len()
    );
    assert!(
        diff.is_empty(),
        "first: {:?} got {:?}, expected {:?}",
        diff[0],
        got.at(diff[0].0, diff[0].1),
        expected.at(diff[0].0, diff[0].1)
    );
}
