use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_kanade::{KanadeMsg, KanadeNotice, ShioriMethod, WaitBudget};
use areka_placement::seat::GhostSeatIndex;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_sylphya::persist::withhold::WithholdGuard;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots, save_scope};
use log_capture_kit::{CapturedEvent, capture, levels_of};
use temp_path_kit::TempPath;
use tracing::Level;

use super::event::Content;
use super::watcher::Access;
use super::*;
use crate::file_tree_test_support::{tree, unwritable};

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

/// 許可は「許した」。2 回目からの一覧に、新しい通知が 1 件在る。
struct FakePort {
    /// 本物の知らせの受け取りと同じく送り口を持ち続ける。窓口が無くなっても通り道は閉じない。
    _commands: Sender<Command>,
    /// 送り手が居る間、許可の答えが返らない。
    held: Receiver<()>,
    lists: Cell<u32>,
    listed: Sender<()>,
}

impl Port for FakePort {
    type Item = ();

    fn access(&self) -> Result<Access, i32> {
        let _ = self.held.recv();
        Ok(Access::Allowed)
    }

    fn list(&self) -> Result<Vec<(u32, ())>, i32> {
        let _ = self.listed.send(());
        let earlier = self.lists.replace(self.lists.get() + 1);
        Ok((earlier > 0).then_some((1, ())).into_iter().collect())
    }

    fn created(&self, (): &()) -> i64 {
        0
    }

    fn read(&self, (): &()) -> Result<Content, i32> {
        Ok(Content {
            family: None,
            app: Some("app".to_owned()),
            texts: vec!["t".to_owned(), "body".to_owned()],
        })
    }

    fn subscribe(&mut self) -> Result<(), i32> {
        Ok(())
    }

    fn unsubscribe(&mut self) {}
}

struct Installed {
    bench: Bench,
    commands: Sender<Command>,
    release: Sender<()>,
    listed: Receiver<()>,
    thread: JoinHandle<()>,
}

fn bench_to_install(on: bool) -> Bench {
    let mut bench = Bench::new(on);
    bench.world.remove_non_send::<Desk>();
    bench.world.init_resource::<Schedules>();
    store(&bench.app_dir(), &on.to_string());
    bench
}

/// 「受け取る」を覚えた状態で、偽の口と本物のスレッドを据える。
fn install_fake() -> Installed {
    let mut bench = bench_to_install(true);
    let app_dir = bench.app_dir();
    let (release, held) = mpsc::channel();
    let (listed_tx, listed) = mpsc::channel();
    let (commands_tx, commands) = mpsc::channel();
    let mut thread = None;
    install_with(
        &mut bench.world,
        app_dir,
        Some("own".to_owned()),
        |body| {
            thread = Some(std::thread::spawn(body));
            Ok(())
        },
        move |commands| {
            let _ = commands_tx.send(commands.clone());
            Ok(FakePort {
                _commands: commands,
                held,
                lists: Cell::new(0),
                listed: listed_tx,
            })
        },
    );
    Installed {
        bench,
        commands: commands.recv().expect("口が作られる"),
        release,
        listed,
        thread: thread.expect("スレッドが起きる"),
    }
}

#[test]
fn a_picked_notice_reaches_the_ghost_through_the_input_schedule() {
    let Installed {
        mut bench,
        commands,
        release,
        listed,
        thread,
    } = install_fake();
    let (kanade, _notices) = bench.seat("A");
    assert!(is_on(&bench.world));
    drop(release);
    listed.recv().expect("残っていた物を覚える一覧");
    // 3 回目の一覧が始まれば、2 回目で拾った物はもう届いている。
    for _ in 0..2 {
        commands.send(Command::Changed).expect("スレッドが居る");
        listed.recv().expect("知らせの後の一覧");
    }
    bench.world.run_schedule(Input);
    assert_eq!(raised(&kanade), [refs("t")]);

    exit_wait::begin_close(&mut bench.world);
    thread.join().expect("Quit で終わる");
}

#[test]
fn exiting_sends_quit_and_does_not_wait_for_an_unanswered_call() {
    let Installed {
        mut bench,
        commands: _commands,
        release,
        listed: _listed,
        thread,
    } = install_fake();
    let ((), events) = capture(|| {
        exit_wait::begin_close(&mut bench.world).wait(WaitBudget {
            started: Instant::now(),
            limit: Duration::ZERO,
        });
    });
    assert!(!thread.is_finished());
    assert!(levels_of(&events, "exit_wait_timeout").is_empty());
    assert!(bench.world.get_non_send::<Desk>().is_none());

    drop(release);
    thread.join().expect("Quit で終わる");
}

#[test]
fn failing_to_start_leaves_a_warning_and_the_rest_keeps_working() {
    for thread_starts in [false, true] {
        let mut bench = bench_to_install(false);
        let app_dir = bench.app_dir();
        let ((), events) = capture(|| {
            install_with(
                &mut bench.world,
                app_dir,
                None,
                |body| {
                    if !thread_starts {
                        return Err(io::Error::from_raw_os_error(8));
                    }
                    body();
                    Ok(())
                },
                |_| Err::<FakePort, _>(-1),
            );
        });
        assert_eq!(
            levels_of(&events, "os_notification_start_failed"),
            [Level::WARN]
        );

        let ((), events) = capture(|| toggle(&mut bench.world));
        assert_eq!(
            levels_of(&events, "os_notification_watcher_gone"),
            [Level::WARN]
        );
        assert!(is_on(&bench.world));
        assert!(read_choice(&bench.app_dir()));
        bench.world.run_schedule(Input);
        exit_wait::begin_close(&mut bench.world);
        assert!(!bench.exiting());
    }
}
