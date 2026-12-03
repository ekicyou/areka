//! 合成で、取り込んだ絵（pattern定義の `import`）のコマと `always` の経過 0 の取り込んだ絵を描く。
//!
//! 欄の取り込んだ絵のコマは段の位置＋ X,Y に `overlay` で置き、ほかのコマと animation の番号の順に
//! 重ねる。全透明のコマは命令にしない。欄が空の `always` は束縛のときに求めた経過 0 の答えを描く。

use std::path::Path;

use areka_emo_atlas::{AnimationFrame, AtlasTable, ElementId, LoopCount, MemoryDecoder, SetId};

use crate::bind::BindSet;
use crate::method::ComposeMethod;
use crate::pattern::{ImportFrame, PatternState};
use crate::plan_test_support::{
    bake_films_and_bind, frame, insert_film, insert_film_2x2, insert_stills, solid,
};
use crate::world::EmoWorld;

const BASE: &str = "shell";
const STILLS: &[&str] = &["body.png", "a.png", "part.png"];
/// コマ 0 は全面不透明・1 は不透明・2 は全透明。待ちは 0・100・100。
pub(super) const FILM: &str = "film.apng";
/// 2×2 の単色 2 コマ（待ち 100・100）。
pub(super) const RGB: &str = "rgb.apng";

fn film_frames() -> Vec<AnimationFrame> {
    let transparent = areka_emo_atlas::DecodedImage {
        width: 2,
        height: 2,
        stride: 8,
        bgra: vec![0; 16],
        has_alpha: true,
    };
    [solid(2, 2, 10), solid(2, 2, 11), transparent]
        .into_iter()
        .zip([0, 100, 100])
        .map(|(image, delay_ms)| AnimationFrame { image, delay_ms })
        .collect()
}

pub(super) fn build(text: &str) -> (EmoWorld, AtlasTable) {
    let mut dec = MemoryDecoder::default();
    insert_stills(
        &mut dec,
        Path::new(BASE),
        STILLS.iter().map(|&rel| (rel, 2, 2)),
    );
    insert_film(
        &mut dec,
        Path::new(BASE).join(FILM),
        film_frames(),
        LoopCount::Infinite,
    );
    insert_film_2x2(&mut dec, Path::new(BASE).join(RGB), &[100, 100], None);
    let rels = STILLS.iter().copied().chain([FILM, RGB]);
    bake_films_and_bind(&dec, Path::new(BASE), rels, text, &[])
}

/// 動く絵 `rel` の k 枚目のコマの絵の番号。
pub(super) fn picture(atlas: &AtlasTable, rel: &str, k: usize) -> u32 {
    let parent = atlas.resolve(SetId(0), rel).expect("焼いてある");
    atlas.animation(parent).expect("動く絵").frames[k].0
}

/// 命令の絵の名前（静止画はファイル名、動く絵のコマは `<ファイル名>#<コマの番号>`）。
fn name(atlas: &AtlasTable, id: ElementId) -> String {
    if let Some(rel) = STILLS
        .iter()
        .find(|rel| atlas.resolve(SetId(0), rel) == Some(id))
    {
        return rel.to_string();
    }
    [FILM, RGB]
        .iter()
        .find_map(|rel| {
            let parent = atlas.resolve(SetId(0), rel)?;
            let k = atlas
                .animation(parent)?
                .frames
                .iter()
                .position(|&f| f == id)?;
            Some(format!("{rel}#{k}"))
        })
        .expect("命令の絵は既知")
}

/// `top` を合成した命令列（絵の名前, X, Y）。命令の描き方は全部 `overlay` であること。
fn ops(
    world: &EmoWorld,
    atlas: &AtlasTable,
    top: u32,
    pattern: &PatternState,
) -> Vec<(String, i64, i64)> {
    ops_with(world, atlas, top, &BindSet::default(), pattern)
}

pub(super) fn ops_with(
    world: &EmoWorld,
    atlas: &AtlasTable,
    top: u32,
    binds: &BindSet,
    pattern: &PatternState,
) -> Vec<(String, i64, i64)> {
    let ops = crate::plan_test_support::ops(world, atlas, top, binds, pattern);
    ops.iter()
        .map(|op| {
            assert_eq!(op.method, ComposeMethod::Overlay);
            let (x, y) = op.transform.offset();
            (name(atlas, op.element), x, y)
        })
        .collect()
}

pub(super) fn op(name: &str, x: i64, y: i64) -> (String, i64, i64) {
    (name.to_string(), x, y)
}

pub(super) fn at(picture: u32, x: i64, y: i64) -> ImportFrame {
    ImportFrame { picture, x, y }
}

const TARGET5: &str = "surface5\n{\nelement0,overlay,a.png,0,0\n}\n";

/// 一番上の欄の取り込んだ絵のコマは X,Y に重なり、サーフェスを指すコマとも animation の番号の順に
/// 重なる。全透明のコマは命令にしない。
#[test]
fn imported_frames_overlay_at_xy_in_animation_order() {
    let text = format!("surface0\n{{\nelement0,overlay,body.png,0,0\n}}\n{TARGET5}");
    let (world, atlas) = build(&text);
    let mut pattern = PatternState::default();
    pattern.set_import(3, at(picture(&atlas, FILM, 0), 1, 2));
    pattern.set_import(1, at(picture(&atlas, RGB, 1), 5, 6));
    pattern.set(2, frame(5, 7, 8));
    pattern.set_import(4, at(picture(&atlas, FILM, 2), 0, 0));

    assert_eq!(
        ops(&world, &atlas, 0, &pattern),
        vec![
            op("body.png", 0, 0),
            op("rgb.apng#1", 5, 6),
            op("a.png", 7, 8),
            op("film.apng#0", 1, 2),
        ]
    );
}

/// 有効な純 `bind` の欄に取り込んだ絵のコマが在れば、コマが着せ替えの手順を置き換える。
#[test]
fn imported_frame_replaces_bind_steps() {
    let text = format!(
        "surface0
{{
element0,overlay,body.png,0,0
animation1.interval,bind
         animation1.pattern0,overlay,5,0,0,0
}}
{TARGET5}"
    );
    let (world, atlas) = build(&text);
    let binds = BindSet::from_ids([1]);
    assert_eq!(
        ops_with(&world, &atlas, 0, &binds, &PatternState::default()),
        vec![op("body.png", 0, 0), op("a.png", 0, 0)]
    );
    let mut pattern = PatternState::default();
    pattern.set_import(1, at(picture(&atlas, RGB, 0), 2, 3));
    assert_eq!(
        ops_with(&world, &atlas, 0, &binds, &pattern),
        vec![op("body.png", 0, 0), op("rgb.apng#0", 2, 3)]
    );
}

/// 部品の段の欄の取り込んだ絵のコマは、部品の位置＋ X,Y に置く。
#[test]
fn part_imported_frame_is_placed_at_part_offset() {
    let text = "surface0\n{\nelement0,overlay,body.png,0,0\nelement1,overlay,20,10,10\n}\n\
                surface20\n{\nelement0,overlay,part.png,0,0\n}\n";
    let (world, atlas) = build(text);
    let mut pattern = PatternState::default();
    pattern.set_part_import(20, 0, at(picture(&atlas, FILM, 0), 1, 1));

    assert_eq!(
        ops(&world, &atlas, 0, &pattern),
        vec![
            op("body.png", 0, 0),
            op("part.png", 10, 10),
            op("film.apng#0", 11, 11),
        ]
    );
}

/// 冒頭の待ちが 0 より大きい `import` の `always` は、欄が空（1 周目の冒頭の待ち）なら何も描かない。
#[test]
fn always_import_with_leading_wait_draws_nothing_at_rest() {
    let text = "surface0\n{\nelement0,overlay,body.png,0,0\nanimation0.interval,always\n\
                animation0.pattern0,import,film.apng,100,3,4\n}\n";
    let (world, atlas) = build(text);
    assert_eq!(
        ops(&world, &atlas, 0, &PatternState::default()),
        vec![op("body.png", 0, 0)]
    );
}

/// 冒頭の待ち 0 で 1 枚目の待ちが 0 なら、経過 0 は 2 枚目。後ろに待ち 0 の pattern定義が続いても、
/// 待ちのある 2 枚目で止まる。
#[test]
fn always_import_without_leading_wait_draws_second_frame_at_rest() {
    let text = format!(
        "surface0\n{{\nelement0,overlay,body.png,0,0\nanimation0.interval,always\n\
         animation0.pattern0,import,film.apng,0,3,4\nanimation0.pattern1,overlay,5,0,0,0\n}}\n{TARGET5}"
    );
    let (world, atlas) = build(&text);
    assert_eq!(
        ops(&world, &atlas, 0, &PatternState::default()),
        vec![op("body.png", 0, 0), op("film.apng#1", 3, 4)]
    );
}

/// 部品の面の `always` の経過 0 が取り込んだ絵なら、見える部品の辺にサーフェスを足さない。
#[test]
fn nest_table_rest_edge_follows_the_import_answer() {
    let text = format!(
        "surface0\n{{\nelement0,overlay,body.png,0,0\nelement1,overlay,20,0,0\n}}\n\
         surface20\n{{\nelement0,overlay,part.png,0,0\nanimation0.interval,always\n\
         animation0.pattern0,import,film.apng,0,0,0\nanimation0.pattern1,overlay,5,0,0,0\n}}\n{TARGET5}"
    );
    let (world, _atlas) = build(&text);
    let table = world.nest_table();
    assert_eq!(table.parts(20).map(|p| p.always_rest.clone()), None);
}
