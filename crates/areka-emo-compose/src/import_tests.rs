//! `import` の行を束縛のときに絵のコマの列へ解く（`import.rs`）。
//!
//! 絵は `MemoryDecoder` へ登録して本物の焼き（`bake_with_limits`・面の `import` の行も焼く一覧に入る）で
//! 焼く。焼く経路が作れない形（コマの並びが約束と違う・待ちの合計が 0）だけは `AtlasTable::with_frames` で組む。

use std::path::{Path, PathBuf};

use areka_emo_atlas::{
    AlphaParams, Animation as Film, AnimationLimits, AtlasEntry, AtlasKey, LoopCount,
    MemoryDecoder, PackConfig, PictureKind, Size, SurfaceSet, UseSelfAlpha, bake_with_limits,
};
use areka_parsers::shell::{Animation, DrawMethod, Interval, Pattern, Surface};

use super::*;
use crate::plan_test_support::{
    bound_world, elem, insert_film_2x2, shell_of, solid, surface_with_anims,
};
use crate::world::EmoWorld;

const BASE: &str = "shell";

fn path(rel: &str) -> PathBuf {
    Path::new(BASE).join(rel)
}

fn import_row(index: u32, target: &str) -> Pattern {
    Pattern {
        index,
        method: DrawMethod::new("import".to_string()),
        surface_id: 0,
        target: target.to_string(),
        wait: 100,
        x: 3,
        y: 4,
    }
}

fn overlay_row(index: u32, surface_id: i64) -> Pattern {
    Pattern {
        index,
        method: DrawMethod::new("overlay".to_string()),
        surface_id,
        target: surface_id.to_string(),
        wait: 50,
        x: 0,
        y: 0,
    }
}

fn anim(id: u32, patterns: Vec<Pattern>) -> Animation {
    Animation {
        id,
        interval: Interval::Other("always".into()),
        patterns,
    }
}

/// 面 0（`body.png` の element と `anims`）。
fn face(anims: Vec<Animation>) -> Vec<Surface> {
    vec![surface_with_anims(
        0,
        vec![elem(0, "body.png", 0, 0)],
        anims,
    )]
}

fn still(dec: &mut MemoryDecoder, rel: &str) {
    dec.insert(path(rel), 2, 2, 8, solid(2, 2, 9).bgra, true);
}

fn decoder_with_body() -> MemoryDecoder {
    let mut dec = MemoryDecoder::new();
    still(&mut dec, "body.png");
    dec
}

/// `surfaces` を焼いて（焼けない絵は落ちる）束縛した World と表。
fn bind_with(
    surfaces: Vec<Surface>,
    dec: &MemoryDecoder,
    limits: AnimationLimits,
) -> (EmoWorld, AtlasTable) {
    let set = SurfaceSet {
        surfaces: &surfaces,
        base_dir: Path::new(BASE),
        alpha_params: AlphaParams {
            use_self_alpha: UseSelfAlpha::On,
        },
    };
    let table = bake_with_limits(&[set], dec, PackConfig::default(), limits).table;
    let world = bound_world(&shell_of(surfaces), &[], &table);
    (world, table)
}

fn bind(surfaces: Vec<Surface>, dec: &MemoryDecoder) -> (EmoWorld, AtlasTable) {
    bind_with(surfaces, dec, AnimationLimits::default())
}

fn key(surface: u32, animation: u32, position: usize) -> ImportKey {
    ImportKey {
        surface,
        animation,
        position,
    }
}

fn parent_of(atlas: &AtlasTable, rel: &str) -> u32 {
    atlas.resolve(SetId(0), rel).unwrap().0
}

fn issue(key: ImportKey, pattern: u32, path: &str, kind: ImportIssueKind) -> ImportIssue {
    ImportIssue {
        key,
        pattern,
        path: path.to_string(),
        kind,
    }
}

#[test]
fn empty_name_is_skipped_with_a_reason() {
    let (world, _) = bind(
        face(vec![anim(1, vec![overlay_row(0, 5), import_row(1, "")])]),
        &decoder_with_body(),
    );
    let table = world.import_table();
    assert_eq!(table.row(key(0, 1, 1)), Some(ImportUse::Skipped));
    assert_eq!(table.row(key(0, 1, 0)), None, "overlay の行は表に載らない");
    assert_eq!(
        table.issues(),
        [issue(key(0, 1, 1), 1, "", ImportIssueKind::EmptyName)]
    );
    assert!(table.sheets.is_empty());
}

#[test]
fn missing_picture_is_skipped_as_not_baked() {
    let (world, _) = bind(
        face(vec![anim(1, vec![import_row(0, "missing.png")])]),
        &decoder_with_body(),
    );
    let table = world.import_table();
    assert_eq!(table.row(key(0, 1, 0)), Some(ImportUse::Skipped));
    assert_eq!(
        table.issues(),
        [issue(
            key(0, 1, 0),
            0,
            "missing.png",
            ImportIssueKind::NotBaked
        )]
    );
    assert!(table.sheets.is_empty());
}

#[test]
fn animated_picture_takes_every_frame() {
    let mut dec = decoder_with_body();
    insert_film_2x2(&mut dec, path("anim.png"), &[100, 0, 70], Some(2));
    let (world, atlas) = bind(face(vec![anim(1, vec![import_row(0, "anim.png")])]), &dec);
    let parent = parent_of(&atlas, "anim.png");
    let film = atlas.animation(ElementId(parent)).unwrap();
    let table = world.import_table();

    assert_eq!(table.row(key(0, 1, 0)), Some(ImportUse::Sheet(parent)));
    assert_eq!(
        table.sheet(parent),
        Some(&ImportSheet {
            path: "anim.png".to_string(),
            frames: film.frames.iter().map(|f| f.0).collect(),
            delays_ms: vec![100, 0, 70],
            original: (2, 2),
        })
    );
    assert_eq!(table.sheet(parent).unwrap().frames.len(), 3);
    assert!(table.issues().is_empty());
}

/// `with_frames` で組む表: `b.png`（2 コマ目の原寸が違う）・`c.png`（待ちがすべて 0）。
/// 番号は b=0,1・c=2,3。
fn crafted_atlas() -> AtlasTable {
    let key = |rel: &str| AtlasKey {
        set: SetId(0),
        rel_path: rel.to_string(),
        kind: PictureKind::Normal,
    };
    let entry = |w, h| AtlasEntry {
        original: Size { w, h },
        placement: None,
    };
    let film = |frames: [u32; 2], delays: [u32; 2]| Film {
        frames: frames.map(ElementId).to_vec(),
        delays_ms: delays.to_vec(),
        loop_count: LoopCount::Infinite,
    };
    AtlasTable::with_frames(
        vec![key("b.png"), key("b.png"), key("c.png"), key("c.png")],
        vec![entry(2, 2), entry(3, 2), entry(2, 2), entry(2, 2)],
        Vec::new(),
        vec![
            (ElementId(0), film([0, 1], [100, 100])),
            (ElementId(2), film([2, 3], [0, 0])),
        ],
    )
}

#[test]
fn failed_check_draws_the_first_frame_with_a_reason() {
    let surfaces = vec![surface_with_anims(
        0,
        Vec::new(),
        vec![anim(
            1,
            vec![import_row(0, "b.png"), import_row(1, "c.png")],
        )],
    )];
    let atlas = crafted_atlas();
    let world = bound_world(&shell_of(surfaces), &[], &atlas);
    let table = world.import_table();

    assert_eq!(table.row(key(0, 1, 0)), Some(ImportUse::Sheet(0)));
    assert_eq!(table.row(key(0, 1, 1)), Some(ImportUse::Sheet(2)));
    for (parent, rel) in [(0, "b.png"), (2, "c.png")] {
        assert_eq!(
            table.sheet(parent),
            Some(&ImportSheet {
                path: rel.to_string(),
                frames: vec![parent],
                delays_ms: vec![0],
                original: (2, 2),
            })
        );
    }
    assert_eq!(
        table.issues(),
        [
            issue(
                key(0, 1, 0),
                0,
                "b.png",
                ImportIssueKind::FirstFrameOnly(FirstFrameReason::BrokenFrames)
            ),
            issue(
                key(0, 1, 1),
                1,
                "c.png",
                ImportIssueKind::FirstFrameOnly(FirstFrameReason::ZeroTotalDelay)
            ),
        ]
    );
}

#[test]
fn animated_gif_draws_the_first_frame_with_a_reason() {
    let mut dec = decoder_with_body();
    still(&mut dec, "move.gif");
    dec.insert_animated_gif(path("move.gif"));
    let (world, atlas) = bind(face(vec![anim(1, vec![import_row(0, "move.gif")])]), &dec);
    let parent = parent_of(&atlas, "move.gif");
    let table = world.import_table();

    assert_eq!(table.row(key(0, 1, 0)), Some(ImportUse::Sheet(parent)));
    let sheet = table.sheet(parent).unwrap();
    assert_eq!((&sheet.frames, &sheet.delays_ms), (&vec![parent], &vec![0]));
    assert_eq!(
        table.issues(),
        [issue(
            key(0, 1, 0),
            0,
            "move.gif",
            ImportIssueKind::FirstFrameOnly(FirstFrameReason::AnimatedGif)
        )]
    );
}

#[test]
fn single_picture_is_one_quiet_frame() {
    let mut dec = decoder_with_body();
    still(&mut dec, "one.png");
    let (world, atlas) = bind(face(vec![anim(1, vec![import_row(0, "one.png")])]), &dec);
    let parent = parent_of(&atlas, "one.png");
    let table = world.import_table();

    assert_eq!(table.row(key(0, 1, 0)), Some(ImportUse::Sheet(parent)));
    let sheet = table.sheet(parent).unwrap();
    assert_eq!(
        (&sheet.frames, &sheet.delays_ms, sheet.original),
        (&vec![parent], &vec![0], (2, 2))
    );
    assert!(table.issues().is_empty());
}

/// 上限越えで 1 枚へ縮めて焼いた動く絵は 1 枚の絵と同じ（取り込む側は記録しない）。
#[test]
fn shrunk_animated_picture_is_one_quiet_frame() {
    let mut dec = decoder_with_body();
    insert_film_2x2(&mut dec, path("anim.png"), &[100, 100, 100], None);
    let limits = AnimationLimits {
        max_frames: 2,
        ..AnimationLimits::default()
    };
    let (world, atlas) = bind_with(
        face(vec![anim(1, vec![import_row(0, "anim.png")])]),
        &dec,
        limits,
    );
    let parent = parent_of(&atlas, "anim.png");
    assert!(
        atlas.animation(ElementId(parent)).is_none(),
        "1 枚へ縮んでいる"
    );
    let table = world.import_table();

    assert_eq!(table.row(key(0, 1, 0)), Some(ImportUse::Sheet(parent)));
    let sheet = table.sheet(parent).unwrap();
    assert_eq!((&sheet.frames, &sheet.delays_ms), (&vec![parent], &vec![0]));
    assert!(table.issues().is_empty());
}

/// 同じ画像を別の animation・別の面・element定義で使っても列は 1 つ。記録は行ごと。
#[test]
fn same_picture_shares_one_sheet() {
    let mut dec = decoder_with_body();
    insert_film_2x2(&mut dec, path("anim.png"), &[100, 70], None);
    still(&mut dec, "move.gif");
    dec.insert_animated_gif(path("move.gif"));
    let surfaces = vec![
        surface_with_anims(
            3,
            vec![elem(0, "anim.png", 0, 0)],
            vec![anim(
                2,
                vec![import_row(0, "anim.png"), import_row(1, "move.gif")],
            )],
        ),
        surface_with_anims(
            1,
            vec![elem(0, "body.png", 0, 0)],
            vec![
                anim(5, vec![import_row(0, "move.gif")]),
                anim(4, vec![overlay_row(0, 3), import_row(1, "anim.png")]),
            ],
        ),
    ];
    let (world, atlas) = bind(surfaces, &dec);
    let film = parent_of(&atlas, "anim.png");
    let gif = parent_of(&atlas, "move.gif");
    let table = world.import_table();

    assert_eq!(table.row(key(3, 2, 0)), Some(ImportUse::Sheet(film)));
    assert_eq!(table.row(key(1, 4, 1)), Some(ImportUse::Sheet(film)));
    assert_eq!(table.row(key(3, 2, 1)), Some(ImportUse::Sheet(gif)));
    assert_eq!(table.row(key(1, 5, 0)), Some(ImportUse::Sheet(gif)));
    assert_eq!(table.sheets.len(), 2);
    assert_eq!(
        table.sheet(film).unwrap().frames.len(),
        2,
        "element定義の子への分解に依らない"
    );

    let gif_issue = ImportIssueKind::FirstFrameOnly(FirstFrameReason::AnimatedGif);
    assert_eq!(
        table.issues(),
        [
            issue(key(1, 5, 0), 0, "move.gif", gif_issue),
            issue(key(3, 2, 1), 1, "move.gif", gif_issue),
        ],
        "面の番号 → animation の書いた順 → pattern の書いた順"
    );
}

/// バルーンの面（記録を出さない面の表の組み方）でも同じに解く。
#[test]
fn balloon_face_resolves_the_same() {
    let mut dec = decoder_with_body();
    insert_film_2x2(&mut dec, path("anim.png"), &[100, 70], None);
    let surfaces = face(vec![anim(
        1,
        vec![import_row(0, "anim.png"), import_row(1, "")],
    )]);
    let (shell_world, atlas) = bind(surfaces.clone(), &dec);

    let mut balloon = EmoWorld::build_with_images_quiet(&shell_of(surfaces), &Default::default());
    balloon.bind_atlas(&atlas, SetId(0));

    let (a, b) = (shell_world.import_table(), balloon.import_table());
    assert_eq!(
        (&a.rows, &a.sheets, &a.issues),
        (&b.rows, &b.sheets, &b.issues)
    );
    assert_eq!(
        b.row(key(0, 1, 0)),
        Some(ImportUse::Sheet(parent_of(&atlas, "anim.png")))
    );
}

#[test]
fn shell_without_import_has_an_empty_table() {
    let surfaces = face(vec![anim(1, vec![overlay_row(0, 5)])]);
    let before = EmoWorld::build(&shell_of(surfaces.clone()));
    assert!(before.import_table().rows.is_empty());

    let (world, _) = bind(surfaces, &decoder_with_body());
    let table = world.import_table();
    assert!(table.rows.is_empty() && table.sheets.is_empty() && table.issues().is_empty());
}
