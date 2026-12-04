use std::num::NonZeroU32;
use std::path::Path;

use areka_emo_atlas::{
    AlphaParams, AnimatedImage, AnimationFrame, AnimationInfo, AnimationLimits, AtlasTable,
    ElementId, LoopCount, MemoryDecoder, PackConfig, SetId, SurfaceSet, UseSelfAlpha,
    bake_with_limits,
};
use areka_parsers::shell::{ElementClip, parse};

use super::asis_picture;
use crate::import::{ImportKey, ImportUse};
use crate::nesting::{ElementKind, FilmId};
use crate::plan_test_support::{bound_world, solid};
use crate::world::EmoWorld;

const BASE: &str = "shell";
const DELAYS: [u32; 3] = [100, 50, 70];
const CLIP: ElementClip = ElementClip {
    left: 1,
    top: 1,
    right: 3,
    bottom: 3,
};

/// 4×4・3 コマ・2 周の APNG（乗算しない答えも同じコマ）。
fn insert_apng(dec: &mut MemoryDecoder, rel: &str) {
    let path = Path::new(BASE).join(rel);
    let animated = AnimatedImage {
        frames: DELAYS
            .iter()
            .enumerate()
            .map(|(i, &delay_ms)| AnimationFrame {
                image: solid(4, 4, 10 + i as u8),
                delay_ms,
            })
            .collect(),
        loop_count: LoopCount::Finite(NonZeroU32::new(2).unwrap()),
    };
    dec.insert_animated_unmultiplied(&path, Err("not used".into()), Ok(animated.clone()));
    dec.insert_animated(
        &path,
        AnimationInfo {
            width: 4,
            height: 4,
            frame_count: DELAYS.len() as u32,
        },
        Err("not used".into()),
        Ok(animated),
    );
}

fn build(text: &str, dec: &MemoryDecoder, limits: AnimationLimits) -> (EmoWorld, AtlasTable) {
    let shell = parse(text);
    let set = SurfaceSet {
        appends: 0..0,
        surfaces: &shell.surfaces,
        base_dir: Path::new(BASE),
        alpha_params: AlphaParams {
            use_self_alpha: UseSelfAlpha::On,
        },
    };
    let baked = bake_with_limits(&[set], dec, PackConfig::default(), limits);
    assert!(baked.errors.is_empty(), "{:?}", baked.errors);
    let world = bound_world(&shell, &[], &baked.table);
    (world, baked.table)
}

fn apng_world(text: &str) -> (EmoWorld, AtlasTable) {
    let mut dec = MemoryDecoder::new();
    insert_apng(&mut dec, "anim.png");
    build(text, &dec, AnimationLimits::default())
}

fn kinds(world: &EmoWorld) -> Vec<ElementKind> {
    world
        .surface(0)
        .unwrap()
        .elements
        .iter()
        .map(|e| e.kind)
        .collect()
}

fn frames_of(atlas: &AtlasTable, id: ElementId) -> Vec<ElementId> {
    atlas.animation(id).expect("動く絵").frames.clone()
}

#[test]
fn clipped_film_row_becomes_a_child_of_clipped_frames() {
    let (world, atlas) = apng_world(
        "charset,UTF-8\nsurface0\n{\n\
         element0,overlay,anim.png,0,0,--clipping,1,1,3,3\n\
         element1,overlay,anim.png,0,0\n\
         }\n",
    );
    let parent = atlas.resolve(SetId(0), "anim.png").unwrap();
    let view = atlas.clipped(parent, CLIP).expect("切り抜いた絵");
    assert_eq!(
        kinds(&world),
        [
            ElementKind::Film(FilmId(view.0)),
            ElementKind::Film(FilmId(parent.0))
        ]
    );
    assert_ne!(view, parent);

    let clipped = world.film_sheet(FilmId(view.0)).expect("切り抜いた子");
    let views = frames_of(&atlas, view);
    assert_eq!(views.len(), DELAYS.len());
    assert!(views.iter().all(|&f| atlas.is_clipped_view(f)));
    assert_eq!(
        clipped.frames,
        views.iter().map(|f| f.0).collect::<Vec<_>>()
    );
    assert_eq!(clipped.delays_ms, DELAYS);
    assert_eq!(clipped.original, (2, 2));

    let whole = world.film_sheet(FilmId(parent.0)).expect("親の子");
    assert_eq!(
        whole.frames,
        frames_of(&atlas, parent)
            .iter()
            .map(|f| f.0)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        (whole.delays_ms.clone(), whole.laps),
        (clipped.delays_ms.clone(), clipped.laps)
    );
    assert_eq!(whole.original, (4, 4));
}

#[test]
fn import_row_resolves_to_the_parent_film_beside_a_clipped_row() {
    let (world, atlas) = apng_world(
        "charset,UTF-8\nsurface0\n{\n\
         element0,overlay,anim.png,0,0,--clipping,1,1,3,3\n\
         animation0.interval,always\n\
         animation0.pattern0,import,anim.png,0,0,0\n\
         }\n",
    );
    let parent = atlas.resolve(SetId(0), "anim.png").unwrap();
    let table = world.import_table();
    let key = ImportKey {
        surface: 0,
        animation: 0,
        position: 0,
    };
    assert_eq!(table.row(key), Some(ImportUse::Sheet(parent.0)));
    let sheet = table.sheet(parent.0).expect("親のコマの列");
    assert_eq!(
        sheet.frames,
        frames_of(&atlas, parent)
            .iter()
            .map(|f| f.0)
            .collect::<Vec<_>>()
    );
    assert_eq!(sheet.original, (4, 4));
}

#[test]
fn gif_and_shrunk_clipped_rows_bind_the_still_clipped_view() {
    let base = Path::new(BASE);
    let mut dec = MemoryDecoder::new();
    let gif = solid(4, 4, 9);
    dec.insert(base.join("anim.gif"), 4, 4, 16, gif.bgra, true);
    dec.insert_animated_gif(base.join("anim.gif"));
    insert_apng(&mut dec, "shrunk.png");
    let still = solid(4, 4, 10);
    dec.insert(base.join("shrunk.png"), 4, 4, 16, still.bgra, true);
    let limits = AnimationLimits {
        max_frames: 2,
        ..AnimationLimits::default()
    };
    let (world, atlas) = build(
        "charset,UTF-8\nsurface0\n{\n\
         element0,overlay,anim.gif,0,0,--clipping,1,1,3,3\n\
         element1,overlay,shrunk.png,0,0,--clipping,1,1,3,3\n\
         }\n",
        &dec,
        limits,
    );
    assert_eq!(kinds(&world), [ElementKind::Image, ElementKind::Image]);
    let views: Vec<Option<ElementId>> = ["anim.gif", "shrunk.png"]
        .into_iter()
        .map(|rel| {
            let parent = atlas.resolve(SetId(0), rel).unwrap();
            let view = atlas.clipped(parent, CLIP).expect(rel);
            assert!(atlas.animation(view).is_none(), "{rel}");
            Some(view)
        })
        .collect();
    let binding =
        crate::plan_test_support::component_of::<crate::world::AtlasBinding>(world.world(), 0)
            .unwrap();
    assert_eq!(binding.0, views);
    assert_eq!(world.film_sheets().count(), 0);
}

#[test]
fn asis_clipped_film_frames_pair_with_asis_clipped_frames() {
    let (world, atlas) = apng_world(
        "charset,UTF-8\nsurface0\n{\n\
         element0,asis,anim.png,0,0,--clipping,1,1,3,3\n\
         }\n",
    );
    let parent = atlas.resolve(SetId(0), "anim.png").unwrap();
    let asis_parent = atlas.resolve_asis(SetId(0), "anim.png").expect("asis");
    let normal = frames_of(&atlas, atlas.clipped(parent, CLIP).unwrap());
    let asis = frames_of(&atlas, atlas.clipped(asis_parent, CLIP).unwrap());
    assert_eq!(normal.len(), DELAYS.len());
    let paired: Vec<Option<ElementId>> = normal
        .iter()
        .map(|&f| asis_picture(world.world(), f))
        .collect();
    assert_eq!(paired, asis.into_iter().map(Some).collect::<Vec<_>>());
}
