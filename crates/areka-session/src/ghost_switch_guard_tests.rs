//! 入れ先を守る走りの切替の決定論テスト（写してから送る・写せなければ今のゴーストを続ける）。
//!
//! 写しの失敗は、作業の棚（`<書ける根>\.copy-work`）をファイルにして起こす。木は `target\` の下だけに作る。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use areka_ghost::BasewareRoot;
use areka_placement::seat::SeatMapForTest as _;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::*;
use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event};
use crate::ghost_seats_test_support::{seat_for_test, session_for_test};
use crate::ghost_session::GhostSession;
use crate::ghost_switch_test_support::boot_context;
use crate::package::InstallSide;
use crate::readonly::{ReadOnlyRun, tests::tree};
use areka_interface::switch_in_flight::SwitchTarget;

/// 同梱の `A`・`B` を持つ入れ先 `exe` と、写し済みの `A` を持つ書ける根 `user`。今のゴーストは写しの `A`。
struct Rig {
    _tmp: TempPath,
    user: PathBuf,
    exe: PathBuf,
    world: World,
    rx: Receiver<KanadeMsg>,
}

fn put_ghost(root: &Path, folder: &str) {
    let master = root.join("ghost").join(folder).join("ghost").join("master");
    std::fs::create_dir_all(&master).unwrap();
    std::fs::write(
        master.join("descript.txt"),
        format!("charset,UTF-8\nname,{folder}\n"),
    )
    .unwrap();
}

fn rig(label: &str, side: impl FnOnce(&Path) -> InstallSide) -> Rig {
    let tmp = TempPath::under_target(label);
    let (user, exe) = (tmp.child("user"), tmp.child("exe"));
    put_ghost(&user, "A");
    put_ghost(&exe, "A");
    put_ghost(&exe, "B");
    let mut ctx = boot_context(&BasewareRoot::new(user.clone()), "A");
    ctx.roots = BasewareRoots::new(vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ]);
    let (tx, rx) = mpsc::channel();
    let mut world = World::new();
    world.insert_resource(ctx);
    world.insert_resource(side(&exe));
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), user.join("ghost").join("A")),
    );
    Rig {
        _tmp: tmp,
        user,
        exe,
        world,
        rx,
    }
}

fn sealed(exe: &Path) -> InstallSide {
    InstallSide::Sealed {
        dir: exe.to_path_buf(),
    }
}

impl Rig {
    fn block_copies(&self) {
        std::fs::write(self.user.join(".copy-work"), "x").unwrap();
    }

    fn switch(&mut self, folder: &str) -> SwitchVerdict {
        request_ghost_switch(
            &mut self.world,
            GhostSeatId::FIRST,
            SwitchRequest {
                ghost: GhostSpec::Folder(folder.to_owned()),
                raise_event: true,
                origin: ChangeOrigin::Manual,
                boot_event: None,
            },
        )
    }

    fn sent_dirs(&self) -> Vec<PathBuf> {
        self.rx
            .try_iter()
            .map(|m| match m {
                KanadeMsg::ChangeGhost(req) => PathBuf::from(req.target.dir),
                _ => panic!("切替の要求以外が送られた"),
            })
            .collect()
    }

    fn reserved_dir(&self) -> Option<PathBuf> {
        self.world
            .first_seat_map::<SwitchInFlight>()
            .map(|f| f.target.dir.clone())
    }
}

#[test]
fn a_refused_copy_keeps_the_current_ghost_and_leaves_no_reservation() {
    let mut r = rig("switch-guard-refused", sealed);
    r.block_copies();
    let install = tree(&r.exe);

    let (verdict, events) = capture(|| r.switch("B"));

    assert_eq!(verdict, SwitchVerdict::CopyRefused, "{events:?}");
    assert_eq!(r.sent_dirs(), Vec::<PathBuf>::new(), "kanade に届かない");
    assert_eq!(r.reserved_dir(), None);
    assert!(session_for_test(&r.world).is_some(), "今のゴーストは続く");
    assert_one_event(&events, "user_data_copy_failed", tracing::Level::ERROR);
    assert_one_event(&events, "ghost_switch_copy_refused", tracing::Level::WARN);
    assert_eq!(count_event(&events, "ghost_switch_requested"), 0);
    assert_eq!(tree(&r.exe), install);

    std::fs::remove_file(r.user.join(".copy-work")).unwrap();
    assert_eq!(r.switch("B"), SwitchVerdict::Accepted, "断りは後に残らない");
}

#[test]
fn a_sealed_switch_copies_first_and_reserves_the_copy() {
    let mut r = rig("switch-guard-copied", sealed);
    let install = tree(&r.exe);

    let (verdict, events) = capture(|| r.switch("B"));

    let copied = r.user.join("ghost").join("B");
    assert_eq!(verdict, SwitchVerdict::Accepted, "{events:?}");
    assert_eq!(r.sent_dirs(), vec![copied.clone()]);
    assert_eq!(r.reserved_dir(), Some(copied.clone()));
    assert_eq!(tree(&copied), tree(&r.exe.join("ghost").join("B")));
    let copy = r.world.first_seat_map::<SwitchInFlight>().map(|f| &f.copy);
    assert!(
        matches!(
            copy,
            Some(areka_interface::switch_in_flight::SwitchCopy::None)
        ),
        "背景で写す物は残らない: {copy:?}"
    );
    let at = |name: &str| {
        events
            .iter()
            .position(|e| e.field_str("event") == Some(name))
            .unwrap_or_else(|| panic!("{name} が無い: {events:?}"))
    };
    assert!(at("user_data_copied") < at("ghost_switch_requested"));
    assert_eq!(tree(&r.exe), install);
}

/// 読み直し（受理を直に呼ぶ）と、上書き・更新の後の同じゴーストへの切替は、写せない置き場でも受理する。
#[test]
fn a_ghost_already_in_the_user_root_is_switched_without_a_copy() {
    for direct in [true, false] {
        let mut r = rig("switch-guard-same", sealed);
        r.block_copies();
        let current = r.user.join("ghost").join("A");

        let (verdict, events) = capture(|| {
            if !direct {
                return r.switch("A");
            }
            let target = SwitchTarget {
                dir: current.clone(),
                folder: "A".to_owned(),
                name: "A".to_owned(),
                sakura_name: None,
            };
            let req = SwitchRequest {
                ghost: GhostSpec::Folder("A".to_owned()),
                raise_event: false,
                origin: ChangeOrigin::Automatic,
                boot_event: None,
            };
            accept_switch(&mut r.world, GhostSeatId::FIRST, target, req)
        });

        assert_eq!(verdict, SwitchVerdict::Accepted, "{direct}: {events:?}");
        assert_eq!(r.reserved_dir(), Some(current));
        assert_eq!(count_event(&events, "user_data_copied"), 0);
        assert_eq!(count_event(&events, "user_data_copy_failed"), 0);
    }
}

/// 守らない走りと読み取りだけの走りは、受理の前に写さず、元のフォルダで予約を立てる。
#[test]
fn an_open_or_readonly_switch_does_not_copy_before_accepting() {
    for readonly in [false, true] {
        let mut r = rig("switch-guard-open", |exe| {
            if readonly {
                sealed(exe)
            } else {
                InstallSide::Open
            }
        });
        if readonly {
            r.world.insert_resource(ReadOnlyRun);
        }
        r.block_copies();
        let bundled = r.exe.join("ghost").join("B");

        let (verdict, events) = capture(|| r.switch("B"));

        assert_eq!(verdict, SwitchVerdict::Accepted, "{readonly}: {events:?}");
        assert_eq!(r.sent_dirs(), vec![bundled.clone()]);
        assert_eq!(r.reserved_dir(), Some(bundled));
        assert_eq!(count_event(&events, "user_data_copy_failed"), 0);
        assert_eq!(count_event(&events, "install_folder_refused"), 0);
    }
}
