//! 入れ先を使う答えを断る 1 段の試験。
//!
//! 写しの失敗は、写し先の親（`<書ける根>\ghost`）をファイルにして起こす。木は `target\` の下だけに作る。

use super::*;
use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event};
use crate::readonly::tests::tree;
use std::fs;
use temp_path_kit::TempPath;

struct Fixture {
    tmp: TempPath,
    user: PathBuf,
    exe: PathBuf,
    bundled: PathBuf,
    sealed: InstallSide,
}

fn fixture(label: &str) -> Fixture {
    let tmp = TempPath::under_target(label);
    let (user, exe) = (tmp.child("user"), tmp.child("exe"));
    let bundled = exe.join("ghost").join("emo2");
    fs::create_dir_all(&user).unwrap();
    fs::create_dir_all(&bundled).unwrap();
    fs::write(bundled.join("a.txt"), "bundled").unwrap();
    Fixture {
        sealed: InstallSide::Sealed { dir: exe.clone() },
        tmp,
        user,
        exe,
        bundled,
    }
}

impl Fixture {
    fn block_copies(&self) {
        fs::write(self.user.join("ghost"), "x").unwrap();
    }

    fn marked(&self) -> BasewareRoots {
        BasewareRoots::new(vec![
            BasewareRoot::user_root(self.user.clone(), false),
            BasewareRoot::new(self.exe.clone()),
        ])
    }

    fn unmarked(&self) -> BasewareRoots {
        BasewareRoots::new(vec![BasewareRoot::new(self.exe.clone())])
    }

    fn copy(&self, side: &InstallSide, roots: &BasewareRoots) -> Result<PathBuf, CopyRefused> {
        copy_or_refuse(
            side,
            roots,
            Some(&self.exe),
            StoreKind::Ghost,
            &self.bundled,
        )
    }
}

#[test]
fn a_failed_copy_is_refused_when_sealed_and_falls_back_when_open() {
    let f = fixture("ur-guard-fail");
    f.block_copies();
    let before = tree(&f.exe);

    let (sealed, events) = log_capture_kit::capture(|| f.copy(&f.sealed, &f.marked()));
    assert_eq!(
        sealed,
        Err(CopyRefused {
            dir: f.bundled.clone(),
            to: f.user.join("ghost").join("emo2"),
        })
    );
    assert_one_event(&events, "user_data_copy_failed", tracing::Level::ERROR);
    assert_one_event(&events, "install_folder_refused", tracing::Level::ERROR);

    let (open, events) = log_capture_kit::capture(|| f.copy(&InstallSide::Open, &f.marked()));
    assert_eq!(open, Ok(f.bundled.clone()));
    assert_one_event(&events, "user_data_copy_failed", tracing::Level::ERROR);
    assert_eq!(count_event(&events, "install_folder_refused"), 0);

    assert_eq!(tree(&f.exe), before);
}

#[test]
fn a_successful_copy_is_used_when_sealed() {
    let f = fixture("ur-guard-copied");
    let before = tree(&f.exe);
    let (got, events) = log_capture_kit::capture(|| f.copy(&f.sealed, &f.marked()));
    let copied = f.user.join("ghost").join("emo2");
    assert_eq!(got, Ok(copied.clone()));
    assert_eq!(fs::read_to_string(copied.join("a.txt")).unwrap(), "bundled");
    assert_eq!(count_event(&events, "install_folder_refused"), 0);
    assert_eq!(tree(&f.exe), before);
}

#[test]
fn roots_without_the_user_mark_are_not_refused() {
    let f = fixture("ur-guard-unmarked");
    let (got, events) = log_capture_kit::capture(|| f.copy(&f.sealed, &f.unmarked()));
    assert_eq!(got, Ok(f.bundled.clone()));
    assert_eq!(count_event(&events, "install_folder_refused"), 0);
}

/// 写しの要らない答え（一時の置き場のゴーストなど）も、入れ先の中なら断り、同じ名前の写し先を答える。
#[test]
fn a_folder_that_is_never_copied_is_refused_inside_the_install_folder() {
    let f = fixture("ur-guard-loose");
    let loose = f.exe.join("loose");
    fs::create_dir_all(&loose).unwrap();
    let got = copy_or_refuse(
        &f.sealed,
        &f.marked(),
        Some(&f.exe),
        StoreKind::Ghost,
        &loose,
    );
    assert_eq!(
        got,
        Err(CopyRefused {
            dir: loose,
            to: f.user.join("ghost").join("loose"),
        })
    );
}

#[test]
fn refusal_covers_the_install_folder_and_below_in_any_spelling() {
    let f = fixture("ur-guard-spelling");
    let roots = f.marked();
    let refuses = |dir: &Path| refuses_install_folder(&f.sealed, &roots, dir);
    let verbatim = PathBuf::from(format!(r"\\?\{}", f.bundled.display()));
    for dir in [&f.exe, &f.bundled, &f.exe.join("not-yet"), &verbatim] {
        assert!(refuses(dir), "{}", dir.display());
    }
    for dir in [&f.tmp.child("exe2"), &f.user] {
        assert!(!refuses(dir), "{}", dir.display());
    }
    assert!(!refuses_install_folder(
        &InstallSide::Open,
        &roots,
        &f.bundled
    ));
}
