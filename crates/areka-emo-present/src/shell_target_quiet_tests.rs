//! 記録を出さない入口 [`load_shell_target_quiet`] の檻。
//!
//! 見ているのは 3 つ——⑴ 読み込みの記録を出す検体（重複・入れ子・箱・相手の無いコマ・`.pna`・
//! 画像だけ・descript が読めない）で、出す入口はその記録を出し、出さない入口は読み込みの記録
//! （宛先 `shell_target`・`self_alpha`・`asset_space`）を 0 行にする ⑵ 戻りの [`ShellTarget`] が両入口で等しい
//! ⑶ 読み込みを `Err` で終える 3 つの失敗は、出さない入口でも `error!` を 1 行だけ出す。
//!
//! 出す入口の記録の中身（文言・欄・数）は `shell_target_load_tests.rs`・
//! `shell_target_nesting_tests.rs`・`shell_target_boxes_tests.rs` ほかが持つ。

use super::*;

use areka_emo_atlas::{ElementId, MemoryDecoder};
use temp_path_kit::TempPath;

use super::test_support::{
    BOXES_FIXTURE_IMAGES, CapturedEvent, NESTING_FIXTURE_IMAGES, boxes_fixture_dir, decoder_with,
    nesting_fixture_dir, write_descript, write_records_fixture,
};
use crate::balloon::test_support::count_message;
use log_capture_kit::capture;

/// 読み込みの記録の宛先（シェルの権威と、透過の宣言と素材の色空間の宣言の記録）。
const LOAD_TARGETS: [&str; 3] = [
    "areka_emo_present::shell_target",
    "areka_emo_present::self_alpha",
    "areka_emo_present::asset_space",
];

/// 読み込みの記録だけを集める（面の表の構築・焼く段の既存の記録は数えない）。
fn load_records(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| LOAD_TARGETS.contains(&e.target.as_str()))
        .collect()
}

/// 戻り値の比べられる写し（索引表は `HashMap` を持ち `Debug` の順が定まらないので鍵の並びで写す）。
pub(super) fn fingerprint(target: &ShellTarget) -> String {
    let keys: Vec<&areka_emo_atlas::AtlasKey> = (0..target.atlas.len() as u32)
        .map(|i| target.atlas.key(ElementId(i)))
        .collect();
    let bake_errors: Vec<String> = target.bake_errors.iter().map(|e| e.to_string()).collect();
    format!(
        "{:?}|{:?}|{keys:?}|{bake_errors:?}|{:?}|{:?}|{:?}|{:?}|{}|{:?}|{}|{:?}|{:?}|{:?}|{}|{:?}|{:?}",
        target.shell,
        target.images,
        target.base_images,
        target.dangling,
        target.boxes,
        target.box_report,
        target.box_surfaces,
        target.nest_report,
        target.ignored_pna,
        target.cursor_braces,
        target.tooltip_braces,
        target.use_self_alpha,
        target.world.is_some(),
        target.keyframes,
        target.keyframe_issues,
    )
}

/// 両入口で 1 回ずつ読み、戻り値が等しいこと・出す入口に `needles` のどの文言の記録も在ること・
/// 出さない入口の読み込みの記録が 0 行であることを確かめる。
fn assert_quiet_matches_emit(dir: &Path, dec: &MemoryDecoder, needles: &[&str]) {
    let (emit, emit_events) = capture(|| load_shell_target(dir, dec).expect("出す入口で読める"));
    let (quiet, quiet_events) =
        capture(|| load_shell_target_quiet(dir, dec).expect("出さない入口で読める"));

    let emitted = load_records(&emit_events);
    for needle in needles {
        assert!(
            emitted.iter().any(|e| e.message().contains(needle)),
            "出す入口に `{needle}` の記録が無い（検体が事象を起こしていない）: {emit_events:?}"
        );
    }
    let quiet_records = load_records(&quiet_events);
    assert!(
        quiet_records.is_empty(),
        "出さない入口が読み込みの記録を出した: {quiet_records:?}"
    );
    assert_eq!(
        fingerprint(&quiet),
        fingerprint(&emit),
        "戻り値が両入口で違う"
    );
}

/// 重複・桁溢れ・使わなかった画像・相手の無いコマ・焼く段で落ちた絵を同居させた検体。
#[test]
fn records_fixture_is_silent_and_equal() {
    let dir = TempPath::new("shell-quiet-records");
    let dec = write_records_fixture(dir.path());

    assert_quiet_matches_emit(dir.path(), &dec, &["同じ番号", "コマの相手", "脱落"]);
}

/// 入れ子の検体（無い番号・循環）。
#[test]
fn nesting_fixture_is_silent_and_equal() {
    let dir = nesting_fixture_dir();
    let dec = decoder_with(&dir, &NESTING_FIXTURE_IMAGES);
    assert_quiet_matches_emit(&dir, &dec, &["element定義が指したサーフェスが無い"]);
}

/// 箱の検体（箱の数の `info!`）と、誤りのある箱（各件の `warn!`）。
#[test]
fn box_fixtures_are_silent_and_equal() {
    let dir = boxes_fixture_dir();
    let dec = decoder_with(&dir, &BOXES_FIXTURE_IMAGES);
    assert_quiet_matches_emit(&dir, &dec, &["箱を読んだ"]);

    let bad = TempPath::new("shell-quiet-bad-box");
    std::fs::write(
        bad.child("surfaces.txt"),
        concat!(
            "charset,UTF-8\n",
            "balloon.nosize\n{\nfont.height,12\n}\n",
            "surface0\n{\nelement0,overlay,base.png,0,0\n}\n",
        ),
    )
    .expect("記述ファイル作成");
    write_descript(bad.path());
    let dec = decoder_with(bad.path(), &["base.png"]);
    assert_quiet_matches_emit(bad.path(), &dec, &["size の無い"]);
}

/// `.pna` が添えてある絵（数つきの `warn!`）と、透過の宣言の `info!`（宛先 `self_alpha`）。
#[test]
fn pna_fixture_is_silent_and_equal() {
    let dir = TempPath::new("shell-quiet-pna");
    std::fs::write(
        dir.child("surfaces.txt"),
        "charset,UTF-8\nsurface0\n{\nelement0,overlay,base.png,0,0\n}\n",
    )
    .expect("記述ファイル作成");
    write_descript(dir.path());
    let mut dec = decoder_with(dir.path(), &["base.png"]);
    dec.insert_pna(dir.child("base.png"));
    assert_quiet_matches_emit(dir.path(), &dec, &[".pna", "透過"]);
}

/// `surfaces.txt` が無く画像だけで組むシェル、と descript.txt が読めないシェル。
#[test]
fn image_only_and_no_descript_are_silent_and_equal() {
    let dir = TempPath::new("shell-quiet-image-only");
    std::fs::File::create(dir.child("surface0.png")).expect("プレースホルダ作成");
    let dec = decoder_with(dir.path(), &["surface0.png"]);
    assert_quiet_matches_emit(dir.path(), &dec, &["画像だけで", "descript.txt が読めない"]);
}

/// 素材の色空間の知らない値の `warn!`（宛先 `asset_space`）。
#[test]
fn unknown_asset_space_is_silent_and_equal() {
    let dir = TempPath::new("shell-quiet-unknown-asset-space");
    std::fs::write(
        dir.child("surfaces.txt"),
        "charset,UTF-8\nsurface0\n{\nelement0,overlay,base.png,0,0\n}\n",
    )
    .expect("記述ファイル作成");
    std::fs::write(
        dir.child("descript.txt"),
        "charset,UTF-8\nareka.colorspace,scrgb\n",
    )
    .expect("descript.txt 作成");
    let dec = decoder_with(dir.path(), &["base.png"]);
    assert_quiet_matches_emit(dir.path(), &dec, &["素材の色空間"]);
}

/// サーフェスと同じ名前の画像が両方在るシェル（サーフェスを先に読んだ `debug!` と、切り抜きの `warn!`）。
#[test]
fn surface_over_image_is_silent_and_equal() {
    let dir = TempPath::new("shell-quiet-surface-over-image");
    std::fs::write(
        dir.child("surfaces.txt"),
        concat!(
            "charset,UTF-8\n",
            "surface0\n{\nelement0,overlay,200,0,0,--clipping,0,0,1,1\n}\n",
            "surface200\n{\nelement0,overlay,base.png,0,0\n}\n",
        ),
    )
    .expect("記述ファイル作成");
    write_descript(dir.path());
    std::fs::File::create(dir.child("200.png")).expect("画像の置き場所を作れる");
    let dec = decoder_with(dir.path(), &["base.png", "200.png"]);
    assert_quiet_matches_emit(
        dir.path(),
        &dec,
        &["サーフェスとして読んだ", "切り抜かずに置く"],
    );
}

/// 出さない入口で読み、`Err` が返ることと、読み込みの記録が `needle` を含む `error!` 1 行だけで
/// あることを確かめる。
fn assert_quiet_failure(dir: &Path, needle: &str) -> ShellLoadError {
    let dec = MemoryDecoder::new();
    let (result, events) = capture(|| load_shell_target_quiet(dir, &dec));
    let records = load_records(&events);
    assert_eq!(records.len(), 1, "失敗の記録だけが 1 行: {records:?}");
    assert_eq!(records[0].level, tracing::Level::ERROR, "{records:?}");
    assert!(records[0].message().contains(needle), "{records:?}");
    result.expect_err("失敗は Err で返る")
}

/// フォルダの一覧に失敗しても、出さない入口は `error!` を 1 行出して `List` を返す。
#[test]
fn quiet_list_failure_still_records_the_error() {
    let root = TempPath::new("shell-quiet-no-dir");
    let dir = root.child("missing");
    let error = assert_quiet_failure(&dir, "一覧に失敗");
    assert!(matches!(error, ShellLoadError::List { .. }), "{error:?}");
}

/// `surfaces.txt` が読めなくても、出さない入口は `error!` を 1 行出して `Read` を返す。
#[test]
fn quiet_read_failure_still_records_the_error() {
    let dir = TempPath::new("shell-quiet-unreadable-surfaces-txt");
    std::fs::create_dir(dir.child("surfaces.txt")).expect("フォルダ作成");
    let error = assert_quiet_failure(dir.path(), "読み取りに失敗");
    assert!(matches!(error, ShellLoadError::Read { .. }), "{error:?}");
}

/// 面が 1 つも無くても、出さない入口は `error!` を 1 行出して `Empty` を返す。
#[test]
fn quiet_empty_failure_still_records_the_error() {
    let dir = TempPath::new("shell-quiet-empty-surfaces-txt");
    std::fs::write(dir.child("surfaces.txt"), "charset,UTF-8\n").expect("記述ファイル作成");
    let error = assert_quiet_failure(dir.path(), "面が 1 つも無い");
    assert!(matches!(error, ShellLoadError::Empty { .. }), "{error:?}");
}

/// 焼く段（`areka_emo_atlas`）の 0 寸の記録の文言。
const ZERO_SIZED: &str = "bake: element の元画像が 0 寸です";
/// 畳み込み（`areka_emo_compose`）の追記の相手の無い面の記録の文言。
const APPEND_NO_TARGET: &str = "surface.append 対象 id が未存在";

/// 出す読み込みは焼く段と畳み込みの記録を 1 行ずつ
/// 出し、出さない読み込みはその文言が 0 行・戻り値は等しい。
#[test]
fn quiet_load_silences_bake_and_fold_records() {
    let dir = TempPath::new("shell-quiet-bake-fold");
    std::fs::write(
        dir.child("surfaces.txt"),
        concat!(
            "charset,UTF-8\n",
            "surface0\n{\nelement0,overlay,base.png,0,0\nelement1,overlay,zero.png,0,0\n}\n",
            "surface.append5\n{\nelement2,overlay,base.png,0,0\n}\n",
        ),
    )
    .expect("記述ファイル作成");
    write_descript(dir.path());
    let mut dec = decoder_with(dir.path(), &["base.png"]);
    dec.insert(dir.child("zero.png"), 0, 0, 0, Vec::new(), true);

    let (emit, emit_events) =
        capture(|| load_shell_target(dir.path(), &dec).expect("出す入口で読める"));
    let (quiet, quiet_events) =
        capture(|| load_shell_target_quiet(dir.path(), &dec).expect("出さない入口で読める"));

    assert_eq!(
        count_message(&emit_events, ZERO_SIZED),
        1,
        "{emit_events:?}"
    );
    assert_eq!(
        count_message(&emit_events, APPEND_NO_TARGET),
        1,
        "{emit_events:?}"
    );
    assert_eq!(
        count_message(&quiet_events, ZERO_SIZED),
        0,
        "{quiet_events:?}"
    );
    assert_eq!(
        count_message(&quiet_events, APPEND_NO_TARGET),
        0,
        "{quiet_events:?}"
    );
    assert_eq!(
        fingerprint(&quiet),
        fingerprint(&emit),
        "戻り値が両入口で違う"
    );
}

/// 読み込みの記録のうち、重さが `level` で文言が `needle` を含む行の数。
fn count_level(events: &[CapturedEvent], level: tracing::Level, needle: &str) -> usize {
    load_records(events)
        .iter()
        .filter(|e| e.level == level && e.message().contains(needle))
        .count()
}

/// 範囲の上限を越える記述子は `error!` 1 行、終わりで閉じていないブレスは `warn!` 1 行を、
/// 出す入口だけが出す。
#[test]
fn shell_issues_are_recorded_by_severity() {
    let dir = TempPath::new("shell-quiet-shell-issues");
    std::fs::write(
        dir.child("surfaces.txt"),
        concat!(
            "charset,UTF-8\n",
            "surface0\n{\nelement0,overlay,base.png,0,0\n}\n",
            "surface1-9000\n{\nelement0,overlay,base.png,0,0\n}\n",
            "surface2\n{\nelement0,overlay,base.png,0,0\n",
        ),
    )
    .expect("記述ファイル作成");
    write_descript(dir.path());
    let dec = decoder_with(dir.path(), &["base.png"]);

    let (_, events) = capture(|| load_shell_target(dir.path(), &dec).expect("読める"));

    assert_eq!(
        count_level(&events, tracing::Level::ERROR, "上限"),
        1,
        "{events:?}"
    );
    assert_eq!(
        count_level(&events, tracing::Level::WARN, "閉じていない"),
        1,
        "{events:?}"
    );
    assert_quiet_matches_emit(dir.path(), &dec, &["上限"]);
}

/// 閉じていないブレスを持つ alias.txt の `warn!` を、出す入口だけが出す。
#[test]
fn broken_alias_file_is_silent_and_equal() {
    let dir = TempPath::new("shell-quiet-broken-alias-file");
    std::fs::write(
        dir.child("surfaces.txt"),
        "charset,UTF-8\nsurface0\n{\nelement0,overlay,base.png,0,0\n}\n",
    )
    .expect("記述ファイル作成");
    std::fs::write(dir.child("alias.txt"), "sakura.surface.alias\n{\n9,[0]\n")
        .expect("alias.txt 作成");
    write_descript(dir.path());
    let dec = decoder_with(dir.path(), &["base.png"]);
    assert_quiet_matches_emit(dir.path(), &dec, &["alias.txt"]);
}
