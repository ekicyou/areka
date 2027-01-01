//! 届いた頼みを扱う順と待ちの決定論テスト（偽の kanade と偽の窓・時刻は引数で渡す）。

use std::ffi::c_void;
use std::fs;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_ghost::BasewareRoot;
use areka_interface::seat_closing::{CloseScope, SeatClosing};
use areka_interface::swap_board::SwapBoard;
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_kanade::{KanadeMsg, KanadeNotice, TalkGap};
use areka_placement::seat::{GhostSeatIndex, take_from_seat_map};
use areka_placement::seat_windows::seat_windows;
use areka_session::boot_guard::enter::Verdict;
use areka_session::boot_guard::policy::GuardWords;
use areka_session::boot_guard::{self, BootGuard};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_session::ghost_seats::{SteadySeat, store_session_for_test};
use areka_session::ghost_swap::enter_for_test;
use areka_session::ghost_switch_test_support::boot_context;
use areka_session::reload::test_support::plant_ghost_switch;
use log_capture_kit::{CapturedEvent, capture, events_named};
use temp_path_kit::TempPath;
use tracing::Level;
use wintf::ecs::window::{BandOp, WindowBandQueue};
use wintf::ecs::{Input, WindowHandle};

use super::*;
use crate::seat_raise::raise_where;

const SECOND: Duration = Duration::from_secs(1);

fn ask(number: u32, ghost: Option<&str>) -> BootAsk {
    BootAsk {
        id: RequestId::new(number, Duration::ZERO),
        ghost: ghost.map(|name| GhostPoint::Name(name.into())),
        archives: Vec::new(),
        call_ghost: false,
        delete_source: false,
    }
}

fn all_shown(_: *mut c_void) -> bool {
    true
}

/// 偽の窓を全部、見えている窓と数える。
const RAISE: Raise = Raise {
    all: |world| {
        let seats: Vec<_> = world
            .get_resource::<GhostSeatIndex>()
            .map_or_else(Vec::new, |index| index.in_boot_order().collect());
        raise_where(world, &seats, all_shown)
    },
    seat: |world, seat| raise_where(world, &[seat], all_shown),
};

struct Seat {
    windows: Vec<Entity>,
    kanade: Receiver<KanadeMsg>,
    _notices: Sender<KanadeNotice>,
}

struct Rig {
    world: World,
    /// 起きた順。
    seats: Vec<Seat>,
    start: Instant,
    tmp: TempPath,
}

impl Rig {
    /// 置き場に `A`〜`D` のゴーストが在り、まだ誰も動いていない World。
    fn new() -> Self {
        Self::on(World::new())
    }

    fn on(mut world: World) -> Self {
        let tmp = TempPath::under_target("boot-desk");
        let root = BasewareRoot::new(tmp.child("root"));
        for folder in ["A", "B", "C", "D"] {
            let master = root.ghost_store().join(folder).join("ghost").join("master");
            fs::create_dir_all(&master).unwrap();
            let text = format!("charset,UTF-8\nname,{folder}\n");
            fs::write(master.join("descript.txt"), text).unwrap();
        }
        world.init_resource::<SeatClosing>();
        world.init_resource::<SwapBoard>();
        world.insert_resource(boot_context(&root, "A"));
        Self {
            world,
            seats: Vec::new(),
            start: Instant::now(),
            tmp,
        }
    }

    /// ゴーストを席に据える（定常には入っていない）。
    fn seat(&mut self, folder: &str) -> GhostSeatId {
        let (kanade_tx, kanade) = mpsc::channel();
        let (notice_tx, notices) = mpsc::channel();
        let id = add_seat_for_test(
            &mut self.world,
            SeatFixture {
                name: folder.to_owned(),
                sakura_name: folder.to_owned(),
                ghost_dir: self.tmp.child("root").join("ghost").join(folder),
                kanade: kanade_tx,
                notices,
                scopes: vec![0],
            },
        );
        let found = seat_windows(&self.world, id).expect("窓の正本");
        let windows = vec![
            found.char_window(0).unwrap(),
            found.balloon_window(0).unwrap(),
        ];
        for (i, &window) in windows.iter().enumerate() {
            let raw = 0x100 * (self.seats.len() + 1) + i;
            self.world
                .entity_mut(window)
                .insert(WindowHandle::from_raw(raw as *mut c_void));
        }
        self.seats.push(Seat {
            windows,
            kanade,
            _notices: notice_tx,
        });
        id
    }

    fn settle(&mut self, seat: GhostSeatId) {
        let entity = self.seat_entity(seat);
        self.world.entity_mut(entity).insert(SteadySeat);
    }

    fn seat_entity(&self, seat: GhostSeatId) -> Entity {
        let index = self.world.resource::<GhostSeatIndex>();
        index.entity(seat).unwrap()
    }

    /// 定常に入った席を据える。
    fn steady_seat(&mut self, folder: &str) -> GhostSeatId {
        let seat = self.seat(folder);
        self.settle(seat);
        seat
    }

    /// 始まりから `after` の刻みを 1 回回す。
    fn tick(&mut self, after: Duration, asks: Vec<BootAsk>) -> Vec<CapturedEvent> {
        let now = self.start + after;
        capture(|| step(&mut self.world, asks, now, RAISE)).1
    }

    /// 席 `i` の kanade へ届いた物。
    fn sent(&self, i: usize) -> Vec<KanadeMsg> {
        self.seats[i].kanade.try_iter().collect()
    }

    /// 席 `i` へ頼まれた `OnGhostCalling` の相手の名前。控えは利用者の中断で外す。
    fn finish_calls(&mut self, i: usize) -> Vec<String> {
        let called = self
            .sent(i)
            .into_iter()
            .map(|msg| {
                let KanadeMsg::AwaitTalkGap {
                    raise: Some(raise),
                    reply,
                } = msg
                else {
                    panic!("呼び出しのほかの物が届いた");
                };
                assert_eq!(raise.id, "OnGhostCalling");
                reply.send(TalkGap::CancelledByUser).expect("控えが在る");
                raise.references[2].clone()
            })
            .collect();
        if self.world.contains_resource::<Schedules>() {
            self.world.run_schedule(Input);
        }
        called
    }

    /// どの席の kanade にも何も届いていない。
    #[track_caller]
    fn assert_silent(&self) {
        for (i, seat) in self.seats.iter().enumerate() {
            assert_eq!(seat.kanade.try_iter().count(), 0, "席 {i}");
        }
    }

    /// 積まれた指令が、席の並び `ops` を 1 つずつ手前へ出す物と同じ。
    #[track_caller]
    fn assert_raised(&self, ops: &[&[usize]]) {
        let mut want = WindowBandQueue::default();
        for seats in ops {
            let windows = seats.iter().flat_map(|&i| self.seats[i].windows.clone());
            want.push(BandOp::Raise, windows.collect());
        }
        let queued = self.world.get_resource::<WindowBandQueue>();
        assert_eq!(
            queued.map(|queue| format!("{queue:?}")),
            Some(format!("{want:?}"))
        );
    }
}

/// ゴーストの指定を扱った記録の（レベル, 値, 結果, 理由）。
fn served(events: &[CapturedEvent]) -> Vec<(Level, String, String, Option<String>)> {
    events_named(events, "boot_request_ghost_served")
        .iter()
        .map(|e| {
            (
                e.level,
                e.field("value").unwrap().to_owned(),
                e.field_str("result").unwrap().to_owned(),
                e.field_str("reason").map(str::to_owned),
            )
        })
        .collect()
}

fn ok(name: &str, result: &str) -> (Level, String, String, Option<String>) {
    (Level::INFO, value(name), result.to_owned(), None)
}

fn refused(name: &str, reason: &str) -> (Level, String, String, Option<String>) {
    let result = "not_served".to_owned();
    (Level::WARN, value(name), result, Some(reason.to_owned()))
}

fn value(name: &str) -> String {
    format!("{:?}", GhostPoint::Name(name.to_owned()))
}

/// 窓を手前へ出した記録の（枚数, 名指し）。
fn raised(events: &[CapturedEvent]) -> Vec<(String, String)> {
    events_named(events, "boot_request_raised")
        .iter()
        .map(|e| {
            assert_eq!(e.level, Level::INFO);
            let field = |name| e.field(name).unwrap().to_owned();
            (field("windows"), field("named"))
        })
        .collect()
}

fn raise_row(windows: usize, named: Option<&str>) -> (String, String) {
    let named = named.map(|name| GhostPoint::Name(name.to_owned()));
    (windows.to_string(), format!("{named:?}"))
}

/// 見張りを持つ側（受け口を開けてある）。
fn guard(tmp: &TempPath) -> BootGuard {
    let words = GuardWords::default();
    let (verdict, guard) = boot_guard::enter(false, words, tmp.path(), &ask(0, None));
    assert_eq!(verdict, Verdict::Guarded);
    let mut guard = guard.unwrap();
    guard.open_door();
    guard
}

/// 最初の刻みの前に受け口へ届いた 2 件が、ゴーストが立った後に届いた順に扱われる。
#[test]
fn asks_that_arrive_before_the_first_tick_are_served_in_order() {
    let profile = TempPath::under_target("boot-desk-door");
    let guard = guard(&profile);
    std::thread::scope(|scope| {
        let second = scope.spawn(|| {
            [(1, "nobody"), (2, "B")].map(|(number, name)| {
                let ask = ask(number, Some(name));
                boot_guard::enter(false, GuardWords::default(), profile.path(), &ask).0
            })
        });
        assert_eq!(second.join().unwrap(), [Verdict::HandedOver; 2]);
    });
    let mut rig = Rig::new();
    rig.world
        .insert_resource(BootDoor(Arc::clone(guard.inbox())));

    let ((), events) = capture(|| run(&mut rig.world));
    assert_eq!(raised(&events), vec![raise_row(0, None); 2]);
    assert!(served(&events).is_empty(), "まだ誰も立っていない");

    rig.steady_seat("A");
    rig.seat("B");
    let ((), events) = capture(|| run(&mut rig.world));
    assert_eq!(
        served(&events),
        [refused("nobody", "not_found"), ok("B", "running")]
    );
    let ((), events) = capture(|| run(&mut rig.world));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn nothing_happens_without_a_door() {
    let mut rig = Rig::new();
    rig.steady_seat("A");
    let ((), events) = capture(|| run(&mut rig.world));
    assert!(events.is_empty(), "{events:?}");
    assert!(!rig.world.contains_resource::<HandoffDesk>());
}

/// 続けて届いた 2 つのゴーストは、前の呼び出しが済んでから次を呼ぶ。
#[test]
fn two_ghosts_in_a_row_are_called_one_after_another() {
    let mut world = World::new();
    areka_session::ghost_session::register_systems(&mut world);
    let mut rig = Rig::on(world);
    rig.steady_seat("A");

    let events = rig.tick(Duration::ZERO, vec![ask(1, Some("C")), ask(2, Some("D"))]);
    assert_eq!(served(&events), [ok("C", "called")]);
    assert!(served(&rig.tick(SECOND, Vec::new())).is_empty());
    assert_eq!(rig.finish_calls(0), ["C"]);

    let events = rig.tick(2 * SECOND, Vec::new());
    assert_eq!(served(&events), [ok("D", "called")]);
    assert_eq!(rig.finish_calls(0), ["D"]);
    assert!(rig.tick(3 * SECOND, Vec::new()).is_empty());
}

#[test]
fn a_ghost_is_not_called_until_the_front_seat_settles() {
    let mut rig = Rig::new();
    let a = rig.seat("A");
    rig.steady_seat("B");

    let events = rig.tick(Duration::ZERO, vec![ask(1, Some("C"))]);
    assert!(served(&events).is_empty(), "2 体目だけが定常に入っている");
    rig.assert_silent();

    rig.settle(a);
    let events = rig.tick(59 * SECOND, Vec::new());
    assert_eq!(served(&events), [ok("C", "called")]);
    assert_eq!(rig.finish_calls(0), ["C"]);
    rig.assert_silent();
}

type Block = fn(&mut Rig);

/// 待ちの理由と、その状態の作り方。
const BLOCKS: [(&str, Block); 4] = [
    ("no_front_seat", |_| {}),
    ("no_front_seat", |rig| {
        // 表示中のゴーストだけが終わりかけている。
        let a = rig.steady_seat("A");
        rig.steady_seat("B");
        enter_for_test(&mut rig.world, a);
        let mut closing = rig.world.resource_mut::<SeatClosing>();
        closing.accept(a, CloseScope::One, false);
    }),
    ("front_seat_busy", |rig| {
        // 切り替えの途中は、前のゴーストの定常の印が残る。
        rig.steady_seat("A");
        plant_ghost_switch(&mut rig.world);
    }),
    ("front_seat_not_steady", |rig| {
        rig.seat("A");
    }),
];

#[test]
fn each_wait_ends_after_a_minute_and_the_next_ask_gets_its_own() {
    for (reason, block) in BLOCKS {
        let mut rig = Rig::new();
        block(&mut rig);
        let asks = vec![ask(1, Some("C")), ask(2, Some("D"))];
        assert!(served(&rig.tick(SECOND, asks)).is_empty(), "{reason}");
        let just_before = 61 * SECOND - Duration::from_millis(1);
        assert!(rig.tick(just_before, Vec::new()).is_empty(), "{reason}");

        let events = rig.tick(61 * SECOND, Vec::new());
        assert_eq!(served(&events), [refused("C", reason)]);
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(rig.tick(120 * SECOND, Vec::new()).is_empty(), "{reason}");
        let events = rig.tick(121 * SECOND, Vec::new());
        assert_eq!(served(&events), [refused("D", reason)]);
        rig.assert_silent();
    }
}

/// 待ちの理由が途中で替わっても、上限は合わせて 60 秒。
#[test]
fn the_waits_share_one_limit() {
    let mut rig = Rig::new();
    rig.tick(Duration::ZERO, vec![ask(1, Some("C")), ask(2, Some("D"))]);
    let a = rig.seat("A");
    assert!(rig.tick(59 * SECOND, Vec::new()).is_empty());

    let events = rig.tick(60 * SECOND, Vec::new());
    assert_eq!(served(&events), [refused("C", "front_seat_not_steady")]);

    rig.settle(a);
    let events = rig.tick(61 * SECOND, Vec::new());
    assert_eq!(served(&events), [ok("D", "called")]);
    assert_eq!(rig.finish_calls(0), ["D"]);
}

/// SHIORI の居ない席は定常に入らないので、待たずに断りの記録になる。
#[test]
fn a_front_seat_without_shiori_is_not_waited_for() {
    let mut rig = Rig::new();
    let a = rig.seat("A");
    let dir = rig.tmp.child("root").join("ghost").join("A");
    store_session_for_test(&mut rig.world, a, GhostSession::for_test(None, dir));

    let events = rig.tick(Duration::ZERO, vec![ask(1, Some("C")), ask(2, None)]);
    assert_eq!(served(&events), [refused("C", "no_session")]);
}

#[test]
fn an_ask_without_a_payload_sends_nothing_to_any_ghost() {
    let mut rig = Rig::new();
    rig.steady_seat("A");
    rig.steady_seat("B");

    let events = rig.tick(Duration::ZERO, vec![ask(1, None)]);
    assert_eq!(raised(&events), [raise_row(4, None)]);
    assert_eq!(events.len(), 1, "{events:?}");
    rig.assert_raised(&[&[0, 1]]);
    assert!(rig.tick(SECOND, Vec::new()).is_empty());
    rig.assert_raised(&[&[0, 1]]);
    rig.assert_silent();
}

/// 前の頼みが待っていても、届いた刻みに窓を出す。同じ刻みに届いた頼みは、合わせて 1 回で出す。
#[test]
fn windows_are_raised_at_once_even_while_an_earlier_ask_waits() {
    let mut rig = Rig::new();
    rig.seat("A");
    rig.seat("B");
    rig.tick(Duration::ZERO, vec![ask(1, Some("C"))]);
    rig.assert_raised(&[&[0, 1]]);

    let events = rig.tick(SECOND, vec![ask(2, None), ask(3, None)]);
    assert_eq!(raised(&events), vec![raise_row(4, None); 2]);
    rig.assert_raised(&[&[0, 1], &[0, 1]]);
    rig.assert_silent();
}

#[test]
fn a_running_ghost_is_raised_after_all_the_windows() {
    let mut rig = Rig::new();
    rig.steady_seat("A");
    rig.steady_seat("B");

    let events = rig.tick(Duration::ZERO, vec![ask(1, Some("A"))]);
    assert_eq!(
        raised(&events),
        [raise_row(4, None), raise_row(2, Some("A"))]
    );
    assert_eq!(served(&events), [ok("A", "running")]);
    rig.assert_raised(&[&[0, 1], &[0]]);
    rig.assert_silent();
}

/// 呼ばないので、先頭のゴーストが定常に入る前も、切り替えの途中も待たない。
#[test]
fn a_visible_running_ghost_is_raised_on_the_tick_it_arrives() {
    for busy in [false, true] {
        let mut rig = Rig::new();
        rig.seat("A");
        rig.seat("B");
        if busy {
            plant_ghost_switch(&mut rig.world);
        }

        let asks = vec![ask(1, Some("B")), ask(2, Some("C"))];
        let events = rig.tick(Duration::ZERO, asks);
        assert_eq!(served(&events), [ok("B", "running")], "途中={busy}");
        rig.assert_raised(&[&[0, 1], &[1]]);
        rig.assert_silent();
    }
}

/// 隠れている動いているゴーストは、定常は待たず、先頭のゴーストの操作の途中だけを待つ。
#[test]
fn a_hidden_running_ghost_waits_only_for_a_busy_front_seat() {
    for busy in [false, true] {
        let mut rig = Rig::new();
        let a = rig.seat("A");
        rig.seat("B");
        enter_for_test(&mut rig.world, a);
        let mut after = Duration::ZERO;
        let mut asks = vec![ask(1, Some("B"))];
        if busy {
            plant_ghost_switch(&mut rig.world);
            let asks = std::mem::take(&mut asks);
            assert!(served(&rig.tick(after, asks)).is_empty());
            take_from_seat_map::<SwitchInFlight>(&mut rig.world, a).expect("途中の印");
            after = SECOND;
        }

        let events = rig.tick(after, asks);
        assert_eq!(served(&events), [ok("B", "display_switched")]);
        rig.assert_silent();
    }
}

#[test]
fn a_hidden_running_ghost_is_displayed_instead_of_raised() {
    let mut rig = Rig::new();
    let a = rig.steady_seat("A");
    rig.steady_seat("B");
    enter_for_test(&mut rig.world, a);

    let events = rig.tick(Duration::ZERO, vec![ask(1, Some("B"))]);
    assert_eq!(served(&events), [ok("B", "display_switched")]);
    assert_eq!(raised(&events).len(), 1);
    rig.assert_silent();
}
