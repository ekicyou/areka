//! 起動の入口の答えと、2 つ目の areka の終わり方の試験（画面は出さない）。

use std::time::Duration;

use areka_input::input_slot::InputSlot;
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_session::boot_guard::enter::{RefusedWhy, SilentWhy, UnguardedWhy};
use areka_session::boot_guard::wire::GhostPoint;
use areka_session::ghost_session::register_systems;
use bevy_ecs::schedule::{InternedSystemSet, NodeId, Schedules, SystemSet};
use bevy_ecs::system::{IntoSystem, System};
use log_capture_kit::{CapturedEvent, capture, events_named, warn_or_worse};
use temp_path_kit::TempPath;
use tracing::Level;
use wintf::AppExit;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;
use wintf::ecs::world::EcsWorld;

use super::*;
use crate::body_register::register_body;

const NAR: &str = r"C:\nars\one.nar";
/// 引き渡す物と、引き渡しで使わない物の両方。
const FULL: &[&str] = &[
    "--ghost",
    "emo2",
    "--install",
    NAR,
    "--random",
    "--option",
    "deletesource,nobootcheck",
];

fn given(args: &[&str]) -> (StartupOptions, StartupInstall) {
    let args: Vec<String> = std::iter::once("areka.exe")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    let opts = crate::cli::parse::parse(&args).options;
    let install = StartupInstall::new_with(opts.install.clone(), None);
    (opts, install)
}

fn has_archives(install: &StartupInstall) -> bool {
    !install.request().archives.is_empty()
}

/// 本物の見張りで、起動の入口を通る。
fn enter_in(profile: &Path, args: &[&str]) -> (Entered, StartupInstall) {
    let (opts, mut install) = given(args);
    let entered = enter_with(&opts, &mut install, profile, boot_guard::enter);
    (entered, install)
}

/// 見張りの答えを決めて、起動の入口を通る。
fn enter_told(profile: &Path, args: &[&str], verdict: Verdict) -> (Entered, StartupInstall) {
    let (opts, mut install) = given(args);
    let entered = enter_with(&opts, &mut install, profile, |_, _, _, _| (verdict, None));
    (entered, install)
}

#[track_caller]
fn booted(entered: Entered) -> ProcessHold {
    match entered {
        Entered::Boot(hold) => hold,
        Entered::Leave(_) => panic!("起動を続けるはず"),
    }
}

#[track_caller]
fn left(entered: Entered) -> Leave {
    match entered {
        Entered::Leave(leave) => leave,
        Entered::Boot(_) => panic!("起動せずに終わるはず"),
    }
}

/// 見張りを取り、受け口を開けた 1 つ目の areka。
fn first(profile: &Path) -> ProcessHold {
    let mut hold = booted(enter_in(profile, &[]).0);
    hold.open_door();
    hold
}

/// 2 つ目の areka の代わりに、別のスレッドで入口から終わりまで通る。
fn second(profile: &Path, args: &[&str]) -> Vec<CapturedEvent> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let (result, events) = capture(|| {
                    let (entered, install) = enter_in(profile, args);
                    assert!(!has_archives(&install), "持ち物は引き渡した");
                    left(entered).finish_with(true)
                });
                assert_eq!(result, Ok(()));
                events
            })
            .join()
            .unwrap()
    })
}

#[test]
fn a_handed_over_ask_is_recorded_and_ends_without_an_alert() {
    let profile = TempPath::under_target("boot-entry-handed-over");
    let hold = first(profile.path());
    let events = second(profile.path(), FULL);

    let asks = hold.door().unwrap().0.take_all();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].ghost, Some(GhostPoint::Name("emo2".into())));
    assert_eq!(asks[0].archives, [PathBuf::from(NAR)]);
    assert!(asks[0].delete_source && !asks[0].call_ghost);

    let done = events_named(&events, "boot_request_handed_over");
    assert_eq!(done.len(), 1, "{events:?}");
    assert_eq!(done[0].level, Level::INFO);
    assert_eq!(done[0].field("ghost"), Some(r#"Some(Name("emo2"))"#));
    assert!(done[0].field("archives").unwrap().contains("one.nar"));
    assert_eq!(done[0].field("call_ghost"), Some("false"));
    assert_eq!(done[0].field("delete_source"), Some("true"));
    assert!(done[0].field("ms").is_some());

    let unused = events_named(&events, "boot_request_unused_options");
    assert_eq!(unused.len(), 1, "{events:?}");
    assert_eq!(unused[0].level, Level::INFO);
    assert_eq!(
        unused[0].field("names"),
        Some(r#"["random", "nobootcheck"]"#)
    );

    assert_eq!(events_named(&events, "boot_guard_checked").len(), 1);
    // 前面に居ないプロセスは前面の権利を譲れないので、その記録は走らせ方しだいで出る。
    let yielding = events_named(&events, "boot_foreground_not_yielded").len();
    assert_eq!(events.len() - yielding, 3, "{events:?}");
    let written = std::fs::read_dir(profile.path()).map_or(0, Iterator::count);
    assert_eq!(written, 0, "記憶の置き場には何も書かない");
}

#[test]
fn a_bare_second_start_is_handed_over_without_unused_options() {
    let profile = TempPath::under_target("boot-entry-bare");
    let hold = first(profile.path());
    let events = second(profile.path(), &[]);
    assert_eq!(hold.door().unwrap().0.take_all().len(), 1);
    assert_eq!(events_named(&events, "boot_request_handed_over").len(), 1);
    assert_eq!(events_named(&events, "boot_guard_checked").len(), 1);
    assert_eq!(events.len(), 2, "{events:?}");
}

#[test]
fn an_unanswered_start_is_recorded_then_told_and_fails() {
    let cases = [
        (
            GaveUpWhy::Silent(SilentWhy::TimedOut),
            true,
            "Silent(TimedOut)",
        ),
        (GaveUpWhy::StillClosing, false, "StillClosing"),
        (
            GaveUpWhy::Refused(RefusedWhy::Version { theirs: Some(2) }),
            false,
            "Refused(Version { theirs: Some(2) })",
        ),
    ];
    let profile = Path::new(r"C:\areka-entry-tests\profile");
    for (why, maybe_accepted, reason) in cases {
        let verdict = Verdict::GaveUp {
            why,
            maybe_accepted,
        };
        let (result, events) = capture(|| {
            let (entered, install) = enter_told(profile, FULL, verdict);
            let result = left(entered).finish_with(true);
            drop(install);
            result
        });
        assert_eq!(result.unwrap_err().code(), E_FAIL);

        let order: Vec<_> = events
            .iter()
            .map(|event| (event.level, event.field_str("event").unwrap()))
            .collect();
        assert_eq!(
            order,
            [
                (Level::ERROR, "boot_guard_gave_up"),
                (Level::ERROR, "alert"),
                // 引き渡せなかった持ち物は残っている。
                (Level::WARN, "startup_install_not_submitted"),
            ]
        );
        let (gave_up, told) = (&events[0], &events[1]);
        assert_eq!(gave_up.field_str("reason"), Some(reason));
        let ask = gave_up.field("ask").unwrap();
        assert!(ask.contains("emo2") && ask.contains("one.nar"), "{ask}");
        let maybe = maybe_accepted.to_string();
        assert_eq!(gave_up.field("maybe_accepted"), Some(maybe.as_str()));
        assert!(gave_up.field("ms").is_some());

        assert_eq!(told.field("suppressed"), Some("true"), "画面は出さない");
        let body = told.field_str("body").unwrap();
        assert!(body.contains(unanswered_reason(&why)), "{body}");
        assert!(body.contains(&*profile.to_string_lossy()), "{body}");
        assert_eq!(body.contains("後で扱うかもしれません"), maybe_accepted);
    }
}

#[test]
fn a_free_guard_boots_with_a_door_and_keeps_the_install() {
    let profile = TempPath::under_target("boot-entry-free");
    let ((entered, install), events) = capture(|| enter_in(profile.path(), FULL));
    assert!(booted(entered).door().is_some());
    assert!(has_archives(&install));
    assert_eq!(events_named(&events, "boot_guard_checked").len(), 1);
    assert_eq!(events.len(), 1, "{events:?}");
}

#[test]
fn options_that_avoid_the_guard_boot_without_asking() {
    let profile = TempPath::under_target("boot-entry-avoid");
    let hold = first(profile.path());
    for (words, shared) in [("readonly", 0), ("standalone", 1)] {
        let args = ["--ghost", "emo2", "--install", NAR, "--option", words];
        // 取っ手はスレッドの持ち物なので、取ったスレッドの外から見る。
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let ((entered, install), events) = capture(|| enter_in(profile.path(), &args));
                assert!(booted(entered).door().is_none(), "{words}");
                assert!(has_archives(&install), "{words}");
                assert_eq!(warn_or_worse(&events).len(), shared, "{events:?}");
            });
        });
    }
    assert!(hold.door().unwrap().0.take_all().is_empty());
}

#[test]
fn an_unanswered_start_that_may_boot_itself_keeps_the_install() {
    let verdict = Verdict::Unguarded(UnguardedWhy::Unanswered {
        why: GaveUpWhy::StillClosing,
        maybe_accepted: false,
    });
    let profile = Path::new(r"C:\areka-entry-tests\profile");
    let ((entered, install), events) = capture(|| enter_told(profile, FULL, verdict));
    assert!(booted(entered).door().is_none());
    assert!(has_archives(&install));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn the_request_id_has_this_process_and_the_time() {
    let (opts, mut install) = given(&[]);
    let mut id = None;
    enter_with(&opts, &mut install, Path::new("x"), |_, _, _, ask| {
        id = Some(ask.id);
        (Verdict::HandedOver, None)
    });
    let pid = std::process::id();
    let (id, timeless) = (id.unwrap(), RequestId::new(pid, Duration::ZERO));
    let process = |id: RequestId| {
        let text = format!("{id:?}");
        text.split(", ").take(8).collect::<Vec<_>>().join(", ")
    };
    assert_eq!(process(id), process(timeless));
    assert_ne!(id, timeless);
}

/// 走った順だけでは、指定を外しても偶然同じ順に並べば通るので、順の指定そのものも見る。
#[test]
fn install_runs_the_desk_after_the_pointer_events_and_the_install_desk() {
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    world.insert_non_send(AppExit::new());
    register_systems(world);
    register_body(world);
    install(world, None);

    let desk = IntoSystem::into_system(desk::run).system_type();
    let installs = IntoSystem::into_system(crate::install::desk::drain).system_type();
    let pointer = IntoSystem::into_system(dispatch_pointer_events).system_type();
    {
        let schedules = world.resource::<Schedules>();
        let graph = schedules.get(Input).expect("Input の段が在る").graph();
        let found = |wanted| {
            let mut found = graph
                .systems
                .iter()
                .filter(|(_, system, _)| system.system_type() == wanted)
                .map(|(key, system, _)| (key, system.default_system_sets()[0]));
            let one = found.next().expect("載っている");
            assert!(found.next().is_none(), "登録は 1 回");
            one
        };
        let key_of = |set: InternedSystemSet| graph.system_sets.get_key(set).expect("組が在る");
        let run = NodeId::System(found(desk).0);
        let drain = NodeId::Set(key_of(found(installs).1));
        assert!(graph.dependency().graph().contains_edge(drain, run));
        let slot = NodeId::Set(key_of(InputSlot::AfterBalloonLeave.intern()));
        assert!(graph.hierarchy().graph().contains_edge(slot, run));
    }

    world.run_schedule(Input);
    let schedules = world.resource::<Schedules>();
    let input = schedules.get(Input).expect("Input の段が在る");
    let ran = |wanted| {
        let mut systems = input.systems().expect("1 回回したので組めている");
        let (_, system) = systems
            .find(|(_, system)| system.system_type() == wanted)
            .expect("載っている");
        system.get_last_run().get()
    };
    let at = [ran(pointer), ran(installs), ran(desk)];
    assert!(at.is_sorted(), "(配送, インストールの窓口, 頼み): {at:?}");
}

#[test]
fn install_puts_the_door_where_the_exit_notice_shuts_it() {
    let profile = TempPath::under_target("boot-entry-install");
    let hold = first(profile.path());
    let mut world = World::new();
    world.init_resource::<Schedules>();
    install(&mut world, hold.door());

    let inbox = world.resource::<BootDoor>().0.clone();
    assert!(!inbox.is_closing());
    tell(&world, LayerNotice::ExitStarted);
    drain_layer_notices(&mut world);
    assert!(inbox.is_closing());
}
