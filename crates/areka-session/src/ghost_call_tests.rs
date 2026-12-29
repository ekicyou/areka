use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc;

use areka_ghost::BasewareRoot;
use areka_input::{MouseWiring, RegionSource};
use areka_interface::reload_in_flight::{ReloadOrigin, ReloadStage, ReloadTarget};
use areka_kanade::KanadeNotice;
use areka_placement::seat::GhostSeatIndex;
use areka_runtime::hit_region::HitRegion;
use areka_runtime::special_name::catalog_entry;
use log_capture_kit::{CapturedEvent, capture};

use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_session::GhostSeats;
use crate::ghost_switch_test_support::boot_context;
use crate::reload::test_support::plant_skin_switch;
use crate::seat_closing::request_close;
use areka_interface::seat_closing::SeatClosing;
use areka_interface::switch_in_flight::{PrevGhost, SwitchInFlight, SwitchStage, SwitchTarget};

struct Seat {
    id: GhostSeatId,
    kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

struct Rig {
    world: World,
    seats: Vec<Seat>,
}

fn ghost_dir(folder: &str) -> PathBuf {
    PathBuf::from(format!("ghost_call_tests/{folder}"))
}

/// `running` のフォルダの席を起きた順に据える（先頭が呼ぶ側）。
fn rig(running: &[&str]) -> Rig {
    let mut world = World::new();
    world.init_resource::<SeatClosing>();
    world.insert_resource(boot_context(
        &BasewareRoot::new(PathBuf::from("ghost_call_tests")),
        running[0],
    ));
    let seats = running
        .iter()
        .map(|folder| {
            let (kanade_tx, kanade) = mpsc::channel();
            let (notice_tx, notices) = mpsc::channel();
            let id = add_seat_for_test(
                &mut world,
                SeatFixture {
                    name: format!("{folder}name"),
                    sakura_name: format!("{folder}sakura"),
                    ghost_dir: ghost_dir(folder),
                    kanade: kanade_tx,
                    notices,
                    scopes: vec![0],
                },
            );
            Seat {
                id,
                kanade,
                _notices: notice_tx,
            }
        })
        .collect();
    Rig { world, seats }
}

fn catalog(folders: &[&str]) -> Vec<GhostEntry> {
    folders
        .iter()
        .map(|f| catalog_entry(f, Some(&format!("{f}name"))))
        .collect()
}

/// raise-event つきの依頼（raise-event 無しは受け付けた系の中で起こしにいくので、控えを見る試験では待たせる）。
fn name(n: &str) -> CallRequest {
    CallRequest {
        ghost: GhostSpec::Name(n.to_owned()),
        raise_event: true,
        origin: ChangeOrigin::Automatic,
    }
}

impl Rig {
    fn caller(&self) -> GhostSeatId {
        self.seats[0].id
    }

    fn call(
        &mut self,
        req: CallRequest,
        entries: &[GhostEntry],
    ) -> (CallVerdict, Vec<CapturedEvent>) {
        let caller = self.caller();
        let entries = entries.to_vec();
        let (verdict, events) =
            capture(|| request_ghost_call_with(&mut self.world, caller, req, |_| 0, |_| entries));
        (verdict, events)
    }

    fn target_folder(&self) -> Option<String> {
        in_seat_map::<CallInFlight>(&self.world, self.caller()).map(|f| f.target.folder.clone())
    }

    fn sent(&self) -> Vec<KanadeMsg> {
        self.seats
            .iter()
            .flat_map(|s| s.kanade.try_iter())
            .collect()
    }

    fn seat_count(&self) -> usize {
        let index = self.world.resource::<GhostSeatIndex>();
        self.world
            .non_send::<GhostSeats>()
            .in_boot_order(index)
            .count()
    }
}

fn reason_of<'a>(events: &'a [CapturedEvent], event: &str) -> Vec<&'a str> {
    events_named(events, event)
        .iter()
        .filter_map(|e| e.field_str("reason"))
        .collect()
}

#[test]
fn a_plain_name_matches_the_descript_name_then_the_folder_and_is_accepted() {
    let mut rig = rig(&["A"]);
    let (verdict, _) = rig.call(name("Xname"), &catalog(&["A", "X"]));
    assert_eq!(verdict, CallVerdict::Accepted);
    assert_eq!(rig.target_folder().as_deref(), Some("X"));

    let mut rig = self::rig(&["A"]);
    let (verdict, events) = rig.call(name("X"), &catalog(&["A", "X"]));
    assert_eq!(verdict, CallVerdict::Accepted);
    assert_eq!(rig.target_folder().as_deref(), Some("X"));
    assert_eq!(events_named(&events, "ghost_call_requested").len(), 1);
    let flight = in_seat_map::<CallInFlight>(&rig.world, rig.caller()).unwrap();
    assert!(matches!(flight.gap, CallGap::Waiting(_)));
    assert!(matches!(flight.copy, SwitchCopy::None));
    assert_eq!(
        flight.caller,
        CallerFace {
            folder: "A".into(),
            name: "Aname".into(),
            sakura_name: "Asakura".into(),
            dir: ghost_dir("A"),
        }
    );
}

#[test]
fn raise_event_asks_the_caller_for_a_talk_gap_marked_with_on_ghost_calling() {
    let mut rig = rig(&["A"]);
    let req = CallRequest {
        ghost: GhostSpec::Folder("X".into()),
        raise_event: true,
        origin: ChangeOrigin::Manual,
    };
    let (verdict, _) = rig.call(req, &catalog(&["A", "X"]));
    assert_eq!(verdict, CallVerdict::Accepted);

    let target = in_seat_map::<CallInFlight>(&rig.world, rig.caller())
        .unwrap()
        .target
        .clone();
    let sent = rig.seats[0].kanade.try_iter().collect::<Vec<_>>();
    assert_eq!(sent.len(), 1);
    match &sent[0] {
        KanadeMsg::AwaitTalkGap {
            raise: Some(raise), ..
        } => {
            assert_eq!(raise.id, "OnGhostCalling");
            assert_eq!(raise.method, ShioriMethod::Get);
            assert_eq!(
                raise.references,
                calling_refs(&target, ChangeOrigin::Manual)
            );
        }
        _ => panic!("印つきの台詞の切れ目の待ちでない"),
    }
    let flight = in_seat_map::<CallInFlight>(&rig.world, rig.caller()).unwrap();
    assert_eq!(flight.origin, ChangeOrigin::Manual);
    let CallGap::Waiting(gap) = &flight.gap else {
        panic!("台詞の切れ目を待っていない");
    };
    assert!(matches!(gap.try_recv(), Ok(None)), "答えはまだ届いていない");
}

#[test]
fn the_request_line_is_logged_before_kanade_is_asked_for_the_talk_gap() {
    let mut rig = rig(&["A"]);
    rig.seats[0].kanade = mpsc::channel().1;
    let (verdict, events) = rig.call(name("X"), &catalog(&["A", "X"]));
    assert_eq!(
        verdict,
        CallVerdict::CallerUnavailable {
            reason: "no_session"
        }
    );
    let order: Vec<_> = events
        .iter()
        .filter_map(|e| e.field_str("event"))
        .filter(|e| e.starts_with("ghost_call_"))
        .collect();
    assert_eq!(order, ["ghost_call_requested", "ghost_call_send_failed"]);
}

#[test]
fn the_production_entry_reads_the_catalog_from_the_boot_roots() {
    let mut rig = rig(&["A"]);
    let caller = rig.caller();
    let (verdict, events) = capture(|| request_ghost_call(&mut rig.world, caller, name("nobody")));
    assert_not_called(&rig, verdict, &events, CallVerdict::NotFound);
}

fn assert_not_called(rig: &Rig, verdict: CallVerdict, events: &[CapturedEvent], want: CallVerdict) {
    assert_eq!(verdict, want);
    assert!(in_seat_map::<CallInFlight>(&rig.world, rig.caller()).is_none());
    assert!(rig.sent().is_empty(), "断りでは何も送らない");
    assert_eq!(rig.seat_count(), rig.seats.len(), "断りで席が増えない");
    assert!(
        events.iter().any(|e| e.level == tracing::Level::WARN),
        "断りは記録が 1 件以上: {events:?}"
    );
}

#[test]
fn an_unknown_name_is_not_found() {
    let mut rig = rig(&["A"]);
    let (verdict, events) = rig.call(name("nobody"), &catalog(&["A", "X"]));
    assert_not_called(&rig, verdict, &events, CallVerdict::NotFound);
    assert_eq!(reason_of(&events, "ghost_call_unknown"), vec!["name"]);
}

#[test]
fn lastinstalled_without_a_record_or_with_a_missing_one_is_not_found() {
    let mut rig = rig(&["A"]);
    let (verdict, events) = rig.call(name("lastinstalled"), &catalog(&["A", "X"]));
    assert_not_called(&rig, verdict, &events, CallVerdict::NotFound);
    assert_eq!(
        reason_of(&events, "ghost_call_unknown"),
        vec!["lastinstalled_none"]
    );

    let mut rig = self::rig(&["A"]);
    rig.world.insert_resource(LastInstalledGhost("gone".into()));
    let (verdict, events) = rig.call(name("lastinstalled"), &catalog(&["A", "X"]));
    assert_not_called(&rig, verdict, &events, CallVerdict::NotFound);
    assert_eq!(
        reason_of(&events, "ghost_call_unknown"),
        vec!["lastinstalled_missing"]
    );
}

#[test]
fn lastinstalled_is_called_unless_it_is_running() {
    let mut rig = rig(&["A", "B"]);
    rig.world.insert_resource(LastInstalledGhost("X".into()));
    let (verdict, _) = rig.call(name("lastinstalled"), &catalog(&["A", "B", "X"]));
    assert_eq!(verdict, CallVerdict::Accepted);
    assert_eq!(rig.target_folder().as_deref(), Some("X"));

    let mut rig = self::rig(&["A", "B"]);
    rig.world.insert_resource(LastInstalledGhost("B".into()));
    let (verdict, events) = rig.call(name("lastinstalled"), &catalog(&["A", "B", "X"]));
    let b = rig.seats[1].id;
    assert_not_called(
        &rig,
        verdict,
        &events,
        CallVerdict::RunningInOtherSeat { seat: b },
    );
    assert_eq!(
        reason_of(&events, "ghost_call_refused"),
        vec!["running_in_other_seat"]
    );
}

#[test]
fn random_picks_only_among_ghosts_not_running_and_is_not_found_when_none_is_left() {
    let mut rig = rig(&["A", "C"]);
    let entries = catalog(&["A", "B", "C", "D"]);
    let caller = rig.caller();
    let offered = Cell::new(0);
    let entries_for_read = entries.clone();
    let verdict = request_ghost_call_with(
        &mut rig.world,
        caller,
        name("random"),
        |n| {
            offered.set(n);
            1
        },
        |_| entries_for_read,
    );
    assert_eq!(verdict, CallVerdict::Accepted);
    assert_eq!(offered.get(), 2, "候補は動いていない B・D の 2 体");
    assert_eq!(rig.target_folder().as_deref(), Some("D"));

    let mut rig = self::rig(&["A", "B"]);
    let (verdict, events) = rig.call(name("random"), &catalog(&["A", "B"]));
    assert_not_called(&rig, verdict, &events, CallVerdict::NotFound);
    assert_eq!(
        reason_of(&events, "ghost_call_unknown"),
        vec!["random_empty"]
    );
}

#[test]
fn sequential_starts_after_the_caller_skips_running_ghosts_and_wraps() {
    let mut rig = rig(&["A", "B"]);
    let (verdict, _) = rig.call(name("sequential"), &catalog(&["A", "B", "C", "D"]));
    assert_eq!(verdict, CallVerdict::Accepted);
    assert_eq!(rig.target_folder().as_deref(), Some("C"));

    let mut rig = self::rig(&["C", "D"]);
    let (verdict, _) = rig.call(name("sequential"), &catalog(&["A", "B", "C", "D"]));
    assert_eq!(verdict, CallVerdict::Accepted);
    assert_eq!(rig.target_folder().as_deref(), Some("A"));

    let mut rig = self::rig(&["A", "B"]);
    let (verdict, events) = rig.call(name("sequential"), &catalog(&["A", "B"]));
    assert_not_called(&rig, verdict, &events, CallVerdict::NotFound);
    assert_eq!(
        reason_of(&events, "ghost_call_unknown"),
        vec!["sequential_empty"]
    );
}

#[test]
fn calling_itself_is_refused_as_running() {
    let mut rig = rig(&["A"]);
    let (verdict, events) = rig.call(name("Aname"), &catalog(&["A", "X"]));
    let a = rig.caller();
    assert_not_called(
        &rig,
        verdict,
        &events,
        CallVerdict::RunningInOtherSeat { seat: a },
    );
}

fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (0, 0),
    }
}

fn plant_closing(rig: &mut Rig) {
    let caller = rig.caller();
    let (close_tx, _close_rx) = mpsc::channel();
    put_in_seat_map(
        &mut rig.world,
        caller,
        MouseWiring::new(close_tx, RegionSource::Mock(no_hit)),
    );
    request_close(&mut rig.world, caller, 0);
    assert!(is_closing(&rig.world, caller));
    rig.sent();
}

fn plant_switching(rig: &mut Rig) {
    let caller = rig.caller();
    put_in_seat_map(
        &mut rig.world,
        caller,
        SwitchInFlight {
            target: SwitchTarget {
                dir: ghost_dir("Y"),
                folder: "Y".into(),
                name: "Y".into(),
                sakura_name: None,
            },
            prev: PrevGhost {
                dir: ghost_dir("A"),
                name: None,
                sakura_name: None,
                shell_folder: String::new(),
            },
            stage: SwitchStage::SendOff,
            boot_event: None,
            copy: SwitchCopy::None,
        },
    );
}

fn plant_busy(rig: &mut Rig) {
    let caller = rig.caller();
    put_in_seat_map(
        &mut rig.world,
        caller,
        CallInFlight {
            purpose: CallPurpose::Call,
            target: CallTarget {
                dir: ghost_dir("Y"),
                folder: "Y".into(),
                name: "Y".into(),
                sakura_name: None,
            },
            caller: CallerFace {
                folder: "A".into(),
                name: "A".into(),
                sakura_name: String::new(),
                dir: ghost_dir("A"),
            },
            origin: ChangeOrigin::Automatic,
            gap: CallGap::NotRaised,
            copy: SwitchCopy::None,
        },
    );
}

fn raised(n: &str) -> CallRequest {
    name(n)
}

fn not_raised(n: &str) -> CallRequest {
    CallRequest {
        raise_event: false,
        ..name(n)
    }
}

/// 止まりかけ・切り替え中 → 控え済み → 台詞の切れ目が使用中 → 文脈無し の順に、先の断りが勝つ。
#[test]
fn refusals_come_in_order() {
    let entries = catalog(&["A", "X"]);
    let all = |rig: &mut Rig, upto: usize| {
        let plants: [fn(&mut Rig); 4] = [plant_closing, plant_switching, plant_busy, |rig| {
            plant_skin_switch(
                &mut rig.world,
                areka_interface::skin::SkinKind::Shell,
                &ghost_dir("A"),
            )
        }];
        for plant in &plants[upto..] {
            plant(rig);
        }
        rig.world.remove_resource::<BootContext>();
    };
    let cases = [
        (0, CallVerdict::CallerUnavailable { reason: "closing" }),
        (
            1,
            CallVerdict::CallerUnavailable {
                reason: "switching",
            },
        ),
        (2, CallVerdict::Busy),
        (
            3,
            CallVerdict::CallerUnavailable {
                reason: "talk_gap_busy",
            },
        ),
        (4, CallVerdict::NoContext),
    ];
    for (upto, want) in cases {
        let mut rig = rig(&["A"]);
        all(&mut rig, upto);
        let (verdict, events) = rig.call(raised("X"), &entries);
        assert_eq!(verdict, want, "{upto} 番目から据えた");
        assert!(rig.sent().is_empty(), "{upto}: 断りでは何も送らない");
        assert_eq!(rig.seat_count(), 1, "{upto}: 席が増えない");
        assert!(
            !events_named(&events, "ghost_call_refused").is_empty(),
            "{upto}: 断りの記録: {events:?}"
        );
        assert_eq!(
            in_seat_map::<CallInFlight>(&rig.world, rig.caller()).is_some(),
            upto <= 2,
            "{upto}: 控えは据えたものだけ"
        );
    }
}

#[test]
fn a_busy_talk_gap_refuses_only_calls_that_raise_the_event() {
    let entries = catalog(&["A", "X"]);

    let mut rig = rig(&["A"]);
    let caller = rig.caller();
    put_in_seat_map(
        &mut rig.world,
        caller,
        ReloadInFlight {
            target: ReloadTarget::Shiori,
            origin: ReloadOrigin::Script,
            ghost: "A".into(),
            stage: ReloadStage::Switching {
                reserved: ghost_dir("A"),
            },
        },
    );
    let (verdict, events) = rig.call(raised("X"), &entries);
    assert_not_called(
        &rig,
        verdict,
        &events,
        CallVerdict::CallerUnavailable {
            reason: "talk_gap_busy",
        },
    );

    let (verdict, _) = rig.call(not_raised("X"), &entries);
    assert_eq!(
        verdict,
        CallVerdict::Failed {
            reason: "not_found"
        },
        "raise-event 無しなら待ちを使わず、同じ系の中で（無いフォルダを）起こしにいく"
    );
}
