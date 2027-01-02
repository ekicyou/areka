//! 引き渡す頼みの組み立ての試験。

use std::path::PathBuf;
use std::time::Duration;

use areka_session::boot_guard::wire::{BootAsk, GhostPoint, RequestId};
use log_capture_kit::{capture, events_named};

use super::{build_ask, unused_names};
use crate::cli::parse::parse;
use crate::cli::{InstallArgs, StartupOptions};
use crate::install::startup::{INITIAL_INSTALL_FILE, StartupInstall};

fn id() -> RequestId {
    RequestId::new(7, Duration::from_secs(1))
}

fn options(args: &[&str]) -> StartupOptions {
    let args: Vec<String> = std::iter::once("areka.exe")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    parse(&args).options
}

fn ask(args: &[&str]) -> BootAsk {
    let opts = options(args);
    let install = StartupInstall::new_with(opts.install.clone(), None);
    build_ask(&opts, install.request(), id())
}

fn name(value: &str) -> Option<GhostPoint> {
    Some(GhostPoint::Name(value.to_owned()))
}

fn path(value: impl Into<PathBuf>) -> Option<GhostPoint> {
    Some(GhostPoint::Path(value.into()))
}

fn from_current(relative: &str) -> PathBuf {
    std::env::current_dir().unwrap().join(relative)
}

#[test]
fn ghost_option_beats_positional_and_only_its_first_value_is_asked() {
    assert_eq!(ask(&["there", "--ghost", "one", "two"]).ghost, name("one"));
    assert_eq!(
        ask(&["--ghost", "one", "--ghost", "two"]).ghost,
        name("one")
    );
    // 値の無い `--ghost` でも、位置の引数のゴーストは使わない。
    assert_eq!(ask(&["there", "--ghost"]).ghost, None);
}

#[test]
fn absolute_ghost_option_is_a_path_and_every_other_value_is_a_name() {
    assert_eq!(
        ask(&["--ghost", r"C:\ghosts\emo"]).ghost,
        path(r"C:\ghosts\emo")
    );
    for value in [
        "emo",
        r"sub\emo",
        "6ba7b810-9dad-11d1-80b4-00c04fd430c8",
        "/emo",
        "random",
    ] {
        // `/` で始まる値は、`=` の形でだけ値として読まれる。
        let written = format!("--ghost={value}");
        assert_eq!(ask(&[&written]).ghost, name(value), "{value}");
    }
}

#[test]
fn positional_ghost_is_a_path_from_the_current_folder() {
    assert_eq!(ask(&["emo"]).ghost, path(from_current("emo")));
    assert_eq!(ask(&[r"C:\ghosts\emo"]).ghost, path(r"C:\ghosts\emo"));
}

/// 1 つ目の UI スレッドがパスをたどらずに済むよう、綴りはこちらで本当の場所へ揃える。
#[test]
fn a_ghost_path_is_asked_in_its_real_spelling() {
    let tmp = temp_path_kit::TempPath::under_target("boot-ask-spelling");
    let real = tmp.child("Emo");
    std::fs::create_dir_all(&real).unwrap();
    let written = tmp.child("EMO").display().to_string();
    let settled = path(areka_session::boot_guard::settle(&real));

    assert_eq!(ask(&[&written]).ghost, settled);
    assert_eq!(ask(&["--ghost", &written]).ghost, settled);
}

#[test]
fn positional_ghost_that_cannot_be_made_absolute_is_kept_and_warned() {
    let (asked, events) = capture(|| ask(&[""]));
    assert_eq!(asked.ghost, path(""));
    assert_eq!(
        events_named(&events, "boot_request_path_not_absolute").len(),
        1
    );
}

#[test]
fn every_archive_is_asked_absolute_in_written_order_with_both_words() {
    let asked = ask(&[
        "--install",
        "b.nar",
        r"C:\nar\a.nar",
        "--option",
        "callghost,deletesource",
    ]);
    assert_eq!(
        asked.archives,
        [from_current("b.nar"), PathBuf::from(r"C:\nar\a.nar")]
    );
    assert!(asked.call_ghost && asked.delete_source);
    assert_eq!(asked.id, id());
    assert_eq!(asked.ghost, None);

    let plain = ask(&["--install", "b.nar"]);
    assert!(!plain.call_ghost && !plain.delete_source);
    for (word, call_ghost, delete_source) in
        [("callghost", true, false), ("deletesource", false, true)]
    {
        let one = ask(&["--install", "b.nar", "--option", word]);
        assert_eq!(
            (one.call_ghost, one.delete_source),
            (call_ghost, delete_source),
            "{word}"
        );
    }
}

#[test]
fn initial_install_beside_the_exe_is_neither_asked_nor_touched() {
    let tmp = temp_path_kit::TempPath::under_target("boot-ask-initial");
    std::fs::create_dir_all(tmp.path()).unwrap();
    let initial = tmp.path().join(INITIAL_INSTALL_FILE);
    std::fs::write(&initial, b"nar").unwrap();
    let install = StartupInstall::new_with(InstallArgs::default(), Some(tmp.path().to_owned()));

    let asked = build_ask(&options(&[]), install.request(), id());

    assert!(asked.archives.is_empty());
    assert_eq!(std::fs::read(&initial).unwrap(), b"nar");
}

#[test]
fn random_and_positional_balloon_are_unused_names_and_not_a_request() {
    let args = ["x", "balloon", "--random", "--ghost", "emo"];
    assert_eq!(
        unused_names(&options(&args)),
        ["positional_balloon", "random"]
    );
    let asked = ask(&["--random"]);
    assert_eq!((asked.ghost, asked.archives.len()), (None, 0));
}

#[test]
fn every_unused_option_is_named_and_used_ones_are_not() {
    let all = options(&[
        "ghost",
        "balloon",
        "--random",
        "--sstp-listen",
        "none",
        "--option",
        "nobootcheck,dontloadmodule",
        "--test-extra-ghost",
        "second",
    ]);
    assert_eq!(
        unused_names(&all),
        [
            "positional_balloon",
            "random",
            "sstp-listen",
            "nobootcheck",
            "dontloadmodule",
            "test-extra-ghost",
        ]
    );
    let used = options(&[
        "--ghost",
        "emo",
        "--install",
        "a.nar",
        "--option",
        "callghost,deletesource,bootunlock,standalone",
    ]);
    assert!(unused_names(&used).is_empty());
    for (args, name) in [
        (&["ghost", "balloon"][..], "positional_balloon"),
        (&["--random"], "random"),
        (&["--sstp-listen"], "sstp-listen"),
        (&["--option", "nobootcheck"], "nobootcheck"),
        (&["--option", "dontloadmodule"], "dontloadmodule"),
        (&["--test-extra-ghost", "second"], "test-extra-ghost"),
    ] {
        assert_eq!(unused_names(&options(args)), [name]);
    }
}
