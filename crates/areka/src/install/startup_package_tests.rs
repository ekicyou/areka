//! 起動の前に入れるパッケージの、書庫を消す決まりと警告と、起こすゴーストのテスト。

use std::path::PathBuf;

use log_capture_kit::{CapturedEvent, events_named, position_of};
use temp_path_kit::TempPath;

use super::flow_tests::{args, boot as boot_through, call_after_boot, root_with, route};
use super::tests::{QUIET, run_once};
use super::*;
use crate::file_tree_test_support::hold;
use crate::install::ends::tests as ends;
use crate::install::judge::FailureWord;
use crate::install::package::package_test_support::{
    one, package_nar, with_balloon, with_ghost, with_shell,
};
use crate::install::procedure::procedure_test_support::{ghost_nar, with_terms, write_nar};
use areka_interface::seat_current::GhostRoute;
use areka_session::boot_config::BootResolved;
use areka_session::ghost_seats_test_support::seat_for_test;
use areka_session::ghost_session::GhostSession;
use areka_session::reload::test_support::boot_context;

const DELETED: &str = "この書庫は消しました。もう一度入れるには、書庫を用意し直してください。";
const DELETE_FAILED: &str = "この書庫を消せませんでした。次の起動でもう一度入ります。";
const DIALOG: &str = "install_warning_dialog";

fn all() -> ArchiveEnd {
    ArchiveEnd::Package(ends::package(
        vec![ends::installed("a", vec![ends::item("ghost", "a")])],
        &[],
        &["docs"],
    ))
}

fn partial() -> ArchiveEnd {
    ArchiveEnd::Package(ends::package(
        vec![
            ends::installed("a", vec![ends::item("ghost", "a")]),
            ends::missed_for("b", ends::failed(FailureWord::FileIo)),
        ],
        &[],
        &[],
    ))
}

fn none() -> ArchiveEnd {
    ArchiveEnd::Package(ends::package(
        vec![ends::missed_for("b", ends::refused("さくら"))],
        &[],
        &[],
    ))
}

#[test]
fn deleted_sources_depend_on_origin_and_how_much_was_installed() {
    let archives = [PathBuf::from(r"C:\a.nar")];
    for (origin, end, deleted) in [
        (InstallOrigin::InitialInstall, all(), true),
        (InstallOrigin::InitialInstall, partial(), true),
        (InstallOrigin::InitialInstall, none(), false),
        (InstallOrigin::StartupArgs, all(), true),
        (InstallOrigin::StartupArgs, partial(), false),
        (InstallOrigin::StartupArgs, none(), false),
    ] {
        let got = sources_to_delete(origin, &archives, std::slice::from_ref(&end));
        assert_eq!(!got.is_empty(), deleted, "{origin:?} {end:?}");
    }
}

#[test]
fn same_package_given_twice_is_deleted_when_either_run_installed_everything() {
    let archives = [r"C:\A.nar", r"c:\a.NAR"].map(PathBuf::from);
    let origin = InstallOrigin::StartupArgs;
    for ends in [[partial(), all()], [all(), partial()]] {
        assert_eq!(sources_to_delete(origin, &archives, &ends), archives[..1]);
    }
    assert!(sources_to_delete(origin, &archives, &[partial(), partial()]).is_empty());
}

/// ゴースト `first` は入り、`accept` 付きのシェルは断られるパッケージ。
fn partial_nar(dir: &TempPath, file: &str) -> PathBuf {
    let nar = with_ghost(package_nar(&[]), "a", "first");
    write_nar(dir, file, with_shell(nar, "b", "さくら"))
}

fn boot(root: &TempPath, archives: Vec<PathBuf>, exe: Option<&TempPath>) -> Vec<CapturedEvent> {
    let args = InstallArgs {
        archives,
        call_ghost: false,
        delete_source: true,
    };
    run_once(root, args, exe, &BootRequest::default(), QUIET).1
}

fn body(events: &[CapturedEvent]) -> &str {
    one(events, DIALOG).field_str("body").expect("本文")
}

#[test]
fn partial_initial_install_is_deleted_then_warned_once() {
    let root = TempPath::under_target("startup-package-root");
    let exe = TempPath::under_target("startup-package-exe");
    let initial = partial_nar(&exe, INITIAL_INSTALL_FILE);
    let events = boot(&root, Vec::new(), Some(&exe));
    assert!(root.path().join("ghost/first").is_dir());
    assert!(!initial.exists(), "一部だけでも消える");
    let body = body(&events);
    assert!(body.contains("入らなかった物: きがえ（b）"), "{body}");
    assert!(body.ends_with(DELETED), "{body}");
    one(&events, "startup_source_deleted");
    assert!(
        position_of(&events, "startup_source_deleted") < position_of(&events, DIALOG),
        "消してから画面を出す"
    );

    let again = boot(&root, Vec::new(), Some(&exe));
    assert!(again.iter().all(|e| e.field_str("event") != Some(DIALOG)));
}

#[test]
fn initial_install_that_cannot_be_deleted_says_so() {
    let root = TempPath::under_target("startup-package-root");
    let exe = TempPath::under_target("startup-package-exe");
    let initial = partial_nar(&exe, INITIAL_INSTALL_FILE);
    let _held = hold(&initial);
    let events = boot(&root, Vec::new(), Some(&exe));
    assert!(initial.is_file());
    one(&events, "startup_source_delete_failed");
    let body = body(&events);
    assert!(
        body.ends_with(DELETE_FAILED) && !body.contains(DELETED),
        "{body}"
    );
}

#[test]
fn initial_install_with_nothing_installed_stays_without_a_dialog() {
    let root = TempPath::under_target("startup-package-root");
    let exe = TempPath::under_target("startup-package-exe");
    let nar = with_shell(package_nar(&[]), "b", "さくら");
    let initial = write_nar(&exe, INITIAL_INSTALL_FILE, nar);
    let events = boot(&root, Vec::new(), Some(&exe));
    assert!(initial.is_file());
    assert!(events_named(&events, DIALOG).is_empty(), "{events:?}");
    assert!(events_named(&events, "startup_source_deleted").is_empty());
    let done = one(&events, "install_package_done");
    assert_eq!(done.field("missed"), Some(r#"[("b", "refused")]"#));
    one(&events, "install_refused_no_ghost");
    assert_no_event_sent(&events);
}

/// `deletesource` があっても、一部だけの書庫は残り、全部入った書庫だけが消える。結果の行は付かない。
#[test]
fn args_keep_the_partial_package_and_warn_after_deleting_the_full_one() {
    let root = TempPath::under_target("startup-package-root");
    let dir = TempPath::under_target("startup-package-nar");
    let partial = partial_nar(&dir, "partial.nar");
    let full = write_nar(
        &dir,
        "full.nar",
        with_balloon(package_nar(&[]), "a", "round"),
    );
    let events = boot(&root, vec![partial.clone(), full.clone()], None);
    assert!(partial.is_file() && !full.exists());
    let body = body(&events);
    assert!(body.contains("書庫: partial.nar"), "{body}");
    assert!(
        !body.contains(DELETED) && !body.contains(DELETE_FAILED),
        "{body}"
    );
    assert!(
        position_of(&events, "startup_source_deleted") < position_of(&events, DIALOG),
        "依頼の書庫を全部扱って消してから画面を出す"
    );
}

/// 2 本とも一部だけなら、画面は書庫ごとに 1 回ずつ（`initial_install.nar` が先）。
#[test]
fn each_partial_package_is_warned_once() {
    let root = TempPath::under_target("startup-package-root");
    let exe = TempPath::under_target("startup-package-exe");
    partial_nar(&exe, INITIAL_INSTALL_FILE);
    let partial = partial_nar(&exe, "partial.nar");
    let events = boot(&root, vec![partial], Some(&exe));
    let bodies: Vec<_> = events_named(&events, DIALOG)
        .into_iter()
        .map(|e| e.field_str("body").expect("本文"))
        .collect();
    assert_eq!(bodies.len(), 2, "{bodies:?}");
    assert!(bodies[0].contains(INITIAL_INSTALL_FILE) && bodies[0].ends_with(DELETED));
    assert!(bodies[1].contains("partial.nar") && !bodies[1].contains(DELETED));
}

/// 単体の `initial_install.nar` は、利用条件を拒まれたら残り、入れば画面なしで消える。
#[test]
fn single_initial_install_has_no_dialog() {
    let root = TempPath::under_target("startup-package-root");
    let exe = TempPath::under_target("startup-package-exe");
    for (nar, left) in [
        (with_terms(ghost_nar("solo", &[])), true),
        (ghost_nar("solo", &[]), false),
    ] {
        let initial = write_nar(&exe, INITIAL_INSTALL_FILE, nar);
        let events = boot(&root, Vec::new(), Some(&exe));
        assert_eq!(initial.exists(), left);
        assert!(events_named(&events, DIALOG).is_empty(), "{events:?}");
    }
}

/// ゴーストを `directories` の順に束ね、`bootghost` を書いたパッケージ。
fn ghosts_nar(
    dir: &TempPath,
    file: &str,
    bootghost: Option<&str>,
    directories: &[&str],
) -> PathBuf {
    let line = bootghost.map(|value| format!("bootghost,{value}"));
    let extra: Vec<&str> = line.as_deref().into_iter().collect();
    let nar = directories
        .iter()
        .enumerate()
        .fold(package_nar(&extra), |nar, (index, directory)| {
            with_ghost(nar, &format!("c{index}"), directory)
        });
    write_nar(dir, file, nar)
}

/// 起動の前に入れてから起動の解決までを通し、選ばれた道・フォルダ名・起動の後に呼ぶゴースト・記録を返す。
fn boot_and_call(
    root: &TempPath,
    install_args: InstallArgs,
    exe: Option<&TempPath>,
) -> (GhostRoute, String, Option<String>, Vec<CapturedEvent>) {
    let mut startup =
        StartupInstall::new_with(install_args, exe.map(|dir| dir.path().to_path_buf()));
    let (got, events) = boot_through(
        areka_session::roots::single_env(root.path().to_path_buf()),
        &root.child("app-profile"),
        &mut startup,
    );
    let (route, dir) = route(got);
    let folder = dir.file_name().expect("フォルダ名").to_string_lossy();
    (route, folder.into_owned(), call_after_boot(startup), events)
}

#[test]
fn bootghost_boots_and_callghost_calls_the_last_installed_ghost() {
    let dir = TempPath::under_target("startup-package-nar");
    let nar = ghosts_nar(&dir, "pair.nar", Some("ZETA"), &["zeta", "alpha"]);
    for (call_ghost, called) in [(false, None), (true, Some("alpha"))] {
        let root = root_with("startup-package-bootghost", &[], None);
        let (route, booted, call, events) =
            boot_and_call(&root, args(vec![nar.clone()], call_ghost), None);
        assert_eq!((route, booted.as_str()), (GhostRoute::Pointed, "zeta"));
        assert_eq!(call.as_deref(), called);
        one(&events, "startup_bootghost_chosen");
    }
}

/// `initial_install.nar` の値も効き、`--install` にも値があれば後に扱ったそちらが勝つ。どちらも前回の記憶より先。
#[test]
fn last_handled_bootghost_wins_across_both_orders() {
    let dir = TempPath::under_target("startup-package-nar");
    for (args_value, booted) in [(None, "first"), (Some("second"), "second")] {
        let root = root_with("startup-package-bootghost", &["g1"], Some("g1"));
        let exe = TempPath::under_target("startup-package-exe");
        ghosts_nar(&exe, INITIAL_INSTALL_FILE, Some("first"), &["first"]);
        let nar = ghosts_nar(&dir, "args.nar", args_value, &["second"]);
        let (route, got, call, _) = boot_and_call(&root, args(vec![nar], true), Some(&exe));
        assert_eq!((route, got.as_str()), (GhostRoute::Pointed, booted));
        assert_eq!(call.as_deref(), Some("second"));
    }
}

#[test]
fn missing_bootghost_warns_once_and_keeps_the_usual_choice() {
    let root = root_with("startup-package-bootghost", &["g1"], Some("g1"));
    let dir = TempPath::under_target("startup-package-nar");
    let nar = ghosts_nar(&dir, "lost.nar", Some("nobody"), &["first"]);
    let (route, booted, _, events) = boot_and_call(&root, args(vec![nar], false), None);
    assert_eq!((route, booted.as_str()), (GhostRoute::Memory, "g1"));
    let skipped = one(&events, "startup_bootghost_skipped");
    assert_eq!(skipped.field_str("reason"), Some("not_found"));
    assert!(events_named(&events, "package_ghost_not_found").is_empty());
}

/// 後ろの書庫から見て、一部だけのパッケージも数え、その中で最後に入ったゴーストを選ぶ。
#[test]
fn callghost_picks_the_last_ghost_of_a_partial_package() {
    let package = ArchiveEnd::Package(ends::package(
        vec![
            ends::installed("a", vec![ends::item("ghost", "early")]),
            ends::installed(
                "b",
                vec![ends::item("ghost", "late"), ends::item("balloon", "round")],
            ),
            ends::missed_for("c", ends::failed(FailureWord::FileIo)),
        ],
        &[],
        &[],
    ));
    let single = ArchiveEnd::Installed(vec![ends::item("ghost", "single")]);
    for (given, chosen) in [
        (vec![single.clone(), package.clone(), none()], "late"),
        (vec![package, single], "single"),
    ] {
        let answer = decide_call_ghost(&CallGhostFacts {
            requested: true,
            readonly: false,
            boot_target: None,
            ends: &given,
        });
        let folder = chosen.to_owned();
        assert_eq!(answer, CallGhost::Choose { folder });
    }
}

/// 起動の前はどのイベントも送らない（送ろうとした分は `install_event_unsent` に残る）。
fn assert_no_event_sent(events: &[CapturedEvent]) {
    assert!(
        events_named(events, "install_event").is_empty(),
        "{events:?}"
    );
    assert!(!events_named(events, "install_event_unsent").is_empty());
}

/// 起動の前の道から起動の解決までを、求め・旗・`initial_install.nar` のフォルダを指定して 1 回通す。
fn boot_request(
    root: &TempPath,
    install_args: InstallArgs,
    exe_dir: Option<PathBuf>,
    request: &BootRequest,
    before: BeforeBootEnv,
) -> (BootResolved, StartupInstall, Vec<CapturedEvent>) {
    let mut startup = StartupInstall::new_with(install_args, exe_dir);
    let (got, events) = log_capture_kit::capture(|| {
        resolve_boot_with_env(
            areka_session::roots::single_env(root.path().to_path_buf()),
            request,
            &mut startup,
            before,
            &root.child("app-profile"),
            |_| 0,
            |_, dir| Ok(dir.to_path_buf()),
        )
    });
    (got.unwrap_or_else(|_| panic!("決まる")), startup, events)
}

/// 起こすゴーストの経路とフォルダ名。
fn booted(got: &BootResolved) -> (GhostRoute, String) {
    let folder = got.1.dir.file_name().expect("フォルダ名");
    (got.1.route, folder.to_string_lossy().into_owned())
}

/// 利用者の指定があれば、指定が当たらなくても `bootghost` を使わず、`callghost` も使わない。
#[test]
fn a_user_given_target_wins_over_bootghost() {
    let dir = TempPath::under_target("startup-package-nar");
    let nar = ghosts_nar(&dir, "given.nar", Some("zeta"), &["zeta"]);
    for (label, target) in [
        ("positional", "positional"),
        ("option", "ghost_option"),
        ("missing_option", "ghost_option"),
        ("random", "random"),
    ] {
        let root = root_with("startup-package-target", &["g1"], Some("g1"));
        let request = BootRequest {
            positional_ghost: (label == "positional").then(|| root.path().join("ghost").join("g1")),
            ghost: match label {
                "option" => Some("g1".to_owned()),
                "missing_option" => Some("nobody".to_owned()),
                _ => None,
            },
            random: label == "random",
            ..Default::default()
        };
        let install_args = args(vec![nar.clone()], true);
        let (got, startup, events) = boot_request(&root, install_args, None, &request, QUIET);
        assert!(root.path().join("ghost/zeta").is_dir(), "{label}: 入る");
        assert_eq!(booted(&got).1, "g1", "{label}");
        let skipped = one(&events, "startup_bootghost_skipped");
        assert_eq!(skipped.field_str("reason"), Some("boot_target_given"));
        assert!(
            skipped.field("target").is_some_and(|t| t.contains(target)),
            "{label}"
        );
        assert!(events_named(&events, "startup_bootghost_chosen").is_empty());
        assert_eq!(call_after_boot(startup), None, "{label}");
    }
}

#[test]
fn readonly_installs_nothing_deletes_nothing_and_ignores_bootghost() {
    let root = root_with("startup-package-readonly", &["g1"], Some("g1"));
    let exe = TempPath::under_target("startup-package-exe");
    let initial = ghosts_nar(&exe, INITIAL_INSTALL_FILE, Some("first"), &["first"]);
    let nar = ghosts_nar(&exe, "args.nar", Some("second"), &["second"]);
    let install_args = InstallArgs {
        archives: vec![nar.clone()],
        call_ghost: true,
        delete_source: true,
    };
    let before = BeforeBootEnv {
        readonly: true,
        ..QUIET
    };
    let exe_dir = Some(exe.path().to_path_buf());
    let request = BootRequest::default();
    let (got, startup, events) = boot_request(&root, install_args, exe_dir, &request, before);
    assert_eq!(booted(&got), (GhostRoute::Memory, "g1".to_owned()));
    assert!(initial.is_file() && nar.is_file());
    for folder in ["first", "second"] {
        assert!(!root.path().join("ghost").join(folder).exists(), "{folder}");
    }
    assert_eq!(events_named(&events, "readonly_refused").len(), 2);
    for name in [
        "install_package_opened",
        "startup_source_deleted",
        "startup_bootghost_chosen",
        "startup_bootghost_skipped",
        DIALOG,
    ] {
        assert!(events_named(&events, name).is_empty(), "{name}: {events:?}");
    }
    assert_eq!(call_after_boot(startup), None);
}

/// MSIX 版は `initial_install.nar` の `bootghost` を読まず、`--install` の分だけが効く。
#[test]
fn msix_uses_only_the_bootghost_of_the_install_args() {
    let dir = TempPath::under_target("startup-package-nar");
    for (value, expected) in [
        (None, (GhostRoute::Memory, "g1")),
        (Some("second"), (GhostRoute::Pointed, "second")),
    ] {
        let root = root_with("startup-package-msix", &["g1"], Some("g1"));
        let exe = TempPath::under_target("startup-package-exe");
        let initial = ghosts_nar(&exe, INITIAL_INSTALL_FILE, Some("first"), &["first"]);
        let nar = ghosts_nar(&dir, "msix.nar", value, &["second"]);
        let exe_dir = initial_install_dir(true, Some(exe.path().to_path_buf()));
        let install_args = args(vec![nar], false);
        let request = BootRequest::default();
        let (got, _, events) = boot_request(&root, install_args, exe_dir, &request, QUIET);
        assert_eq!(booted(&got), (expected.0, expected.1.to_owned()));
        assert!(initial.is_file(), "消さない");
        assert!(!root.path().join("ghost/first").exists(), "入れない");
        one(&events, "install_package_opened");
        assert!(events_named(&events, "startup_source_deleted").is_empty());
    }
}

/// 一部だけ入ったパッケージでも `bootghost` と `callghost` が効き、前回の並びは復元せず、
/// 断られた中身は記録だけに残る。
#[test]
fn a_partial_package_decides_bootghost_and_callghost_without_sending_events() {
    let root = root_with("startup-package-partial", &["g1", "g2"], Some("g1|g2"));
    let dir = TempPath::under_target("startup-package-nar");
    let nar = with_ghost(package_nar(&["bootghost,zeta"]), "c0", "zeta");
    let nar = with_shell(with_ghost(nar, "c1", "alpha"), "c2", "さくら");
    let nar = write_nar(&dir, "partial.nar", nar);
    let install_args = args(vec![nar], true);
    let request = BootRequest::default();
    let (got, startup, events) = boot_request(&root, install_args, None, &request, QUIET);
    assert_eq!(booted(&got), (GhostRoute::Pointed, "zeta".to_owned()));
    assert!(got.5.is_empty(), "復元しない: {:?}", got.5);
    assert_eq!(call_after_boot(startup).as_deref(), Some("alpha"));
    let done = one(&events, "install_package_done");
    assert_eq!(done.field_str("end"), Some("partial"));
    assert_eq!(done.field("missed"), Some(r#"[("c2", "refused")]"#));
    assert!(events_named(&events, "install_refused_no_ghost").is_empty());
    assert_no_event_sent(&events);
    one(&events, DIALOG);
}

#[test]
fn bootghost_and_callghost_naming_the_same_ghost_do_not_call_it_again() {
    let root = root_with("startup-package-same", &[], None);
    let dir = TempPath::under_target("startup-package-nar");
    let nar = ghosts_nar(&dir, "same.nar", Some("alpha"), &["zeta", "alpha"]);
    let install_args = args(vec![nar], true);
    let request = BootRequest::default();
    let (got, startup, _) = boot_request(&root, install_args, None, &request, QUIET);
    assert_eq!(booted(&got), (GhostRoute::Pointed, "alpha".to_owned()));

    let base = areka_ghost::BasewareRoot::new(root.path().to_path_buf());
    let mut world = World::new();
    world.insert_resource(boot_context(root.path(), &base));
    let (tx, rx) = std::sync::mpsc::channel();
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), got.1.dir.clone()),
    );
    install(&mut world, startup);
    let ((), events) = log_capture_kit::capture(|| crate::install::startup_call::run(&mut world));
    one(&events, "startup_callghost_already_running");
    assert!(events_named(&events, "startup_callghost_requested").is_empty());
    assert!(rx.try_recv().is_err());
}

/// 全部入っても飛ばしたフォルダがあれば、`initial_install.nar` を消してから警告を 1 回出す。
#[test]
fn skipped_folder_in_a_fully_installed_initial_package_is_warned_once() {
    let root = TempPath::under_target("startup-package-root");
    let exe = TempPath::under_target("startup-package-exe");
    let nar = with_ghost(package_nar(&[]), "a", "first")
        .file("docs/readme.txt", b"memo")
        .done();
    let initial = write_nar(&exe, INITIAL_INSTALL_FILE, nar);
    let events = boot(&root, Vec::new(), Some(&exe));
    assert!(!initial.exists());
    let done = one(&events, "install_package_done");
    assert_eq!(done.field_str("end"), Some("installed"));
    let body = body(&events);
    assert!(body.contains("docs") && body.ends_with(DELETED), "{body}");
}

/// 起動の途中でも利用条件の画面は出す（抑止では拒否になり、何も入らず残る）。
#[test]
fn top_terms_are_asked_before_boot_and_declining_keeps_the_initial_package() {
    let root = TempPath::under_target("startup-package-root");
    let exe = TempPath::under_target("startup-package-exe");
    let nar = with_terms(with_ghost(package_nar(&[]), "a", "first"));
    let initial = write_nar(&exe, INITIAL_INSTALL_FILE, nar);
    let events = boot(&root, Vec::new(), Some(&exe));
    one(&events, "ask");
    assert!(initial.is_file());
    assert!(!root.path().join("ghost/first").exists());
    assert!(events_named(&events, DIALOG).is_empty(), "{events:?}");
    assert_no_event_sent(&events);
}

/// 控えは `initial_install.nar`、`--install` の順で、中身は扱った順。
#[test]
fn package_contents_are_carried_in_handling_order() {
    let root = TempPath::under_target("startup-package-root");
    let exe = TempPath::under_target("startup-package-exe");
    let initial = with_balloon(with_ghost(package_nar(&[]), "a", "zeta"), "b", "round");
    write_nar(&exe, INITIAL_INSTALL_FILE, initial);
    let nar = ghosts_nar(&exe, "args.nar", None, &["alpha"]);
    let mut startup =
        StartupInstall::new_with(args(vec![nar], false), Some(exe.path().to_path_buf()));
    let roots = BasewareRoots::single(root.path().to_path_buf());
    startup.run_before_boot(&roots, &BootRequest::default(), &QUIET);
    let folders: Vec<_> = startup.carried.iter().map(|c| c.folder.as_str()).collect();
    assert_eq!(folders, ["zeta", "round", "alpha"]);
}
