//! `reactor::seat_icons` の決定論テスト。土台は代役、検体のゴーストは作業木の `target\` の下に作る。

use std::path::{Path, PathBuf};

use areka_placement::seat::{GhostSeatId, GhostSeatIndex, forget_seat};
use areka_session::app_exit::ExitOrigin;
use areka_session::boot_config::{ConfigInputs, CurrentGhost};
use areka_session::boot_resolve::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use temp_path_kit::TempPath;

use super::*;

/// `descript` を `ghost\master\descript.txt` に書いたゴーストのフォルダ。
fn ghost(label: &str, descript: &str) -> (TempPath, PathBuf) {
    let tmp = TempPath::under_target(label);
    let dir = tmp.child("ghost");
    let master = dir.join("ghost").join("master");
    std::fs::create_dir_all(&master).unwrap();
    std::fs::write(master.join("descript.txt"), descript).unwrap();
    (tmp, dir)
}

fn current(dir: &Path) -> GhostSeatCurrent {
    GhostSeatCurrent(CurrentGhost {
        cfg: ConfigInputs {
            ghost_root: dir.to_path_buf(),
            balloon_root: dir.join("balloon"),
        },
        ghost: GhostDecision {
            route: GhostRoute::Default,
            dir: dir.to_path_buf(),
            folder: None,
        },
        balloon: BalloonDecision {
            route: BalloonRoute::Default,
            dir: dir.join("balloon"),
            folder: None,
        },
    })
}

fn world() -> World {
    let mut world = World::new();
    world.init_resource::<FakeTray>();
    world
}

fn seat(world: &mut World, name: &str, dir: Option<&Path>) -> (IconId, Entity) {
    let names = GhostSeatNames {
        name: name.to_owned(),
        sakura_name: "s".to_owned(),
    };
    let (id, entity) = GhostSeatIndex::allocate(world, names);
    if let Some(dir) = dir {
        world.entity_mut(entity).insert(current(dir));
    }
    (IconId(id.get()), entity)
}

fn calls(world: &World) -> Vec<TrayCall> {
    world.resource::<FakeTray>().0.clone()
}

fn set(id: IconId, name: &str, image: Option<PathBuf>) -> TrayCall {
    TrayCall::Set(
        id,
        TrayIcon {
            tip: format!("areka/{name}"),
            label: name.to_owned(),
            image,
        },
    )
}

#[test]
fn sends_tip_and_picture_location() {
    let (_tmp, dir) = ghost("seat_icons_picture", "charset,UTF-8\r\nicon,icon.png\r\n");
    let png = dir.join("ghost").join("master").join("icon.png");
    std::fs::write(&png, b"x").unwrap();
    let mut world = world();
    let (id, entity) = seat(&mut world, "Emily", Some(&dir));

    sync_seat(&mut world, entity);

    assert_eq!(calls(&world), [set(id, "Emily", Some(png))]);
}

#[test]
fn absent_or_empty_icon_requests_the_standard_icon() {
    for (label, descript) in [
        ("seat_icons_absent", "charset,UTF-8\r\n"),
        ("seat_icons_empty", "charset,UTF-8\r\nicon,\r\n"),
    ] {
        let (_tmp, dir) = ghost(label, descript);
        let mut world = world();
        let (id, entity) = seat(&mut world, "Emily", Some(&dir));

        sync_seat(&mut world, entity);

        assert_eq!(calls(&world), [set(id, "Emily", None)], "{label}");
    }
}

#[test]
fn unusable_icon_requests_the_standard_icon() {
    let (_tmp, dir) = ghost(
        "seat_icons_unusable",
        "charset,UTF-8\r\nicon,..\\outside.png\r\n",
    );
    std::fs::write(dir.parent().unwrap().join("outside.png"), b"x").unwrap();
    let mut world = world();
    let (id, entity) = seat(&mut world, "Emily", Some(&dir));

    let ((), events) = log_capture_kit::capture(|| sync_seat(&mut world, entity));

    assert_eq!(calls(&world), [set(id, "Emily", None)]);
    let event = events
        .iter()
        .find(|e| e.field_str("event") == Some("tray_icon_image_unusable"))
        .expect("記録が残る");
    assert_eq!(event.level, tracing::Level::WARN);
    assert_eq!(event.field_str("ghost"), Some("Emily"));
    assert_eq!(event.field_str("reason"), Some("outside_ghost"));
    assert!(
        event
            .field("file")
            .is_some_and(|f| f.contains("outside.png"))
    );
}

#[test]
fn interval_is_ignored_and_the_icon_still_sent() {
    let (_tmp, dir) = ghost(
        "seat_icons_interval",
        "charset,UTF-8\r\nicon.interval,100\r\n",
    );
    let mut world = world();
    let (id, entity) = seat(&mut world, "Emily", Some(&dir));

    let ((), events) = log_capture_kit::capture(|| sync_seat(&mut world, entity));

    assert_eq!(calls(&world), [set(id, "Emily", None)]);
    let event = events
        .iter()
        .find(|e| e.field_str("event") == Some("tray_icon_interval_ignored"))
        .expect("記録が残る");
    assert_eq!(event.level, tracing::Level::INFO);
    assert_eq!(event.field_str("value"), Some("100"));
}

#[test]
fn same_content_is_sent_again() {
    let (_tmp, dir) = ghost("seat_icons_again", "charset,UTF-8\r\n");
    let mut world = world();
    let (id, entity) = seat(&mut world, "Emily", Some(&dir));

    sync_seat(&mut world, entity);
    sync_seat(&mut world, entity);

    assert_eq!(
        calls(&world),
        [set(id, "Emily", None), set(id, "Emily", None)]
    );
}

/// 席の窓を持たない席（窓を見せていない・交代モードで隠れている席と同じ）でも同じに送る。
#[test]
fn seat_without_windows_sends_the_same() {
    let (_tmp, dir) = ghost("seat_icons_no_windows", "charset,UTF-8\r\n");
    let mut world = world();
    let (first, a) = seat(&mut world, "Emily", Some(&dir));
    let (second, b) = seat(&mut world, "Teddy", Some(&dir));

    sync_seat(&mut world, a);
    sync_seat(&mut world, b);

    assert_eq!(
        calls(&world),
        [set(first, "Emily", None), set(second, "Teddy", None)]
    );
}

#[test]
fn seat_missing_parts_sends_nothing() {
    let (_tmp, dir) = ghost("seat_icons_missing", "charset,UTF-8\r\n");
    let mut world = world();
    let (_, no_current) = seat(&mut world, "Emily", None);
    let no_names = world.spawn(current(&dir)).id();
    let gone = world.spawn_empty().id();
    world.despawn(gone);

    for entity in [no_current, no_names, gone] {
        sync_seat(&mut world, entity);
    }

    assert!(calls(&world).is_empty());
}

#[test]
fn nothing_is_sent_after_shutdown_started() {
    let (_tmp, dir) = ghost("seat_icons_exit", "charset,UTF-8\r\n");
    let mut world = world();
    let (id, entity) = seat(&mut world, "Emily", Some(&dir));
    sync_seat(&mut world, entity);
    world.insert_resource(FirstExit(ExitOrigin::Escape));

    sync_seat(&mut world, entity);

    assert_eq!(calls(&world), [set(id, "Emily", None)]);
}

/// 席の変化の observer を登録した World（代役は土台を起こした後の印として後から置く）。
fn observed() -> World {
    let mut world = World::new();
    register(&mut world);
    world
}

fn start_foundation(world: &mut World) {
    world.init_resource::<FakeTray>();
    sync_all(world);
}

fn take(world: &mut World) -> Vec<TrayCall> {
    std::mem::take(&mut world.resource_mut::<FakeTray>().0)
}

fn names(name: &str) -> GhostSeatNames {
    GhostSeatNames {
        name: name.to_owned(),
        sakura_name: "s".to_owned(),
    }
}

#[test]
fn seats_before_and_after_the_foundation_are_copied_once() {
    let (_tmp, dir) = ghost("seat_icons_boot", "charset,UTF-8\r\n");
    let mut world = observed();
    let (first, _) = seat(&mut world, "Emily", Some(&dir));
    let (second, _) = seat(&mut world, "Teddy", Some(&dir));

    start_foundation(&mut world);
    let (third, _) = seat(&mut world, "Pasta", Some(&dir));

    assert_eq!(
        calls(&world),
        [
            set(first, "Emily", None),
            set(second, "Teddy", None),
            set(third, "Pasta", None),
        ]
    );
}

#[test]
fn adding_a_seat_sends_only_that_seat() {
    let (_tmp, dir) = ghost("seat_icons_add", "charset,UTF-8\r\n");
    let mut world = observed();
    seat(&mut world, "Emily", Some(&dir));
    start_foundation(&mut world);
    take(&mut world);

    let (added, _) = seat(&mut world, "Teddy", Some(&dir));

    assert_eq!(take(&mut world), [set(added, "Teddy", None)]);
}

#[test]
fn removing_one_seat_removes_only_its_icon() {
    let (_tmp, dir) = ghost("seat_icons_remove", "charset,UTF-8\r\n");
    let mut world = observed();
    let (first, _) = seat(&mut world, "Emily", Some(&dir));
    seat(&mut world, "Teddy", Some(&dir));
    start_foundation(&mut world);
    take(&mut world);

    forget_seat(&mut world, GhostSeatId::FIRST);

    assert_eq!(take(&mut world), [TrayCall::Remove(first)]);
}

/// 切り替えの間は席が残り部品も入れ直されないので仕事は出ず、次のゴーストが据わった時に 1 回だけ替わる。
#[test]
fn switching_keeps_the_icon_until_the_next_ghost_is_seated() {
    let (_tmp_a, old) = ghost("seat_icons_switch_old", "charset,UTF-8\r\n");
    let (_tmp_b, new) = ghost("seat_icons_switch_new", "charset,UTF-8\r\nicon,i.ico\r\n");
    let ico = new.join("ghost").join("master").join("i.ico");
    std::fs::write(&ico, b"x").unwrap();
    let mut world = observed();
    let (id, entity) = seat(&mut world, "Emily", Some(&old));
    start_foundation(&mut world);
    take(&mut world);

    world.flush();
    assert!(take(&mut world).is_empty());

    world
        .entity_mut(entity)
        .insert((names("Teddy"), current(&new)));

    assert_eq!(take(&mut world), [set(id, "Teddy", Some(ico))]);
}

#[test]
fn reloading_rewrites_the_name_and_rereads_the_picture() {
    let (_tmp, dir) = ghost("seat_icons_reload", "charset,UTF-8\r\n");
    let mut world = observed();
    let (id, entity) = seat(&mut world, "Emily", Some(&dir));
    start_foundation(&mut world);
    take(&mut world);
    let master = dir.join("ghost").join("master");
    std::fs::write(
        master.join("descript.txt"),
        "charset,UTF-8\r\nicon,i.ico\r\n",
    )
    .unwrap();
    std::fs::write(master.join("i.ico"), b"x").unwrap();

    world.entity_mut(entity).insert(names("Emily2"));

    assert_eq!(
        take(&mut world),
        [set(id, "Emily2", Some(master.join("i.ico")))]
    );
}

/// 席が降りた後に代わりのゴーストが新しい席で起きる。
#[test]
fn a_replacement_gets_its_own_icon() {
    let (_tmp, dir) = ghost("seat_icons_replace", "charset,UTF-8\r\n");
    let mut world = observed();
    let (gone, _) = seat(&mut world, "Emily", Some(&dir));
    start_foundation(&mut world);
    take(&mut world);

    forget_seat(&mut world, GhostSeatId::FIRST);
    let (replacement, _) = seat(&mut world, "emo2", Some(&dir));

    assert_ne!(gone, replacement);
    assert_eq!(
        take(&mut world),
        [TrayCall::Remove(gone), set(replacement, "emo2", None)]
    );
}

#[test]
fn shutdown_clears_all_and_stops_later_sync() {
    let (_tmp, dir) = ghost("seat_icons_shutdown", "charset,UTF-8\r\n");
    let mut world = observed();
    let (_, entity) = seat(&mut world, "Emily", Some(&dir));
    start_foundation(&mut world);
    take(&mut world);

    world.insert_resource(FirstExit(ExitOrigin::Escape));
    world.entity_mut(entity).insert(names("Teddy"));
    seat(&mut world, "Pasta", Some(&dir));
    forget_seat(&mut world, GhostSeatId::FIRST);
    sync_all(&mut world);

    assert_eq!(take(&mut world), [TrayCall::Clear]);
}

/// 刻みが回っても、席の部品を書き換えずに中身だけ替えても（バルーンの付け替え）仕事は出ない。
#[test]
fn a_tick_without_seat_changes_sends_nothing() {
    let (_tmp, dir) = ghost("seat_icons_idle", "charset,UTF-8\r\n");
    let mut world = observed();
    let (_, entity) = seat(&mut world, "Emily", Some(&dir));
    start_foundation(&mut world);
    take(&mut world);

    let mut schedule = Schedule::default();
    schedule.add_systems(|mut q: Query<&mut GhostSeatCurrent>| {
        for mut current in &mut q {
            current.0.balloon.folder = Some("other".to_owned());
        }
    });
    schedule.run(&mut world);
    schedule.run(&mut world);

    assert!(world.get::<GhostSeatCurrent>(entity).is_some());
    assert!(take(&mut world).is_empty());
}

#[test]
fn without_a_usable_foundation_nothing_happens() {
    let (_tmp, dir) = ghost("seat_icons_unusable_foundation", "charset,UTF-8\r\n");
    let mut world = observed();

    let ((), events) = log_capture_kit::capture(|| {
        let (_, entity) = seat(&mut world, "Emily", Some(&dir));
        sync_all(&mut world);
        world.entity_mut(entity).insert(names("Teddy"));
        forget_seat(&mut world, GhostSeatId::FIRST);
        world.insert_resource(FirstExit(ExitOrigin::Escape));
    });

    assert!(events.is_empty(), "{events:?}");
    assert!(!world.contains_resource::<FakeTray>());
}
