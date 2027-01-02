//! 終わりが始まったときに、扱っていない頼みを 1 回だけ記録して捨てる決定論テスト（見張り・箱・窓口は本物）。

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use areka_interface::seat_closing::{CloseScope, SeatClosing};
use areka_session::boot_guard;
use areka_session::boot_guard::enter::Verdict;
use areka_session::boot_guard::policy::GuardWords;
use areka_session::exit_wait::begin_close;
use areka_session::session_end::test_support::end_session;
use log_capture_kit::{CapturedEvent, capture, events_named};
use temp_path_kit::TempPath;
use tracing::Level;
use wintf::AppExit;

use super::tests::{Rig, SECOND, ask, guard};
use super::*;
use crate::boot_handoff::hold::ProcessHold;
use crate::install::desk::{desk_world, fake_worker_for_test};

/// 見張りを持つ areka（背景のスレッドは偽物）。
struct Areka {
    rig: Rig,
    hold: ProcessHold,
    profile: TempPath,
    _orders: Receiver<InstallOrder>,
}

impl Areka {
    fn new() -> Self {
        let profile = TempPath::under_target("boot-desk-exit");
        let hold = ProcessHold::new(Some(guard(&profile)));
        let mut world = desk_world();
        register(&mut world);
        world.insert_non_send(AppExit::new());
        world.insert_resource(hold.door().expect("見張りを持てば箱が在る"));
        let (orders, _) = fake_worker_for_test(&mut world);
        Self {
            rig: Rig::on(world),
            hold,
            profile,
            _orders: orders,
        }
    }

    fn inbox(&self) -> &Inbox {
        &self.rig.world.resource::<BootDoor>().0
    }

    fn close(&mut self, seat: GhostSeatId) {
        let mut closing = self.rig.world.resource_mut::<SeatClosing>();
        closing.accept(seat, CloseScope::One, false);
    }
}

/// 2 つ目の areka の代わりに、別のスレッドから頼みを渡す（同じスレッドからは見張りが空いて見える）。
fn hand_over(profile: &Path, ask: &BootAsk) -> Verdict {
    let enter = || boot_guard::enter(false, GuardWords::default(), profile, ask).0;
    std::thread::scope(|scope| scope.spawn(enter).join().unwrap())
}

fn nar_ask(number: u32) -> BootAsk {
    BootAsk {
        archives: vec![PathBuf::from("one.nar")],
        ..ask(number, None)
    }
}

/// 捨てた記録の（頼みの中身, どこまで扱ったか）。
fn dropped(events: &[CapturedEvent]) -> Vec<(String, String)> {
    events_named(events, "boot_request_dropped")
        .iter()
        .map(|e| {
            assert_eq!(e.level, Level::WARN);
            assert_eq!(e.field_str("reason"), Some("closing"));
            let ask = e.field("ask").unwrap().to_owned();
            (ask, e.field_str("progress").unwrap().to_owned())
        })
        .collect()
}

fn row(ask: &BootAsk, progress: &str) -> (String, String) {
    (format!("{ask:?}"), progress.to_owned())
}

/// 頼みを扱った記録が無い。
#[track_caller]
fn assert_none_served(events: &[CapturedEvent]) {
    for name in ["boot_request_ghost_served", "boot_request_install_done"] {
        assert!(events_named(events, name).is_empty(), "{events:?}");
    }
}

type Exit = fn(&mut Areka, GhostSeatId);

/// 終わり方。
const EXITS: [(&str, Exit); 3] = [
    (
        "最後のゴーストの別れの間の刻み",
        |areka, seat| {
            areka.close(seat);
            run(&mut areka.rig.world);
        },
    ),
    // 席は止まりかけていないので、知らせの受け手だけが箱を閉じる。
    ("ふつうの終了", |areka, _| {
        let _ = begin_close(&mut areka.rig.world);
    }),
    ("OS のセッションの終了", |areka, _| {
        end_session(&mut areka.rig.world, SECOND);
    }),
];

/// どの終わり方でも、箱の中・列の先頭・その後ろの頼みを 1 件ずつ、どこまで扱ったかを添えて残す。
/// 後からほかの片付けが走っても増えない。
#[test]
fn every_exit_logs_each_left_ask_once() {
    for (exit_name, exit) in EXITS {
        for (head, progress) in [
            (nar_ask(1), "installing"),
            (ask(1, Some("C")), "waiting_ghost"),
        ] {
            let mut areka = Areka::new();
            let seat = areka.rig.seat("A");
            let next = ask(2, Some("D"));
            areka
                .rig
                .tick(Duration::ZERO, vec![head.clone(), next.clone()]);
            let boxed = ask(3, Some("B"));
            assert_eq!(hand_over(areka.profile.path(), &boxed), Verdict::HandedOver);

            let ((), events) = capture(|| exit(&mut areka, seat));
            assert_eq!(
                dropped(&events),
                [
                    row(&boxed, "not_taken"),
                    row(&head, progress),
                    row(&next, "waiting")
                ],
                "{exit_name}"
            );
            assert_none_served(&events);
            assert!(areka.inbox().is_closing(), "{exit_name}");

            let ((), events) = capture(|| {
                run(&mut areka.rig.world);
                let _ = begin_close(&mut areka.rig.world);
                run(&mut areka.rig.world);
                areka.hold.let_go();
            });
            assert!(dropped(&events).is_empty(), "{exit_name}: {events:?}");
            assert_none_served(&events);
            let _ = areka.inbox().set_closing(false);
            assert!(areka.inbox().is_closing(), "{exit_name}: 二度と開かない");
        }
    }
}

/// 見張りを先に放しても、取り出していた頼みは知らせの受け手が 1 回だけ残す。
#[test]
fn letting_go_before_the_exit_notice_still_logs_each_ask_once() {
    let mut areka = Areka::new();
    areka.rig.seat("A");
    let taken = ask(1, Some("C"));
    areka.rig.tick(Duration::ZERO, vec![taken.clone()]);
    let boxed = ask(2, None);
    assert_eq!(hand_over(areka.profile.path(), &boxed), Verdict::HandedOver);

    let ((), events) = capture(|| areka.hold.let_go());
    assert_eq!(dropped(&events), [row(&boxed, "not_taken")]);
    let ((), events) = capture(|| {
        let _ = begin_close(&mut areka.rig.world);
        run(&mut areka.rig.world);
    });
    assert_eq!(dropped(&events), [row(&taken, "waiting_ghost")]);
}

/// 窓が見えるのを待つ列も空にする。
#[test]
fn the_waits_for_windows_end_with_the_exit() {
    for (exit_name, exit) in EXITS {
        let mut areka = Areka::new();
        areka.rig.tick(Duration::ZERO, vec![ask(1, None)]);
        let seat = areka.rig.seat("A");
        exit(&mut areka, seat);
        let events = areka.rig.tick(600 * SECOND, Vec::new());
        assert!(events.is_empty(), "{exit_name}: {events:?}");
    }
}

/// 捨てた頼みの番号は箱が忘れるので、終わりが続かなくなった後の送り直しは新しい頼みとして届く。
#[test]
fn a_dropped_ask_can_be_sent_again() {
    let mut areka = Areka::new();
    let a = areka.rig.seat("A");
    let again = ask(1, Some("C"));
    assert_eq!(hand_over(areka.profile.path(), &again), Verdict::HandedOver);
    run(&mut areka.rig.world);
    areka.close(a);
    let ((), events) = capture(|| run(&mut areka.rig.world));
    assert_eq!(dropped(&events), [row(&again, "waiting_ghost")]);

    areka.rig.seat("B");
    run(&mut areka.rig.world);
    assert!(!areka.inbox().is_closing());
    let (inbox, profile) = (areka.inbox(), areka.profile.path());
    let taken = std::thread::scope(|scope| {
        let second = scope.spawn(|| hand_over(profile, &again));
        let mut taken = Vec::new();
        while !second.is_finished() {
            taken.extend(inbox.take_all());
            std::thread::yield_now();
        }
        assert_eq!(second.join().unwrap(), Verdict::HandedOver);
        taken
    });
    assert_eq!(taken, [again]);
}

/// 見張りを持たない areka の終わりでは何も起きない。
#[test]
fn the_exit_notice_does_nothing_without_a_door() {
    let mut world = desk_world();
    register(&mut world);
    let (_, events) = capture(|| begin_close(&mut world));
    assert!(events.is_empty(), "{events:?}");
}
