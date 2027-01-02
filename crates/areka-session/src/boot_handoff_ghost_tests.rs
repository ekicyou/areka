//! 受け取ったゴーストの指定を席か呼び出しへ結び付ける決定論テスト（偽の kanade・置き場は本物のフォルダ）。

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_ghost::catalog_roots::Aliases;
use areka_ghost::{BasewareRoot, BasewareRoots};
use areka_interface::boot_context::BootContext;
use areka_interface::seat_closing::{CloseScope, SeatClosing};
use areka_interface::skin::SkinKind;
use areka_interface::swap_board::SwapBoard;
use areka_kanade::{KanadeMsg, KanadeNotice};
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::ecs::world::tick_waker::testing;

use super::*;
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_swap::enter_for_test;
use crate::ghost_switch_test_support::boot_context;
use crate::reload::test_support::{plant_ghost_switch, plant_reload, plant_skin_switch};

struct Seat {
    kanade: Receiver<KanadeMsg>,
    _notices: Sender<KanadeNotice>,
}

struct Rig {
    world: World,
    /// 起きた順。
    seats: Vec<Seat>,
    tmp: TempPath,
}

/// `descript.txt` の名前が `<フォルダ名>name` のゴーストを `store` に置く。
fn ghost(store: &Path, folder: &str) -> PathBuf {
    let dir = store.join(folder);
    let master = dir.join("ghost").join("master");
    fs::create_dir_all(&master).unwrap();
    let text = format!("charset,UTF-8\nname,{folder}name\n");
    fs::write(master.join("descript.txt"), text).unwrap();
    dir
}

impl Rig {
    /// 置き場 `root\ghost` に `stored` のゴーストが在り、まだ誰も動いていない World。
    fn new(stored: &[&str]) -> Self {
        let tmp = TempPath::under_target("boot-handoff-ghost");
        let root = BasewareRoot::new(tmp.child("root"));
        fs::create_dir_all(root.ghost_store()).unwrap();
        for folder in stored {
            ghost(&root.ghost_store(), folder);
        }
        let mut world = World::new();
        world.init_resource::<SeatClosing>();
        world.init_resource::<SwapBoard>();
        world.insert_resource(boot_context(&root, "A"));
        Self {
            world,
            seats: Vec::new(),
            tmp,
        }
    }

    fn store(&self) -> PathBuf {
        self.tmp.child("root").join("ghost")
    }

    fn set_roots(&mut self, roots: BasewareRoots) {
        self.world.resource_mut::<BootContext>().roots = roots;
    }

    /// フォルダ `dir` のゴーストを席に据える。
    fn run(&mut self, dir: PathBuf) -> GhostSeatId {
        let (kanade_tx, kanade) = mpsc::channel();
        let (notice_tx, notices) = mpsc::channel();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let id = add_seat_for_test(
            &mut self.world,
            SeatFixture {
                name: name.clone(),
                sakura_name: name,
                ghost_dir: dir,
                kanade: kanade_tx,
                notices,
                scopes: vec![0],
            },
        );
        self.seats.push(Seat {
            kanade,
            _notices: notice_tx,
        });
        id
    }

    fn run_stored(&mut self, folder: &str) -> GhostSeatId {
        self.run(self.store().join(folder))
    }

    fn serve_path(&mut self, path: impl Into<PathBuf>) -> GhostServed {
        serve_ghost_point(&mut self.world, &GhostPoint::Path(settle(&path.into())))
    }

    fn serve_name(&mut self, name: &str) -> GhostServed {
        serve_ghost_point(&mut self.world, &GhostPoint::Name(name.to_owned()))
    }

    /// 席ごとに、頼まれたイベントの名前と引数。
    fn raised(&self) -> Vec<Vec<(String, Vec<String>)>> {
        let raises = |seat: &Seat| {
            seat.kanade
                .try_iter()
                .filter_map(|msg| match msg {
                    KanadeMsg::AwaitTalkGap { raise, .. } => raise,
                    _ => None,
                })
                .map(|raise| (raise.id, raise.references))
                .collect()
        };
        self.seats.iter().map(raises).collect()
    }

    /// 先頭の席だけが、`folder` のゴーストを手動で呼ぶ `OnGhostCalling` を頼まれている。
    #[track_caller]
    fn assert_called_by(&self, caller: usize, folder: &str) {
        for (i, raised) in self.raised().into_iter().enumerate() {
            if i != caller {
                assert!(raised.is_empty(), "席 {i}: {raised:?}");
                continue;
            }
            let [(id, refs)] = &raised[..] else {
                panic!("席 {i}: {raised:?}");
            };
            assert_eq!(id, "OnGhostCalling");
            assert_eq!(refs[1], "manual");
            assert_eq!(refs[2], format!("{folder}name"));
        }
    }

    #[track_caller]
    fn assert_nobody_called(&self) {
        assert!(self.raised().iter().all(Vec::is_empty));
    }
}

/// 席の終了を受け付けた状態にする。
fn close(rig: &mut Rig, seat: GhostSeatId) {
    let mut closing = rig.world.resource_mut::<SeatClosing>();
    closing.accept(seat, CloseScope::One, false);
}

fn called(folder: &str) -> GhostServed {
    GhostServed::Called {
        folder: folder.to_owned(),
    }
}

fn not_served(reason: &'static str) -> GhostServed {
    GhostServed::NotServed { reason }
}

#[test]
fn a_stored_ghost_is_called_from_the_front_seat_by_path_or_name() {
    for by_path in [true, false] {
        let mut rig = Rig::new(&["A", "B", "C"]);
        rig.run_stored("A");
        rig.run_stored("B");

        let served = if by_path {
            rig.serve_path(rig.store().join("C"))
        } else {
            rig.serve_name("Cname")
        };

        assert_eq!(served, called("C"), "パス={by_path}");
        rig.assert_called_by(0, "C");
    }
}

#[test]
fn a_closing_first_seat_is_not_the_caller() {
    let mut rig = Rig::new(&["A", "B", "C"]);
    let a = rig.run_stored("A");
    rig.run_stored("B");
    close(&mut rig, a);

    assert_eq!(rig.serve_name("C"), called("C"));
    rig.assert_called_by(1, "C");
}

#[test]
fn a_running_ghost_is_answered_with_its_seat() {
    let mut rig = Rig::new(&["A", "B"]);
    rig.run_stored("A");
    let b = rig.run_stored("B");
    let store = rig.store();

    for spelling in [
        store.join("B"),
        store.join("B").to_string_lossy().to_uppercase().into(),
        format!("{}\\", store.join("B").display()).into(),
        store.join("A").join("..").join("b"),
    ] {
        assert_eq!(
            rig.serve_path(&spelling),
            GhostServed::Running(b),
            "{spelling:?}"
        );
    }
    assert_eq!(rig.serve_name("Bname"), GhostServed::Running(b));
    assert_eq!(rig.serve_name("b"), GhostServed::Running(b));
    rig.assert_nobody_called();
}

/// 動いているかの問いは、扱う側と同じ席を答え、何も頼まず、記録も残さない。
#[test]
fn asking_for_the_running_seat_changes_nothing() {
    let mut rig = Rig::new(&["A", "B", "C"]);
    let a = rig.run_stored("A");
    let b = rig.run_stored("B");
    let x = rig.run(ghost(&rig.tmp.child("elsewhere"), "X"));
    enter_for_test(&mut rig.world, a);
    let path = |dir: PathBuf| GhostPoint::Path(dir);
    let name = |name: &str| GhostPoint::Name(name.to_owned());

    for (point, seat) in [
        (path(rig.store().join("B")), Some(b)),
        (name("Bname"), Some(b)),
        (path(rig.tmp.child("elsewhere").join("X")), Some(x)),
        (name("Xname"), None),
        (path(rig.store().join("C")), None),
        (name("C"), None),
        (name("nobody"), None),
    ] {
        let (found, events) = capture(|| running_seat(&rig.world, &point));
        assert_eq!(found, seat, "{point:?}");
        assert!(events.is_empty(), "{events:?}");
    }
    rig.assert_nobody_called();
}

#[test]
fn a_running_ghost_outside_the_stores_is_found_by_its_folder_only() {
    let mut rig = Rig::new(&["A"]);
    rig.run_stored("A");
    let elsewhere = rig.tmp.child("elsewhere");
    let dir = ghost(&elsewhere, "X");
    let x = rig.run(dir.clone());

    assert_eq!(rig.serve_path(dir), GhostServed::Running(x));
    assert_eq!(rig.serve_name("Xname"), not_served("not_found"));
    rig.assert_nobody_called();
}

/// 届かない所を指すパスで UI スレッドが止まらないよう、指定のパスは綴りのまま比べる。
#[test]
fn the_asked_path_is_not_resolved_on_the_disk() {
    let mut rig = Rig::new(&["A"]);
    rig.run_stored("A");
    let dir = ghost(&rig.tmp.child("elsewhere"), "X");
    rig.run(dir.clone());

    let roundabout = dir.join("..").join("X");
    let served = serve_ghost_point(&mut rig.world, &GhostPoint::Path(roundabout));
    assert_eq!(served, not_served("not_found"));
}

#[test]
fn a_ghost_outside_the_stores_is_not_found_and_adds_no_store() {
    let mut rig = Rig::new(&["A"]);
    rig.run_stored("A");
    let dir = ghost(&rig.tmp.child("elsewhere"), "X");
    let roots = rig.world.resource::<BootContext>().roots.clone();

    assert_eq!(rig.serve_path(dir), not_served("not_found"));
    assert_eq!(rig.serve_path(rig.store()), not_served("not_found"));
    assert_eq!(rig.serve_path(r"C:\"), not_served("not_found"));
    assert_eq!(rig.serve_name("nobody"), not_served("not_found"));
    assert_eq!(rig.world.resource::<BootContext>().roots, roots);
    rig.assert_nobody_called();
}

#[test]
fn a_ghost_outside_the_stores_is_not_taken_for_a_listed_one_of_the_same_folder_name() {
    let mut rig = Rig::new(&["A", "B", "C"]);
    rig.run_stored("A");
    rig.run_stored("B");
    let elsewhere = rig.tmp.child("elsewhere");

    for folder in ["B", "C"] {
        let served = rig.serve_path(ghost(&elsewhere, folder));
        assert_eq!(served, not_served("not_found"), "{folder}");
    }
    rig.assert_nobody_called();
}

/// 利用者ごとの置き場に写しが在れば、並びに載るのは写しだけ。元のパスは置き場の中のフォルダ名で写しを指す。
#[test]
fn the_original_path_of_a_copied_ghost_points_at_the_copy() {
    let mut rig = Rig::new(&["A", "B", "C"]);
    let user = BasewareRoot::new(rig.tmp.child("user"));
    let copied_b = ghost(&user.ghost_store(), "B");
    ghost(&user.ghost_store(), "C");
    let exe = BasewareRoot::new(rig.tmp.child("root"));
    rig.set_roots(BasewareRoots::new(vec![user, exe]));
    rig.run_stored("A");
    let b = rig.run(copied_b);

    assert_eq!(
        rig.serve_path(rig.store().join("B")),
        GhostServed::Running(b)
    );
    assert_eq!(rig.serve_path(rig.store().join("C")), called("C"));
    rig.assert_called_by(0, "C");
}

/// 並びに載るゴーストのフォルダは、置き場の外に在っても同じフォルダなら見つかる。
#[test]
fn a_listed_ghost_whose_folder_lies_outside_the_stores_is_found_by_its_folder() {
    let mut rig = Rig::new(&["A"]);
    rig.run_stored("A");
    let alias = ghost(&rig.tmp.child("elsewhere"), "X");
    let linked = ghost(&rig.tmp.child("linked"), "Y");
    let out = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .raw_arg(format!("\"{}\"", rig.store().join("Y").display()))
        .raw_arg(format!("\"{}\"", linked.display()))
        .output()
        .expect("cmd を起こせる");
    assert!(out.status.success(), "ジャンクションを作れない");
    let roots = rig.world.resource::<BootContext>().roots.clone();
    rig.set_roots(roots.with_aliases(Aliases {
        ghosts: vec![alias.clone()],
        ..Aliases::default()
    }));

    for (folder, path) in [("X", alias), ("Y", rig.store().join("Y")), ("Y", linked)] {
        assert_eq!(rig.serve_path(path), called(folder));
        rig.assert_called_by(0, folder);
        crate::ghost_call_progress::discard_for_exit(&mut rig.world);
    }
}

#[test]
fn a_special_name_is_read_as_a_plain_name() {
    for name in ["random", "sequential", "lastinstalled"] {
        let mut rig = Rig::new(&["A", "B"]);
        rig.run_stored("A");
        assert_eq!(rig.serve_name(name), not_served("not_found"), "{name}");
        rig.assert_nobody_called();

        ghost(&rig.store(), name);
        assert_eq!(rig.serve_name(name), called(name));
        rig.assert_called_by(0, name);
    }
}

#[test]
fn a_hidden_running_ghost_is_asked_to_be_displayed() {
    let _wakes = testing::lock();
    let mut rig = Rig::new(&["A", "B"]);
    let a = rig.run_stored("A");
    let b = rig.run_stored("B");
    enter_for_test(&mut rig.world, a);

    let (served, events) = capture(|| rig.serve_name("B"));
    assert_eq!(served, GhostServed::DisplaySwitched(b));
    let reserved = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_swap_switch_reserved"))
        .count();
    assert_eq!(reserved, 1, "{events:?}");
    assert_eq!(rig.serve_name("A"), GhostServed::Running(a));
    rig.assert_nobody_called();
}

#[test]
fn a_refused_display_switch_tells_the_reason() {
    let mut rig = Rig::new(&["A", "B"]);
    let a = rig.run_stored("A");
    let b = rig.run_stored("B");
    enter_for_test(&mut rig.world, a);
    crate::ghost_swap::mark_closing_for_test(&rig.world, b);

    assert_eq!(rig.serve_name("B"), not_served("target_stopped"));
}

/// 表示中の席が止まりかけなら、隠れた席を呼ぶ側にも、表示を替える側にも選ばない。
#[test]
fn a_closing_displayed_seat_leaves_no_front_seat() {
    let mut rig = Rig::new(&["A", "B", "C"]);
    let a = rig.run_stored("A");
    rig.run_stored("B");
    enter_for_test(&mut rig.world, a);
    close(&mut rig, a);

    assert_eq!(rig.serve_name("B"), not_served("no_front_seat"));
    assert_eq!(rig.serve_name("C"), not_served("no_front_seat"));
    rig.assert_nobody_called();
}

#[test]
fn a_closing_running_ghost_is_not_served() {
    let mut rig = Rig::new(&["A", "B"]);
    rig.run_stored("A");
    let b = rig.run_stored("B");
    close(&mut rig, b);

    let path = rig.store().join("B");
    assert_eq!(rig.serve_path(path), not_served("closing"));
    assert_eq!(rig.serve_name("B"), not_served("closing"));
    rig.assert_nobody_called();
}

#[test]
fn a_second_call_waits_for_the_first_one() {
    let mut rig = Rig::new(&["A", "B", "C"]);
    rig.run_stored("A");
    assert!(!call_blocked(&rig.world));

    assert_eq!(rig.serve_name("B"), called("B"));
    let (blocked, events) = capture(|| call_blocked(&rig.world));
    assert!(blocked);
    assert!(events.is_empty(), "{events:?}");

    assert_eq!(rig.serve_name("C"), not_served("busy"));
    rig.assert_called_by(0, "B");
}

#[test]
fn a_caller_in_the_middle_of_a_change_blocks_calls() {
    let plants: [(&str, fn(&mut World)); 3] = [
        ("switching", plant_ghost_switch),
        ("talk_gap_busy", plant_reload),
        ("talk_gap_busy", |world| {
            plant_skin_switch(world, SkinKind::Shell, Path::new("planted"))
        }),
    ];
    for (reason, plant) in plants {
        let mut rig = Rig::new(&["A", "B", "C"]);
        rig.run_stored("A");
        rig.run_stored("B");
        plant(&mut rig.world);

        let (blocked, events) = capture(|| call_blocked(&rig.world));
        assert!(blocked, "{reason}");
        assert!(events.is_empty(), "{events:?}");
        assert_eq!(rig.serve_name("C"), not_served(reason));
        rig.assert_nobody_called();
    }
}

#[test]
fn a_change_of_another_seat_does_not_block_calls() {
    let mut rig = Rig::new(&["A", "B", "C"]);
    let a = rig.run_stored("A");
    rig.run_stored("B");
    plant_ghost_switch(&mut rig.world);
    close(&mut rig, a);

    assert!(!call_blocked(&rig.world));
    assert_eq!(rig.serve_name("C"), called("C"));
    rig.assert_called_by(1, "C");
}

#[test]
fn nobody_blocks_calls_without_a_front_seat() {
    let mut rig = Rig::new(&["A"]);
    assert!(!call_blocked(&rig.world));
    assert_eq!(rig.serve_name("A"), not_served("no_front_seat"));
}
