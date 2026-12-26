//! 置き場が使えないときに起動を止める判断の試験。

use std::path::PathBuf;

use areka_user_data::{Layout, Reason, Unlocatable, UnusableRoot};

use super::*;
use crate::alert::alert_text;

fn layout(unusable: Option<UnusableRoot>) -> Layout {
    Layout {
        user_root: None,
        reason: Reason::Neither,
        unusable,
    }
}

/// 4 種の使えない形が、起動の時点の告知の文（題・置き場・理由）になる。
fn told(unusable: UnusableRoot, place: &str, reason: &str) {
    let failure = check_user_root_of(&layout(Some(unusable))).expect_err("起動を止める");
    assert_eq!(failure.scope, PersistScope::App);
    assert!(failure.keys.is_empty());
    let (title, body) = alert_text(&AlertScene::MemoryWrite {
        failure,
        moment: WriteMoment::Boot,
    });
    assert_eq!(title, "areka を起動できません");
    assert!(body.contains(&format!("置き場: {place}\n")), "{body}");
    assert!(body.contains(&format!("理由: {reason}\n")), "{body}");
}

#[test]
fn local_app_data_unusable_has_no_place() {
    for error in [
        Unlocatable::LocalAppDataMissing,
        Unlocatable::LocalAppDataRelative {
            value: PathBuf::from("rel"),
        },
    ] {
        told(
            UnusableRoot::Unlocatable(error),
            "決まっていません",
            "記憶の置き場が決まっていません",
        );
    }
}

#[test]
fn missing_package_folder_names_the_place() {
    told(
        UnusableRoot::Unlocatable(Unlocatable::PackageFolderMissing {
            dir: PathBuf::from(r"C:\pkg\LocalState"),
        }),
        r"C:\pkg\LocalState",
        "パッケージ専用のフォルダがありません。",
    );
}

#[test]
fn create_failure_names_the_place_and_the_os_error() {
    told(
        UnusableRoot::CreateFailed {
            dir: PathBuf::from(r"C:\pkg\LocalState"),
            error: "os error 5".to_owned(),
        },
        r"C:\pkg\LocalState",
        "os error 5",
    );
}

#[test]
fn env_inside_the_install_folder_names_the_variable() {
    told(
        UnusableRoot::InsideInstall {
            var: "AREKA_PROFILE_DIR",
            dir: PathBuf::from(r"C:\install\profile"),
        },
        r"C:\install\profile",
        "環境変数 AREKA_PROFILE_DIR が areka の入れ先の中を指しています。入れ先の中は使えません。",
    );
}

#[test]
fn usable_layout_passes() {
    assert_eq!(check_user_root_of(&layout(None)), Ok(()));
}
