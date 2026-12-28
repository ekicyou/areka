//! ゴーストの `areka.compose` が起動・読み込み直し・切り替えの資産づくりでシェルとバルーンのどの世界にも載るテスト。

// bake の WIC デコードに要る COM は、テストのプロセスの寿命の MTA（`crash_report_test_support`）が持つ。
use std::io::Write as _;
use std::path::Path;

use areka_emo_compose::ComposeMode;

use super::*;
use crate::sample_test_support::emo2_balloon_root;
use crate::switch_assets::{SwapBuilt, SwitchBuildRequest, build_swap};

fn declare_compose(ghost_root: &Path, value: &str) {
    let path = areka_parsers::package::shiori_dir(ghost_root).join(DESCRIPT_TXT);
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .expect("検体のゴーストの descript.txt を開ける");
    write!(file, "\r\nareka.compose,{value}\r\n").expect("宣言を足せる");
}

fn boot_modes(ghost_root: &Path) -> (Vec<ComposeMode>, Vec<ComposeMode>) {
    let boot = build_boot_assets(ghost_root, &emo2_balloon_root(), &[0, 1], 96, 96)
        .expect("検体の資産づくりは成功する");
    (
        boot.shells
            .iter()
            .map(|s| s.emo_world.compose_mode())
            .collect(),
        boot.balloons
            .iter()
            .map(|b| b.emo_world.compose_mode())
            .collect(),
    )
}

#[test]
fn boot_carries_the_declared_compose_mode_to_every_shell_and_balloon_world() {
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    declare_compose(rpost.folder(), "f16");

    let (shells, balloons) = boot_modes(rpost.folder());
    assert_eq!(shells, vec![ComposeMode::F16; 2], "シェルの世界");
    assert_eq!(balloons, vec![ComposeMode::F16; 2], "バルーンの世界");
}

#[test]
fn boot_without_a_declaration_stays_u8() {
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");

    let (shells, balloons) = boot_modes(rpost.folder());
    assert_eq!(shells, vec![ComposeMode::U8; 2], "シェルの世界");
    assert_eq!(balloons, vec![ComposeMode::U8; 2], "バルーンの世界");
}

/// 読み込み直しは起動と同じ資産づくりを通るので、その間に足した宣言を読み直す。
#[test]
fn rebuilding_after_the_declaration_changes_reads_it_again() {
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    let (shells, balloons) = boot_modes(rpost.folder());
    assert_eq!((shells[0], balloons[0]), (ComposeMode::U8, ComposeMode::U8));

    declare_compose(rpost.folder(), "f16");
    let (shells, balloons) = boot_modes(rpost.folder());
    assert_eq!(shells, vec![ComposeMode::F16; 2], "シェルの世界");
    assert_eq!(balloons, vec![ComposeMode::F16; 2], "バルーンの世界");
}

/// 起動の値で切り替えた先のシェルとバルーンの世界の合成の色空間。
fn switched_modes(ghost_root: &Path, boot: ComposeMode) -> (Vec<ComposeMode>, Vec<ComposeMode>) {
    let shell = build_swap(&SwitchBuildRequest::Shell {
        ghost_root: ghost_root.to_path_buf(),
        folder: "second".to_string(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: boot,
        scopes: vec![0, 1],
        roots: areka_ghost::BasewareRoots::new(Vec::new()),
    })
    .expect("シェルの切り替えの資産づくりは成功する");
    let SwapBuilt::Shell { assets: shell, .. } = shell else {
        panic!("シェルの依頼にはシェルの結果が返る");
    };
    let balloon = build_swap(&SwitchBuildRequest::Balloon {
        dir: emo2_balloon_root(),
        compose_mode: boot,
        scopes: vec![0, 1],
    })
    .expect("バルーンの切り替えの資産づくりは成功する");
    let SwapBuilt::Balloon {
        assets: balloon, ..
    } = balloon
    else {
        panic!("バルーンの依頼にはバルーンの結果が返る");
    };
    (
        shell
            .shells
            .iter()
            .map(|s| s.emo_world.compose_mode())
            .collect(),
        balloon
            .balloons
            .iter()
            .map(|b| b.emo_world.compose_mode())
            .collect(),
    )
}

/// 切り替えは起動で読んだ値を使い、その後に descript へ足した宣言を読まない（シェルとバルーンで混ざらない）。
#[test]
fn switches_keep_the_boot_compose_mode_even_after_the_descript_changes() {
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    rpost
        .add_shell_copy("master", "second", "second")
        .expect("2 つ目のシェルを写せる");
    let boot = read_ghost_compose_mode(rpost.folder());
    declare_compose(rpost.folder(), "f16");

    let (shells, balloons) = switched_modes(rpost.folder(), boot);
    assert_eq!(boot, ComposeMode::U8);
    assert_eq!(
        shells,
        vec![ComposeMode::U8; 2],
        "切り替えた先のシェルの世界"
    );
    assert_eq!(
        balloons,
        vec![ComposeMode::U8; 2],
        "切り替えた先のバルーンの世界"
    );
}

#[test]
fn switches_carry_a_declared_boot_compose_mode_to_shell_and_balloon() {
    let rpost =
        sample_ghost_kit::SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
    rpost
        .add_shell_copy("master", "second", "second")
        .expect("2 つ目のシェルを写せる");
    declare_compose(rpost.folder(), "f16");
    let boot = read_ghost_compose_mode(rpost.folder());

    let (shells, balloons) = switched_modes(rpost.folder(), boot);
    assert_eq!(boot, ComposeMode::F16);
    assert_eq!(
        shells,
        vec![ComposeMode::F16; 2],
        "切り替えた先のシェルの世界"
    );
    assert_eq!(
        balloons,
        vec![ComposeMode::F16; 2],
        "切り替えた先のバルーンの世界"
    );
}
