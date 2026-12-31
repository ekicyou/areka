//! 起動の解決で、入れ先のゴーストを写せないときに止めるか飛ばすか。
//!
//! 写しは本番と同じ口（`user_root::writable_ghost_with`）で行い、守る側だけを値で渡す。
//! 根は `TempPath::under_target`。

use super::roots_tests::resolved;
use super::*;
use crate::alert::{AlertScene, alert_text};
use crate::boot_request::BootRequest;
use crate::boot_resolve::boot_resolve_tests::{
    assert_one_event, count_event, events_named, no_pick, put_ghost,
};
use crate::boot_resolve::{DEFAULT_BALLOON_FOLDER, DEFAULT_GHOST_FOLDER};
use crate::package::InstallSide;
use crate::readonly::tests::tree;
use crate::roots::user_root::{CopyRefused, writable_ghost_with};
use areka_ghost::{BasewareRoot, BasewareRoots};
use areka_interface::seat_current::GhostRoute;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots, store::fs_backend};
use log_capture_kit::{CapturedEvent, capture};
use std::cell::RefCell;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use temp_path_kit::TempPath;

thread_local! {
    /// 写す口へ渡す値（読み取りだけか・入れ先）。
    static RUN: RefCell<(bool, PathBuf)> = const { RefCell::new((false, PathBuf::new())) };
}

fn sealed_copy(roots: &BasewareRoots, dir: &Path) -> Result<PathBuf, CopyRefused> {
    let (readonly, exe) = RUN.with(|r| r.borrow().clone());
    let side = InstallSide::Sealed { dir: exe.clone() };
    writable_ghost_with(readonly, &side, roots, Some(&exe), dir)
}

/// 入れ先 `exe`（既定のゴーストと `g2` と既定のバルーン）と、空の書ける根 `user`。
struct Fixture {
    tmp: TempPath,
    user: PathBuf,
    exe: PathBuf,
}

fn fixture(label: &str) -> Fixture {
    let tmp = TempPath::under_target(label);
    let (user, exe) = (tmp.child("user"), tmp.child("exe"));
    std::fs::create_dir_all(&user).expect("フォルダを組む");
    for folder in [DEFAULT_GHOST_FOLDER, "g2"] {
        put_ghost(&exe, folder, "");
    }
    let balloon = exe.join("balloon").join(DEFAULT_BALLOON_FOLDER);
    std::fs::create_dir_all(&balloon).expect("フォルダを組む");
    std::fs::write(balloon.join("descript.txt"), "charset,UTF-8\n").expect("descript");
    Fixture { tmp, user, exe }
}

impl Fixture {
    fn boot(
        &self,
        readonly: bool,
        request: &BootRequest,
    ) -> (Result<BootResolved, AlertScene>, Vec<CapturedEvent>) {
        RUN.with(|r| *r.borrow_mut() = (readonly, self.exe.clone()));
        let roots = BasewareRoots::new(vec![
            BasewareRoot::user_root(self.user.clone(), false),
            BasewareRoot::new(self.exe.clone()),
        ]);
        capture(|| {
            resolve_boot_with(
                Ok(resolved(&roots)),
                request,
                &self.tmp.child("app-profile"),
                no_pick,
                sealed_copy,
            )
        })
    }

    fn copied(&self, folder: &str) -> PathBuf {
        self.user.join("ghost").join(folder)
    }

    /// 写し先の親をファイルにして、どの写しも失敗させる。
    fn block_copies(&self) {
        std::fs::write(self.user.join("ghost"), "x").expect("ファイルを置く");
    }
}

#[test]
fn refused_first_ghost_stops_the_boot_and_names_the_copy_destination() {
    let f = fixture("cfg-guard-first");
    f.block_copies();
    let before = tree(&f.exe);
    let (got, events) = f.boot(false, &BootRequest::default());
    let (title, body) = alert_text(&got.map(|_| ()).expect_err("起動を止める"));
    assert_eq!(title, "areka を起動できません");
    let place = f.copied(DEFAULT_GHOST_FOLDER);
    assert!(
        body.contains(&format!("置き場: {}\n", place.display())),
        "{body}"
    );
    assert!(
        body.contains("理由: 同梱のゴーストを置き場へ写せませんでした"),
        "{body}"
    );
    assert_one_event(&events, "install_folder_refused", tracing::Level::ERROR);
    assert_eq!(count_event(&events, "ghost_resolved"), 0);
    assert_eq!(tree(&f.exe), before);
}

#[test]
fn refused_second_ghost_is_skipped_and_the_first_boots() {
    let f = fixture("cfg-guard-second");
    let app = f.tmp.child("app-profile");
    assert_eq!(
        areka_sylphya::save_scope(
            PersistScope::App,
            &ScopeRoots {
                app: Some(app),
                ..ScopeRoots::default()
            },
            &fs_backend(),
            vec![(PersistKey::LastGhost, format!("{DEFAULT_GHOST_FOLDER}|g2"))],
        ),
        PersistOutcome::Saved
    );
    let locked = f.exe.join("ghost").join("g2").join("locked.txt");
    std::fs::write(&locked, "x").expect("ファイルを置く");
    let before = tree(&f.exe);
    // 共有なしで開いたままにして、`g2` の写しだけを失敗させる。
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&locked)
        .expect("開く");
    let (got, events) = f.boot(false, &BootRequest::default());
    drop(held);
    let (cfg, ghost, _, _, _, restore) = got.expect("1 体目は起こす");
    assert_eq!(ghost.dir, f.copied(DEFAULT_GHOST_FOLDER));
    assert_eq!(cfg.ghost_root, ghost.dir);
    assert!(restore.is_empty(), "{restore:?}");
    let skipped = events_named(&events, "restore_skipped");
    assert_eq!(skipped.len(), 1, "{events:?}");
    assert_eq!(skipped[0].level, tracing::Level::WARN);
    assert_eq!(skipped[0].field_str("reason"), Some("copy_refused"));
    assert_eq!(skipped[0].field("ghost"), Some("g2"));
    assert_eq!(tree(&f.exe), before);
}

#[test]
fn ghost_option_by_name_boots_the_copy() {
    let f = fixture("cfg-guard-name");
    let before = tree(&f.exe);
    let request = BootRequest {
        ghost: Some("g2".to_owned()),
        ..BootRequest::default()
    };
    let (got, _) = f.boot(false, &request);
    let (_, ghost, _, _, _, _) = got.expect("決まる");
    assert_eq!(
        (ghost.route, ghost.dir),
        (GhostRoute::Pointed, f.copied("g2"))
    );
    assert_eq!(tree(&f.exe), before);
}

#[test]
fn readonly_boots_the_original_without_copying() {
    let f = fixture("cfg-guard-readonly");
    let (got, events) = f.boot(true, &BootRequest::default());
    let (_, ghost, _, _, _, _) = got.expect("決まる");
    assert_eq!(ghost.dir, f.exe.join("ghost").join(DEFAULT_GHOST_FOLDER));
    assert!(tree(&f.user).is_empty());
    assert_eq!(count_event(&events, "install_folder_refused"), 0);
}
