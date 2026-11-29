//! 素材の色空間の宣言の読みのテスト。
//!
//! 値の読み（`srgb`・`linear`・大文字と空白・鍵なし・知らない値）と、知らない値の `warn!` の欄と、
//! 記録を出さない読みでは知らない値でも `warn!` を出さないことと、
//! シェルとバルーンの読み込みでどの面の表にも読んだ素材の色空間と受けた合成の色空間が載ることを固定する。

use std::path::Path;

use areka_emo_atlas::MemoryDecoder;
use areka_emo_compose::{AssetColorSpace, ComposeMode};
use log_capture_kit::CapturedEvent;
use temp_path_kit::TempPath;

use super::{ASSET_SPACE_KEY, read_asset_space};
use crate::balloon::{
    build_balloon_target, build_balloon_target_from_faces_quiet, load_balloon_declarations,
    load_balloon_declarations_quiet, resolve_balloon_faces,
};
use crate::load_records::LoadRecords;
use crate::shell_target::{load_shell_target, load_shell_target_quiet};

fn read(descript: Option<&str>) -> (AssetColorSpace, Vec<CapturedEvent>) {
    log_capture_kit::capture(|| {
        read_asset_space(Path::new("shells/master"), descript, LoadRecords::Emit)
    })
}

fn warns(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN && e.message().starts_with("asset_space:"))
        .collect()
}

#[test]
fn known_values_are_read_ignoring_case_and_surrounding_spaces() {
    let table: &[(&str, AssetColorSpace)] = &[
        ("areka.colorspace,srgb\n", AssetColorSpace::Srgb),
        ("areka.colorspace,linear\n", AssetColorSpace::Linear),
        ("areka.colorspace,LINEAR\n", AssetColorSpace::Linear),
        ("areka.colorspace, Linear \r\n", AssetColorSpace::Linear),
        ("areka.colorspace,SRGB\n", AssetColorSpace::Srgb),
    ];
    for &(text, expected) in table {
        let (got, events) = read(Some(text));
        assert_eq!(got, expected, "{text:?}");
        assert!(warns(&events).is_empty(), "{text:?}: {events:?}");
    }
}

#[test]
fn missing_key_is_srgb_without_warn() {
    for descript in [None, Some("charset,UTF-8\nseriko.use_self_alpha,1\n")] {
        let (got, events) = read(descript);
        assert_eq!(got, AssetColorSpace::Srgb, "{descript:?}");
        assert!(warns(&events).is_empty(), "{descript:?}: {events:?}");
    }
}

#[test]
fn unknown_value_is_srgb_with_one_warn_naming_key_value_and_dir() {
    let (got, events) = read(Some("areka.colorspace,scrgb\n"));
    assert_eq!(got, AssetColorSpace::Srgb);
    let warns = warns(&events);
    assert_eq!(warns.len(), 1, "{events:?}");
    assert_eq!(
        warns[0].field_str("key"),
        Some(ASSET_SPACE_KEY),
        "{:?}",
        warns[0]
    );
    assert_eq!(warns[0].field_str("value"), Some("scrgb"), "{:?}", warns[0]);
    assert_eq!(
        warns[0].field("dir"),
        Some("shells/master"),
        "{:?}",
        warns[0]
    );
}

#[test]
fn unknown_value_in_quiet_read_is_srgb_without_warn() {
    let (got, events) = log_capture_kit::capture(|| {
        read_asset_space(
            Path::new("shells/master"),
            Some("areka.colorspace,scrgb\n"),
            LoadRecords::Quiet,
        )
    });
    assert_eq!(got, AssetColorSpace::Srgb);
    assert!(warns(&events).is_empty(), "{events:?}");
}

fn shell_with(label: &str, descript: &[u8]) -> (TempPath, MemoryDecoder) {
    let dir = TempPath::new(label);
    std::fs::write(
        dir.child("surfaces.txt"),
        "charset,UTF-8\nsurface0\n{\nelement0,overlay,base.png,0,0\n}\n",
    )
    .expect("surfaces.txt 作成");
    std::fs::write(dir.child("descript.txt"), descript).expect("descript.txt 作成");
    let mut dec = MemoryDecoder::new();
    dec.insert(dir.child("base.png"), 1, 1, 4, vec![10, 20, 30, 255], true);
    (dir, dec)
}

fn tone(world: &areka_emo_compose::EmoWorld) -> (AssetColorSpace, ComposeMode) {
    (world.asset_space(), world.compose_mode())
}

#[test]
fn shell_load_puts_the_declared_space_and_the_given_mode_on_every_world() {
    let (dir, dec) = shell_with("asset-space-linear", b"areka.colorspace,linear\n");
    for mut target in [
        load_shell_target(dir.path(), &dec).expect("シェルは読める"),
        load_shell_target_quiet(dir.path(), &dec).expect("シェルは読める"),
    ] {
        target.set_compose_mode(ComposeMode::F16);
        let expected = (AssetColorSpace::Linear, ComposeMode::F16);
        assert_eq!(tone(&target.take_world()), expected);
        assert_eq!(tone(&target.take_world()), expected);
        assert_eq!(tone(&target.build_world()), expected);
    }
}

#[test]
fn shell_load_without_the_key_or_a_mode_is_srgb_and_u8() {
    let (dir, dec) = shell_with("asset-space-none", b"seriko.use_self_alpha,1\n");
    let mut target = load_shell_target(dir.path(), &dec).expect("シェルは読める");
    let expected = (AssetColorSpace::Srgb, ComposeMode::U8);
    assert_eq!(tone(&target.take_world()), expected);
    assert_eq!(tone(&target.build_world()), expected);
}

fn balloon_with(label: &str, descript: &[u8]) -> (TempPath, MemoryDecoder) {
    let dir = TempPath::new(label);
    std::fs::write(dir.child("descript.txt"), descript).expect("descript.txt 作成");
    let mut dec = MemoryDecoder::new();
    for name in ["balloons0.png", "balloonk0.png"] {
        std::fs::File::create(dir.child(name)).expect("プレースホルダ作成");
        dec.insert(dir.child(name), 1, 1, 4, vec![10, 20, 30, 255], true);
    }
    (dir, dec)
}

#[test]
fn balloon_load_puts_the_declared_space_and_the_given_mode_on_every_scope() {
    let (dir, dec) = balloon_with(
        "asset-space-balloon-linear",
        b"charset,UTF-8\nareka.colorspace,LINEAR\n",
    );
    let expected = (AssetColorSpace::Linear, ComposeMode::F16);
    for scope in [0, 1] {
        let (world, _) =
            build_balloon_target(dir.path(), &dec, scope, ComposeMode::F16).expect("組める");
        assert_eq!(tone(&world), expected, "scope {scope}");
    }
    let faces = resolve_balloon_faces(dir.path(), 0).expect("面 0 を解決できる");
    let (world, _) = build_balloon_target_from_faces_quiet(
        dir.path(),
        &dec,
        &faces,
        load_balloon_declarations_quiet(dir.path()),
        ComposeMode::F16,
    )
    .expect("組める");
    assert_eq!(tone(&world), expected);
}

#[test]
fn balloon_without_the_key_is_srgb_and_unknown_value_warns_once_naming_the_folder() {
    let (dir, dec) = balloon_with("asset-space-balloon-none", b"charset,UTF-8\n");
    let (world, _) = build_balloon_target(dir.path(), &dec, 0, ComposeMode::U8).expect("組める");
    assert_eq!(tone(&world), (AssetColorSpace::Srgb, ComposeMode::U8));

    let (dir, _) = balloon_with(
        "asset-space-balloon-unknown",
        b"charset,UTF-8\nareka.colorspace,scrgb\n",
    );
    let (decl, events) = log_capture_kit::capture(|| load_balloon_declarations(dir.path()));
    assert_eq!(decl.asset_space, AssetColorSpace::Srgb);
    let warns = warns(&events);
    assert_eq!(warns.len(), 1, "{events:?}");
    assert_eq!(
        warns[0].field("dir"),
        Some(dir.path().display().to_string().as_str()),
        "{:?}",
        warns[0]
    );

    let (quiet, events) = log_capture_kit::capture(|| load_balloon_declarations_quiet(dir.path()));
    assert_eq!(quiet, decl);
    assert!(self::warns(&events).is_empty(), "{events:?}");
}
