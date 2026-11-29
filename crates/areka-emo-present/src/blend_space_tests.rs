//! 混ぜる尺度の宣言の読みのテスト。
//!
//! 値の読み（`srgb`・`linear`・大文字と空白・鍵なし・知らない値）と、知らない値の `warn!` の欄と、
//! 記録を出さない読みでは知らない値でも `warn!` を出さないことと、
//! シェルの読み込みで面の表に載ることを固定する。

use std::path::Path;

use areka_emo_atlas::MemoryDecoder;
use areka_emo_compose::BlendSpace;
use log_capture_kit::CapturedEvent;
use temp_path_kit::TempPath;

use super::{BLEND_SPACE_KEY, read_blend_space};
use crate::load_records::LoadRecords;
use crate::shell_target::load_shell_target;

fn read(descript: Option<&str>) -> (BlendSpace, Vec<CapturedEvent>) {
    log_capture_kit::capture(|| {
        read_blend_space(Path::new("shells/master"), descript, LoadRecords::Emit)
    })
}

fn warns(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN && e.message().starts_with("blend_space:"))
        .collect()
}

#[test]
fn known_values_are_read_ignoring_case_and_surrounding_spaces() {
    let table: &[(&str, BlendSpace)] = &[
        ("areka.blendspace,srgb\n", BlendSpace::Srgb),
        ("areka.blendspace,linear\n", BlendSpace::Linear),
        ("areka.blendspace,LINEAR\n", BlendSpace::Linear),
        ("areka.blendspace, Linear \r\n", BlendSpace::Linear),
        ("areka.blendspace,SRGB\n", BlendSpace::Srgb),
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
        assert_eq!(got, BlendSpace::Srgb, "{descript:?}");
        assert!(warns(&events).is_empty(), "{descript:?}: {events:?}");
    }
}

#[test]
fn unknown_value_is_srgb_with_one_warn_naming_key_value_and_dir() {
    let (got, events) = read(Some("areka.blendspace,scrgb\n"));
    assert_eq!(got, BlendSpace::Srgb);
    let warns = warns(&events);
    assert_eq!(warns.len(), 1, "{events:?}");
    assert_eq!(
        warns[0].field_str("key"),
        Some(BLEND_SPACE_KEY),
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
        read_blend_space(
            Path::new("shells/master"),
            Some("areka.blendspace,scrgb\n"),
            LoadRecords::Quiet,
        )
    });
    assert_eq!(got, BlendSpace::Srgb);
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

#[test]
fn shell_load_puts_the_declared_blend_space_on_every_world() {
    let (dir, dec) = shell_with("blend-space-linear", b"areka.blendspace,linear\n");
    let mut target = load_shell_target(dir.path(), &dec).expect("シェルは読める");
    assert_eq!(target.take_world().blend_space(), BlendSpace::Linear);
    assert_eq!(target.take_world().blend_space(), BlendSpace::Linear);
    assert_eq!(target.build_world().blend_space(), BlendSpace::Linear);
}

#[test]
fn shell_load_without_the_key_is_srgb() {
    let (dir, dec) = shell_with("blend-space-none", b"seriko.use_self_alpha,1\n");
    let mut target = load_shell_target(dir.path(), &dec).expect("シェルは読める");
    assert_eq!(target.take_world().blend_space(), BlendSpace::Srgb);
    assert_eq!(target.build_world().blend_space(), BlendSpace::Srgb);
}
