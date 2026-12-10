use super::*;

use std::collections::BTreeSet;
use std::path::Path;

use areka_emo_atlas::{AnimationLimits, MemoryDecoder, UseSelfAlpha, WicDecoderArm};
use areka_emo_compose::ComposeMode;
use areka_emo_present::balloon::{
    BalloonDeclarations, ChainTier, build_balloon_target_from_faces_with_limits,
    load_balloon_declarations, resolve_balloon_faces,
};

const BASE: &str = "balloon/face-facts-test";

/// 素の色 (R,G,B)。`A` は `B` より小さい（同数の決まりの較正）。
const A: (u8, u8, u8) = (10, 20, 30);
const B: (u8, u8, u8) = (40, 50, 60);

/// 不透明の画素（premultiplied BGRA）。
fn opaque((r, g, b): (u8, u8, u8)) -> [u8; 4] {
    [b, g, r, 255]
}

/// 素の色を α で掛けた画素（α で割り切れる値だけを使う）。
fn premul((r, g, b): (u8, u8, u8), a: u8) -> [u8; 4] {
    let m = |c: u8| (u16::from(c) * u16::from(a) / 255) as u8;
    [m(b), m(g), m(r), a]
}

const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn face(surface_id: u32, file_name: &str) -> ResolvedFace {
    ResolvedFace {
        surface_id,
        prefix: "balloons".to_string(),
        tier: ChainTier::Own,
        file_name: file_name.to_string(),
    }
}

/// 4×2 の画像を面ごとに置き、本番と同じ組み立てで World とアトラスを作る。
fn build(images: &[(u32, &str, [[u8; 4]; 8])]) -> (Vec<ResolvedFace>, EmoWorld, AtlasTable) {
    let base = Path::new(BASE);
    let mut dec = MemoryDecoder::new();
    let mut faces = Vec::new();
    for (id, name, pixels) in images {
        dec.insert(base.join(name), 4, 2, 16, pixels.concat(), true);
        faces.push(face(*id, name));
    }
    let (world, atlas) = build_balloon_target_from_faces_with_limits(
        base,
        &dec,
        &faces,
        BalloonDeclarations::from(UseSelfAlpha::On),
        ComposeMode::default(),
        AnimationLimits::default(),
    )
    .expect("検体のバルーンを組める");
    (faces, world, atlas)
}

/// 不透明の 2 色・半透明・全透明を混ぜた面。不透明は B が 3・A が 2 で B が最も多い。
/// 半透明の画素は割り戻すと A なので、半透明まで数える実装は A と B が 3 ずつの同数になり
/// 小さい A を返して赤になる。
fn mixed() -> [[u8; 4]; 8] {
    [
        opaque(A),
        opaque(B),
        opaque(B),
        CLEAR,
        opaque(A),
        opaque(B),
        premul(A, 51),
        CLEAR,
    ]
}

/// 不透明の A と B が 2 つずつ。B を先に置き、先に見た色を採る実装を赤にする。
fn tie() -> [[u8; 4]; 8] {
    [
        opaque(B),
        opaque(B),
        opaque(A),
        opaque(A),
        CLEAR,
        CLEAR,
        CLEAR,
        CLEAR,
    ]
}

/// 不透明の画素が無い面。α=51 の (100,50,200) が 2 つ・α=102 の (255,0,0) が 1 つ。
fn translucent() -> [[u8; 4]; 8] {
    [
        premul((255, 0, 0), 102),
        premul((100, 50, 200), 51),
        premul((100, 50, 200), 51),
        CLEAR,
        CLEAR,
        CLEAR,
        CLEAR,
        CLEAR,
    ]
}

fn facts_of(images: &[(u32, &str, [[u8; 4]; 8])]) -> BalloonFaceFacts {
    let (faces, world, atlas) = build(images);
    collect_face_facts(&world, &atlas, &faces)
}

#[test]
fn most_frequent_opaque_color_ignores_translucent_pixels() {
    let facts = facts_of(&[(0, "balloons0.png", mixed())]);
    assert_eq!(
        facts.faces.get(&0),
        Some(&FaceFact {
            extent: (4, 2),
            dominant_color: Some(B),
        })
    );
}

#[test]
fn tie_picks_the_smaller_rgb() {
    let facts = facts_of(&[(0, "balloons0.png", tie())]);
    assert_eq!(facts.faces[&0].dominant_color, Some(A));
}

#[test]
fn face_without_opaque_pixels_counts_unpremultiplied_colors() {
    let facts = facts_of(&[(0, "balloons0.png", translucent())]);
    assert_eq!(facts.faces[&0].dominant_color, Some((100, 50, 200)));
}

#[test]
fn fully_transparent_face_has_no_color() {
    let facts = facts_of(&[
        (0, "balloons0.png", mixed()),
        (5, "balloons5.png", [CLEAR; 8]),
    ]);
    assert_eq!(
        facts.faces.get(&5),
        Some(&FaceFact {
            extent: (4, 2),
            dominant_color: None,
        })
    );
}

#[test]
fn image_count_is_the_number_of_faces_with_a_plan() {
    let (mut faces, world, atlas) = build(&[
        (0, "balloons0.png", mixed()),
        (2, "balloons2.png", tie()),
        (5, "balloons5.png", [CLEAR; 8]),
    ]);
    // 表示の World に無い面は計画が作れない。
    faces.push(face(9, "balloons9.png"));
    let facts = collect_face_facts(&world, &atlas, &faces);
    assert_eq!(
        facts.faces.keys().copied().collect::<Vec<_>>(),
        vec![0, 2, 5]
    );
    assert_eq!(facts.image_count, 3);
}

#[test]
fn pixels_without_any_visible_one_have_no_color() {
    assert_eq!(
        dominant_color([[CLEAR; 3].concat().as_slice()].into_iter()).0,
        None
    );
    assert_eq!(
        dominant_color([[CLEAR, opaque(A)].concat().as_slice()].into_iter()),
        (Some(A), false)
    );
    assert_eq!(
        dominant_color([translucent().concat().as_slice()].into_iter()),
        (Some((100, 50, 200)), true)
    );
}

#[test]
fn emo2_balloon_facts_cover_exactly_the_displayed_faces() {
    let root = crate::sample_test_support::emo2_balloon_root();
    let decoder = WicDecoderArm::new().expect("WIC のデコーダ");
    for scope in [0, 1] {
        let faces = resolve_balloon_faces(&root, scope).expect("emo2 のバルーンの面");
        let (world, atlas) = build_balloon_target_from_faces_with_limits(
            &root,
            &decoder,
            &faces,
            load_balloon_declarations(&root),
            ComposeMode::default(),
            AnimationLimits::default(),
        )
        .expect("emo2 のバルーンを組める");
        let facts = collect_face_facts(&world, &atlas, &faces);

        let fact_ids: BTreeSet<u32> = facts.faces.keys().copied().collect();
        let resolved: BTreeSet<u32> = faces.iter().map(|f| f.surface_id).collect();
        let displayed: BTreeSet<u32> = world.surface_ids().collect();
        assert_eq!(fact_ids, resolved, "scope {scope}");
        assert_eq!(fact_ids, displayed, "scope {scope}");
        assert_eq!(facts.image_count as usize, fact_ids.len(), "scope {scope}");
        assert!(
            facts.faces.values().all(|f| f.dominant_color.is_some()),
            "scope {scope}: {facts:?}"
        );
    }
}
