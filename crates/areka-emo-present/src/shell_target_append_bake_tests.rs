//! `surface.append*`ブレスの画像の element定義が焼く一覧に入り、合成まで届くことを確かめる檻。
//!
//! 画像はメモリ上の復号器に登録し、核 [`build_shell_target`] から WARP の合成まで通す。

use super::*;

use std::path::PathBuf;

use areka_emo_atlas::{DecodedImage, MemoryDecoder};
use areka_emo_compose::{BindSet, PatternState};
use areka_parsers::shell::parse;

use super::test_support::{insert_solid, pixel, render};

const BASE: [u8; 4] = [200, 0, 0, 255];
const PART: [u8; 4] = [0, 0, 200, 255];

fn shell_dir() -> PathBuf {
    PathBuf::from(r"C:\areka-test\shell-target-append-bake")
}

fn bake(text: &str) -> ShellTarget {
    let dir = shell_dir();
    let mut dec = MemoryDecoder::new();
    insert_solid(&mut dec, &dir, "base.png", (20, 20), BASE);
    insert_solid(&mut dec, &dir, "part.png", (10, 10), PART);
    let part = DecodedImage {
        width: 10,
        height: 10,
        stride: 40,
        bgra: PART.repeat(100),
        has_alpha: true,
    };
    dec.insert_unmultiplied(dir.join("part.png"), part);
    let no_files: [&str; 0] = [];
    build_shell_target(
        parse(text),
        select_surface_images(&no_files),
        &dir,
        &dec,
        UseSelfAlpha::On,
    )
}

fn draw(target: &ShellTarget, id: u32) -> areka_emo_compose::ComposedSurface {
    render(
        &target.build_world(),
        target.atlas(),
        id,
        &BindSet::default(),
        &PatternState::default(),
    )
    .expect("合成")
}

const BASE_ONLY: &str = "surface0\n{\nelement0,overlay,base.png,0,0\n}\n";

#[test]
fn image_only_in_append_brace_is_baked_and_drawn() {
    let target = bake(&format!(
        "{BASE_ONLY}surface.append0\n{{\nelement1,overlay,part.png,5,5\n}}\n"
    ));

    assert!(
        target.bake_errors().is_empty(),
        "{:?}",
        target.bake_errors()
    );
    assert!(target.atlas().resolve(SetId(0), "part.png").is_some());
    let drawn = draw(&target, 0);
    assert_eq!(pixel(&drawn, 5, 5), PART);
    assert_eq!(pixel(&drawn, 14, 14), PART);
    assert_eq!(pixel(&drawn, 15, 15), BASE);
}

#[test]
fn clipping_row_in_append_brace_is_drawn_clipped() {
    let target = bake(&format!(
        "{BASE_ONLY}surface.append0\n{{\nelement1,overlay,part.png,5,5,--clipping,2,2,6,6\n}}\n"
    ));

    let drawn = draw(&target, 0);
    assert_eq!(pixel(&drawn, 5, 5), PART);
    assert_eq!(pixel(&drawn, 8, 8), PART);
    assert_eq!(pixel(&drawn, 9, 9), BASE);
    assert_eq!(pixel(&drawn, 4, 4), BASE);
}

#[test]
fn image_shared_with_surface_brace_keeps_its_number() {
    let alone = bake(&format!(
        "{BASE_ONLY}surface1\n{{\nelement0,overlay,part.png,0,0\n}}\n"
    ));
    let with_append = bake(&format!(
        "{BASE_ONLY}surface1\n{{\nelement0,overlay,part.png,0,0\n}}\n\
         surface.append0\n{{\nelement1,overlay,part.png,5,5\n}}\n"
    ));

    assert_eq!(with_append.atlas().len(), alone.atlas().len());
    for name in ["base.png", "part.png"] {
        let id = alone.atlas().resolve(SetId(0), name).expect(name);
        assert_eq!(
            with_append.atlas().resolve(SetId(0), name),
            Some(id),
            "{name}"
        );
        assert_eq!(with_append.atlas().key(id), alone.atlas().key(id), "{name}");
    }
}

#[test]
fn nested_surface_row_in_append_brace_is_not_baked() {
    let target = bake(&format!(
        "{BASE_ONLY}surface1\n{{\nelement0,overlay,part.png,0,0\n}}\n\
         surface.append0\n{{\nelement1,overlay,1,5,5\n}}\n"
    ));

    assert!(
        target.bake_errors().is_empty(),
        "{:?}",
        target.bake_errors()
    );
}

#[test]
fn asis_picture_named_only_by_an_append_brace_pattern_is_baked() {
    let plain = format!(
        "{BASE_ONLY}surface1
{{
element0,overlay,part.png,0,0
}}
"
    );
    let alone = bake(&plain);
    let with_pattern = bake(&format!(
        "{plain}surface.append0
{{
         animation6.interval,never
         animation6.pattern0,asis,1,0,0,0
}}
"
    ));

    assert!(
        with_pattern.bake_errors().is_empty(),
        "{:?}",
        with_pattern.bake_errors()
    );
    assert!(alone.atlas().resolve_asis(SetId(0), "part.png").is_none());
    assert!(
        with_pattern
            .atlas()
            .resolve_asis(SetId(0), "part.png")
            .is_some()
    );
    for name in ["base.png", "part.png"] {
        assert_eq!(
            with_pattern.atlas().resolve(SetId(0), name),
            alone.atlas().resolve(SetId(0), name),
            "{name}"
        );
    }
}

#[test]
fn image_named_only_by_an_append_brace_import_is_baked() {
    let target = bake(&format!(
        "{BASE_ONLY}surface.append0
{{
         animation5.interval,never
         animation5.pattern0,import,part.png,0,0,0
}}
"
    ));

    assert!(
        target.bake_errors().is_empty(),
        "{:?}",
        target.bake_errors()
    );
    assert!(target.atlas().resolve(SetId(0), "part.png").is_some());
}

#[test]
fn non_overlapping_clip_record_carries_its_own_brace_heading() {
    let (_, events) = log_capture_kit::capture(|| {
        bake(&format!(
            "{BASE_ONLY}surface5\n{{\nelement1,overlay,part.png,0,0,--clipping,20,20,30,30\n}}\n\
             surface.append5\n{{\nelement2,overlay,part.png,0,0,--clipping,20,20,30,30\n}}\n"
        ))
    });

    let mut got: Vec<(String, String)> = events
        .iter()
        .filter(|e| e.target == "areka_emo_atlas" && e.message().contains("重ならない"))
        .map(|e| {
            (
                e.field_str("heading").unwrap_or_default().to_owned(),
                e.field("element").unwrap_or_default().to_owned(),
            )
        })
        .collect();
    got.sort();
    let want =
        [("surface.append5", "2"), ("surface5", "1")].map(|(h, e)| (h.to_owned(), e.to_owned()));
    assert_eq!(got, want);
}
