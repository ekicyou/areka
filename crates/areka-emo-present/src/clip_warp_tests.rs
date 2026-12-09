//! `--clipping` の切り抜いた絵の画素を、等倍と拡大の WARP の画面の外の描き手で固める檻。

use std::num::NonZeroU32;
use std::path::Path;

use areka_emo_atlas::{
    AlphaParams, AnimatedImage, AnimationFrame, AnimationInfo, AnimationLimits, DecodedImage,
    MemoryDecoder, PackConfig, SetId, SurfaceSet, UseSelfAlpha, bake_with_limits,
};
use areka_emo_compose::{BindSet, ComposeMode, Composer, EmoWorld, PatternState};
use areka_parsers::shell::parse;
use bevy_ecs::prelude::*;
use windows_numerics::Matrix3x2;
use wintf::ecs::{Visual, render_tree_offscreen, warp_d2d_device};

use crate::bindings::ID2D1Device;

use crate::compose_mode::root_compose_mode;
use crate::draw_nodes::{DrawNodes, place};
use crate::gpu_atlas::{GpuAtlas, LeafTone};
use crate::offscreen::draw_methods_warp_tests::Scene;

type Px = [u8; 4];

const RED: Px = [0, 0, 255, 255];
const GREEN: Px = [0, 255, 0, 255];
const BLUE: Px = [255, 0, 0, 255];
const YELLOW: Px = [0, 255, 255, 255];
const CLEAR: Px = [0; 4];

/// 描いた乗算済み BGRA（行の詰めなし）。
struct Drawn {
    w: u32,
    h: u32,
    bytes: Vec<u8>,
}

impl Drawn {
    fn at(&self, x: u32, y: u32) -> Px {
        let i = ((y * self.w + x) * 4) as usize;
        self.bytes[i..i + 4].try_into().unwrap()
    }

    fn pixels(&self) -> impl Iterator<Item = (u32, u32, Px)> + '_ {
        (0..self.h).flat_map(move |y| (0..self.w).map(move |x| (x, y, self.at(x, y))))
    }
}

/// 面 `surface` の計画を、場面の合成の色空間の根に拡大 `s` で描く。
fn draw(scene: &Scene, gpu: &mut GpuAtlas, surface: u32, s: f32) -> Drawn {
    draw_with(scene, gpu, surface, s, &PatternState::default())
}

fn draw_with(
    scene: &Scene,
    gpu: &mut GpuAtlas,
    surface: u32,
    s: f32,
    pattern: &PatternState,
) -> Drawn {
    let plan = Composer::new()
        .plan(
            &scene.world,
            &scene.atlas,
            surface,
            &BindSet::default(),
            pattern,
        )
        .expect("計画");
    let compose = scene.world.compose_mode();
    let (w, h) = (plan.extent.w, plan.extent.h);
    let mut world = World::new();
    let root = world
        .spawn((
            Visual::default(),
            place(0, 0, w, h),
            root_compose_mode(compose),
        ))
        .id();
    DrawNodes::new(root)
        .sync(
            &mut world,
            gpu,
            &plan,
            LeafTone::of(scene.world.asset_space(), compose),
        )
        .expect("節へ写す");
    let size = ((w as f32 * s).ceil() as u32, (h as f32 * s).ceil() as u32);
    let image = render_tree_offscreen(
        gpu.device().as_interface::<ID2D1Device>(),
        &mut world,
        root,
        size,
        Matrix3x2::scale(s, s),
    )
    .expect("画面の外へ描く");
    assert_eq!(image.bytes.len(), (image.width * image.height * 4) as usize);
    Drawn {
        w: image.width,
        h: image.height,
        bytes: image.bytes,
    }
}

fn gpu_of(scene: &Scene) -> GpuAtlas {
    GpuAtlas::new(&warp_d2d_device().expect("WARP の装置"), &scene.atlas).expect("GPU の絵")
}

fn picture(w: u32, h: u32, f: impl Fn(u32, u32) -> Px) -> Vec<u8> {
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .flat_map(|(x, y)| f(x, y))
        .collect()
}

/// `n`×`n` を 4 つに分けた絵（左上 赤・右上 緑・左下 青・右下 黄）の (x, y) の色。
fn quadrant(n: u32, x: u32, y: u32) -> Px {
    match (x < n / 2, y < n / 2) {
        (true, true) => RED,
        (false, true) => GREEN,
        (true, false) => BLUE,
        (false, false) => YELLOW,
    }
}

/// 400×400 の `q.png` を `--clipping` で (100,100) に置いた土台なしの面（矩形が絵の中・右下へのはみ出し・左上へのはみ出し）。
fn quadrant_scene() -> Scene {
    let text = "charset,UTF-8\n\
        surface1\n{\nelement0,overlay,q.png,100,100,--clipping,100,100,300,300\n}\n\
        surface2\n{\nelement0,overlay,q.png,100,100,--clipping,300,300,500,500\n}\n\
        surface3\n{\nelement0,overlay,q.png,100,100,--clipping,-100,-100,100,100\n}\n";
    let q = picture(400, 400, |x, y| quadrant(400, x, y));
    Scene::build(text, vec![("q.png", 400, 400, q, true)], &[])
}

/// 合成の答えの画素が `want` の (x, y) と全部一致し、`inside` の外は透明。
fn assert_only_inside(
    what: &str,
    got: &Drawn,
    inside: (u32, u32, u32, u32),
    want: impl Fn(u32, u32) -> Px,
) {
    let (l, t, r, b) = inside;
    assert!(
        got.w >= r && got.h >= b,
        "{what}: 大きさ {}×{}",
        got.w,
        got.h
    );
    let outside_drawn = got
        .pixels()
        .filter(|&(x, y, p)| !((l..r).contains(&x) && (t..b).contains(&y)) && p != CLEAR)
        .count();
    assert_eq!(outside_drawn, 0, "{what}: 矩形の外に出た画素");
    for (x, y, p) in got.pixels() {
        if (l..r).contains(&x) && (t..b).contains(&y) {
            assert_eq!(p, want(x, y), "{what}: ({x},{y})");
        }
    }
}

#[test]
fn clipped_quadrants_keep_their_image_positions_inside_the_rect_on_warp() {
    let scene = quadrant_scene();
    let mut gpu = gpu_of(&scene);
    let got = draw(&scene, &mut gpu, 1, 1.0);
    // 画像の (100..300) が面の (100..300) へ: 区画の境は面の 200。
    assert_only_inside("面 1", &got, (100, 100, 300, 300), |x, y| {
        quadrant(400, x, y)
    });
}

#[test]
fn clipped_overhangs_keep_only_the_overlap_at_its_position_on_warp() {
    let scene = quadrant_scene();
    let mut gpu = gpu_of(&scene);
    let got = draw(&scene, &mut gpu, 2, 1.0);
    assert_only_inside("右下のはみ出し", &got, (100, 100, 200, 200), |_, _| YELLOW);
    let got = draw(&scene, &mut gpu, 3, 1.0);
    assert_only_inside("左上のはみ出し", &got, (200, 200, 300, 300), |_, _| RED);
}

/// 40×40 の絵の矩形 (10,10)〜(30,30) の中が純な赤、外の隣が純な緑。面 10 は切り抜いて (5,5) に、面 11 は切り抜かずに置く。
fn edge_scene(compose: ComposeMode) -> Scene {
    let text = "charset,UTF-8\n\
        surface10\n{\nelement0,overlay,edge.png,5,5,--clipping,10,10,30,30\n}\n\
        surface11\n{\nelement0,overlay,edge.png,5,5\n}\n";
    let edge = picture(40, 40, |x, y| {
        if (10..30).contains(&x) && (10..30).contains(&y) {
            RED
        } else {
            GREEN
        }
    });
    let mut scene = Scene::build(text, vec![("edge.png", 40, 40, edge, true)], &[]);
    scene.world.set_compose_mode(compose);
    scene
}

fn greens(got: &Drawn) -> usize {
    got.pixels().filter(|&(_, _, p)| p[1] != 0).count()
}

fn assert_no_green_at_scales(compose: ComposeMode, scales: &[f32]) {
    let scene = edge_scene(compose);
    let mut gpu = gpu_of(&scene);
    for &s in scales {
        let clipped = draw(&scene, &mut gpu, 10, s);
        let reds = clipped.pixels().filter(|&(_, _, p)| p[2] != 0).count();
        assert!(
            reds > 0,
            "{compose:?} 拡大 {s}: 切り抜いた絵が描かれていない"
        );
        assert_eq!(
            greens(&clipped),
            0,
            "{compose:?} 拡大 {s}: 矩形の外の緑が縁に出た"
        );
        let whole = draw(&scene, &mut gpu, 11, s);
        assert!(
            greens(&whole) > 0,
            "{compose:?} 拡大 {s}: 対照の切り抜き無しに緑が無い"
        );
    }
}

#[test]
fn clipped_edges_show_no_outside_color_when_scaled_on_warp() {
    assert_no_green_at_scales(ComposeMode::U8, &[1.0, 1.25, 1.5]);
}

#[test]
fn clipped_edges_show_no_outside_color_when_scaled_in_f16_on_warp() {
    assert_no_green_at_scales(ComposeMode::F16, &[1.25, 1.5]);
}

const WORDS: [&str; 5] = ["overlay", "reduce", "replace", "asis", "blend-multiply"];

/// 面 `100+k` は語 k で `q.png`（40×40 の 4 区画）を `--clipping,10,10,30,30` で、面 `200+k` は同じ大きさの
/// `cut.png`（切り抜いた 20×20）を、どちらも 60×60 の土台の (10,10) に置く。
fn words_scene() -> Scene {
    let mut text = String::from("charset,UTF-8\n");
    for (k, word) in WORDS.iter().enumerate() {
        text += &format!(
            "surface{}\n{{\nelement0,overlay,base.png,0,0\n\
             element1,{word},q.png,10,10,--clipping,10,10,30,30\n}}\n\
             surface{}\n{{\nelement0,overlay,base.png,0,0\nelement1,{word},cut.png,10,10\n}}\n",
            100 + k,
            200 + k,
        );
    }
    let base = picture(60, 60, |x, _| match x {
        0..20 => [40, 120, 200, 255],
        20..40 => [30, 60, 90, 128],
        _ => CLEAR,
    });
    let q = picture(40, 40, |x, y| quadrant(40, x, y));
    let cut = picture(20, 20, |x, y| quadrant(40, x + 10, y + 10));
    Scene::build(
        &text,
        vec![
            ("base.png", 60, 60, base, true),
            ("q.png", 40, 40, q, true),
            ("cut.png", 20, 20, cut, true),
        ],
        &[],
    )
}

#[test]
fn clipped_picture_draws_the_same_bytes_as_a_same_size_file_for_every_word_on_warp() {
    let scene = words_scene();
    let mut gpu = gpu_of(&scene);
    for (k, word) in WORDS.iter().enumerate() {
        let clipped = draw(&scene, &mut gpu, 100 + k as u32, 1.0);
        let file = draw(&scene, &mut gpu, 200 + k as u32, 1.0);
        assert_eq!((clipped.w, clipped.h), (file.w, file.h), "{word} の大きさ");
        let differ = clipped
            .bytes
            .chunks(4)
            .zip(file.bytes.chunks(4))
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            differ, 0,
            "{word}: 切り抜いた絵と同じ大きさの画像で違う画素"
        );
    }
}

const FRAME_COLORS: [Px; 2] = [RED, BLUE];

/// 40×40・2 コマの APNG（矩形 (10,10)〜(30,30) の中がコマごとの色、外は緑）を `--clipping` で (5,5) に置いた面 0。
fn film_scene() -> Scene {
    let base = Path::new("shell/master");
    let frames: Vec<DecodedImage> = FRAME_COLORS
        .iter()
        .map(|&inside| {
            let bgra = picture(40, 40, |x, y| {
                if (10..30).contains(&x) && (10..30).contains(&y) {
                    inside
                } else {
                    GREEN
                }
            });
            DecodedImage {
                width: 40,
                height: 40,
                stride: 160,
                bgra,
                has_alpha: true,
            }
        })
        .collect();
    let animated = AnimatedImage {
        frames: frames
            .iter()
            .map(|image| AnimationFrame {
                image: image.clone(),
                delay_ms: 100,
            })
            .collect(),
        loop_count: areka_emo_atlas::LoopCount::Finite(NonZeroU32::new(2).unwrap()),
    };
    let mut dec = MemoryDecoder::new();
    let path = base.join("anim.png");
    dec.insert_animated_unmultiplied(&path, Ok(frames[0].clone()), Ok(animated.clone()));
    dec.insert_animated(
        &path,
        AnimationInfo {
            width: 40,
            height: 40,
            frame_count: 2,
        },
        Ok(frames[0].clone()),
        Ok(animated),
    );
    let shell = parse(
        "charset,UTF-8
surface0
{
element0,overlay,anim.png,5,5,--clipping,10,10,30,30
}
",
    );
    let set = SurfaceSet {
        appends: 0..0,
        surfaces: &shell.surfaces,
        base_dir: base,
        alpha_params: AlphaParams {
            use_self_alpha: UseSelfAlpha::On,
        },
    };
    let baked = bake_with_limits(
        &[set],
        &dec,
        PackConfig::default(),
        AnimationLimits::default(),
    );
    assert!(baked.errors.is_empty(), "{:?}", baked.errors);
    let mut world = EmoWorld::build(&shell);
    world.bind_atlas(&baked.table, SetId(0));
    Scene::from_parts(world, baked.table)
}

#[test]
fn clipped_film_frames_show_their_own_color_only_inside_the_rect_on_warp() {
    let scene = film_scene();
    let mut gpu = gpu_of(&scene);
    let sheet = scene
        .world
        .film_sheets()
        .next()
        .expect("切り抜いた動く絵の子")
        .clone();
    assert_eq!(sheet.frames.len(), FRAME_COLORS.len());
    for (k, &color) in FRAME_COLORS.iter().enumerate() {
        let mut pattern = PatternState::default();
        pattern.set_film(sheet.id, sheet.frames[k]);
        let got = draw_with(&scene, &mut gpu, 0, 1.0, &pattern);
        assert_only_inside(&format!("コマ {k}"), &got, (5, 5, 25, 25), |_, _| color);
    }
}
