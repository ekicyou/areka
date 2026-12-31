//! 説明書と設定の窓を開く要求を、受け口から窓の道まで通すテスト。

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_interface::layer_notice::{LayerNotice, tell};
use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::GhostSeatId;
use areka_reactor::PageRequest;
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use areka_session::readme::readme_cue::ReadmeCueSink;
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::menu::reactor_show::FakeFoundation;
use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;

type Ends = (Receiver<KanadeMsg>, Sender<KanadeNotice>);

/// 窓を出せる偽の土台を据える。
fn insert_fake_foundation(world: &mut World) -> Rc<RefCell<FakeFoundation>> {
    let fake = Rc::new(RefCell::new(FakeFoundation {
        state: areka_reactor::FoundationState::Usable,
        outcome: None,
        opened: Vec::new(),
        closes: 0,
        releases: 0,
        shown: Vec::new(),
        settings: Vec::new(),
        refreshed: Vec::new(),
        pointed: None,
    }));
    world.insert_non_send(Rc::clone(&fake));
    fake
}

/// 本体の機能を登録し、窓を出せる偽の土台を据えた World。
fn body_world() -> (World, Rc<RefCell<FakeFoundation>>) {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    crate::body_register::register_body(&mut world);
    let fake = insert_fake_foundation(&mut world);
    (world, fake)
}

fn seat(world: &mut World, name: &str) -> (GhostSeatId, Ends) {
    let (kanade, kanade_rx) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_owned(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from("ghost").join(name),
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    (id, (kanade_rx, notice_tx))
}

fn bind(world: &World, seat: GhostSeatId, boot: BootKey) {
    tell(
        world,
        LayerNotice::SeatBound {
            seat,
            boot: Some(boot),
        },
    );
}

/// 台本 1 本ぶんの受け口の全部（登録された受け口と、areka-session の開く系の受け口）。
fn talk_sinks(world: &World, boot: BootKey) -> Vec<Box<dyn BootCueSink>> {
    // 受信端を捨てるので、areka-session の受け口が送れば `readme_cue_send_failed` が残る。
    let session: Box<dyn BootCueSink> = Box::new(ReadmeCueSink::new(mpsc::channel().0));
    let registered = world.resource::<ScriptCueSinks>().for_boot(boot);
    registered
        .into_iter()
        .chain([session])
        .map(|sink| sink.clone_box().clone_box())
        .collect()
}

fn emit(sinks: &mut [Box<dyn BootCueSink>], args: &[&str]) {
    for sink in sinks {
        sink.emit(carrier_cue("open", args));
    }
}

fn opened_readme(events: &[CapturedEvent]) -> Vec<(String, String)> {
    events_named(events, "readme_window_requested")
        .into_iter()
        .map(|e| {
            let field = |name: &str| e.field_str(name).or(e.field(name)).unwrap().to_owned();
            (field("seat"), field("tag"))
        })
        .collect()
}

/// 台本ごとの複製から届いた 2 つの綴りは、流した席の説明書と設定の窓を 1 回ずつ開く。
#[test]
fn both_spellings_open_once_on_the_seat_of_the_script() {
    let (mut world, fake) = body_world();
    let (_a, _a_ends) = seat(&mut world, "a");
    let (b, _b_ends) = seat(&mut world, "b");
    let mut sinks = talk_sinks(&world, BootKey(1));
    bind(&world, b, BootKey(1));

    let ((), events) = capture(|| {
        emit(&mut sinks, &["readme"]);
        emit(&mut sinks, &["configurationdialog", "developer", "extra"]);
        emit(&mut sinks, &["configurationdialog"]);
        drain(&mut world);
        drain(&mut world);
    });

    assert_eq!(
        opened_readme(&events),
        [(b.to_string(), r"\![open,readme]".to_owned())]
    );
    let requested = events_named(&events, "settings_window_requested");
    let seats: Vec<_> = requested.iter().map(|e| e.field("seat")).collect();
    let b = b.get().to_string();
    assert_eq!(seats, [Some(b.as_str()); 2]);
    let pages: Vec<bool> = fake
        .borrow()
        .settings
        .iter()
        .map(|(_, page)| matches!(page, PageRequest::Select(_)))
        .collect();
    assert_eq!(pages, [true, false], "ID を渡した要求だけがページを選ぶ");
    assert!(events_named(&events, "readme_cue_send_failed").is_empty());
}

/// 引数付きの説明書の綴りは、areka-session の受け口と同じ出所の警告を 1 件だけ残し、何も開かない。
#[test]
fn a_readme_with_arguments_warns_once_and_opens_nothing() {
    let (mut world, _fake) = body_world();
    let (a, _ends) = seat(&mut world, "a");
    let mut sinks = talk_sinks(&world, BootKey(1));
    bind(&world, a, BootKey(1));

    let ((), events) = capture(|| {
        emit(&mut sinks, &["readme", "ghost", "x"]);
        drain(&mut world);
    });

    let warned = events_named(&events, "readme_cue_unsupported");
    assert_eq!(warned.len(), 1);
    assert_eq!(
        (warned[0].level, warned[0].target.as_str()),
        (Level::WARN, "areka_session::readme::readme_cue")
    );
    assert_eq!(warned[0].field("arguments"), Some(r#"["ghost", "x"]"#));
    assert!(opened_readme(&events).is_empty());
}

/// 担当外の cue は、この受け口では何も送らず記録もしない。
#[test]
fn other_cues_leave_nothing() {
    let (tx, rx) = seat_cues::test_support::bound_channel();
    let mut sink = WindowOpenCueSink::new(tx);
    let ((), events) = capture(|| {
        for (name, args) in [
            ("open", &["help"][..]),
            ("open", &["browser", "https://example.com/"]),
            ("open", &[]),
            ("move", &["readme"]),
        ] {
            dola::cue::CueSink::emit(&mut sink, carrier_cue(name, args));
        }
    });
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(rx.try_iter().count(), 0);
}

/// 据え直した席では、汲んでいない要求の数を今までと同じ出所で 1 件残して捨て、前の受け口は送れずに警告を残す。
#[test]
fn a_reseated_seat_drops_its_requests_and_closes_the_old_sinks() {
    let (mut world, _fake) = body_world();
    let (a, _ends) = seat(&mut world, "a");
    let mut sinks = talk_sinks(&world, BootKey(1));
    bind(&world, a, BootKey(1));
    drain_layer_notices(&mut world);
    emit(&mut sinks, &["readme"]);
    emit(&mut sinks, &["configurationdialog"]);

    bind(&world, a, BootKey(2));
    let ((), events) = capture(|| {
        drain(&mut world);
        emit(&mut sinks, &["readme"]);
        drain(&mut world);
    });

    let dropped = events_named(&events, "readme_requests_dropped");
    assert_eq!(dropped.len(), 1);
    assert_eq!(
        (dropped[0].level, dropped[0].target.as_str()),
        (Level::WARN, "areka_session::readme")
    );
    assert_eq!(dropped[0].field("seat"), Some(a.to_string().as_str()));
    assert_eq!(dropped[0].field("requests"), Some("2"));
    let failed = events_named(&events, "readme_cue_send_failed");
    assert_eq!(failed.len(), 1);
    assert_eq!(
        (failed[0].level, failed[0].target.as_str()),
        (Level::WARN, "areka_session::readme::readme_cue")
    );
    assert!(opened_readme(&events).is_empty());
    assert!(events_named(&events, "settings_window_requested").is_empty());
}

/// 本物の起動を通す。`OnBoot` の台本の `\![open,readme]` は、読み込みを経て説明書の窓を 1 回だけ開く。
#[test]
fn a_boot_script_opens_the_readme_window_once() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\![open,readme]\e"))),
    )]);
    rig.plant_boot_record("A");
    let fake = insert_fake_foundation(&mut rig.world);

    rig.boot("A");
    let steady = rig.wait_steady();
    let shown = rig.pump_talking_until(|_| !fake.borrow().shown.is_empty());
    let windows = fake.borrow().shown.clone();
    let down = rig.shutdown();

    assert_eq!(
        (steady, shown, windows, down),
        (true, true, vec![(crate::menu::README_WINDOW, 0)], true),
        "(定常・窓を出した・出した窓・降ろせた)"
    );
}
