//! MSIX 版の起動の判断（`decide`）・準備（`establish_from`・`establish_readonly_from`）・
//! 記憶の置き場を決めるだけの口（`locate_app_profile`）の決定論テスト。
//! `Signals` を注入し、本物の identity・環境変数・`%LOCALAPPDATA%` に触れない。根はすべて `target\` の下。

use super::*;
use crate::test_support::{logged, profile, tree};
use crate::{PackageIdentity, UnusableRoot, app_profile_dir, package_data_dir};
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
