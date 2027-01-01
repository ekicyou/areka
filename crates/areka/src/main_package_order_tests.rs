//! 判定 → 読み取りだけの旗 → 置き場の確かめ → ログのファイル、の並びを `main.rs` の本文で固定する。

use std::path::Path;

use areka_runtime::source_text_test_support::{code_only, index_of};

use crate::body_rule_tests::readonly_body_tests::{all_sources, files_calling};

#[test]
fn main_judges_then_checks_the_user_root_before_opening_the_log_file() {
    let code = code_only(include_str!("main.rs"));
    let at: Vec<usize> = [
        "package::run()",
        // 綴りを割る（`engage` の呼び手を本文で数える別の試験が、この行を呼び出しに数えないように）。
        concat!("readonly::eng", "age("),
        "write_failure::check_user_root()",
        "log_file::start()",
    ]
    .into_iter()
    .map(|call| {
        assert_eq!(code.matches(call).count(), 1, "{call} の呼び出しは 1 回");
        index_of(&code, call)
    })
    .collect();
    assert!(at.is_sorted(), "main.rs の並びが違う: {at:?}");
}

/// 中継は知らせのファイルも記録のファイルも作らないので、その用意より前に分かれる。
#[test]
fn main_branches_to_the_bridge_before_the_panic_report_and_the_log() {
    let code = code_only(include_str!("main.rs"));
    let request = "cli::bridge::request()";
    assert_eq!(code.matches(request).count(), 1, "見分けるのは 1 回");
    for later in ["panic_report::install()", "log_history::init()"] {
        assert!(index_of(&code, request) < index_of(&code, later), "{later}");
    }
}

/// 守りを読む最初のゴーストより前に、入れ先を守るかを World に据える。
#[test]
fn main_puts_the_install_guard_in_the_world_once_before_the_first_ghost() {
    let code = code_only(include_str!("main.rs"));
    let install = "package::install(";
    assert_eq!(code.matches(install).count(), 1, "据えるのは 1 回");
    assert!(index_of(&code, install) < index_of(&code, "= boot_first_ghost("));
}

/// 据え忘れると項目が黙って選べないままになり、試験が据えると本物のスタートメニューに触れる。
#[test]
fn only_main_puts_the_start_menu_place_in_the_world_once_before_the_first_ghost() {
    let code = code_only(include_str!("main.rs"));
    let install = concat!("start_menu::", "install(");
    assert_eq!(code.matches(install).count(), 1, "据えるのは 1 回");
    assert!(index_of(&code, install) < index_of(&code, "= boot_first_ghost("));

    let files = all_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    let def = concat!("fn ", "install(");
    assert_eq!(
        files_calling(&files, concat!("start_menu::", "install"), def),
        ["main.rs"]
    );
    // `use super::*` で名前だけで呼べる所は、裸の呼び出しも禁じる。
    let bare: Vec<_> = files
        .into_iter()
        .filter(|(rel, _)| rel.starts_with("start_menu"))
        .collect();
    assert_eq!(bare.len(), 2, "start_menu.rs とその試験が走査に見えない");
    assert!(files_calling(&bare, "install(", def).is_empty());
}

/// ゴーストを出さない起動は、通知の許可を確かめる据え付けより前に終わる。
#[test]
fn main_watches_notifications_only_when_it_shows_a_ghost() {
    let code = code_only(include_str!("main.rs"));
    let install = "os_notification::install(";
    assert_eq!(code.matches(install).count(), 1, "据えるのは 1 回");
    for earlier in [
        "return cli::bridge::run(",
        "return cli::help::run()",
        "std::process::exit(offline_dump::run(",
        "settings::load_at_boot(",
    ] {
        assert!(
            index_of(&code, earlier) < index_of(&code, install),
            "{earlier}"
        );
    }
}

/// 実機でだけ `true` になる判定を、定数や別の値に替えたら赤にする。
#[test]
fn production_passes_the_package_judgement_to_the_bridge_initial_install_and_start_menu() {
    let squeezed = |src: &str| code_only(src).split_whitespace().collect::<String>();
    for (code, call) in [
        (
            squeezed(include_str!("main.rs")),
            "cli::listen::bridge_command(package::is_msix(),",
        ),
        (
            squeezed(include_str!("install/startup.rs")),
            "initial_install_dir(areka_session::package::is_msix(),",
        ),
        (
            squeezed(include_str!("menu/mod.rs")),
            "start_menu_frame::register(world,areka_session::package::is_msix())",
        ),
    ] {
        assert_eq!(code.matches(call).count(), 1, "{call} が本番に無い");
    }
}

/// ゴーストを起こす 4 つの道が送った知らせは、ループを回す前に 1 回取り出す。
#[test]
fn main_drains_the_boot_notices_once_after_every_way_of_raising_a_ghost() {
    let code = code_only(include_str!("main.rs"));
    let drain = "drain_layer_notices(";
    assert_eq!(code.matches(drain).count(), 1, "取り出すのは 1 回");
    let drain = index_of(&code, drain);
    for earlier in [
        "= boot_first_ghost(",
        "commit_ghost_windows(",
        "boot_restored(",
        "boot_extras(",
    ] {
        assert!(index_of(&code, earlier) < drain, "{earlier}");
    }
    for later in ["reactor::install(", "app.run()"] {
        assert!(drain < index_of(&code, later), "{later}");
    }
}
