//! `reactor::tray_script` の決定論テスト。通知領域は代役、検体のゴーストは作業木の `target\` の下に作る。

use std::path::{Path, PathBuf};

use areka_ghost::sink::BootKey;
use areka_interface::cue_sinks::ScriptCueSinks;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_interface::seat_current::{
    BalloonDecision, BalloonRoute, ConfigInputs, CurrentGhost, GhostDecision, GhostRoute,
    GhostSeatCurrent,
};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use areka_reactor::{IconId, TrayIcon};
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use areka_session::ghost_session::ghost_seats::take_seat_session_for_test;
use areka_session::ghost_session::{GhostSeatOrigin, GhostSession, seat_session};
use areka_talk::{GhostPlace, ScriptOrigin, TalkId, TalkMeta, TalkRunner};
use bevy_ecs::schedule::Schedules;
use log_capture_kit::{CapturedEvent, capture, events_named, warn_or_worse};
use temp_path_kit::TempPath;
use tracing::Level;
use wintf::ecs::Input;

use super::*;
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use crate::reactor::icon_override::SeatIcon;
use crate::reactor::seat_icons::{FakeTray, TrayCall};

const APPLIED: &str = "tray_icon_script_applied";
const REFUSED: &str = "tray_icon_script_refused";
const DROPPED: &str = "tray_icon_tag_dropped";

/// 起動の鍵が `boot` で、`icon` が `own.ico` のゴースト 1 体。
struct Ghost {
    name: &'static str,
    dir: PathBuf,
    boot: BootKey,
    seat: GhostSeatId,
}

impl Ghost {
    fn picture(&self, file: &str) -> PathBuf {
        self.dir.join("ghost").join("master").join(file)
    }

    fn meta(&self, place: Option<GhostPlace>) -> TalkMeta {
        TalkMeta {
            runner: TalkRunner {
                name: self.name.to_owned(),
                place,
            },
            ..TalkMeta::default()
        }
    }

    fn place(&self) -> GhostPlace {
        GhostPlace {
            master: self.dir.join("ghost").join("master"),
            root: self.dir.clone(),
        }
    }

    fn shows(&self, tip: &str, file: &str) -> TrayCall {
        TrayCall::Set(
            IconId(self.seat.get()),
            TrayIcon {
                label: self.name.to_owned(),
                tip: tip.to_owned(),
                image: Some(self.picture(file)),
            },
        )
    }
}

fn current(dir: &Path) -> CurrentGhost {
    CurrentGhost {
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
    }
}

/// 本番の登録と代役の通知領域を持つ World。
fn tray_world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    crate::reactor::register(&mut world);
    world.init_resource::<FakeTray>();
    world
}

/// `tmp` の下に `name` のゴーストのフォルダを作る。
fn ghost_dir(tmp: &TempPath, name: &str) -> PathBuf {
    let dir = tmp.child(name);
    let master = dir.join("ghost").join("master");
    std::fs::create_dir_all(&master).unwrap();
    std::fs::write(
        master.join("descript.txt"),
        "charset,UTF-8\r\nicon,own.ico\r\n",
    )
    .unwrap();
    for file in ["own.ico", "a.png", "b.png"] {
        std::fs::write(master.join(file), b"x").unwrap();
    }
    dir
}

/// 席に起動の鍵を当てる。
fn bind(world: &mut World, seat: GhostSeatId, boot: BootKey) {
    let boot = Some(boot);
    tell(world, LayerNotice::SeatBound { seat, boot });
}

fn seat_ghost(world: &mut World, tmp: &TempPath, name: &'static str, boot: u64) -> Ghost {
    let dir = ghost_dir(tmp, name);
    let session = GhostSession::for_test(None, dir.clone());
    let seat = seat_session(world, session, current(&dir), GhostSeatOrigin::TestEntry);
    let boot = BootKey(boot);
    bind(world, seat, boot);
    take(world);
    Ghost {
        name,
        dir,
        boot,
        seat,
    }
}

fn take(world: &mut World) -> Vec<TrayCall> {
    std::mem::take(&mut world.resource_mut::<FakeTray>().0)
}

/// ゴーストの起動の受け口に、差し替えのタグ 1 つを配る（`args` は `tasktrayicon` の後ろ）。
fn say_from(world: &World, ghost: &Ghost, place: Option<GhostPlace>, args: &[&str]) {
    let params: Vec<&str> = ["tasktrayicon"].iter().chain(args).copied().collect();
    for mut sink in world.resource::<ScriptCueSinks>().for_boot(ghost.boot) {
        sink.begin_talk(TalkId(1), ScriptOrigin::GHOST, &ghost.meta(place.clone()));
        sink.emit(carrier_cue("set", &params));
    }
}

fn say(world: &World, ghost: &Ghost, args: &[&str]) {
    say_from(world, ghost, Some(ghost.place()), args);
}

fn readable(_: &Path) -> Result<(), String> {
    Ok(())
}

fn entity_of(world: &World, ghost: &Ghost) -> Entity {
    let seats = world.resource::<GhostSeatIndex>();
    seats.entity(ghost.seat).unwrap()
}

fn icon_of(world: &World, ghost: &Ghost) -> SeatIcon {
    world
        .get::<SeatIcon>(entity_of(world, ghost))
        .unwrap()
        .clone()
}

/// 席の名前の部品を入れ直す（descript の読み直し）。
fn rename(world: &mut World, ghost: &mut Ghost, name: &'static str) {
    let entity = entity_of(world, ghost);
    ghost.name = name;
    world.entity_mut(entity).insert(GhostSeatNames {
        name: name.to_owned(),
        sakura_name: "s".to_owned(),
    });
}

/// `event` の記録がちょうど 1 件で、段と欄が期待どおりか。
fn assert_record(
    events: &[CapturedEvent],
    event: &str,
    level: Level,
    ghost: &Ghost,
    fields: &[(&str, &str)],
) {
    let found = events_named(events, event);
    let [record] = found.as_slice() else {
        panic!("{event} は 1 件: {events:?}");
    };
    assert_eq!(record.level, level);
    assert_eq!(record.field("seat"), Some(ghost.seat.to_string().as_str()));
    assert_eq!(record.field_str("ghost"), Some(ghost.name));
    for (name, value) in fields {
        let found = record.field_str(name).or(record.field(name));
        assert_eq!(found, Some(*value), "{event} の {name}");
    }
}

#[test]
fn each_tag_changes_the_talking_ghosts_icon_and_records_what_changed() {
    let tmp = TempPath::under_target("tray_script_steps");
    let mut world = tray_world();
    let hana = seat_ghost(&mut world, &tmp, "hana", 1);
    let yuki = seat_ghost(&mut world, &tmp, "yuki", 2);
    let yuki_icon = icon_of(&world, &yuki);
    let a = hana.picture("a.png").display().to_string();
    let b = hana.picture("b.png").display().to_string();

    type Step<'a> = (&'a [&'a str], (&'a str, &'a str), [&'a str; 3]);
    let steps: [Step; 7] = [
        (
            &["a.png", "hello"],
            ("hello", "a.png"),
            ["replaced", "replaced", &a],
        ),
        (&["b.png"], ("hello", "b.png"), ["replaced", "kept", &b]),
        (&[""], ("hello", "own.ico"), ["restored", "kept", ""]),
        (&["", "bye"], ("bye", "own.ico"), ["kept", "replaced", ""]),
        (
            &["--reset"],
            ("areka/hana", "own.ico"),
            ["kept", "restored", ""],
        ),
        (
            &["a.png"],
            ("areka/hana", "a.png"),
            ["replaced", "kept", &a],
        ),
        (
            &["--reset"],
            ("areka/hana", "own.ico"),
            ["restored", "kept", ""],
        ),
    ];
    for (args, (tip, file), [picture, text, recorded]) in steps {
        say(&world, &hana, args);
        let ((), events) = capture(|| drain_with(&mut world, readable));

        assert_eq!(take(&mut world), [hana.shows(tip, file)], "{args:?}");
        assert!(warn_or_worse(&events).is_empty(), "{events:?}");
        assert_record(
            &events,
            APPLIED,
            Level::INFO,
            &hana,
            &[("picture", picture), ("text", text), ("file", recorded)],
        );
    }
    assert_eq!(icon_of(&world, &yuki), yuki_icon);

    say(&world, &yuki, &["a.png"]);
    drain_with(&mut world, readable);
    assert_eq!(take(&mut world), [yuki.shows("areka/yuki", "a.png")]);
}

#[test]
fn cues_of_one_tick_are_applied_in_the_order_they_arrived() {
    let tmp = TempPath::under_target("tray_script_order");
    let mut world = tray_world();
    let hana = seat_ghost(&mut world, &tmp, "hana", 1);
    for args in [&["a.png", "1"], &["missing.png", "2"], &["b.png", "3"]] {
        say(&world, &hana, args);
    }
    drain_with(&mut world, readable);
    assert_eq!(
        take(&mut world),
        [hana.shows("1", "a.png"), hana.shows("3", "b.png")]
    );
}

#[test]
fn a_reset_without_an_override_leaves_only_a_debug_record() {
    let tmp = TempPath::under_target("tray_script_unchanged");
    let mut world = tray_world();
    let hana = seat_ghost(&mut world, &tmp, "hana", 1);
    for args in [[""], ["--reset"]] {
        say(&world, &hana, &args);
        let ((), events) = capture(|| drain_with(&mut world, readable));
        assert!(take(&mut world).is_empty(), "{args:?}");
        let levels: Vec<Level> = events.iter().map(|event| event.level).collect();
        assert_eq!(levels, [Level::DEBUG], "{args:?}: {events:?}");
    }
}

#[test]
fn a_refused_file_changes_nothing_and_warns_once() {
    let tmp = TempPath::under_target("tray_script_refused");
    let mut world = tray_world();
    let hana = seat_ghost(&mut world, &tmp, "hana", 1);
    std::fs::write(tmp.child("outside.png"), b"x").unwrap();
    say(&world, &hana, &["b.png", "before"]);
    drain_with(&mut world, readable);
    take(&mut world);
    let before = icon_of(&world, &hana);

    let missing = hana.dir.join("missing.png").display().to_string();
    let outside = hana.picture(r"..\..\..\outside.png").display().to_string();
    let broken = hana.picture("a.png").display().to_string();
    let place = Some(hana.place());
    let cases = [
        (place.clone(), "missing.png", missing.as_str(), "not_found"),
        (
            place.clone(),
            r"..\..\..\outside.png",
            &outside,
            "outside_ghost",
        ),
        (
            place.clone(),
            r"\\server\share\a.png",
            r"\\server\share\a.png",
            "network_path",
        ),
        (None, "a.png", "a.png", "no_place"),
        (place, "a.png", &broken, "unreadable: broken"),
    ];
    for (place, written, file, reason) in cases {
        say_from(&world, &hana, place, &[written, "after"]);
        let mut probed = Vec::new();
        let ((), events) = capture(|| {
            drain_with(&mut world, |path| {
                probed.push(path.to_path_buf());
                Err("broken".to_owned())
            })
        });

        assert!(take(&mut world).is_empty(), "{reason}");
        assert_eq!(icon_of(&world, &hana), before, "{reason}");
        assert_eq!(warn_or_worse(&events).len(), 1, "{events:?}");
        assert_record(
            &events,
            REFUSED,
            Level::WARN,
            &hana,
            &[("file", file), ("reason", reason)],
        );
        let readable_place: &[PathBuf] = if reason.starts_with("unreadable") {
            &[hana.picture("a.png")]
        } else {
            &[]
        };
        assert_eq!(probed, readable_place, "{reason}");
    }
}

#[test]
fn a_cue_for_an_absent_ghost_or_after_shutdown_started_is_dropped() {
    for reason in ["ghost_gone", "exiting"] {
        let tmp = TempPath::under_target("tray_script_dropped");
        let mut world = tray_world();
        let hana = seat_ghost(&mut world, &tmp, "hana", 1);
        say(&world, &hana, &["b.png", "before"]);
        drain_with(&mut world, readable);
        say(&world, &hana, &["a.png", "hello"]);
        if reason == "exiting" {
            world.insert_resource(FirstExit(ExitOrigin::Escape));
        } else {
            drop(take_seat_session_for_test(&mut world, hana.seat));
        }
        take(&mut world);
        let before = icon_of(&world, &hana);

        let ((), events) = capture(|| {
            drain_with(&mut world, |path| panic!("probed {}", path.display()));
        });

        assert!(take(&mut world).is_empty(), "{reason}");
        assert_eq!(icon_of(&world, &hana), before, "{reason}");
        assert_record(
            &events,
            DROPPED,
            Level::INFO,
            &hana,
            &[("file", "a.png"), ("reason", reason)],
        );
    }
}

#[test]
fn a_reseat_shows_the_new_own_value_and_then_the_boot_scripts_override() {
    for next_name in ["hana", "yuki"] {
        let tmp = TempPath::under_target("tray_script_reseat");
        let mut world = tray_world();
        let hana = seat_ghost(&mut world, &tmp, "hana", 1);
        say(&world, &hana, &["a.png", "old"]);
        drain_with(&mut world, readable);
        take(&mut world);
        say(&world, &hana, &["b.png", "unread"]);

        let next = Ghost {
            name: next_name,
            dir: ghost_dir(&tmp, next_name),
            boot: BootKey(2),
            seat: hana.seat,
        };
        // 起動の台本は、席に鍵を当てるより先に流れうる。
        say(&world, &next, &["b.png", "boot"]);
        let entity = entity_of(&world, &hana);
        let names = GhostSeatNames {
            name: next_name.to_owned(),
            sakura_name: "s".to_owned(),
        };
        world
            .entity_mut(entity)
            .insert((names, GhostSeatCurrent(current(&next.dir))));
        let own = next.shows(&format!("areka/{next_name}"), "own.ico");
        assert_eq!(take(&mut world), [own], "{next_name}");

        bind(&mut world, next.seat, next.boot);
        drain_with(&mut world, readable);
        assert_eq!(take(&mut world), [next.shows("boot", "b.png")]);
    }
}

#[test]
fn a_cue_waits_for_its_boot_key_across_ticks() {
    let tmp = TempPath::under_target("tray_script_waiting");
    let mut world = tray_world();
    let mut hana = seat_ghost(&mut world, &tmp, "hana", 1);
    hana.boot = BootKey(2);
    say(&world, &hana, &["a.png", "boot"]);
    drain_with(&mut world, readable);
    assert!(take(&mut world).is_empty());

    bind(&mut world, hana.seat, hana.boot);
    drain_with(&mut world, readable);
    assert_eq!(take(&mut world), [hana.shows("boot", "a.png")]);
}

#[test]
fn the_override_outlives_a_new_boot_key_and_a_rewritten_name() {
    let tmp = TempPath::under_target("tray_script_rebind");
    let mut world = tray_world();
    let mut hana = seat_ghost(&mut world, &tmp, "hana", 1);
    say(&world, &hana, &["a.png", "kept"]);
    drain_with(&mut world, readable);
    take(&mut world);
    let before = icon_of(&world, &hana);

    // SHIORI だけの読み直しは、起動の鍵だけを当て直す。
    hana.boot = BootKey(2);
    bind(&mut world, hana.seat, hana.boot);
    drain_with(&mut world, readable);
    assert!(take(&mut world).is_empty());
    assert_eq!(icon_of(&world, &hana), before);
    say(&world, &hana, &["b.png"]);
    drain_with(&mut world, readable);
    assert_eq!(take(&mut world), [hana.shows("kept", "b.png")]);

    rename(&mut world, &mut hana, "hana2");
    assert_eq!(take(&mut world), [hana.shows("kept", "b.png")]);
}

#[test]
fn a_seat_without_a_window_is_sent_to_only_when_a_cue_arrives() {
    let tmp = TempPath::under_target("tray_script_idle");
    let mut world = tray_world();
    let hana = seat_ghost(&mut world, &tmp, "hana", 1);
    world.run_schedule(Input);
    assert!(take(&mut world).is_empty());

    say(&world, &hana, &["a.png"]);
    drain_with(&mut world, readable);
    assert_eq!(take(&mut world), [hana.shows("areka/hana", "a.png")]);

    for _ in 0..3 {
        world.run_schedule(Input);
    }
    assert!(take(&mut world).is_empty());
}

#[test]
fn every_replacement_is_sent_without_reading_the_descript_again() {
    const IGNORED: &str = "tray_icon_interval_ignored";
    let tmp = TempPath::under_target("tray_script_resend");
    let mut world = tray_world();
    let mut hana = seat_ghost(&mut world, &tmp, "hana", 1);
    std::fs::write(
        hana.picture("descript.txt"),
        "charset,UTF-8\r\nicon,own.ico\r\nicon.interval,100\r\n",
    )
    .unwrap();
    let ((), events) = capture(|| rename(&mut world, &mut hana, "hana"));
    assert_eq!(events_named(&events, IGNORED).len(), 1, "{events:?}");
    take(&mut world);

    let ((), events) = capture(|| {
        for _ in 0..10 {
            say(&world, &hana, &["a.png"]);
            drain_with(&mut world, readable);
        }
    });
    let sent = hana.shows("areka/hana", "a.png");
    assert_eq!(take(&mut world), vec![sent; 10]);
    assert!(events_named(&events, IGNORED).is_empty(), "{events:?}");
}

/// `Input` の段に載った系が、本番の確かめと絵の読み手で当てる。
#[test]
fn the_registered_system_applies_pictures_that_windows_can_read() {
    // SAFETY: テストスレッドごとの COM 初期化。結果は既初期化でも続けてよいので捨てる。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let tmp = TempPath::under_target("tray_script_system");
    let mut world = tray_world();
    let hana = seat_ghost(&mut world, &tmp, "hana", 1);
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("icon");
    for file in ["tray.ico", "tray-32.png"] {
        std::fs::copy(samples.join(file), hana.picture(file)).unwrap();
        say(&world, &hana, &[file]);
        world.run_schedule(Input);
        assert_eq!(take(&mut world), [hana.shows("areka/hana", file)]);
    }

    say(&world, &hana, &["a.png"]);
    let ((), events) = capture(|| world.run_schedule(Input));
    assert!(take(&mut world).is_empty());
    assert_eq!(events_named(&events, REFUSED).len(), 1, "{events:?}");
}
