//! `shell_target` の檻が共有する受け口（検体・COM 初期化・復号器と記録の手伝い）。
//!
//! 檻は `shell_target_*_tests.rs` と `presenter_keycolor_clickthrough_tests.rs` に分かれる。
//! 検体の複製と COM の初期化は**テストバイナリに 1 つ**で足りる。各ファイルが自前で持つと、その数だけ
//! 検体の木が複製される。`presenter` の配下の檻と `balloon` の檻からも引くので、クレート内公開にしている。
//!
//! 一時フォルダは共有窓口 [`temp_path_kit::TempPath`] をその場で呼び、ここには置かない（窓口を迂回する
//! 新設は `crates/log-capture-kit/tests/temp_path_guard_test.rs` が拒む）。ログの捕捉は
//! [`log_capture_kit::capture`] を各檻がそのまま呼ぶ。

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use areka_emo_atlas::MemoryDecoder;
use areka_emo_compose::ComposedSurface;
use sample_ghost_kit::SampleRoot;

use super::EmoWorld;

pub(super) use log_capture_kit::CapturedEvent;

/// COM を初期化して `f` を走らせる（`WicDecoderArm` の前提）。
pub(crate) fn with_com_initialized<F: FnOnce()>(f: F) {
    // SAFETY: 予約の引数は null を渡す決まり。このスレッドの COM を初期化するだけ。
    unsafe {
        // 既に初期化済みでも `RPC_E_CHANGED_MODE` を許容して続行する。
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    f();
    // SAFETY: 上の `CoInitializeEx` と対になる。`f` の中で作った COM の物は `f` を抜けるときに落ちている。
    unsafe {
        CoUninitialize();
    }
}

/// 一時フォルダのシェルに `seriko.use_self_alpha,1` の descript.txt を置く（descript.txt が
/// 読めない `warn!` も出ない）。
pub(super) fn write_descript(dir: &std::path::Path) {
    std::fs::write(
        dir.join("descript.txt"),
        "charset,UTF-8\nseriko.use_self_alpha,1\n",
    )
    .expect("descript.txt 作成");
}

/// 本モジュールが出す記録の宛先（既定の target＝モジュールパス）。
pub(super) const SHELL_TARGET: &str = "areka_emo_present::shell_target";

/// 宛先が権威のもので、水準が `level` の記録。
pub(super) fn from_shell_target(
    events: &[CapturedEvent],
    level: tracing::Level,
) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.target == SHELL_TARGET && e.level == level)
        .collect()
}

/// 不透明 1×1 PBGRA の絵を `names` の名前で入れた復号器（bake が placement を必ず産む＝非退化）。
/// 重複・桁溢れ・使わなかった画像・相手の無いコマ・焼く段で落ちる絵を同居させた検体を `dir` に書き、
/// 復号器を返す。面 0 は `element0` を持つ（画像を使わない）、面 1 は画像を土台に使い相手の居ない
/// コマ（面 777）を持つ。焼けるのは 2 枚だけ——`parts1.png` を入れないので、その 1 枚が焼く段で落ちる。
pub(super) fn write_records_fixture(dir: &Path) -> MemoryDecoder {
    let child = |name: &str| dir.join(name);
    std::fs::write(
        child("surfaces.txt"),
        concat!(
            "charset,UTF-8\n",
            "surface0\n{\nelement0,overlay,base0.png,0,0\n}\n",
            "surface1\n{\nelement1,overlay,parts1.png,0,0\n",
            "animation0.interval,random,4\n",
            "animation0.pattern0,overlay,777,0,0,0\n}\n",
        ),
    )
    .expect("記述ファイル作成");
    write_descript(dir);
    for name in [
        "surface0.png",
        "surface0000.png",
        "surface1.png",
        "surface99999999999.png",
        "base0.png",
        "parts1.png",
    ] {
        std::fs::File::create(child(name)).expect("プレースホルダ作成");
    }
    decoder_with(dir, &["base0.png", "surface1.png"])
}

pub(super) fn decoder_with(dir: &Path, names: &[&str]) -> MemoryDecoder {
    let mut dec = MemoryDecoder::new();
    for name in names {
        dec.insert(dir.join(name), 1, 1, 4, vec![10u8, 20, 30, 255], true);
    }
    dec
}

/// 全画素が同じ色の絵を復号器へ登録する（バルーンの檻も使う）。
pub(crate) fn insert_solid(
    dec: &mut MemoryDecoder,
    dir: &Path,
    name: &str,
    (w, h): (u32, u32),
    color: [u8; 4],
) {
    let bgra: Vec<u8> = color
        .iter()
        .copied()
        .cycle()
        .take((w * h * 4) as usize)
        .collect();
    dec.insert(dir.join(name), w, h, w * 4, bgra, true);
}

/// 面 `id` を画面の外の描き手（WARP）で原寸に描く。合成の失敗はそのまま返し、装置や描画の失敗は panic。
pub(super) fn render(
    world: &EmoWorld,
    atlas: &areka_emo_atlas::AtlasTable,
    id: u32,
    binds: &areka_emo_compose::BindSet,
    pattern: &areka_emo_compose::PatternState,
) -> Result<ComposedSurface, areka_emo_compose::ComposeError> {
    crate::OffscreenRenderer::warp()
        .expect("WARP の描き手")
        .render(world, atlas, id, binds, pattern)
        .map_err(|e| match e {
            crate::PresentError::Compose(e) => e,
            other => panic!("面 {id} を描けない: {other}"),
        })
}

/// 合成結果の 1 画素（premultiplied BGRA）を引く。
pub(super) fn pixel(surface: &ComposedSurface, x: u32, y: u32) -> [u8; 4] {
    let at = (y * surface.stride() + x * 4) as usize;
    surface.bytes()[at..at + 4]
        .try_into()
        .expect("4 バイトの画素")
}

/// 面の表の層 0 の画像パスを引く（層 0 が無ければ `None`）。
pub(super) fn layer0_path(world: &EmoWorld, id: u32) -> Option<String> {
    world
        .surface(id)?
        .elements
        .iter()
        .find(|e| e.layer == 0)
        .map(|e| e.path.as_str().to_string())
}

/// 記録 1 行を「本文|欄=値…」の 1 本の文字列にする（`message` 以外の欄は名前の昇順）。
pub(super) fn describe(e: &CapturedEvent) -> String {
    let mut line = e.message().to_string();
    for (name, value) in e.fields_map() {
        if name != "message" {
            line.push_str(&format!("|{name}={value}"));
        }
    }
    line
}

/// 水準が `warn` 以上（`warn!`／`error!`）の記録を [`describe`] の文字列にする（宛先は問わない）。
pub(super) fn warn_lines(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e.level <= tracing::Level::WARN)
        .map(describe)
        .collect()
}

// ── 他クレートの検体（書き換えずに読む）────────────────────────────────────────

/// 入れ子の検体のフォルダ（`areka-emo-compose/tests/fixtures/surface-nesting/`）。
pub(super) fn nesting_fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("areka-emo-compose")
        .join("tests")
        .join("fixtures")
        .join("surface-nesting")
}

/// 入れ子の検体のフォルダに在る画像（`surfaces.txt`・`descript.txt` 以外の全部）。
pub(super) const NESTING_FIXTURE_IMAGES: [&str; 8] = [
    "body.png",
    "eye.png",
    "eye_closed.png",
    "mouth.png",
    "mouth_open.png",
    "part.png",
    "surface11.png",
    "surface2.png",
];

/// 箱の検体のフォルダ（`areka-emo-text/tests/fixtures/shell-balloon/`）。
pub(super) fn boxes_fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("areka-emo-text")
        .join("tests")
        .join("fixtures")
        .join("shell-balloon")
}

/// 箱の検体の element定義の overlay が指す画像（フォルダには無いので復号器へ入れる）。
pub(super) const BOXES_FIXTURE_IMAGES: [&str; 4] =
    ["body0.png", "body1.png", "body2.png", "body3.png"];

// ── 検体（`sample_ghost_kit::SampleRoot::acquire` 経由のみ）────────────────
//
// `Drop` が展開した複製を消すため、一時値にせずプロセス寿命で保持する。
// `vendors/sample_ghost/<検体名>/` の直パスは 1 か所も綴らない。

/// `emo2` 検体（`areka` の実ゴースト・既存の期待値の出どころ）。
pub(crate) static EMO2: LazyLock<SampleRoot> =
    LazyLock::new(|| SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体"));

/// 里々の標準テンプレート `R_POST_and_KOMAINU` 検体。
static R_POST_AND_KOMAINU: LazyLock<SampleRoot> = LazyLock::new(|| {
    SampleRoot::acquire("R_POST_and_KOMAINU").expect("R_POST_and_KOMAINU は登記済みの検体")
});

/// YAYA の標準テンプレート `konnoyayame` 検体。
static KONNOYAYAME: LazyLock<SampleRoot> =
    LazyLock::new(|| SampleRoot::acquire("konnoyayame").expect("konnoyayame は登記済みの検体"));

/// クローディア `claudia` 検体（element定義の `base` を使う無改変の実ゴースト）。
static CLAUDIA: LazyLock<SampleRoot> =
    LazyLock::new(|| SampleRoot::acquire("claudia").expect("claudia は登記済みの検体"));

/// `emo2` のシェル（`shell/master/`）のフォルダ。
pub(super) fn emo2_shell_dir() -> PathBuf {
    EMO2.folder().join("shell").join("master")
}

/// `R_POST_and_KOMAINU` のシェル（`shell/master/`）のフォルダ。
pub(crate) fn r_post_and_komainu_shell_dir() -> PathBuf {
    R_POST_AND_KOMAINU.folder().join("shell").join("master")
}

/// `konnoyayame` のシェル（`shell/master/`）のフォルダ。
pub(crate) fn konnoyayame_shell_dir() -> PathBuf {
    KONNOYAYAME.folder().join("shell").join("master")
}

/// `claudia` のシェル（`shell/master/`）のフォルダ。
pub(crate) fn claudia_shell_dir() -> PathBuf {
    CLAUDIA.folder().join("shell").join("master")
}

/// 4 つの受け口が実在するシェルのフォルダを指す（`surfaces.txt` が在る）。
///
/// 受け口そのものの較正である——検体の登記名や木の形が変わると、これを使う檻は「読めない」の
/// 一言で赤くなって原因が見えなくなる。ここが先に赤くなれば、原因が受け口側だと分かる。
#[test]
fn every_sample_receptor_points_at_a_real_shell_folder() {
    for (name, dir) in [
        ("emo2", emo2_shell_dir()),
        ("R_POST_and_KOMAINU", r_post_and_komainu_shell_dir()),
        ("konnoyayame", konnoyayame_shell_dir()),
        ("claudia", claudia_shell_dir()),
    ] {
        assert!(
            dir.join("surfaces.txt").is_file(),
            "{name} の受け口が指す先に surfaces.txt が無い: {}",
            dir.display()
        );
    }
}
