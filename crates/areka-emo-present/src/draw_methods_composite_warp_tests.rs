//! 重ね方の語・別名・入れ子・最初の element・コマと着せ替えの画素を WARP で固める檻。

use areka_emo_compose::{BindSet, BlendKind, Composer, CompositeRule, Mix, PatternState, PlanItem};
use bevy_ecs::prelude::*;
use windows_numerics::Matrix3x2;
use wintf::ecs::{MixMode, Visual, VisualDrawContent, render_tree_offscreen, warp_d2d_device};

use crate::bindings::{
    D2D1_COMPOSITE_MODE, D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY, D2D1_COMPOSITE_MODE_SOURCE_COPY,
    ID2D1Device,
};
use crate::draw_nodes::blend_warp_tests::{
    B1, B2_ALPHA, B2_PREMUL, F, F_HALF, Point, XS, basic, columns, f2, points, premul,
};
use crate::draw_nodes::{DrawNodes, place};
use crate::gpu_atlas::{GpuAtlas, LeafTone};
use crate::offscreen::draw_methods_warp_tests::{Scene, assert_px, px};

/// `replace` の面（番号）と着せ替え。全域・範囲・コマ・着せ替え（最初の element の `replace` は新しい層に読み替わるので外す）。
const REPLACE_SURFACES: [(u32, Option<u32>); 6] = [
    (1003, None),
    (1103, None),
    (2003, None),
    (2103, None),
    (3003, Some(135)),
    (3103, Some(136)),
];

const SCALES: [f32; 3] = [1.0, 1.25, 1.5];

/// 計画を節へ写し、`BOUNDED_SOURCE_COPY` の葉を `mode` に差し替えて拡大 `s` で描いた乗算済み BGRA。
fn draw_with(
    gpu: &mut GpuAtlas,
    plan: &areka_emo_compose::DrawPlan,
    s: f32,
    mode: D2D1_COMPOSITE_MODE,
) -> Vec<u8> {
    let (w, h) = (plan.extent.w, plan.extent.h);
    let mut world = World::new();
    let root = world.spawn((Visual::default(), place(0, 0, w, h))).id();
    DrawNodes::new(root)
        .sync(&mut world, gpu, plan, &LeafTone::AsIs.into())
        .expect("節へ写す");
    let mut q = world.query::<&mut VisualDrawContent>();
    for mut c in q.iter_mut(&mut world) {
        if c.mix_mode == MixMode::Composite(D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY) {
            c.mix_mode = MixMode::Composite(mode);
        }
    }
    let size = ((w as f32 * s).ceil() as u32, (h as f32 * s).ceil() as u32);
    render_tree_offscreen(
        gpu.device().as_interface::<ID2D1Device>(),
        &mut world,
        root,
        size,
        Matrix3x2::scale(s, s),
    )
    .expect("画面の外へ描く")
    .bytes
}

#[test]
fn draw_methods_replace_equals_bounded_source_copy_with_range_clip_on_warp() {
    let scene = Scene::new();
    let device = warp_d2d_device().expect("WARP の装置");
    let mut gpu = GpuAtlas::new(&device, &scene.atlas).expect("GPU の絵");
    let mut composer = Composer::new();
    let mut ranged = 0;
    for (surface, bind) in REPLACE_SURFACES {
        let binds = bind.map_or_else(BindSet::default, |b| BindSet::from_ids([b]));
        let plan = composer
            .plan(
                &scene.world,
                &scene.atlas,
                surface,
                &binds,
                &PatternState::default(),
            )
            .expect("計画");
        assert!(
            plan.items.iter().any(|i| matches!(
                i,
                PlanItem::Image {
                    mix: Mix::Composite(CompositeRule::BoundedSourceCopy),
                    ..
                } | PlanItem::GroupBegin {
                    mix: Mix::Composite(CompositeRule::BoundedSourceCopy),
                    ..
                }
            )),
            "面 {surface} は replace を持つ"
        );
        ranged += plan
            .items
            .iter()
            .filter(|i| {
                matches!(
                    i,
                    PlanItem::Image {
                        mix: Mix::Composite(CompositeRule::BoundedSourceCopy),
                        range: Some(_),
                        ..
                    }
                )
            })
            .count();
        for s in SCALES {
            let today = draw_with(&mut gpu, &plan, s, D2D1_COMPOSITE_MODE_SOURCE_COPY);
            let bounded = draw_with(&mut gpu, &plan, s, D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY);
            assert!(
                today == bounded,
                "面 {surface} 拡大 {s}: 違う画素 {} 個",
                today
                    .chunks(4)
                    .zip(bounded.chunks(4))
                    .filter(|(a, b)| a != b)
                    .count()
            );
        }
    }
    assert!(ranged > 0, "範囲の切り抜きを持つ replace を描いていない");
}

/// 重ね方・別名・入れ子・最初の element・コマ・はみ出しの面の番号。新規レイヤの絵だけの面は `NEW_FACE`。
const NEW_FACE: u32 = 90;
const RULE_SURFACE: u32 = 12000;
const ALIAS_SURFACE: u32 = 12100;
const NEST_SURFACE: u32 = 12200;
const FIRST_SURFACE: u32 = 12300;
const ELEMENT_SURFACE: u32 = 12400;
const FRAME_SURFACE: u32 = 12500;
const DRESS_SURFACE: u32 = 12600;
const OVERHANG_SURFACE: u32 = 12700;

/// (別名, 正規の名)。
const ALIASES: [(&str, &str); 9] = [
    ("overlay", "d2d-source-over"),
    ("overlay-fast", "d2d-source-atop"),
    ("overlayfast", "d2d-source-atop"),
    ("interpolate", "d2d-destination-over"),
    ("reduce", "d2d-destination-in"),
    ("replace", "d2d-bounded-source-copy"),
    ("blend-add", "d2d-linear-dodge"),
    ("blend-divide-fast", "d2d-division-source-atop"),
    ("overlaymultiply", "d2d-multiply-source-atop"),
];

/// 入れ子の面を指す語。ブレンド 2 つと、ukadoc に無い重ね方 2 つ（`d2d-source-in` は範囲の外も消す）。
const NEST_WORDS: [&str; 4] = [
    "d2d-multiply",
    "d2d-multiply-source-atop",
    "d2d-xor",
    "d2d-source-in",
];

const FIRST_WORDS: [&str; 4] = [
    "blend-multiply-fast",
    "d2d-multiply-source-atop",
    "d2d-source-atop",
    "d2d-source-in",
];

const FRAME_WORDS: [&str; 6] = [
    "d2d-source-in",
    "d2d-xor",
    "d2d-mask-invert",
    "d2d-multiply",
    "d2d-multiply-source-atop",
    "blend-screen-fast",
];

const OVERHANG_WORDS: [&str; 4] = [
    "overlay",
    "d2d-multiply",
    "d2d-multiply-source-atop",
    "d2d-source-in",
];

fn element_surface(id: u32, rows: &[(&str, &str, u32)]) -> String {
    let mut s = format!("surface{id}\n{{\n");
    for (n, (word, file, x)) in rows.iter().enumerate() {
        s += &format!("element{n},{word},{file},{x},0\n");
    }
    s + "}\n"
}

/// ベース 60 幅（B1・B2・透明・B1・B1・B1）の上に新規レイヤ 50 幅（F・F・F・α130 の F・透明）を重ねる面。
fn rules_scene() -> Scene {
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
    ];
    let pair =
        |id, word: &str| element_surface(id, &[("overlay", "base.png", 0), (word, "new.png", 0)]);
    let mut text = String::from("charset,UTF-8\n");
    for (i, rule) in CompositeRule::ALL.iter().enumerate() {
        text += &pair(RULE_SURFACE + i as u32, &format!("d2d-{}", rule.name()));
    }
    for (k, (alias, canonical)) in ALIASES.iter().enumerate() {
        text += &pair(ALIAS_SURFACE + 2 * k as u32, alias);
        text += &pair(ALIAS_SURFACE + 2 * k as u32 + 1, canonical);
    }
    text += &element_surface(
        NEST_SURFACE,
        &[("overlay", "new.png", 0), ("overlay", "new.png", 0)],
    );
    for (k, word) in NEST_WORDS.iter().enumerate() {
        text += &format!(
            "surface{}\n{{\nelement0,overlay,base.png,0,0\nelement1,{word},{NEST_SURFACE},0,0\n}}\n",
            NEST_SURFACE + 1 + k as u32
        );
    }
    for (j, word) in FIRST_WORDS.iter().enumerate() {
        text += &element_surface(FIRST_SURFACE + j as u32, &[(word, "new.png", 0)]);
    }
    for (j, word) in FRAME_WORDS.iter().enumerate() {
        let j = j as u32;
        text += &pair(ELEMENT_SURFACE + j, word);
        text += &format!(
            "surface{}\n{{\nelement0,overlay,base.png,0,0\nanimation{}.interval,always\n\
             animation{}.pattern0,{word},{NEW_FACE},0,0,0\n}}\n\
             surface{}\n{{\nelement0,overlay,base.png,0,0\nanimation{}.interval,bind\n\
             animation{}.pattern0,{word},{NEW_FACE},0,0,0\n}}\n",
            FRAME_SURFACE + j,
            30 + j,
            30 + j,
            DRESS_SURFACE + j,
            40 + j,
            40 + j,
        );
    }
    for (j, word) in OVERHANG_WORDS.iter().enumerate() {
        text += &element_surface(
            OVERHANG_SURFACE + j as u32,
            &[("overlay", "base.png", 0), (word, "new.png", 40)],
        );
    }
    Scene::build(&text, pictures, &[(NEW_FACE, "new.png")])
}

fn unit4(c: [u8; 4]) -> [f64; 4] {
    c.map(|v| v as f64 / 255.0)
}

/// `XS` の 6 点の新規レイヤ S とベース D（乗算済み・0〜1）。範囲の外の S は透明。
fn rule_inputs() -> [([f64; 4], [f64; 4]); 6] {
    let b1 = unit4(premul(B1, 255));
    let b2 = unit4([B2_PREMUL[0], B2_PREMUL[1], B2_PREMUL[2], B2_ALPHA]);
    let f = unit4(premul(F, 255));
    let half = unit4(premul(F, F_HALF));
    let clear = [0.0; 4];
    [
        (f, b1),
        (f, b2),
        (f, clear),
        (half, b1),
        (clear, b1),
        (clear, b1),
    ]
}

/// D2D の Composite effect の文書の式（乗算済み）。`outside` は新規レイヤの範囲の外。
fn rule_px(rule: CompositeRule, s: [f64; 4], d: [f64; 4], outside: bool) -> [u8; 4] {
    use CompositeRule::*;
    let (sa, da) = (s[3], d[3]);
    let out: [f64; 4] = match rule {
        // 文書: 色は (1−D)·S + (1−SA)·D、α は変えない。
        MaskInvert => std::array::from_fn(|k| {
            if k == 3 {
                da
            } else {
                (1.0 - d[k]) * s[k] + (1.0 - sa) * d[k]
            }
        }),
        BoundedSourceCopy if outside => d,
        _ => {
            let (fs, fd) = match rule {
                SourceOver => (1.0, 1.0 - sa),
                DestinationOver => (1.0 - da, 1.0),
                SourceIn => (da, 0.0),
                DestinationIn => (0.0, sa),
                SourceOut => (1.0 - da, 0.0),
                DestinationOut => (0.0, 1.0 - sa),
                SourceAtop => (da, 1.0 - sa),
                DestinationAtop => (1.0 - da, sa),
                Xor => (1.0 - da, 1.0 - sa),
                Plus => (1.0, 1.0),
                SourceCopy | BoundedSourceCopy | MaskInvert => (1.0, 0.0),
            };
            std::array::from_fn(|k| fs * s[k] + fd * d[k])
        }
    };
    out.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
}

#[test]
fn draw_methods_composite_rules_follow_the_d2d_formula_on_warp() {
    let mut scene = rules_scene();
    for (i, rule) in CompositeRule::ALL.iter().enumerate() {
        let got = scene.draw(RULE_SURFACE + i as u32, &BindSet::default());
        for (k, (x, (s, d))) in XS.into_iter().zip(rule_inputs()).enumerate() {
            let what = format!("d2d-{} x={x}", rule.name());
            assert_px(&what, px(&got, x), rule_px(*rule, s, d, k == 5));
        }
    }
}

#[test]
fn draw_methods_aliases_draw_the_same_pixels_as_canonical_names_on_warp() {
    let mut scene = rules_scene();
    for (k, (alias, canonical)) in ALIASES.iter().enumerate() {
        let a = scene.draw(ALIAS_SURFACE + 2 * k as u32, &BindSet::default());
        let c = scene.draw(ALIAS_SURFACE + 2 * k as u32 + 1, &BindSet::default());
        assert!(
            a.bytes() == c.bytes(),
            "{alias} と {canonical} の画素が違う"
        );
    }
}

/// 入れ子の面は新規レイヤを 2 枚重ねた絵。平らに重ねると半透明の列で 2 回混ざって答えが変わる。
#[test]
fn draw_methods_nested_surface_is_blended_as_one_picture_on_warp() {
    let mut scene = rules_scene();
    let i = BlendKind::ALL
        .iter()
        .position(|k| *k == BlendKind::Multiply)
        .unwrap();
    let half = F_HALF as f64 / 255.0;
    let twice = 1.0 - (1.0 - half) * (1.0 - half);
    let cases = [
        (basic as fn(&Point) -> [u8; 4], "d2d-multiply"),
        (f2, "d2d-multiply-source-atop"),
    ];
    for (k, (formula, word)) in cases.into_iter().enumerate() {
        let got = scene.draw(NEST_SURFACE + 1 + k as u32, &BindSet::default());
        let mut pts = points(i);
        pts[3].fa = twice;
        for (x, p) in XS.into_iter().zip(pts) {
            assert_px(&format!("入れ子の {word} x={x}"), px(&got, x), formula(&p));
        }
    }
}

#[test]
fn draw_methods_nested_surface_is_composited_as_one_picture_on_warp() {
    let mut scene = rules_scene();
    let half = F_HALF as f64 / 255.0;
    let twice = 1.0 - (1.0 - half) * (1.0 - half);
    let mut inputs = rule_inputs();
    inputs[3].0 = unit4(premul(F, 255)).map(|v| v * twice);
    for (k, rule) in [CompositeRule::Xor, CompositeRule::SourceIn]
        .into_iter()
        .enumerate()
    {
        let got = scene.draw(NEST_SURFACE + 3 + k as u32, &BindSet::default());
        for (j, (x, (s, d))) in XS.into_iter().zip(inputs).enumerate() {
            let what = format!("入れ子の d2d-{} x={x}", rule.name());
            assert_px(&what, px(&got, x), rule_px(rule, s, d, j == 5));
        }
    }
}

#[test]
fn draw_methods_first_element_copies_the_new_layer_on_warp() {
    let mut scene = rules_scene();
    let f = premul(F, 255);
    let want = [f, f, f, premul(F, F_HALF), [0; 4]];
    for (j, word) in FIRST_WORDS.iter().enumerate() {
        let got = scene.draw(FIRST_SURFACE + j as u32, &BindSet::default());
        for (x, w) in XS.into_iter().zip(want) {
            assert_px(&format!("最初の {word} x={x}"), px(&got, x), w);
        }
    }
}

#[test]
fn draw_methods_frames_and_dress_up_use_the_same_rule_as_elements_on_warp() {
    let mut scene = rules_scene();
    for (j, word) in FRAME_WORDS.iter().enumerate() {
        let j = j as u32;
        let element = scene.draw(ELEMENT_SURFACE + j, &BindSet::default());
        let frame = scene.draw(FRAME_SURFACE + j, &BindSet::default());
        let dress = scene.draw(DRESS_SURFACE + j, &BindSet::from_ids([40 + j]));
        for x in XS {
            let want = px(&element, x);
            assert_px(&format!("コマの {word} x={x}"), px(&frame, x), want);
            assert_px(&format!("着せ替えの {word} x={x}"), px(&dress, x), want);
        }
    }
}

#[test]
fn draw_methods_overhang_and_outline_stay_as_overlay_on_warp() {
    let mut scene = rules_scene();
    let multiply = BlendKind::ALL
        .iter()
        .position(|k| *k == BlendKind::Multiply)
        .unwrap();
    let on_b1 = &points(multiply)[0];
    let (f, b1) = (premul(F, 255), premul(B1, 255));
    // 新規レイヤは x=40 から 50 幅で、ベースの外（x=60 から）へはみ出し、外形ははみ出した所まで広がる。x=35 は範囲の外、x=45 は F の上。
    let want = [(b1, f), (b1, basic(on_b1)), (b1, f2(on_b1)), ([0; 4], f)];
    for (j, (word, (left, inside))) in OVERHANG_WORDS.iter().zip(want).enumerate() {
        let got = scene.draw(OVERHANG_SURFACE + j as u32, &BindSet::default());
        assert_eq!((got.width(), got.height()), (90, 10), "{word} の外形");
        assert_px(&format!("はみ出しの {word} x=35"), px(&got, 35), left);
        assert_px(&format!("はみ出しの {word} x=45"), px(&got, 45), inside);
    }
}
