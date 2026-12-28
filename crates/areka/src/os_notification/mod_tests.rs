use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use areka_kanade::{KanadeMsg, KanadeNotice, ShioriMethod};
use areka_placement::seat::GhostSeatIndex;
use areka_session::app_exit::{ExitOrigin, FirstExit};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_sylphya::persist::withhold::WithholdGuard;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots, save_scope};
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;
use crate::session_tests::{levels_of, tree, unwritable};

const MARK: &str = "目印の文";

struct Bench {
    world: World,
    commands: Option<Receiver<Command>>,
    deliver: Sender<Delivery>,
    calls: Rc<RefCell<Vec<&'static str>>>,
    app: TempPath,
}

impl Bench {
    /// 同意の答えは、試験が `asking` を下ろすまで来ない。
    fn new(on: bool) -> Self {
        let app = TempPath::under_target("os-notification-desk");
        let (command_tx, commands) = mpsc::channel();
        let (deliver, deliveries) = mpsc::channel();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut world = World::new();
        world.init_resource::<GhostSeatIndex>();
        world.insert_non_send(Desk {
            on,
            app_dir: app.child("app"),
            commands: command_tx,
            deliveries,
            asking: Arc::default(),
            ask_consent: Box::new({
                let calls = Rc::clone(&calls);
                move |_, asking: Arc<AtomicBool>| {
                    assert!(asking.load(Ordering::SeqCst));
                    calls.borrow_mut().push("ask");
                }
            }),
            open_settings: Box::new({
                let calls = Rc::clone(&calls);
                move || calls.borrow_mut().push("settings")
            }),
        });
        Self {
            world,
            commands: Some(commands),
            deliver,
            calls,
            app,
        }
    }

    fn seat(&mut self, name: &str) -> (Receiver<KanadeMsg>, Sender<KanadeNotice>) {
        let (kanade_tx, kanade) = mpsc::channel();
        let (notice_tx, notices) = mpsc::channel();
        add_seat_for_test(
            &mut self.world,
            SeatFixture {
                name: name.into(),
                sakura_name: name.into(),
                ghost_dir: PathBuf::from(format!("os_notification_tests/{name}")),
                kanade: kanade_tx,
                notices,
                scopes: vec![],
            },
        );
        (kanade, notice_tx)
    }

    fn deliver(&mut self, deliveries: impl IntoIterator<Item = Delivery>) {
        for delivery in deliveries {
            self.deliver.send(delivery).expect("窓口が在る");
        }
        handle_deliveries(&mut self.world);
    }

    fn deliver_all_kinds(&mut self) {
        self.deliver([notice("t"), Delivery::AskConsent, Delivery::OpenSettings]);
    }

    fn chosen(&self) -> Vec<bool> {
        let commands = self.commands.as_ref().expect("受け手が在る");
        commands
            .try_iter()
            .map(|command| match command {
                Command::Choose(on) => on,
                _ => panic!("選択のほかの命令が届いた"),
            })
            .collect()
    }

    fn app_dir(&self) -> PathBuf {
        self.app.child("app")
    }

    fn exiting(&self) -> bool {
        self.world.contains_resource::<FirstExit>()
    }
}

fn notice(title: &str) -> Delivery {
    Delivery::Notice(refs(title))
}

fn refs(title: &str) -> Vec<String> {
    vec!["app".to_owned(), title.to_owned(), "body".to_owned()]
}

/// 席に届いた通知のイベントの Reference。
fn raised(kanade: &Receiver<KanadeMsg>) -> Vec<Vec<String>> {
    kanade
        .try_iter()
        .map(|msg| match msg {
            KanadeMsg::RaiseEvent {
                id,
                references,
                method: ShioriMethod::Get,
                reply: None,
            } if id == "OnOSNotification" => references,
            _ => panic!("通知のイベントでない物が届いた"),
        })
        .collect()
}

fn store(app: &Path, value: &str) {
    let roots = ScopeRoots {
        app: Some(app.to_path_buf()),
        ..ScopeRoots::default()
    };
    let entries = vec![(PersistKey::OsNotification, value.to_owned())];
    assert_eq!(
        save_scope(PersistScope::App, &roots, &fs_backend(), entries),
        PersistOutcome::Saved
    );
}

fn assert_no_mark(events: &[CapturedEvent]) {
    assert!(!events.is_empty());
    for event in events {
        assert!(
            !format!("{event:?}").contains(MARK),
            "{:?}",
            event.message()
        );
    }
}

#[test]
fn the_choice_is_off_at_first_and_survives_a_restart() {
    let mut bench = Bench::new(false);
    assert!(!read_choice(&bench.app_dir()));
    assert!(!is_on(&bench.world));

    toggle(&mut bench.world);
    assert!(is_on(&bench.world));
    assert!(read_choice(&bench.app_dir()));

    toggle(&mut bench.world);
    assert!(!is_on(&bench.world));
    assert!(!read_choice(&bench.app_dir()));
    assert_eq!(bench.chosen(), [true, false]);
}

#[test]
fn an_unknown_stored_value_reads_as_off_with_a_warning() {
    let app = TempPath::under_target("os-notification-unknown");
    for (value, want, warnings) in [("true", true, 0), ("false", false, 0), ("yes", false, 1)] {
        store(app.path(), value);
        let (on, events) = capture(|| read_choice(app.path()));
        assert_eq!(on, want, "{value}");
        assert_eq!(
            levels_of(&events, "os_notification_choice_unreadable"),
            vec![Level::WARN; warnings],
            "{value}"
        );
    }
}

#[test]
fn a_choice_that_cannot_be_saved_still_holds_and_does_not_end_areka() {
    let mut bench = Bench::new(false);
    unwritable(&bench.app_dir());
    let ((), events) = capture(|| toggle(&mut bench.world));
    assert_eq!(
        levels_of(&events, "os_notification_choice_unsaved"),
        [Level::WARN]
    );
    assert!(is_on(&bench.world));
    assert_eq!(bench.chosen(), [true]);
    assert!(!bench.exiting());
}

#[test]
fn a_readonly_run_keeps_the_choice_in_the_run_only() {
    let mut bench = Bench::new(true);
    store(&bench.app_dir(), "true");
    let before = tree(&bench.app_dir());
    let guard = WithholdGuard::under(&bench.app_dir());
    let ((), events) = capture(|| toggle(&mut bench.world));
    assert_eq!(
        levels_of(&events, "os_notification_choice_withheld"),
        [Level::INFO]
    );
    assert!(levels_of(&events, "os_notification_choice_unsaved").is_empty());
    assert!(!is_on(&bench.world));
    assert_eq!(bench.chosen(), [false]);
    drop(guard);
    assert!(tree(&bench.app_dir()) == before);
    assert!(read_choice(&bench.app_dir()));
}

#[test]
fn a_notice_reaches_every_ghost_once() {
    let mut bench = Bench::new(true);
    let (a, _a_notices) = bench.seat("A");
    let (b, _b_notices) = bench.seat("B");
    bench.deliver([notice("t1"), notice("t2")]);
    handle_deliveries(&mut bench.world);
    for kanade in [&a, &b] {
        assert_eq!(raised(kanade), [refs("t1"), refs("t2")]);
    }
}

#[test]
fn everything_delivered_after_opting_out_or_while_exiting_is_dropped() {
    let mut bench = Bench::new(true);
    let (kanade, _notices) = bench.seat("A");
    bench.deliver_all_kinds();
    assert_eq!(raised(&kanade).len(), 1);
    assert_eq!(bench.calls.take(), ["ask", "settings"]);
    bench.world.non_send_mut::<Desk>().asking = Arc::default();

    toggle(&mut bench.world);
    bench.deliver_all_kinds();
    assert_eq!(raised(&kanade).len(), 0);
    assert_eq!(bench.calls.take(), [""; 0]);

    toggle(&mut bench.world);
    bench.deliver_all_kinds();
    assert_eq!(raised(&kanade).len(), 1);
    assert_eq!(bench.calls.take(), ["ask", "settings"]);
    bench.world.non_send_mut::<Desk>().asking = Arc::default();

    bench.world.insert_resource(FirstExit(ExitOrigin::Escape));
    bench.deliver_all_kinds();
    assert_eq!(raised(&kanade).len(), 0);
    assert_eq!(bench.calls.take(), [""; 0]);
}

#[test]
fn a_second_consent_request_waits_for_the_first_answer() {
    let mut bench = Bench::new(true);
    bench.deliver([Delivery::AskConsent]);
    toggle(&mut bench.world);
    toggle(&mut bench.world);
    bench.deliver([Delivery::AskConsent]);
    assert_eq!(bench.calls.take(), ["ask"]);

    let asking = Arc::clone(&bench.world.non_send::<Desk>().asking);
    asking.store(false, Ordering::SeqCst);
    bench.deliver([Delivery::AskConsent]);
    assert_eq!(bench.calls.take(), ["ask"]);
}

#[test]
fn no_failure_writes_the_content_to_the_log() {
    let mut bench = Bench::new(true);
    let (alive, _a_notices) = bench.seat("A");
    let (gone, _b_notices) = bench.seat("B");
    drop(gone);
    bench.commands = None;
    unwritable(&bench.app_dir());

    let ((), events) = capture(|| {
        bench.deliver([notice(MARK), Delivery::AskConsent, Delivery::OpenSettings]);
        bench.deliver.send(notice(MARK)).expect("窓口が在る");
        toggle(&mut bench.world);
        handle_deliveries(&mut bench.world);
        toggle(&mut bench.world);
        bench.world.insert_resource(FirstExit(ExitOrigin::Escape));
        bench.deliver([notice(MARK)]);
    });

    assert_eq!(raised(&alive), [refs(MARK)]);
    for (event, count) in [
        ("other_ghost_notice_send_failed", 1),
        ("os_notification_choice_unsaved", 2),
        ("os_notification_watcher_gone", 2),
    ] {
        assert_eq!(
            levels_of(&events, event),
            vec![Level::WARN; count],
            "{event}"
        );
    }
    assert_no_mark(&events);
}

#[test]
fn without_a_desk_the_choice_reads_as_off_and_toggling_does_nothing() {
    let mut world = World::new();
    toggle(&mut world);
    handle_deliveries(&mut world);
    assert!(!is_on(&world));
}
