//! 最上位のシェルの記憶を、起動・切り替え・入れ直し・更新を通して見る統合テスト。
//!
//! 偽の SHIORI を持つゴーストを本番と同じ入口で起こし、書庫は本物の展開で最上位へ入れ、更新は取得口だけを
//! 偽物にする。確かめること: 値はゴーストの側に入って残り、シェルのフォルダの木には何も足されないこと・
//! ゴーストの中のシェルやほかのゴーストの値と混ざらないこと・識別子が変わっても前の置き場が残ること。

use areka_interface::seat_ghost::seat_ghost;
use areka_session::ghost_session::ghost_seats::{
    store_session_for_test, take_seat_session_for_test,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use areka_interface::switch_in_flight::SwitchInFlight;
use areka_kanade::RaiseOutcome;
use areka_nar::NarArchive;
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use areka_runtime::session_hooks::SessionHooks;
use areka_session::ghost_seat_extra::boot_extra_seat;
use areka_session::ghost_seats_test_support::first_seat;
use areka_session::ghost_session::GhostSeatOrigin;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, copy_tree, standard_script};
use areka_sylphya::store::fs_backend;
use areka_sylphya::{
    AskerId, PersistKey, PersistOutcome, PersistScope, ScopeRoots, WriteOutcome, save_scope,
};
use areka_user_data::profile_areka_root;
use sample_ghost_kit::{fold_tree, install_txt};
use temp_path_kit::TempPath;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::tree;
use crate::install::destination::install_into;
use crate::sample_test_support::switch_rig;
use crate::update::desk::shared_shell_tests::{FILE, HOMEURL, answer_kanade, order_current_shell};

const KEPT: &str = "areka.boot.count";
const OLD_TOML: &str = "format-version = 1\n[boot]\ncount = \"9\"\n";

fn rig() -> SwitchRig {
    let ghost = || {
        FakeShiori::Scripted(Box::new(|| {
            standard_script("\\0A\\e").get("OnUpdateResult", Ok(None))
        }))
    };
    let mut rig = switch_rig(vec![("A", ghost()), ("B", ghost())]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    for folder in ["A", "B"] {
        rig.plant_boot_record(folder);
    }
    rig
}

fn ghost_memory(rig: &SwitchRig, ghost: &str) -> PathBuf {
    profile_areka_root(&rig.root.ghost_dir(ghost).join("ghost").join("master"))
}

/// ゴーストの側の、識別子のフォルダ `folder` に在る記憶のファイル。
fn store(rig: &SwitchRig, ghost: &str, folder: &str) -> PathBuf {
    let memory = ghost_memory(rig, ghost).join("shell").join(folder);
    memory.join("sylphya.sqlite")
}

fn master(rig: &SwitchRig) -> PathBuf {
    rig.root.ghost_dir("A").join("shell").join("master")
}

/// 次の起動が使うシェルを `folder` にする。
pub(super) fn remember_shell(rig: &SwitchRig, ghost: &str, folder: &str) {
    let roots = ScopeRoots {
        ghost: Some(ghost_memory(rig, ghost)),
        ..ScopeRoots::default()
    };
    let entries = vec![(PersistKey::LastShell, folder.to_owned())];
    assert_eq!(
        save_scope(PersistScope::Ghost, &roots, &fs_backend(), entries),
        PersistOutcome::Saved
    );
}

type Tree = BTreeMap<PathBuf, Option<Vec<u8>>>;

/// 増えた・消えた・中身が変わった物の相対パス（木の全体は画像を含み、赤のときに出すには大きすぎる）。
fn changed(before: &Tree, after: &Tree) -> Vec<PathBuf> {
    let paths: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    let differs = |path: &&&PathBuf| before.get(**path) != after.get(**path);
    paths.iter().filter(differs).map(|p| (*p).clone()).collect()
}

const NOTHING: [PathBuf; 0] = [];

/// 識別子 `id` の `refresh,1` のフリーシェルを組み、最上位の `shell/dress` へ入れる。
fn install_dress(rig: &SwitchRig, id: &str) -> PathBuf {
    let tmp = TempPath::under_target("shared-shell-memory-nar");
    let src = tmp.child("dress");
    copy_tree(&master(rig), &src, None);
    let mut descript = std::fs::read(src.join("descript.txt")).unwrap();
    descript.extend_from_slice(format!("\r\nid,{id}\r\nhomeurl,{HOMEURL}\r\n").as_bytes());
    std::fs::write(src.join("descript.txt"), descript).unwrap();
    let install = install_txt(&[
        "charset,UTF-8",
        "type,freeshell",
        "name,Dress",
        "directory,dress",
        "refresh,1",
    ]);
    std::fs::write(src.join("install.txt"), install).unwrap();
    let nar = tmp.child("dress.nar");
    fold_tree(&src).unwrap().write_to(&nar).unwrap();

    let roots = areka_ghost::BasewareRoots::new(vec![rig.root.clone()]);
    install_into(&roots, &NarArchive::open(&nar).unwrap(), None, None).expect("入る");
    let dress = rig.root.shell_store().join("dress");
    assert_eq!(
        changed(&tree(&src), &tree(&dress)),
        NOTHING,
        "前の中身は消えて書庫の中身になる"
    );
    dress
}

fn set_shell(rig: &mut SwitchRig, dir: &Path) {
    let hooks = *rig.world.resource::<SessionHooks>();
    assert!((hooks.set_shell_dir)(
        &mut rig.world,
        GhostSeatId::FIRST,
        dir.to_path_buf()
    ));
}

fn kvs(rig: &SwitchRig, seat: GhostSeatId) -> areka_sylphya::Kvs {
    let runtime = seat_ghost(&rig.world, seat)
        .and_then(|s| s.runtime())
        .expect("実行系");
    runtime.sylphya_reader().kvs(AskerId::new("test"))
}

fn kept(rig: &SwitchRig, seat: GhostSeatId) -> Option<String> {
    kvs(rig, seat).get_in(PersistScope::Shell, KEPT)
}

fn put(rig: &SwitchRig, seat: GhostSeatId, value: &str) {
    let wrote = kvs(rig, seat).put(PersistScope::Shell, &[(KEPT, value)]);
    assert_eq!(wrote, WriteOutcome::Written);
}

/// 起動で使い始めても、切り替えで使い始めても、最上位のシェルの値はゴーストの側に入り、ゴーストの中の
/// シェルへ替えて戻すと読み直せる。シェルのフォルダは、古い記憶のファイルも含めて 1 バイトも変わらない。
#[test]
fn a_top_shell_keeps_its_values_across_switches_and_its_folder_unchanged() {
    const SEAT: GhostSeatId = GhostSeatId::FIRST;
    for by_boot in [true, false] {
        let mut rig = rig();
        let (dress, master) = (install_dress(&rig, "dress-id"), master(&rig));
        std::fs::create_dir_all(profile_areka_root(&dress)).unwrap();
        std::fs::write(profile_areka_root(&dress).join("sylphya.toml"), OLD_TOML).unwrap();
        let before = tree(&dress);
        remember_shell(&rig, "A", if by_boot { "dress" } else { "master" });

        rig.boot("A");
        if !by_boot {
            set_shell(&mut rig, &dress);
        }
        assert_eq!(kept(&rig, SEAT), None, "古い記憶は読まない: {by_boot}");
        put(&rig, SEAT, "top");
        assert!(store(&rig, "A", "id-DRESS-ID").is_file(), "{by_boot}");

        set_shell(&mut rig, &master);
        assert_eq!(kept(&rig, SEAT), None, "{by_boot}");
        put(&rig, SEAT, "inner");
        assert!(profile_areka_root(&master).join("sylphya.sqlite").is_file());

        for (shell, value) in [(&dress, "top"), (&master, "inner"), (&dress, "top")] {
            set_shell(&mut rig, shell);
            assert_eq!(kept(&rig, SEAT).as_deref(), Some(value), "{by_boot}");
        }
        assert!(rig.shutdown());
        assert_eq!(changed(&before, &tree(&dress)), NOTHING, "{by_boot}");
    }
}

/// `refresh,1` で入れ直しても値は残る。識別子が変わると空の置き場から始まり、前の置き場は残るので、
/// 識別子を戻すと前の値が読める。
#[test]
fn values_survive_a_refreshing_reinstall_and_stay_with_their_id() {
    const SEAT: GhostSeatId = GhostSeatId::FIRST;
    let mut rig = rig();
    install_dress(&rig, "dress-id");
    remember_shell(&rig, "A", "dress");
    rig.boot("A");
    put(&rig, SEAT, "1");

    for (id, value) in [
        ("dress-id", Some("1")),
        ("new-id", None),
        ("dress-id", Some("1")),
        ("new-id", Some("2")),
    ] {
        let dress = install_dress(&rig, id);
        let installed = tree(&dress);
        assert!(rig.shutdown());
        rig.boot("A");
        assert_eq!(kept(&rig, SEAT).as_deref(), value, "{id}");
        if value.is_none() {
            put(&rig, SEAT, "2");
        }
        assert_eq!(changed(&installed, &tree(&dress)), NOTHING, "{id}");
    }
    for folder in ["id-DRESS-ID", "id-NEW-ID"] {
        assert!(store(&rig, "A", folder).is_file(), "{folder}");
    }
    assert!(rig.shutdown());
}

/// 更新で起き直した後も値は残り、シェルのフォルダに足されるのは配られたファイルと更新の一覧だけ。
#[test]
fn values_survive_a_network_update() {
    let mut rig = rig();
    let dress = install_dress(&rig, "dress-id");
    let before = tree(&dress);
    remember_shell(&rig, "A", "dress");
    rig.boot("A");
    assert!(rig.wait_steady());
    let seat = first_seat(&rig.world).expect("A の席");
    put(&rig, seat, "1");

    let kanade = order_current_shell(&mut rig, seat);
    answer_kanade(&kanade, |_| RaiseOutcome::NoReply);
    let reloaded = rig.pump_talking_until(|rig| {
        rig.exit_requested()
            || (rig.calls("A").len() == 2 && rig.world.first_seat_map::<SwitchInFlight>().is_none())
    });

    assert!(reloaded && !rig.exit_requested());
    assert_eq!(kept(&rig, seat).as_deref(), Some("1"));
    assert!(rig.shutdown());
    assert_eq!(
        changed(&before, &tree(&dress)),
        [Path::new(FILE), Path::new("updates2.dau")]
    );
}

/// 同じ最上位のシェルを同時に使う 2 体は、それぞれの値だけを読む。
#[test]
fn two_ghosts_wearing_one_top_shell_do_not_mix_their_values() {
    let mut rig = rig();
    let dress = install_dress(&rig, "dress-id");
    let before = tree(&dress);
    for ghost in ["A", "B"] {
        remember_shell(&rig, ghost, "dress");
    }
    rig.boot("A");
    let a = first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B の席");

    put(&rig, a, "a");
    assert_eq!(kept(&rig, b), None);
    put(&rig, b, "b");
    assert_eq!(kept(&rig, a).as_deref(), Some("a"));
    for ghost in ["A", "B"] {
        assert!(store(&rig, ghost, "id-DRESS-ID").is_file(), "{ghost}");
    }

    assert!(rig.shutdown());
    let session = take_seat_session_for_test(&mut rig.world, b).expect("B のゴースト");
    store_session_for_test(&mut rig.world, a, session);
    assert!(rig.shutdown());
    assert_eq!(changed(&before, &tree(&dress)), NOTHING);
}
