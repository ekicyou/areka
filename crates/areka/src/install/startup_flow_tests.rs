//! 根を解いてから入れ、入れた後の置き場で起動の解決を続ける口。
//!
//! 中身の口 `resolve_boot_with_env` に根の結果・旗・選び方を差し込む（env は触らない）。
//! 根と書庫は `TempPath::under_target`（ワークツリーの `target\` の下）。

use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::tests::{QUIET, ghost_nar};
use super::*;
use crate::cli::parse::parse_boot_config_test_support::no_pick;
use crate::file_tree_test_support::put_ghost;
use crate::install::procedure::procedure_test_support::{balloon_nar, write_nar};
use crate::memory_test_support::save_scope;
use areka_interface::seat_current::GhostRoute;
use areka_session::alert::{AlertScene, WriteMoment};
use areka_session::boot_config::BootResolved;
use areka_session::boot_resolve::DEFAULT_BALLOON_FOLDER;
use areka_sylphya::{PersistFailure, PersistFailureCause, PersistScope};
use log_capture_kit::{events_named, position_of};

/// 既定のバルーンだけを置いた根（ゴーストは `ghosts`・記憶は `remember`）。
pub(super) fn root_with(label: &str, ghosts: &[&str], remember: Option<&str>) -> TempPath {
    let tmp = TempPath::under_target(label);
    let balloon = tmp.child("balloon").join(DEFAULT_BALLOON_FOLDER);
    std::fs::create_dir_all(&balloon).expect("フォルダを組む");
    std::fs::write(balloon.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    for g in ghosts {
        put_ghost(&tmp.child("ghost").join(g));
    }
    if let Some(last) = remember {
        save_scope(&tmp.child("app-profile"), last);
    }
    tmp
}

/// 根 `root` の上で起動の前の道 → 起動の解決を 1 回走らせ、答えと記録を返す。
pub(super) fn boot(
    resolved: Result<areka_session::roots::ResolvedRoots, areka_session::roots::RootError>,
    profile: &Path,
    startup: &mut StartupInstall,
) -> (
    Result<BootResolved, AlertScene>,
    Vec<log_capture_kit::CapturedEvent>,
) {
    boot_as(resolved, profile, startup, &BootRequest::default(), QUIET)
}

fn boot_as(
    resolved: Result<areka_session::roots::ResolvedRoots, areka_session::roots::RootError>,
    profile: &Path,
    startup: &mut StartupInstall,
    request: &BootRequest,
    before: BeforeBootEnv,
) -> (
    Result<BootResolved, AlertScene>,
    Vec<log_capture_kit::CapturedEvent>,
) {
    log_capture_kit::capture(|| {
        resolve_boot_with_env(
            resolved,
            request,
            startup,
            before,
            profile,
            no_pick,
            |_, dir| Ok(dir.to_path_buf()),
        )
    })
}

/// 起動の後に World へ移した、起動の後に呼ぶゴースト。
pub(super) fn call_after_boot(startup: StartupInstall) -> Option<String> {
    let mut world = World::new();
    install(&mut world, startup);
    world
        .remove_resource::<super::super::startup_call::StartupCallGhost>()
        .map(|call| call.0)
}

pub(super) fn args(archives: Vec<PathBuf>, call_ghost: bool) -> InstallArgs {
    InstallArgs {
        archives,
        call_ghost,
        delete_source: false,
    }
}

pub(super) fn route(got: Result<BootResolved, AlertScene>) -> (GhostRoute, PathBuf) {
    let got = got.unwrap_or_else(|_| panic!("決まる"));
    (got.1.route, got.1.dir)
}

/// 空の根（バルーンだけ）に起動の前に入れたゴーストが、唯一のゴーストとして選ばれる。
#[test]
fn ghost_installed_into_an_empty_root_is_chosen_as_the_only_one() {
    let root = root_with("startup-flow-empty", &[], None);
    let dir = TempPath::under_target("startup-flow-nar");
    let mut startup =
        StartupInstall::new_with(args(vec![ghost_nar(&dir, "newbie", &[])], false), None);
    let (got, events) = boot(
        areka_session::roots::single_env(root.path().to_path_buf()),
        &root.child("app-profile"),
        &mut startup,
    );
    assert_eq!(
        route(got),
        (GhostRoute::Only, root.child("ghost").join("newbie"))
    );
    let started = position_of(&events, "startup_install_started");
    let resolved = position_of(&events, "ghost_resolved");
    assert!(started < resolved && started.is_some(), "入れてから選ぶ");
}

/// callghost で入れたゴーストは起動の選びに使わず（記憶の前回のゴーストで起動する）、起動の後に呼ぶ
/// ゴーストとして World へ移る。
#[test]
fn callghost_keeps_the_usual_choice_and_is_carried_to_after_boot() {
    let root = root_with("startup-flow-callghost", &["g1"], Some("g1"));
    let dir = TempPath::under_target("startup-flow-nar");
    let mut startup = StartupInstall::new_with(args(vec![ghost_nar(&dir, "g2", &[])], true), None);
    let (got, events) = boot(
        areka_session::roots::single_env(root.path().to_path_buf()),
        &root.child("app-profile"),
        &mut startup,
    );
    assert_eq!(
        route(got),
        (GhostRoute::Memory, root.child("ghost").join("g1"))
    );
    assert_eq!(events_named(&events, "startup_callghost_chosen").len(), 1);
    assert_eq!(call_after_boot(startup).as_deref(), Some("g2"));
}

/// `--install` 無し・読み取りだけ・起動の引数でゴースト指定のどれでも、起動の後に呼ぶゴーストは置かれない。
#[test]
fn callghost_is_not_carried_without_install_readonly_or_boot_target() {
    let dir = TempPath::under_target("startup-flow-nar");
    let readonly = BeforeBootEnv {
        readonly: true,
        ..QUIET
    };
    let pointed = BootRequest {
        ghost: Some("g1".to_owned()),
        ..Default::default()
    };
    let cases: [(&str, Vec<PathBuf>, &BootRequest, BeforeBootEnv); 3] = [
        ("no_install", Vec::new(), &BootRequest::default(), QUIET),
        (
            "readonly",
            vec![ghost_nar(&dir, "g2", &[])],
            &BootRequest::default(),
            readonly,
        ),
        (
            "boot_target",
            vec![ghost_nar(&dir, "g3", &[])],
            &pointed,
            QUIET,
        ),
    ];
    for (label, archives, request, before) in cases {
        let root = root_with("startup-flow-callghost-not", &["g1"], Some("g1"));
        let mut startup = StartupInstall::new_with(args(archives, true), None);
        let (got, _) = boot_as(
            areka_session::roots::single_env(root.path().to_path_buf()),
            &root.child("app-profile"),
            &mut startup,
            request,
            before,
        );
        assert!(got.is_ok(), "{label}");
        assert_eq!(call_after_boot(startup), None, "{label}");
    }
}

/// ゴーストが `initial_install.nar` だけから入ったら `no_ghost_installed` でいつもの選び方（記憶）になる。
#[test]
fn ghost_only_from_initial_install_falls_back_to_the_usual_choice() {
    let root = root_with("startup-flow-initial", &["g1"], Some("g1"));
    let exe = TempPath::under_target("startup-flow-exe");
    std::fs::rename(
        ghost_nar(&exe, "first", &[]),
        exe.child(INITIAL_INSTALL_FILE),
    )
    .expect("exe の隣へ");
    let mut startup = StartupInstall::new_with(
        args(vec![write_nar(&exe, "round.nar", balloon_nar())], true),
        Some(exe.path().to_path_buf()),
    );
    let (got, events) = boot(
        areka_session::roots::single_env(root.path().to_path_buf()),
        &root.child("app-profile"),
        &mut startup,
    );
    assert!(root.child("ghost").join("first").is_dir(), "initial は入る");
    assert_eq!(
        route(got),
        (GhostRoute::Memory, root.child("ghost").join("g1"))
    );
    let skipped = events_named(&events, "startup_callghost_skipped");
    assert_eq!(skipped.len(), 1, "{events:?}");
    assert_eq!(skipped[0].field_str("reason"), Some("no_ghost_installed"));
}

/// 根が決まらなければ warn `startup_install_not_submitted`（`reason=root_missing`）を 1 件残して何も入れず、根なしの場面で止まる。
/// 取り出した後なので落としても `boot_stopped` は出ない。
#[test]
fn root_missing_warns_once_and_installs_nothing() {
    let profile = TempPath::under_target("startup-flow-noroot");
    let dir = TempPath::under_target("startup-flow-nar");
    let archive = ghost_nar(&dir, "lost", &[]);
    let gone = profile.child("gone");
    let mut startup = StartupInstall::new_with(args(vec![archive.clone()], true), None);
    let (got, events) = boot(
        Err(areka_session::roots::RootError::NoneFound {
            tried: vec![gone.clone()],
            origin: areka_interface::boot_context::RootsOrigin::EnvVar,
            skipped: Vec::new(),
            memory_fell_back: false,
        }),
        &profile.child("app-profile"),
        &mut startup,
    );
    assert!(matches!(got, Err(AlertScene::RootMissing(_))));
    let warned = events_named(&events, "startup_install_not_submitted");
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].level, tracing::Level::WARN);
    assert_eq!(warned[0].field_str("reason"), Some("root_missing"));
    assert!(events_named(&events, "startup_install_started").is_empty());
    assert!(
        archive.is_file() && !gone.exists(),
        "何も入らず何も消さない"
    );
    let ((), dropped) = log_capture_kit::capture(|| drop(startup));
    assert!(events_named(&dropped, "startup_install_not_submitted").is_empty());
}

/// 入れた後も 0 体（バルーンだけ入れた）なら「ゴーストなし」の場面で止まり、`boot_stopped` は出ない。
#[test]
fn no_ghost_after_install_stops_with_ghost_missing_and_no_boot_stopped() {
    let root = root_with("startup-flow-balloon-only", &[], None);
    let dir = TempPath::under_target("startup-flow-nar");
    let mut startup = StartupInstall::new_with(
        args(vec![write_nar(&dir, "round.nar", balloon_nar())], false),
        None,
    );
    let (got, events) = boot(
        areka_session::roots::single_env(root.path().to_path_buf()),
        &root.child("app-profile"),
        &mut startup,
    );
    assert!(
        root.child("balloon").join("round").is_dir(),
        "バルーンは入る"
    );
    assert!(matches!(
        got,
        Err(AlertScene::GhostMissing { argv: None, .. })
    ));
    let ((), dropped) = log_capture_kit::capture(|| drop(startup));
    assert!(events_named(&events, "startup_install_not_submitted").is_empty());
    assert!(events_named(&dropped, "startup_install_not_submitted").is_empty());
}

fn carried(
    kind: areka_nar::InstallKind,
    folder: &str,
    ghost_folder: Option<&str>,
    ghost_name: Option<&str>,
) -> CarriedInstall {
    CarriedInstall {
        kind,
        folder: folder.to_owned(),
        ghost_folder: ghost_folder.map(str::to_owned),
        object_name: format!("{folder} の書庫"),
        ghost_name: ghost_name.map(str::to_owned),
        shared_shell: None,
    }
}

/// 控えは入れた順に窓口の記録と同じ受け皿と置換語へ置かれ（最後の値が残る）、info
/// `startup_install_carried` が 1 件。続けて窓口の記録の口で入れた物がそれを置き換える。
#[test]
fn carried_installs_reach_the_desk_receivers_and_the_desk_replaces_them() {
    use areka_interface::last_name_words::LastNameWords;
    use areka_nar::InstallKind;
    use areka_runtime::shell_balloon_resolve::{LastInstalledBalloon, LastInstalledShell};
    use areka_session::ghost_switch::LastInstalledGhost;

    let mut world = World::new();
    let startup = StartupInstall {
        pending: None,
        call_after_boot: None,
        boot_ghost: None,
        carried: vec![
            carried(
                InstallKind::Ghost,
                "first",
                Some("first"),
                Some("ファースト"),
            ),
            carried(
                InstallKind::Shell,
                "dress",
                Some("first"),
                Some("ファースト"),
            ),
            carried(InstallKind::Balloon, "round", None, None),
            carried(
                InstallKind::Ghost,
                "second",
                Some("second"),
                Some("セカンド"),
            ),
            carried(
                InstallKind::Supplement,
                "extra",
                Some("second"),
                Some("セカンド"),
            ),
            carried(InstallKind::Balloon, "square", None, None),
        ],
    };
    let ((), events) = log_capture_kit::capture(|| install(&mut world, startup));
    assert_eq!(
        world
            .get_resource::<LastInstalledGhost>()
            .map(|g| g.0.as_str()),
        Some("second")
    );
    assert_eq!(
        world.get_resource::<LastInstalledShell>(),
        Some(&LastInstalledShell {
            ghost_folder: Some("first".to_owned()),
            folder: "dress".to_owned(),
        })
    );
    assert_eq!(
        world
            .get_resource::<LastInstalledBalloon>()
            .map(|b| b.0.as_str()),
        Some("square")
    );
    assert_eq!(
        world.get_resource::<LastNameWords>(),
        Some(&LastNameWords {
            ghost: Some("セカンド".to_owned()),
            object: Some("square の書庫".to_owned()),
        }),
        "バルーンは %lastghostname を前の値のまま"
    );
    let carried_log = events_named(&events, "startup_install_carried");
    assert_eq!(carried_log.len(), 1);
    assert_eq!(carried_log[0].level, tracing::Level::INFO);
    assert_eq!(carried_log[0].field("count"), Some("6"));

    super::super::desk::record_installed(
        &mut world,
        crate::install::worker::carry_record(
            None,
            None,
            crate::install::procedure::InstalledRecord {
                kind: InstallKind::Ghost,
                object_name: "あとの書庫".to_owned(),
                folder: "later".to_owned(),
                ghost_folder: Some("later".to_owned()),
            },
        ),
    );
    assert_eq!(
        world
            .get_resource::<LastInstalledGhost>()
            .map(|g| g.0.as_str()),
        Some("later")
    );
    assert_eq!(
        world.get_resource::<LastNameWords>(),
        Some(&LastNameWords {
            ghost: Some("あとの書庫".to_owned()),
            object: Some("あとの書庫".to_owned()),
        })
    );
}

/// 控えが無ければ何も置かず、`startup_install_carried` も残さない。
#[test]
fn nothing_carried_places_nothing_and_logs_nothing() {
    let mut world = World::new();
    let ((), events) = log_capture_kit::capture(|| install(&mut world, StartupInstall::default()));
    assert!(
        world
            .get_resource::<areka_interface::last_name_words::LastNameWords>()
            .is_none()
    );
    assert!(events_named(&events, "startup_install_carried").is_empty());
}

/// 入れ先 `exe` のゴースト `g1` を直に指した起動を 1 回。`user_root` は並びに書ける根を入れるか。
fn boot_direct(
    tmp: &TempPath,
    user_root: bool,
    install_side: InstallSide,
    request: &BootRequest,
) -> Result<BootResolved, AlertScene> {
    let mut found = areka_session::roots::single_env(tmp.child("exe")).expect("根");
    if user_root {
        found.roots = BasewareRoots::new(vec![
            areka_ghost::BasewareRoot::user_root(tmp.child("user"), false),
            areka_ghost::BasewareRoot::new(tmp.child("exe")),
        ]);
    }
    let before = BeforeBootEnv {
        install_side,
        ..QUIET
    };
    let profile = tmp.child("app-profile");
    boot_as(
        Ok(found),
        &profile,
        &mut StartupInstall::default(),
        request,
        before,
    )
    .0
}

/// 入れ先 `exe`（ゴースト `g1` と既定のバルーン）と書ける根 `user`、入れ先を守る値。
fn install_tree(label: &str) -> (TempPath, InstallSide) {
    let tmp = TempPath::under_target(label);
    put_ghost(&tmp.child("exe").join("ghost").join("g1"));
    areka_session::descript_file_test_support::write_descript(
        &tmp.child("exe")
            .join("balloon")
            .join(DEFAULT_BALLOON_FOLDER),
        "name,B",
    );
    std::fs::create_dir_all(tmp.child("user")).expect("フォルダを組む");
    let sealed = InstallSide::Sealed {
        dir: tmp.child("exe"),
    };
    (tmp, sealed)
}

fn positional(dir: &Path) -> BootRequest {
    BootRequest {
        positional_ghost: Some(dir.to_path_buf()),
        ..Default::default()
    }
}

/// `dir` の、今のフォルダからの相対パス。
fn relative(dir: &Path) -> PathBuf {
    let here = std::env::current_dir().expect("今のフォルダ");
    let shared = here
        .ancestors()
        .find(|up| dir.starts_with(up))
        .expect("同じドライブ");
    let ups = here.strip_prefix(shared).unwrap().components().count();
    std::iter::repeat_n("..", ups)
        .collect::<PathBuf>()
        .join(dir.strip_prefix(shared).unwrap())
}

/// 入れ先のゴーストを直に指した起動は、どの綴りでも告知の場面で止まり、入れ先にも書ける根にも何も書かない。
#[test]
fn ghost_pointed_inside_the_install_folder_stops_the_boot_in_any_spelling() {
    let (tmp, sealed) = install_tree("startup-flow-direct");
    let g1 = tmp.child("exe").join("ghost").join("g1");
    let verbatim = PathBuf::from(format!(r"\\?\{}", g1.display()));
    let link = tmp.child("links").join("g1");
    crate::file_tree_test_support::junction(&link, &g1);
    let near = relative(&g1);
    assert!(near.is_relative() && near.is_dir(), "{}", near.display());
    let by_option = |dir: &Path| BootRequest {
        ghost: Some(dir.display().to_string()),
        ..Default::default()
    };
    let exe_before = crate::file_tree_test_support::tree(&tmp.child("exe"));
    let place = tmp.child("user").join("ghost").join("g1");
    for (request, dir) in [
        (positional(&g1), &g1),
        (positional(&near), &near),
        (positional(&verbatim), &verbatim),
        (positional(&link), &link),
        (by_option(&g1), &g1),
        (by_option(&verbatim), &verbatim),
        (by_option(&link), &link),
    ] {
        let got = boot_direct(&tmp, true, sealed.clone(), &request).map(|_| ());
        let reason = format!("入れ先のゴーストは直に起こせません: {}", dir.display());
        assert_eq!(
            got,
            Err(AlertScene::MemoryWrite {
                failure: PersistFailure {
                    scope: PersistScope::Ghost,
                    dir: Some(place.clone()),
                    keys: vec![],
                    cause: PersistFailureCause::Io(reason),
                },
                moment: WriteMoment::Boot,
            })
        );
    }
    assert_eq!(
        crate::file_tree_test_support::tree(&tmp.child("exe")),
        exe_before
    );
    let mut written = std::fs::read_dir(tmp.child("user")).expect("書ける根");
    assert!(written.next().is_none());
}

/// 守らない走り・書ける根の印が無い並び（`AREKA_ROOT`）・入れ先の外のゴーストは、直に指して起こせる。
#[test]
fn ghost_pointed_directly_boots_when_not_guarded_or_outside() {
    let (tmp, sealed) = install_tree("startup-flow-direct-ok");
    let g1 = tmp.child("exe").join("ghost").join("g1");
    let outside = tmp.child("work").join("g1");
    put_ghost(&outside);
    for (user_root, side, dir) in [
        (true, InstallSide::Open, &g1),
        (false, sealed.clone(), &g1),
        (true, sealed, &outside),
    ] {
        let got = boot_direct(&tmp, user_root, side, &positional(dir));
        assert_eq!(route(got), (GhostRoute::Argv, dir.clone()));
    }
}
