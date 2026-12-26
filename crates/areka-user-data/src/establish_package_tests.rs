//! MSIX 版の起動の判断（`decide`）・準備（`establish_from`・`establish_readonly_from`）・
//! 記憶の置き場を決めるだけの口（`locate_app_profile`）の決定論テスト。
//! `Signals` を注入し、本物の identity・環境変数・`%LOCALAPPDATA%` に触れない。根はすべて `target\` の下。

use super::*;
use crate::test_support::{junction, logged, profile, tree};
use crate::{PackageIdentity, UnusableRoot, ZipWhy, app_profile_dir, package_data_dir};
use log_capture_kit::{CapturedEvent, capture};
use std::ffi::OsString;
use std::fs;
use temp_path_kit::TempPath;

const FAMILY: &str = "areka.Test_abc";

fn msix_signals(user_root_env: Option<&OsStr>, local_app_data: Option<&OsStr>) -> Signals {
    Signals {
        user_root_env: user_root_env.map(OsString::from),
        local_app_data: local_app_data.map(OsString::from),
        winget_marker: None,
        writability: Writability::Writable,
        package: PackageRun::Msix(PackageIdentity {
            full_name: "areka.Test_1.0.0.0_x64__abc".to_owned(),
            family_name: FAMILY.to_owned(),
        }),
    }
}

fn reason() -> Reason {
    Reason::Package {
        family_name: FAMILY.to_owned(),
    }
}

/// 入れ先（中身は `areka.exe` だけ）と、偽の `LOCALAPPDATA`（zip 版の `areka\` の木在り）。
struct Fixture {
    tmp: TempPath,
    exe: PathBuf,
    lad: PathBuf,
    /// 専用のフォルダ。親も含めてまだ無い。
    local_state: PathBuf,
}

fn fixture(label: &str) -> Fixture {
    let tmp = TempPath::under_target(label);
    let exe = tmp.child("exe");
    fs::create_dir_all(&exe).unwrap();
    fs::write(exe.join("areka.exe"), "").unwrap();
    let lad = tmp.child("lad");
    let zip_memory = profile(&lad.join("areka"));
    fs::create_dir_all(&zip_memory).unwrap();
    fs::write(zip_memory.join("sylphya.toml"), "zip = 1").unwrap();
    let local_state = package_data_dir(&lad, FAMILY);
    Fixture {
        tmp,
        exe,
        lad,
        local_state,
    }
}

fn establish_logged(
    signals: &Signals,
    exe: &Path,
    profile_env: Option<&OsStr>,
) -> (Layout, Vec<CapturedEvent>) {
    let (layout, events) = capture(|| establish_from(signals, Some(exe), profile_env));
    assert!(events.iter().all(|e| e.message().is_ascii()));
    (layout, events)
}

/// 使えないの error がちょうど 1 件で、隣で続けるとは書かない。
fn assert_unavailable_once(events: &[CapturedEvent]) {
    let errors = logged(events, "user_root_unavailable");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].level, tracing::Level::ERROR);
    assert!(!errors[0].message().contains("staying beside the exe"));
}

/// 環境変数 4 通り × `LOCALAPPDATA` 4 通り × 控えと書けるかの全部の組。
/// 控えと書けるかは答えを変えない（等しさで見るので、隣の形も `Fallback` も出ない）。
#[test]
fn decide_for_a_package_uses_only_the_env_var_and_the_package_folder() {
    let lad = r"C:\Users\u\AppData\Local";
    let env_root = r"C:\work\ur";
    let unusable = |error| Decision::Unusable {
        reason: reason(),
        error,
    };
    let by_lad = [
        (
            Some(lad),
            Decision::UserRoot {
                root: UserRoot {
                    dir: PathBuf::from(
                        r"C:\Users\u\AppData\Local\Packages\areka.Test_abc\LocalState",
                    ),
                    origin: UserRootOrigin::Package,
                },
                reason: reason(),
            },
        ),
        (None, unusable(Unlocatable::LocalAppDataMissing)),
        (Some(""), unusable(Unlocatable::LocalAppDataMissing)),
        (
            Some(r"AppData\Local"),
            unusable(Unlocatable::LocalAppDataRelative {
                value: PathBuf::from(r"AppData\Local"),
            }),
        ),
    ];
    for env in [Some(env_root), Some(""), Some(r"rel\ur"), None] {
        for (lad, without_env) in &by_lad {
            let expected = if env == Some(env_root) {
                Decision::UserRoot {
                    root: UserRoot {
                        dir: PathBuf::from(env_root),
                        origin: UserRootOrigin::EnvVar,
                    },
                    reason: Reason::EnvVar,
                }
            } else {
                without_env.clone()
            };
            for marker in [None, Some("Areka.Areka.Portable_x.db".to_owned())] {
                for writability in [
                    Writability::Writable,
                    Writability::Denied,
                    Writability::Unknown("sharing violation".to_owned()),
                ] {
                    let signals = Signals {
                        winget_marker: marker.clone(),
                        writability,
                        ..msix_signals(env.map(OsStr::new), lad.map(OsStr::new))
                    };
                    assert_eq!(decide(&signals), expected, "{signals:?}");
                }
            }
        }
    }
}

#[test]
fn package_folder_is_made_and_the_zip_tree_is_left_alone() {
    for with_zip_tree in [true, false] {
        let fx = fixture("ud-pkg-make");
        let zip_root = fx.lad.join("areka");
        if !with_zip_tree {
            fs::remove_dir_all(&zip_root).unwrap();
        }
        fs::create_dir_all(fx.local_state.parent().unwrap()).unwrap();
        let mut expected = tree(fx.tmp.path());
        expected.push((
            fx.local_state
                .strip_prefix(fx.tmp.path())
                .unwrap()
                .to_path_buf(),
            None,
        ));
        expected.sort();

        let signals = msix_signals(None, Some(fx.lad.as_os_str()));
        let (layout, events) = establish_logged(&signals, &fx.exe, None);

        assert_eq!(
            layout,
            Layout {
                user_root: Some(UserRoot {
                    dir: fx.local_state.clone(),
                    origin: UserRootOrigin::Package,
                }),
                reason: reason(),
                unusable: None,
            }
        );
        assert_eq!(
            app_profile_dir(None, &layout, Some(&fx.exe)),
            Some(profile(&fx.local_state))
        );
        assert_eq!(
            tree(fx.tmp.path()),
            expected,
            "増えるのは専用のフォルダだけ"
        );
        let layouts = logged(&events, "user_data_layout");
        assert_eq!(layouts.len(), 1);
        assert_eq!(layouts[0].field_str("mode"), Some("user_root"));
        assert_eq!(layouts[0].field_str("reason"), Some("package"));
        assert_eq!(layouts[0].field_str("origin"), Some("package"));
        assert_eq!(
            layouts[0].field("user_root"),
            Some(fx.local_state.display().to_string().as_str())
        );
    }
}

#[test]
fn an_existing_package_folder_is_used_as_it_is() {
    let fx = fixture("ud-pkg-present");
    fs::create_dir_all(profile(&fx.local_state)).unwrap();
    fs::write(profile(&fx.local_state).join("sylphya.toml"), "new = 2").unwrap();
    let before = tree(fx.tmp.path());

    let signals = msix_signals(None, Some(fx.lad.as_os_str()));
    let (layout, events) = establish_logged(&signals, &fx.exe, None);

    assert_eq!(layout.user_root.map(|r| r.dir), Some(fx.local_state));
    assert_eq!(layout.unusable, None);
    assert!(logged(&events, "user_root_created").is_empty());
    assert_eq!(tree(fx.tmp.path()), before);
}

#[test]
fn an_unusable_user_root_env_is_dropped_with_one_error() {
    for value in ["", r"rel\ur"] {
        let fx = fixture("ud-pkg-env-unusable");
        fs::create_dir_all(&fx.local_state).unwrap();
        let signals = msix_signals(Some(OsStr::new(value)), Some(fx.lad.as_os_str()));
        let (layout, events) = establish_logged(&signals, &fx.exe, None);

        assert_eq!(layout.user_root.map(|r| r.dir), Some(fx.local_state));
        let errors = logged(&events, "user_root_env_unusable");
        assert_eq!(errors.len(), 1, "{value:?}");
        assert_eq!(errors[0].level, tracing::Level::ERROR, "{value:?}");
        assert_eq!(errors[0].field("value"), Some(value));
    }
}

#[test]
fn an_absolute_user_root_env_is_created_and_used() {
    let fx = fixture("ud-pkg-env");
    let root = fx.tmp.child("a").join("b");
    let signals = msix_signals(Some(root.as_os_str()), Some(fx.lad.as_os_str()));
    let (layout, events) = establish_logged(&signals, &fx.exe, None);

    assert!(root.is_dir());
    assert_eq!(layout.user_root.map(|r| r.dir), Some(root));
    assert_eq!(layout.unusable, None);
    assert!(logged(&events, "user_root_env_unusable").is_empty());
    let layouts = logged(&events, "user_data_layout");
    assert_eq!(layouts[0].field_str("origin"), Some("env_var"));
}

/// 使えない 5 通り。何も作らず、`AREKA_PROFILE_DIR` が使えても記憶の置き場を答えない。
#[test]
fn an_unusable_user_root_creates_nothing_and_gives_no_memory_place() {
    #[derive(Clone, Copy, Debug)]
    enum Case {
        NoParent,
        FileInPlace,
        EnvUnderFile,
        NoLocalAppData,
        RelativeLocalAppData,
    }
    for case in [
        Case::NoParent,
        Case::FileInPlace,
        Case::EnvUnderFile,
        Case::NoLocalAppData,
        Case::RelativeLocalAppData,
    ] {
        let fx = fixture("ud-pkg-unusable");
        let file = fx.tmp.child("a-file");
        fs::write(&file, "x").unwrap();
        let env_root = file.join("user");
        let lad = Some(fx.lad.as_os_str());
        let signals = match case {
            Case::NoParent => msix_signals(None, lad),
            Case::FileInPlace => {
                fs::create_dir_all(fx.local_state.parent().unwrap()).unwrap();
                fs::write(&fx.local_state, "x").unwrap();
                msix_signals(None, lad)
            }
            Case::EnvUnderFile => msix_signals(Some(env_root.as_os_str()), lad),
            Case::NoLocalAppData => msix_signals(None, None),
            Case::RelativeLocalAppData => msix_signals(None, Some(OsStr::new("rel"))),
        };
        let before = tree(fx.tmp.path());

        let (layout, events) = establish_logged(&signals, &fx.exe, None);

        assert_eq!(layout.user_root, None, "{case:?}");
        let unusable = layout.unusable.clone().expect("使えない");
        match case {
            Case::NoParent => assert_eq!(
                unusable,
                UnusableRoot::Unlocatable(Unlocatable::PackageFolderMissing {
                    dir: fx.local_state.clone()
                })
            ),
            Case::FileInPlace | Case::EnvUnderFile => {
                let expected = match case {
                    Case::FileInPlace => &fx.local_state,
                    _ => &env_root,
                };
                assert!(
                    matches!(&unusable, UnusableRoot::CreateFailed { dir, error }
                        if dir == expected && !error.is_empty()),
                    "{unusable:?}"
                );
            }
            Case::NoLocalAppData => assert_eq!(
                unusable,
                UnusableRoot::Unlocatable(Unlocatable::LocalAppDataMissing)
            ),
            Case::RelativeLocalAppData => assert_eq!(
                unusable,
                UnusableRoot::Unlocatable(Unlocatable::LocalAppDataRelative {
                    value: PathBuf::from("rel")
                })
            ),
        }
        assert_unavailable_once(&events);
        let layouts = logged(&events, "user_data_layout");
        assert_eq!(layouts[0].field_str("mode"), Some("unusable"), "{case:?}");
        let elsewhere = fx.tmp.child("elsewhere");
        for profile_env in [None, Some(elsewhere.as_os_str())] {
            assert_eq!(app_profile_dir(profile_env, &layout, Some(&fx.exe)), None);
        }
        assert_eq!(tree(fx.tmp.path()), before, "{case:?}: 何も作らない");
    }
}

#[test]
fn a_readonly_run_creates_nothing_and_is_never_unusable() {
    let fx = fixture("ud-pkg-readonly");
    fs::create_dir_all(fx.local_state.parent().unwrap()).unwrap();
    let before = tree(fx.tmp.path());
    for lad in [None, Some(OsStr::new("rel")), Some(fx.lad.as_os_str())] {
        let signals = msix_signals(None, lad);
        let (layout, events) = capture(|| establish_readonly_from(&signals, Some(&fx.exe)));
        assert_eq!(
            layout,
            Layout {
                user_root: None,
                reason: reason(),
                unusable: None,
            },
            "{lad:?}"
        );
        if lad == Some(fx.lad.as_os_str()) {
            assert!(logged(&events, "user_root_unavailable").is_empty());
        } else {
            assert_unavailable_once(&events);
        }
    }
    assert_eq!(tree(fx.tmp.path()), before);

    fs::create_dir_all(&fx.local_state).unwrap();
    let signals = msix_signals(None, Some(fx.lad.as_os_str()));
    let layout = establish_readonly_from(&signals, Some(&fx.exe));
    assert_eq!(layout.user_root.map(|r| r.dir), Some(fx.local_state));
}

#[test]
fn locate_agrees_with_establish() {
    let fx = fixture("ud-pkg-locate");
    let env_root = fx.tmp.child("env-root");
    fs::create_dir_all(&fx.local_state).unwrap();
    let lad = Some(fx.lad.as_os_str());
    let elsewhere = fx.tmp.child("elsewhere");
    for env in [None, Some(env_root.as_os_str())] {
        for profile_env in [None, Some(elsewhere.as_os_str())] {
            let signals = msix_signals(env, lad);
            let layout = establish_from(&signals, Some(&fx.exe), profile_env);
            let before = tree(fx.tmp.path());
            assert_eq!(
                locate_app_profile(&signals, &fx.exe, profile_env),
                AppProfile::Ready(app_profile_dir(profile_env, &layout, Some(&fx.exe)).unwrap())
            );
            assert_eq!(tree(fx.tmp.path()), before);
        }
    }
}

#[test]
fn locate_reports_a_missing_package_folder_without_making_it() {
    let fx = fixture("ud-pkg-locate-missing");
    let signals = msix_signals(None, Some(fx.lad.as_os_str()));
    for with_parent in [false, true] {
        if with_parent {
            fs::create_dir_all(fx.local_state.parent().unwrap()).unwrap();
        }
        let before = tree(fx.tmp.path());
        assert_eq!(
            locate_app_profile(&signals, &fx.exe, None),
            AppProfile::RootMissing {
                root: fx.local_state.clone()
            },
            "{with_parent}"
        );
        assert_eq!(tree(fx.tmp.path()), before);
    }
}

#[test]
fn locate_is_unlocatable_when_the_root_is_unusable() {
    let fx = fixture("ud-pkg-locate-unusable");
    let elsewhere = fx.tmp.child("elsewhere");
    let before = tree(fx.tmp.path());
    for lad in [None, Some(OsStr::new("rel"))] {
        for profile_env in [None, Some(elsewhere.as_os_str())] {
            let signals = msix_signals(None, lad);
            let (answer, events) = capture(|| locate_app_profile(&signals, &fx.exe, profile_env));
            assert_eq!(answer, AppProfile::Unlocatable, "{lad:?} {profile_env:?}");
            assert_unavailable_once(&events);
        }
    }
    assert_eq!(tree(fx.tmp.path()), before);
}

/// 環境変数 2 つのどちらかだけを `value` にした（`AREKA_USER_ROOT`, `AREKA_PROFILE_DIR`）。もう片方は `other`。
fn env_pair<'a>(
    var: &str,
    value: &'a Path,
    other: Option<&'a Path>,
) -> (Option<&'a OsStr>, Option<&'a OsStr>) {
    let (value, other) = (Some(value.as_os_str()), other.map(Path::as_os_str));
    if var == USER_ROOT_ENV {
        (value, other)
    } else {
        (other, value)
    }
}

/// 入れ先そのもの・その下のまだ無いフォルダ・ジャンクション経由。もう片方が使える値でも止まる。
#[test]
fn an_env_var_inside_the_install_folder_stops_before_anything_is_made() {
    let fx = fixture("ud-pkg-inside");
    fs::create_dir_all(profile(&fx.exe)).unwrap();
    fs::write(profile(&fx.exe).join("sylphya.toml"), "beside = 1").unwrap();
    fs::create_dir_all(fx.local_state.parent().unwrap()).unwrap();
    let link = fx.tmp.child("link");
    junction(&link, &fx.exe);
    let usable = fx.tmp.child("usable");
    let before = tree(fx.tmp.path());

    for var in [USER_ROOT_ENV, PROFILE_DIR_ENV] {
        for dir in [
            fx.exe.clone(),
            fx.exe.join("new").join("deeper"),
            link.join("new"),
        ] {
            for other in [None, Some(usable.as_path())] {
                let (user_root, profile_env) = env_pair(var, &dir, other);
                let signals = msix_signals(user_root, Some(fx.lad.as_os_str()));

                let (layout, events) = establish_logged(&signals, &fx.exe, profile_env);
                assert_eq!(layout.user_root, None);
                assert_eq!(
                    layout.unusable,
                    Some(UnusableRoot::InsideInstall {
                        var,
                        dir: dir.clone()
                    })
                );
                assert_eq!(app_profile_dir(profile_env, &layout, Some(&fx.exe)), None);
                assert_unavailable_once(&events);
                let error = logged(&events, "user_root_unavailable")[0];
                assert_eq!(error.field_str("error"), Some("env_inside_install"));
                assert_eq!(error.field_str("var"), Some(var));
                assert_eq!(
                    error.field("value"),
                    Some(dir.display().to_string().as_str())
                );

                let (answer, events) =
                    capture(|| locate_app_profile(&signals, &fx.exe, profile_env));
                assert_eq!(answer, AppProfile::Unlocatable, "{var} {dir:?}");
                assert_unavailable_once(&events);

                let layout = establish_readonly_from(&signals, Some(&fx.exe));
                assert_eq!(layout.unusable, None, "読み取りだけの走りは止めない");

                assert_eq!(tree(fx.tmp.path()), before, "{var} {dir:?}: 何も作らない");
            }
        }
    }
}

/// 2 つとも入れ先の中なら `AREKA_USER_ROOT` を答える。置き場も決められないときも、環境変数の名前を答える。
#[test]
fn the_first_env_var_inside_the_install_folder_is_named() {
    let fx = fixture("ud-pkg-inside-first");
    let (a, b) = (fx.exe.join("a"), fx.exe.join("b"));
    let inside = |var, dir: &Path| {
        Some(UnusableRoot::InsideInstall {
            var,
            dir: dir.to_path_buf(),
        })
    };
    let both = msix_signals(Some(a.as_os_str()), Some(fx.lad.as_os_str()));
    let layout = establish_from(&both, Some(&fx.exe), Some(b.as_os_str()));
    assert_eq!(layout.unusable, inside(USER_ROOT_ENV, &a));

    let layout = establish_from(
        &msix_signals(None, None),
        Some(&fx.exe),
        Some(b.as_os_str()),
    );
    assert_eq!(layout.unusable, inside(PROFILE_DIR_ENV, &b));
}

/// 名前の頭だけが入れ先（`exe`）と同じ隣のフォルダは使える。
#[test]
fn a_next_door_folder_with_the_same_name_head_is_usable() {
    for var in [USER_ROOT_ENV, PROFILE_DIR_ENV] {
        let fx = fixture("ud-pkg-next-door");
        fs::create_dir_all(&fx.local_state).unwrap();
        let next = fx.tmp.child("exe2");
        let (user_root, profile_env) = env_pair(var, &next, None);
        let signals = msix_signals(user_root, Some(fx.lad.as_os_str()));
        let layout = establish_from(&signals, Some(&fx.exe), profile_env);
        assert_eq!(layout.unusable, None, "{var}");
        let expected = if var == USER_ROOT_ENV {
            profile(&next)
        } else {
            next.clone()
        };
        assert_eq!(
            app_profile_dir(profile_env, &layout, Some(&fx.exe)),
            Some(expected.clone())
        );
        assert_eq!(
            locate_app_profile(&signals, &fx.exe, profile_env),
            AppProfile::Ready(expected)
        );
    }
}

/// zip 版の起動では、環境変数が実行ファイルのフォルダの中を指しても使う。
#[test]
fn a_zip_run_may_point_inside_the_exe_folder() {
    let fx = fixture("ud-zip-inside");
    let dir = fx.exe.join("data");
    for var in [PROFILE_DIR_ENV, USER_ROOT_ENV] {
        let (user_root, profile_env) = env_pair(var, &dir, None);
        let signals = Signals {
            package: PackageRun::UNPACKAGED,
            ..msix_signals(user_root, Some(fx.lad.as_os_str()))
        };
        let (layout, events) = establish_logged(&signals, &fx.exe, profile_env);
        assert_eq!(layout.unusable, None);
        assert!(logged(&events, "user_root_unavailable").is_empty());
        let expected = if var == USER_ROOT_ENV {
            assert_eq!(layout.user_root.as_ref().map(|r| &r.dir), Some(&dir));
            assert!(dir.is_dir());
            profile(&dir)
        } else {
            dir.clone()
        };
        assert_eq!(
            locate_app_profile(&signals, &fx.exe, profile_env),
            AppProfile::Ready(expected)
        );
    }
}

/// パッケージのフォルダに居て自分の identity が無い: 環境変数が使えても、壊れていても `NoIdentity`。
#[test]
fn locate_answers_no_identity_before_reading_the_env_vars() {
    let fx = fixture("ud-pkg-no-identity");
    let usable = fx.tmp.child("usable");
    let inside = fx.exe.join("new");
    let before = tree(fx.tmp.path());
    for why in [
        ZipWhy::NoIdentity,
        ZipWhy::Foreign {
            full_name: "Claude_1.0.0.0_x64__xyz".to_owned(),
        },
        ZipWhy::Unreadable {
            call: "GetCurrentPackageFullName",
            code: 5,
        },
    ] {
        for env in [
            None,
            Some(usable.as_os_str()),
            Some(inside.as_os_str()),
            Some(OsStr::new("rel")),
        ] {
            let signals = Signals {
                package: PackageRun::Zip {
                    why: why.clone(),
                    in_package_folder: true,
                },
                ..msix_signals(env, Some(fx.lad.as_os_str()))
            };
            let (answer, events) = capture(|| locate_app_profile(&signals, &fx.exe, env));
            assert_eq!(answer, AppProfile::NoIdentity, "{why:?} {env:?}");
            assert!(events.is_empty(), "記録は判定の側と呼び手が残す");
        }
    }
    assert_eq!(tree(fx.tmp.path()), before);
}
