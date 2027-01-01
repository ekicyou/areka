//! 見張りを確かめる所・受け口を開ける所・告知の前に見張りを放す所を、`main.rs` の本文で固定する。

use areka_runtime::source_text_test_support::{code_only, index_of};

/// 注釈と空白を除いた `main.rs`。
fn squeezed() -> String {
    code_only(include_str!("../main.rs"))
        .split_whitespace()
        .collect()
}

#[test]
fn main_checks_the_guard_once_between_the_user_root_and_the_log_file() {
    let code = squeezed();
    let at = [
        "returncli::help::run()",
        "std::process::exit(offline_dump::run(",
        // `engage` の呼び手を本文で数える別の試験が、この行を呼び出しに数えないように割る。
        concat!("readonly::eng", "age("),
        "write_failure::check_user_root()",
        "boot_handoff::enter(&opts,&mutstartup_install)",
        "log_file::start()",
        "returnleave.finish()",
        "thread_roles::install();hold.open_door();",
        "install::startup::resolve_boot(",
        "hold.keep_mcp(",
        "letapp=WinApp::with_exit_policy(",
        "body_register::register_body(",
        "boot_handoff::install(app.world().borrow_mut().world_mut(),hold.door());",
        "=boot_first_ghost(",
        "app.run()",
    ]
    .map(|call| {
        assert_eq!(code.matches(call).count(), 1, "{call} は 1 回");
        index_of(&code, call)
    });
    assert!(at.is_sorted(), "main.rs の並びが違う: {at:?}");
}

/// 告知の画面を閉じるまで見張りを持っていると、その間の次の起動が答えを待たされる。
#[test]
fn main_lets_the_guard_go_right_before_each_boot_alert() {
    let code = squeezed();
    let boot = &code[index_of(&code, "hold.open_door();")..index_of(&code, "app.run()")];
    let raises = ["alert::raise(", "write_failure::stop_boot"];
    let total: usize = raises.map(|raise| boot.matches(raise).count()).iter().sum();

    let after: Vec<&str> = boot.split("hold.let_go()").skip(1).collect();
    let wanted = [
        ";alert::raise(&scene,",
        ").map_err(write_failure::stop_boot)?;",
        ";alert::raise(&alert::AlertScene::StartupWindow{",
        ").map_err(write_failure::stop_boot)?;",
    ];
    assert_eq!(after.len(), wanted.len(), "見張りを放す所の数");
    for (after, wanted) in after.iter().zip(wanted) {
        assert!(after.starts_with(wanted), "{wanted} の直前で放す");
    }
    assert_eq!(total, wanted.len(), "見張りを放さずに出す告知が在る");
}
