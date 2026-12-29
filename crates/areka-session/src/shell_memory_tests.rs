//! シェルの層の記憶の置き場の決定論テスト。
//!
//! 確かめること: 最上位のシェルだけがゴーストの側の置き場になり、使い始めの記録が 1 件ずつ出ること・
//! 起動、倒れ先の起動、実行系の組み直し、切り替えのどれでも、シェルのフォルダの古い記憶を読まず、
//! そのフォルダに何も作らないこと。

use std::path::{Path, PathBuf};

use areka_ghost::{Aliases, ShellAlias};
use areka_interface::boot_context::BootContext;
use areka_kanade::KanadeMsg;
use areka_placement::seat::GhostSeatId;
use areka_runtime::session_hooks::SessionHooks;
use areka_sylphya::{AskerId, PersistScope, WriteOutcome};
use areka_user_data::profile_areka_root;
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::ghost_seats_test_support::{ghost_for_test, seat_for_test, session_for_test};
use crate::ghost_session::boot_shell_tests::{
    add_hidden_shell_from, mounted_shell, remember_shell,
};
use crate::ghost_session::{GhostSession, RuntimeRebuild, SeatedSession, rebuild_runtime_in_place};
use crate::ghost_switch_test_support::{
    FakeShiori, SwitchRig, boot_context, copy_tree, standard_script,
};

const KEPT: &str = "areka.boot.count";
const OLD_TOML: &str = "format-version = 1\n[boot]\ncount = \"9\"\n";

/// ゴーストの側の、フォルダ名 `folder` の置き場。
fn ghost_side(ghost_dir: &Path, folder: &str) -> PathBuf {
    let master = ghost_dir.join("ghost").join("master");
    profile_areka_root(&master).join("shell").join(folder)
}

fn in_use(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events_named(events, "shared_shell_in_use")
}

/// 識別子 `id` を `descript.txt` に書く（前の `id` は消す）。
fn write_id(shell: &Path, id: &str) {
    let path = shell.join("descript.txt");
    let bytes = std::fs::read(&path).unwrap();
    let mut lines: Vec<&[u8]> = bytes
        .split(|b| *b == b'\n')
        .filter(|line| !line.starts_with(b"id,"))
        .collect();
    let line = format!("id,{id}\r");
    lines.push(line.as_bytes());
    lines.push(b"");
    std::fs::write(&path, lines.join(&b'\n')).unwrap();
}

/// 最上位に、古い記憶の在るシェル `dress`（識別子 `dress-id`）を持つ土台。A はそれを記憶している。
fn rig_with_dress(fake: FakeShiori) -> (SwitchRig, PathBuf) {
    let rig = SwitchRig::new(vec![("A", fake)]);
    let ghost_dir = rig.root.ghost_dir("A");
    let master = ghost_dir.join("shell").join("master");
    add_hidden_shell_from(&master, rig.root.dir(), "dress", "Dress");
    let dress = rig.root.dir().join("shell").join("dress");
    write_id(&dress, "dress-id");
    std::fs::create_dir_all(profile_areka_root(&dress)).unwrap();
    std::fs::write(profile_areka_root(&dress).join("sylphya.toml"), OLD_TOML).unwrap();
    rig.plant_boot_record("A");
    remember_shell(&ghost_dir, "dress");
    (rig, dress)
}

fn scripted() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e")))
}

fn kept(rig: &SwitchRig) -> Option<String> {
    let runtime = ghost_for_test(&rig.world)?.runtime()?;
    let kvs = runtime.sylphya_reader().kvs(AskerId::new("test"));
    kvs.get_in(PersistScope::Shell, KEPT)
}

fn put(rig: &SwitchRig, value: &str) {
    let runtime = ghost_for_test(&rig.world).unwrap().runtime().unwrap();
    let kvs = runtime.sylphya_reader().kvs(AskerId::new("test"));
    assert_eq!(
        kvs.put(PersistScope::Shell, &[(KEPT, value)]),
        WriteOutcome::Written
    );
}

/// 古い記憶のファイルだけが、そのまま残っている。
fn assert_untouched(shell: &Path) {
    let dir = profile_areka_root(shell);
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["sylphya.toml"]);
    let text = std::fs::read_to_string(dir.join("sylphya.toml")).unwrap();
    assert_eq!(text, OLD_TOML);
}

/// `dir` を A のエイリアスのシェルにする。
fn add_alias(world: &mut World, dir: &Path) {
    let mut ctx = world.resource_mut::<BootContext>();
    ctx.roots = ctx.roots.clone().with_aliases(Aliases {
        shells: vec![ShellAlias {
            ghost: "A".to_owned(),
            dir: dir.to_path_buf(),
        }],
        ..Aliases::default()
    });
}

fn hook_set_shell_dir(world: &mut World, dir: &Path) -> bool {
    crate::hooks::install(world);
    let hooks = *world.resource::<SessionHooks>();
    (hooks.set_shell_dir)(world, GhostSeatId::FIRST, dir.to_path_buf())
}

/// 最上位のシェルだけがゴーストの側になり、記録の欄がそろう。起動の文脈が無くても段は同じに分かれ、
/// 根の欄だけが空になる。
#[test]
fn only_a_top_shell_is_kept_on_the_ghost_side_and_recorded() {
    let tmp = TempPath::under_target("shell-memory-layer-root");
    let root = areka_ghost::BasewareRoot::new(tmp.path().to_path_buf());
    let ghost_dir = root.ghost_dir("A");
    let inner = ghost_dir.join("shell").join("master");
    let alias = tmp.path().join("work").join("dev");
    let dress = tmp.path().join("shell").join("dress");
    for dir in [&inner, &alias, &dress] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("descript.txt"), "charset,UTF-8\r\nname,x\r\n").unwrap();
    }
    std::fs::write(
        dress.join("install.txt"),
        "charset,UTF-8\r\ntype,shell\r\ndirectory,wear\r\n",
    )
    .unwrap();
    let memory = ghost_side(&ghost_dir, "id-WEAR");

    let mut world = World::new();
    world.insert_resource(boot_context(&root, "A"));
    add_alias(&mut world, &alias);
    for dir in [&inner, &alias] {
        let (got, events) = capture(|| layer_root(&world, &ghost_dir, dir));
        assert_eq!(got, profile_areka_root(dir));
        assert_eq!(in_use(&events).len(), 0);
    }
    for (world, found_in) in [(&world, tmp.path()), (&World::new(), Path::new(""))] {
        let (got, events) = capture(|| layer_root(world, &ghost_dir, &dress));
        assert_eq!(got, memory);
        let [record] = in_use(&events)[..] else {
            panic!("使い始めの記録はちょうど 1 件: {events:?}");
        };
        assert_eq!(record.level, tracing::Level::INFO);
        assert_eq!(record.target, "areka_session::shell_memory");
        let path = |dir: &Path| Some(dir.display().to_string());
        let fields = [
            "ghost_dir",
            "dir",
            "root",
            "tier",
            "id",
            "id_source",
            "memory",
        ]
        .map(|name| record.field(name).map(ToOwned::to_owned));
        let text = |value: &str| Some(value.to_owned());
        assert_eq!(
            fields,
            [
                path(&ghost_dir),
                path(&dress),
                path(found_in),
                text("Shared"),
                text("wear"),
                text("Install"),
                path(&memory),
            ]
        );
    }
}

/// 起動の入口へ置き場を渡すのは絶対パスのときだけで、フォルダ名と既定のシェルでは何も調べない。
#[test]
fn a_folder_name_or_the_default_shell_boots_without_a_memory_root() {
    let ghost_dir = PathBuf::from("shell_memory_tests/無い/ghost");
    for name in [None, Some("master")] {
        let (shell, events) = capture(|| boot_shell(&World::new(), &ghost_dir, name));
        assert_eq!((shell.name, shell.memory_root), (name, None));
        assert!(events.is_empty(), "{events:?}");
    }
}

/// 結線ありの起動でも、倒れ先の起動でも、最上位のシェルの記憶は起こした時からゴーストの側に在る。
#[test]
fn both_boots_keep_the_top_shell_untouched() {
    for (fake, fallback) in [(scripted(), false), (FakeShiori::BalloonMissing, true)] {
        let (mut rig, dress) = rig_with_dress(fake);
        let memory = ghost_side(&rig.root.ghost_dir("A"), "id-DRESS-ID");
        let ((), events) = capture(|| rig.boot("A"));
        assert_eq!(
            session_for_test(&rig.world).map(SeatedSession::logsink_fallback),
            Some(fallback)
        );
        assert_eq!(mounted_shell(&rig), Some(dress.clone()));
        assert_eq!(in_use(&events).len(), 1, "倒れ先={fallback}");
        assert_eq!(kept(&rig), None, "倒れ先={fallback}");
        put(&rig, "1");
        assert!(memory.join("sylphya.sqlite").is_file());
        rig.shutdown();
        assert_untouched(&dress);
    }
}

/// 切り替えと実行系の組み直しは、今のシェルの段に合う置き場を渡す。最上位のシェルのときだけ記録が 1 件出て、
/// 組み直しの後も同じ値を読む。
#[test]
fn switches_and_rebuilds_follow_the_tier_of_the_shell() {
    let (mut rig, dress) = rig_with_dress(scripted());
    let ghost_dir = rig.root.ghost_dir("A");
    remember_shell(&ghost_dir, "master");
    let master = ghost_dir.join("shell").join("master");
    let tmp = TempPath::under_target("shell-memory-alias");
    let alias = tmp.path().join("dev");
    copy_tree(&master, &alias, None);
    let ((), events) = capture(|| rig.boot("A"));
    assert_eq!(in_use(&events).len(), 0);
    add_alias(&mut rig.world, &alias);

    for (value, shell, memory, records) in [
        ("1", &dress, ghost_side(&ghost_dir, "id-DRESS-ID"), 1),
        ("2", &alias, profile_areka_root(&alias), 0),
        ("3", &master, profile_areka_root(&master), 0),
    ] {
        let (switched, events) = capture(|| hook_set_shell_dir(&mut rig.world, shell));
        assert!(switched);
        assert_eq!(in_use(&events).len(), records, "{}", shell.display());
        assert_eq!(kept(&rig), None, "{}", shell.display());
        put(&rig, value);
        assert!(memory.join("sylphya.sqlite").is_file());

        let (answer, events) =
            capture(|| rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A"));
        assert!(matches!(answer, RuntimeRebuild::Rebuilt), "{answer:?}");
        assert_eq!(mounted_shell(&rig).as_ref(), Some(shell));
        assert_eq!(in_use(&events).len(), records, "{}", shell.display());
        assert_eq!(kept(&rig).as_deref(), Some(value));
    }
    assert!(rig.shutdown());
    assert_untouched(&dress);
}

/// 同じ最上位のシェルを渡し直したとき、識別子が変わっていれば新しい置き場へ移り、前の置き場は残る。
#[test]
fn the_same_top_shell_with_a_new_id_moves_to_a_new_memory() {
    let (mut rig, dress) = rig_with_dress(scripted());
    let ghost_dir = rig.root.ghost_dir("A");
    rig.boot("A");
    put(&rig, "1");
    write_id(&dress, "new-id");

    let (switched, events) = capture(|| hook_set_shell_dir(&mut rig.world, &dress));

    assert!(switched);
    let ids: Vec<_> = in_use(&events).iter().map(|e| e.field("id")).collect();
    assert_eq!(ids, [Some("new-id")]);
    assert_eq!(kept(&rig), None);
    put(&rig, "2");
    for folder in ["id-DRESS-ID", "id-NEW-ID"] {
        let store = ghost_side(&ghost_dir, folder).join("sylphya.sqlite");
        assert!(store.is_file(), "{folder}");
    }
    write_id(&dress, "dress-id");
    assert!(hook_set_shell_dir(&mut rig.world, &dress));
    assert_eq!(kept(&rig).as_deref(), Some("1"));
    assert!(rig.shutdown());
    assert_untouched(&dress);
}

/// 実行系の無い席と、席の無い World では、使い始めの記録を残さず偽を返す。
#[test]
fn a_seat_without_a_runtime_records_nothing() {
    let tmp = TempPath::under_target("shell-memory-no-runtime");
    let dress = tmp.path().join("shell").join("dress");
    let mut world = World::new();
    let (tx, _rx) = std::sync::mpsc::channel::<KanadeMsg>();
    for seated in [false, true] {
        if seated {
            let ghost_dir = tmp.path().join("ghost").join("A");
            seat_for_test(
                &mut world,
                GhostSession::for_test(Some(tx.clone()), ghost_dir),
            );
        }
        let (switched, events) = capture(|| hook_set_shell_dir(&mut world, &dress));
        assert!(!switched);
        assert_eq!(in_use(&events).len(), 0);
    }
}
