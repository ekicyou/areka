//! 読み込みの入口がシェルのフォルダの alias.txt を読んで別名の表へ混ぜる檻。

use std::path::{Path, PathBuf};

use areka_emo_compose::SurfaceKeys;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::super::load_shell_target;
use super::super::test_support::{CapturedEvent, SHELL_TARGET, decoder_with};

/// alias.txt にだけ本体の別名を持つシェルを入口から読むと、写しの表に本体の別名が載る。
#[test]
fn entry_reads_body_alias_from_alias_txt() {
    let dir = TempPath::new("shell-target-alias-file-only");
    std::fs::write(
        dir.child("surfaces.txt"),
        "charset,UTF-8\nsurface0\n{\nelement0,overlay,base.png,0,0\n}\n",
    )
    .expect("surfaces.txt 作成");
    std::fs::write(
        dir.child("alias.txt"),
        "sakura.surface.alias\n{\n9,[0]\n}\n",
    )
    .expect("alias.txt 作成");
    let dec = decoder_with(dir.path(), &["base.png"]);

    let target = load_shell_target(dir.path(), &dec).expect("読み込み");

    let keys = target.build_world().alias_snapshot();
    assert_eq!(keys.character_alias(0, "9"), Some(&[0][..]));
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("alias-file")
        .join(name)
}

fn load_keys(dir: &Path) -> (SurfaceKeys, Vec<CapturedEvent>) {
    let dec = decoder_with(dir, &["base.png"]);
    let (target, events) = capture(|| load_shell_target(dir, &dec).expect("読み込み"));
    (target.build_world().alias_snapshot(), events)
}

/// 宛先が読み込みの権威で、どこかの欄に `alias.txt` を含む記録。
fn alias_txt_records(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.target == SHELL_TARGET)
        .filter(|e| e.fields_map().values().any(|v| v.contains("alias.txt")))
        .collect()
}

/// Shift_JIS の alias.txt だけが持つ別名で、本体 `9`→7・相方 `13`→11・日本語の鍵が引ける。
#[test]
fn alias_only_shell_resolves_both_characters() {
    let (keys, events) = load_keys(&fixture("alias-only"));

    assert_eq!(keys.character_alias(0, "9"), Some(&[7][..]));
    assert_eq!(keys.character_alias(1, "13"), Some(&[11][..]));
    assert_eq!(keys.character_alias(0, "笑顔"), Some(&[7][..]));
    let records = alias_txt_records(&events);
    assert!(records.is_empty(), "{records:?}");
}

/// 両方にある同じ鍵は surfaces.txt が勝ち、片方だけの鍵はどちらも効く。`charset,UTF-8` の鍵も読める。
#[test]
fn both_files_merge_per_key_with_surfaces_txt_winning() {
    let (keys, _) = load_keys(&fixture("both"));

    assert_eq!(keys.character_alias(0, "9"), Some(&[7][..]));
    assert_eq!(keys.character_alias(0, "共通"), Some(&[0][..]));
    assert_eq!(keys.character_alias(0, "片方"), Some(&[8][..]));
    assert_eq!(keys.character_alias(1, "13"), Some(&[11][..]));
}

/// alias.txt の無いシェルは alias.txt の記録を出さず、ゴーストの側の alias.txt も読まない。
#[test]
fn ghost_level_alias_txt_is_not_read() {
    let (keys, events) = load_keys(&fixture("ghost-level").join("shell").join("master"));

    assert_eq!(keys.character_alias(0, "9"), None);
    let records = alias_txt_records(&events);
    assert!(records.is_empty(), "{records:?}");
}

/// 別のシェルを読み直すと、そのシェルの alias.txt の別名だけになる。
#[test]
fn reloading_another_shell_takes_its_own_alias_txt() {
    let (first, _) = load_keys(&fixture("alias-only"));
    let (second, _) = load_keys(&fixture("both"));

    assert_eq!(first.character_alias(0, "笑顔"), Some(&[7][..]));
    assert_eq!(second.character_alias(0, "笑顔"), None);
    assert_eq!(second.character_alias(0, "片方"), Some(&[8][..]));
}

/// alias.txt が開けない（フォルダ）ときは path を載せた warn を 1 行出し、surfaces.txt の別名で読み終える。
#[test]
fn unreadable_alias_txt_warns_once_and_keeps_surfaces_aliases() {
    let dir = TempPath::new("shell-target-alias-file-unreadable");
    std::fs::copy(
        fixture("both").join("surfaces.txt"),
        dir.child("surfaces.txt"),
    )
    .expect("surfaces.txt 写し");
    std::fs::create_dir(dir.child("alias.txt")).expect("alias.txt のフォルダ作成");

    let (keys, events) = load_keys(dir.path());

    let records = alias_txt_records(&events);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].level, tracing::Level::WARN);
    assert_eq!(
        records[0].field("path"),
        Some(dir.child("alias.txt").display().to_string().as_str())
    );
    assert_eq!(keys.character_alias(0, "9"), Some(&[7][..]));
    assert_eq!(keys.character_alias(0, "片方"), None);
}
