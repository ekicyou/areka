//! 合成で、待ち 0 のコマを飛ばした経過 0 の答え（element定義の動く絵・取り込んだ絵）を固定する。
//!
//! 「赤 0・緑 100・青 100ms」の動く絵は、欄が空（書き出し）でも赤を描かず緑を描く。

use std::path::Path;

use areka_emo_atlas::{AtlasTable, ElementId, MemoryDecoder, SetId};

use crate::nesting::FilmId;
use crate::pattern::{ImportFrame, PatternState};
use crate::plan_test_support::{bake_films_and_bind, insert_film_2x2, insert_stills, ops};
use crate::world::EmoWorld;

const BASE: &str = "shell";
const RGB: &str = "rgb.apng";

fn build(text: &str) -> (EmoWorld, AtlasTable) {
    let mut dec = MemoryDecoder::default();
    insert_stills(&mut dec, Path::new(BASE), [("body.png", 2, 2)]);
    insert_film_2x2(&mut dec, Path::new(BASE).join(RGB), &[0, 100, 100], None);
    bake_films_and_bind(
        &dec,
        Path::new(BASE),
        ["body.png", RGB].into_iter(),
        text,
        &[],
    )
}

fn drawn(world: &EmoWorld, atlas: &AtlasTable, pattern: &PatternState) -> Vec<ElementId> {
    ops(world, atlas, 0, &Default::default(), pattern)
        .iter()
        .map(|op| op.element)
        .collect()
}

fn frames(atlas: &AtlasTable) -> Vec<ElementId> {
    let parent = atlas.resolve(SetId(0), RGB).expect("焼いてある");
    atlas
        .animation(parent)
        .expect("動く絵")
        .frames
        .iter()
        .map(|&f| ElementId(f.0))
        .collect()
}

/// element定義の動く絵は、欄が空なら赤（待ち 0）を飛ばして緑を描く。欄が緑・青ならその絵、
/// どの欄でも赤は描かない（赤の欄は経過 0 の答えを書かない限り現れない）。
#[test]
fn film_element_rest_skips_the_zero_delay_frame() {
    let (world, atlas) =
        build("surface0\n{\nelement0,overlay,body.png,0,0\nelement1,overlay,rgb.apng,0,0\n}\n");
    let [red, green, blue] = frames(&atlas)[..] else {
        panic!("3 コマ");
    };
    let body = atlas.resolve(SetId(0), "body.png").unwrap();
    let film = FilmId(atlas.resolve(SetId(0), RGB).unwrap().0);
    assert_eq!(world.film_sheet(film).map(|s| s.rest), Some(1));

    assert_eq!(
        drawn(&world, &atlas, &PatternState::default()),
        vec![body, green]
    );
    for (picture, want) in [(green, green), (blue, blue)] {
        let mut p = PatternState::default();
        p.set_film(film, picture.0);
        assert_eq!(drawn(&world, &atlas, &p), vec![body, want]);
    }
    assert_ne!(red, green);
}

/// 取り込んだ絵の経過 0 は、冒頭の待ち 0 なら待ちが 0 でない最初のコマ（緑）、冒頭の待ちがあれば何も描かない。
/// 欄が取り込んだ絵のコマなら、そのコマ（青）を位置つきで描く。
#[test]
fn import_rest_skips_the_zero_delay_frame() {
    let always = |wait: u32| {
        format!(
            "surface0\n{{\nelement0,overlay,body.png,0,0\nanimation0.interval,always\n\
             animation0.pattern0,import,rgb.apng,{wait},3,4\n}}\n"
        )
    };
    let (world, atlas) = build(&always(0));
    let [_, green, blue] = frames(&atlas)[..] else {
        panic!("3 コマ");
    };
    let body = atlas.resolve(SetId(0), "body.png").unwrap();
    assert_eq!(
        drawn(&world, &atlas, &PatternState::default()),
        vec![body, green]
    );

    let mut p = PatternState::default();
    p.set_import(
        0,
        ImportFrame {
            picture: blue.0,
            x: 3,
            y: 4,
        },
    );
    assert_eq!(drawn(&world, &atlas, &p), vec![body, blue]);

    let (world, atlas) = build(&always(100));
    assert_eq!(drawn(&world, &atlas, &PatternState::default()), vec![body]);
}
