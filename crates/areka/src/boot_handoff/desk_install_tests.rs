//! 引き渡された NAR を入れてからゴーストへ進む順の決定論テスト（窓口は本物・背景のスレッドは偽物か本物・
//! 時刻は引数で渡す）。

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use areka_session::ghost_swap::enter_for_test;
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use log_capture_kit::{CapturedEvent, capture, events_named};
use sample_ghost_kit::{NarBuilder, install_txt};
use temp_path_kit::TempPath;
use tracing::Level;
use wintf::ecs::Input;
use wintf::ecs::world::WakingSender;

use super::tests::{RAISE, Rig, SECOND, ask, late_row, ok, raise_row, raised, refused, served};
use super::*;
use crate::install::desk::{desk_world, drain, fake_worker_for_test, remove_desk_for_test};
use crate::install::judge::InstalledItem;
use crate::install::procedure_test_support::{ghost_nar, write_nar};
use crate::install::{ArchiveEnd, DeskAsk, queued_orders};
use crate::sample_test_support::switch_rig;

/// 本物の窓口と、背景のスレッドの代わり。
struct Desk {
    rig: Rig,
    orders: Receiver<InstallOrder>,
    asks: WakingSender<DeskAsk>,
}

impl Desk {
    fn new() -> Self {
        let mut world = desk_world();
        areka_session::ghost_session::register_systems(&mut world);
        let (orders, asks) = fake_worker_for_test(&mut world);
        Self {
            rig: Rig::on(world),
            orders,
            asks,
        }
    }

    /// 本番の順（窓口の取り出し → 進め役）で刻みを 1 回回す。
    fn tick(&mut self, after: Duration, asks: Vec<BootAsk>) -> Vec<CapturedEvent> {
        drain(&mut self.rig.world);
        self.rig.tick(after, asks)
    }

    /// 背景のスレッドが受け取った引き渡しの依頼 1 件（書庫・席・消すか）と札。
    #[track_caller]
    fn order(&mut self) -> (u32, (Vec<PathBuf>, Option<GhostSeatId>, bool)) {
        drain(&mut self.rig.world);
        let order = self.orders.try_recv().expect("依頼が届く");
        let InstallOrigin::Handoff {
            ticket,
            delete_source,
        } = order.origin
        else {
            panic!("引き渡しの依頼: {order:?}");
        };
        (ticket, (order.archives, order.seat, delete_source))
    }

    /// 背景のスレッドが依頼を終える。
    fn finish(&self, ticket: u32, ends: Vec<ArchiveEnd>) {
        let ends = DeskAsk::OrderEnds { ticket, ends };
        self.asks.send(ends).unwrap();
        self.asks.send(DeskAsk::OrderDone).unwrap();
    }

    fn installing(&self) -> bool {
        is_busy(&self.rig.world, BUSY_INSTALL)
    }
}

/// NAR を運ぶ頼み。
fn nar_ask(number: u32, archives: &[&str], ghost: Option<&str>, call_ghost: bool) -> BootAsk {
    BootAsk {
        archives: archives.iter().map(PathBuf::from).collect(),
        call_ghost,
        ..ask(number, ghost)
    }
}

/// ゴースト `folder` が入った終わり方。
fn ghost_in(folder: &str) -> ArchiveEnd {
    ArchiveEnd::Installed(vec![InstalledItem {
        kind: "ghost",
        name: folder.to_owned(),
        place: format!("C:/ghost/{folder}"),
    }])
}

/// NAR を扱い終えた記録の（レベル, 書庫ごとの結果, 入れられなかった理由）。
fn installs(events: &[CapturedEvent]) -> Vec<(Level, Option<String>, Option<String>)> {
    events_named(events, "boot_request_install_done")
        .iter()
        .map(|e| {
            (
                e.level,
                e.field("results").map(str::to_owned),
                e.field_str("reason").map(str::to_owned),
            )
        })
        .collect()
}

fn installed(results: &[(&str, &str)]) -> (Level, Option<String>, Option<String>) {
    (Level::INFO, Some(format!("{results:?}")), None)
}

fn not_installed(reason: &str) -> (Level, Option<String>, Option<String>) {
    (Level::WARN, None, Some(reason.to_owned()))
}

/// `callghost` を使わなかった理由。
fn skipped(events: &[CapturedEvent]) -> Vec<&str> {
    events_named(events, "boot_request_callghost_skipped")
        .iter()
        .map(|e| e.field_str("reason").unwrap())
        .collect()
}

/// `callghost` で呼んだゴーストのフォルダ名。
fn called(events: &[CapturedEvent]) -> Vec<&str> {
    events_named(events, "startup_callghost_requested")
        .iter()
        .map(|e| e.field("folder").unwrap())
        .collect()
}

/// 1 件の頼みの NAR を 1 つの依頼で出し、全部終わってから指定のゴーストを呼ぶ。`callghost` は使わない。
#[test]
fn the_named_ghost_is_called_after_all_the_archives() {
    let mut desk = Desk::new();
    let a = desk.rig.steady_seat("A");
    desk.rig.steady_seat("B");
    let mut asked = nar_ask(1, &["one.nar", "two.nar"], Some("C"), true);
    asked.delete_source = true;
    let events = desk.tick(Duration::ZERO, vec![asked]);
    assert!(served(&events).is_empty());
    let archives = vec!["one.nar".into(), "two.nar".into()];
    let (ticket, order) = desk.order();
    assert_eq!(order, (archives, Some(a), true));

    assert!(desk.tick(600 * SECOND, Vec::new()).is_empty(), "待ち続ける");
    desk.rig.assert_silent();

    desk.finish(ticket, vec![ArchiveEnd::Refused, ghost_in("D")]);
    let events = desk.tick(601 * SECOND, Vec::new());
    assert_eq!(
        installs(&events),
        [installed(&[
            ("one.nar", "refused"),
            ("two.nar", "installed")
        ])]
    );
    assert_eq!(skipped(&events), ["boot_target_given"]);
    assert_eq!(served(&events), [ok("C", "called")]);
    assert!(called(&events).is_empty());
    assert_eq!(desk.rig.finish_calls(0), ["C"]);
}

/// 窓口がほかの依頼を扱っている間と、先頭の席が無い間は、依頼を出さずに待つ。
#[test]
fn the_archives_wait_for_an_idle_desk_and_a_front_seat() {
    let mut desk = Desk::new();
    let asks = vec![
        nar_ask(1, &["one.nar"], None, false),
        nar_ask(2, &["two.nar"], None, false),
    ];
    desk.tick(Duration::ZERO, asks);
    desk.tick(600 * SECOND, Vec::new());
    assert!(!desk.installing(), "先頭の席が無い");

    let a = desk.rig.seat("A");
    desk.tick(601 * SECOND, Vec::new());
    let (ticket, order) = desk.order();
    assert_eq!(order, (vec!["one.nar".into()], Some(a), false));
    desk.tick(602 * SECOND, Vec::new());

    let ends = vec![ArchiveEnd::Declined];
    desk.asks.send(DeskAsk::OrderEnds { ticket, ends }).unwrap();
    let events = desk.tick(603 * SECOND, Vec::new());
    assert_eq!(installs(&events), [installed(&[("one.nar", "declined")])]);
    let queued = queued_orders(&desk.rig.world);
    assert!(queued.is_empty(), "まだ扱っている最中: {queued:?}");

    desk.asks.send(DeskAsk::OrderDone).unwrap();
    desk.tick(604 * SECOND, Vec::new());
    let (second, order) = desk.order();
    assert_eq!(order.0, [PathBuf::from("two.nar")]);
    assert_ne!(second, ticket);
}

/// `callghost` は最後に入ったゴーストを `OnGhostCalling` なしで呼び、窓が見えたら 1 回手前へ出す。
#[test]
fn callghost_calls_the_last_installed_ghost_without_an_event() {
    let mut desk = Desk::new();
    desk.rig.steady_seat("A");
    let asked = nar_ask(1, &["one.nar", "two.nar", "three.nar"], None, true);
    desk.tick(Duration::ZERO, vec![asked]);
    let (ticket, _) = desk.order();
    let ends = vec![ghost_in("B"), ghost_in("C"), ArchiveEnd::Abandoned];
    desk.finish(ticket, ends);

    let events = desk.tick(SECOND, Vec::new());
    assert_eq!(called(&events), ["C"]);
    let requested = events_named(&events, "ghost_call_requested");
    assert_eq!(requested.len(), 1);
    assert_eq!(requested[0].field("raise_event"), Some("false"));
    assert!(skipped(&events).is_empty());
    desk.rig.assert_silent();

    desk.rig.seat("C");
    let events = desk.tick(2 * SECOND, Vec::new());
    assert_eq!(raised(&events), [late_row(2, "C")]);
    assert!(desk.tick(3 * SECOND, Vec::new()).is_empty());
    desk.rig.assert_raised(&[&[0], &[1]]);
}

/// 取りやめになった呼び出しの後に同じゴーストを `callghost` で呼んでも、手前へ出すのは 1 回。
#[test]
fn callghost_replaces_the_wait_of_an_earlier_call() {
    let mut desk = Desk::new();
    desk.rig.steady_seat("A");
    let asks = vec![ask(1, Some("C")), nar_ask(2, &["one.nar"], None, true)];
    let events = desk.tick(Duration::ZERO, asks);
    assert_eq!(served(&events), [ok("C", "called")]);
    assert_eq!(desk.rig.finish_calls(0), ["C"]);
    let (ticket, _) = desk.order();
    desk.finish(ticket, vec![ghost_in("C")]);
    assert_eq!(called(&desk.tick(SECOND, Vec::new())), ["C"]);

    desk.rig.seat("C");
    let events = desk.tick(2 * SECOND, Vec::new());
    assert_eq!(raised(&events), [late_row(2, "C")]);
}

/// `callghost` のゴーストも、先頭のゴーストが定常に入るまで待ち、60 秒で諦めて次へ進む。
#[test]
fn callghost_waits_for_the_front_ghost_like_a_named_ghost() {
    for settles in [true, false] {
        let mut desk = Desk::new();
        let a = desk.rig.seat("A");
        let asks = vec![nar_ask(1, &["one.nar"], None, true), ask(2, Some("A"))];
        desk.tick(Duration::ZERO, asks);
        let (ticket, _) = desk.order();
        desk.finish(ticket, vec![ghost_in("C")]);
        let events = desk.tick(100 * SECOND, Vec::new());
        assert_eq!(installs(&events).len(), 1);
        assert!(called(&events).is_empty() && served(&events).is_empty());

        if settles {
            desk.rig.settle(a);
            let events = desk.tick(159 * SECOND, Vec::new());
            assert_eq!(called(&events), ["C"]);
            assert_eq!(served(&events), [ok("A", "running")]);
        } else {
            assert!(desk.tick(159 * SECOND, Vec::new()).is_empty());
            let events = desk.tick(160 * SECOND, Vec::new());
            assert!(called(&events).is_empty());
            let mut want = refused("C", "front_seat_not_steady");
            want.1 = format!("{:?}", "C");
            assert_eq!(served(&events), [want, ok("A", "running")]);
        }
    }
}

/// 入れたゴーストがもう動いていれば、見えていても隠れていても呼ばず、表示も並びも変えない。
#[test]
fn callghost_leaves_a_running_ghost_alone() {
    for hidden in [false, true] {
        let mut desk = Desk::new();
        let a = desk.rig.seat("A");
        desk.rig.seat("B");
        if hidden {
            enter_for_test(&mut desk.rig.world, a);
        }
        desk.tick(
            Duration::ZERO,
            vec![nar_ask(1, &["one.nar"], None, true), ask(2, Some("A"))],
        );
        let (ticket, _) = desk.order();
        desk.finish(ticket, vec![ghost_in("B")]);
        let events = desk.tick(SECOND, Vec::new());
        let running = events_named(&events, "startup_callghost_already_running");
        assert_eq!(running.len(), 1, "{events:?}");
        assert!(called(&events).is_empty());
        assert_eq!(served(&events), [ok("A", "running")], "次へ進む");
        assert!(desk.tick(2 * SECOND, Vec::new()).is_empty());
        desk.rig.assert_raised(&[&[0, 1], &[0]]);
        desk.rig.assert_silent();
    }
}

#[test]
fn callghost_without_an_installed_ghost_is_recorded() {
    let mut desk = Desk::new();
    desk.rig.steady_seat("A");
    desk.tick(Duration::ZERO, vec![nar_ask(1, &["one.nar"], None, true)]);
    let (ticket, _) = desk.order();
    desk.finish(ticket, vec![ArchiveEnd::Declined]);
    let events = desk.tick(SECOND, Vec::new());
    assert_eq!(skipped(&events), ["no_ghost_installed"]);
    assert!(called(&events).is_empty());
}

/// `callghost` が無ければ、入れただけで終わる。
#[test]
fn archives_alone_call_nobody() {
    let mut desk = Desk::new();
    desk.rig.steady_seat("A");
    desk.tick(Duration::ZERO, vec![nar_ask(1, &["one.nar"], None, false)]);
    let (ticket, _) = desk.order();
    desk.finish(ticket, vec![ghost_in("C")]);
    let events = desk.tick(SECOND, Vec::new());
    assert_eq!(installs(&events), [installed(&[("one.nar", "installed")])]);
    assert_eq!(events.len(), 1, "{events:?}");
    desk.rig.assert_silent();
}

/// スレッドが倒れて結果が失われても、その頼みのゴーストと次の頼みの NAR へ進む。
#[test]
fn a_lost_result_moves_on_to_the_ghost_and_the_next_ask() {
    let mut desk = Desk::new();
    desk.rig.steady_seat("A");
    let asks = vec![
        nar_ask(1, &["one.nar"], Some("A"), false),
        nar_ask(2, &["two.nar"], None, false),
    ];
    desk.tick(Duration::ZERO, asks);
    desk.order();
    desk.asks.send(DeskAsk::WorkerPanicked).unwrap();
    let (orders, _) = {
        drain(&mut desk.rig.world);
        fake_worker_for_test(&mut desk.rig.world)
    };
    desk.orders = orders;
    let events = desk.rig.tick(SECOND, Vec::new());
    assert_eq!(installs(&events), [not_installed("lost")]);
    assert_eq!(served(&events), [ok("A", "running")]);
    assert_eq!(desk.order().1.0, [PathBuf::from("two.nar")]);
}

/// 受付に断られたら、理由を残してゴーストへ進む。
#[test]
fn a_refused_order_moves_on_to_the_ghost() {
    let mut desk = Desk::new();
    desk.rig.steady_seat("A");
    remove_desk_for_test(&mut desk.rig.world);
    let asked = nar_ask(1, &["one.nar"], Some("C"), true);
    let events = desk.rig.tick(Duration::ZERO, vec![asked]);
    assert_eq!(installs(&events), [not_installed("NoDesk")]);
    assert_eq!(skipped(&events), ["boot_target_given"]);
    assert_eq!(served(&events), [ok("C", "called")]);
}

/// 前の頼みの NAR が終わらなくても、次の頼みが届いた刻みに窓を手前へ出す。
#[test]
fn windows_are_raised_while_the_archives_of_an_earlier_ask_are_installed() {
    let mut desk = Desk::new();
    desk.rig.steady_seat("A");
    desk.tick(Duration::ZERO, vec![nar_ask(1, &["one.nar"], None, false)]);
    desk.order();
    let events = desk.tick(SECOND, vec![ask(2, Some("A"))]);
    assert_eq!(raised(&events), [raise_row(2, None)]);
    assert!(served(&events).is_empty(), "扱うのは順番どおり");
    desk.rig.assert_raised(&[&[0], &[0]]);
    desk.rig.assert_silent();
}

/// ゴースト 2 体を束ね、`bootghost` に 1 体目を書いたパッケージ。
fn package_nar() -> NarBuilder {
    let lines = [
        "charset,UTF-8",
        "type,package",
        "name,つめあわせ",
        "bootghost,inner1",
    ];
    ["inner1", "inner2"].iter().fold(
        NarBuilder::new()
            .file("install.txt", &install_txt(&lines))
            .done(),
        |nar, folder| {
            let name = format!("name,{folder}");
            let directory = format!("directory,{folder}");
            let lines = ["charset,UTF-8", "type,ghost", &name, &directory];
            nar.file(format!("{folder}/install.txt"), &install_txt(&lines))
                .done()
                .file(
                    format!("{folder}/ghost/master/descript.txt"),
                    format!("charset,UTF-8\r\n{name}\r\n").as_bytes(),
                )
                .done()
        },
    )
}

/// 本物の背景のスレッドと手続きで入れる。入った書庫だけが消え、`bootghost` は使わず、`callghost` は
/// 最後に入ったゴーストを呼ぶ。
#[test]
fn real_archives_are_installed_and_bootghost_is_not_used() {
    for call_ghost in [true, false] {
        let mut rig = switch_rig(vec![
            (
                "A",
                FakeShiori::Scripted(Box::new(|| {
                    let mut script = standard_script(r"\0A\e");
                    for _ in 0..3 {
                        script = script.get("OnInstallBegin", Ok(None));
                    }
                    for _ in 0..4 {
                        script = script
                            .get("OnInstallCompleteEx", Ok(None))
                            .get("OnInstallComplete", Ok(None));
                    }
                    script.get("OnInstallFailure", Ok(None))
                })),
            ),
            ("inner1", FakeShiori::ConnectFail),
            ("inner2", FakeShiori::ConnectFail),
        ]);
        let now = Instant::now();
        rig.world.resource_mut::<Schedules>().add_systems(
            Input,
            (move |world: &mut World| step(world, Vec::new(), now, RAISE)).after(drain),
        );
        rig.boot("A");

        let dir = TempPath::under_target("boot-desk-install");
        let first = write_nar(&dir, "first.nar", ghost_nar("first", &[]));
        let broken = dir.child("broken.nar");
        std::fs::write(&broken, b"not a nar").unwrap();
        let package = write_nar(&dir, "package.nar", package_nar());
        let archives = vec![first, broken, package];
        let asked = BootAsk {
            archives: archives.clone(),
            call_ghost,
            delete_source: true,
            ..ask(1, None)
        };
        let (finished, events) = capture(|| {
            step(&mut rig.world, vec![asked], now, RAISE);
            rig.pump_input_until(|rig| {
                rig.world.resource::<HandoffDesk>().works.is_empty()
                    && !is_busy(&rig.world, BUSY_INSTALL)
            })
        });
        assert!(finished, "頼みを扱い終える（期限切れ）: {events:?}");

        let words = ["installed", "failed", "installed"];
        let results: Vec<_> = archives.iter().zip(words).collect();
        assert_eq!(
            installs(&events),
            [(Level::INFO, Some(format!("{results:?}")), None)]
        );
        let left: Vec<_> = archives.iter().map(|path| path.exists()).collect();
        assert_eq!(left, [false, true, false]);
        for folder in ["first", "inner1", "inner2"] {
            assert!(rig.root.ghost_dir(folder).is_dir(), "{folder}");
        }
        let want: &[&str] = if call_ghost { &["inner2"] } else { &[] };
        assert_eq!(called(&events), want, "{events:?}");
        assert!(
            events
                .iter()
                .all(|e| !e.field_str("event").unwrap_or("").contains("bootghost")),
            "{events:?}"
        );
        assert!(rig.shutdown());
    }
}
