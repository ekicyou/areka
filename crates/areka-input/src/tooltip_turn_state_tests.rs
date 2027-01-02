//! 番の状態機械の檻。
//!
//! 土台を持つ層の代役（[`Fake`]）と、kanade の受け口に届いた問い合わせへの手の答えで、状態の表の行を 1 つずつ回す。
//! 滞在は見張りの表（`MouseWiring.hover`）へ直に置く。

use super::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc;

use areka_actor::ReplySender;
use areka_interface::seat_closing::{CloseScope, SeatClosing};
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_interface::switch_in_flight::{
    PrevGhost, SwitchCopy, SwitchInFlight, SwitchStage, SwitchTarget,
};
use areka_kanade::resources::{ResourceId, ResourceOutcome};
use areka_kanade::{KanadeMsg, ReferencedResourceQuery};
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, SeatMapForTest as _, put_in_seat_map};
use areka_placement::spawn::CharWindowMarker;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::hit_region::HitRegion;
use areka_runtime::skin_switch::{SkinSwitchInFlight, SkinSwitchStage};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;
use wintf::ecs::{DPI, Point, WindowHidden, WindowPos};

use crate::balloon::test_support::{empty_runtime, headless_runtime_wiring};
use crate::hover_region::{HoverState, RestClock};
use crate::pointer_test_support::{first_seat_char, world_with_wiring};
use crate::{MouseWiring, RegionSource};
use areka_runtime::hold::{self, HoldGuard};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

/// 土台を持つ層の代役: 注文の受信端と報告の送信端を持ち、受けた注文を種類ごとに控える。
struct Fake {
    orders: mpsc::Receiver<TooltipOrder>,
    reports: mpsc::Sender<TooltipReport>,
    shows: Vec<TooltipRequest>,
    hides: Vec<TooltipId>,
    /// 出した（真）と消した（偽）の番号を、届いた順に並べた物。
    sequence: Vec<(bool, u64)>,
    declined: usize,
}

thread_local! {
    static FAKE: RefCell<Option<Fake>> = const { RefCell::new(None) };
}

/// 届いた注文を控えてから `f` を呼ぶ。
fn fake<R>(f: impl FnOnce(&mut Fake) -> R) -> R {
    FAKE.with(|p| {
        let mut slot = p.borrow_mut();
        let fake = slot.as_mut().expect("代役を据えた");
        while let Ok(order) = fake.orders.try_recv() {
            match order {
                TooltipOrder::Show { id, request } => {
                    fake.sequence.push((true, id.0));
                    fake.shows.push(request);
                    assert_eq!(id, last_shown(fake), "番号は 1 から、出した順");
                }
                TooltipOrder::Hide { id } => {
                    fake.sequence.push((false, id.0));
                    fake.hides.push(id);
                }
                TooltipOrder::Declined => fake.declined += 1,
            }
        }
        f(fake)
    })
}

fn last_shown(fake: &Fake) -> TooltipId {
    TooltipId(fake.shows.len() as u64)
}

type Reply = ReplySender<Option<ResourceOutcome>>;

struct Rig {
    world: World,
    rx: mpsc::Receiver<KanadeMsg>,
    over: Over,
    gate: Option<HoldGuard>,
}

fn no_hit(scope: u32, x: i64, y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (x, y),
    }
}

/// 線を作って代役を据え、使える印を置く。
pub(crate) fn install_fake(world: &mut World) {
    register(world);
    let TooltipOrdersRx(orders) = world.remove_non_send().unwrap();
    let fake = Fake {
        orders,
        reports: world.resource::<TooltipLines>().reports.clone(),
        shows: Vec::new(),
        hides: Vec::new(),
        sequence: Vec::new(),
        declined: 0,
    };
    FAKE.with(|p| *p.borrow_mut() = Some(fake));
    world.insert_resource(TooltipAvailability::Ready);
}

/// スコープ 1 の窓の `Head` の上で、滞在の 1 回を使った所。
fn rig() -> Rig {
    let (mut world, rx) = world_with_wiring(no_hit, Box::new(|| 0));
    install_fake(&mut world);
    let window = world
        .spawn((
            first_seat_char(1),
            WindowPos {
                position: Some(Point { x: -1500, y: -40 }),
                ..Default::default()
            },
            DPI::from_dpi(144, 144),
        ))
        .id();
    let state = HoverState {
        scope: 1,
        client: (10, 5),
        surface: (20, 10),
        region: Some("Head".into()),
        anim_region: None,
        screen: (0, 0),
        rest: RestClock {
            spent: true,
            ..Default::default()
        },
    };
    let mut r = Rig {
        world,
        rx,
        over: Over {
            window,
            scope: 1,
            client: (10, 5),
            transparent: false,
            wheel: 0,
            pressed: false,
            on_link: false,
        },
        gate: None,
    };
    r.mouse().hover.insert(window, state);
    r
}

impl Rig {
    fn mouse(&mut self) -> &mut MouseWiring {
        self.world.first_seat_map_mut::<MouseWiring>().unwrap()
    }

    fn define(&mut self, name: &str, text: &str) {
        let wiring = headless_runtime_wiring(empty_runtime());
        wiring.shell_tooltips().set_by_name(1, name, text).unwrap();
        self.world.put_first_seat_map(wiring);
    }

    fn opportunity(&mut self) {
        let over = self.over;
        opportunity(&mut self.world, SEAT, &over, (20, 10), "Head".into());
    }

    fn advance(&mut self) {
        let over = self.over;
        advance(&mut self.world, SEAT, &[over]);
    }

    fn query(&mut self) -> Option<ReferencedResourceQuery> {
        self.rx.try_iter().next().map(|msg| match msg {
            KanadeMsg::ReferencedResourceQuery(q) => q,
            _ => panic!("問い合わせ以外の知らせが届いた"),
        })
    }

    /// 答え待ちにして、答えの送り口を返す。
    fn asking() -> (Rig, Reply) {
        let mut r = rig();
        r.opportunity();
        let reply = r.query().expect("問い合わせが 1 件").reply;
        (r, reply)
    }

    /// 定義の文字で開き待ちにする。
    fn opening() -> Rig {
        let mut r = rig();
        r.define("Head", "定義");
        r.opportunity();
        assert_eq!(shows().len(), 1);
        r
    }

    /// 定義の文字で表示にする。
    fn shown() -> Rig {
        let mut r = Rig::opening();
        set_progress(TooltipProgress::Shown);
        r.advance();
        r
    }

    fn is_idle(&self) -> bool {
        self.world
            .get_non_send::<TooltipTurns>()
            .is_none_or(|t| t.turn.is_none())
    }

    fn start_ghost_switch(&mut self) {
        self.world.put_first_seat_map(ghost_switch_in_flight());
    }

    fn start_skin_switch(&mut self, kind: SkinKind) {
        self.world.put_first_seat_map(SkinSwitchInFlight {
            kind,
            target: SkinCandidate {
                dir: PathBuf::from("target/fluffy"),
                folder: "fluffy".into(),
                name: None,
                hidden: false,
                shared: false,
            },
            stage: SkinSwitchStage::Waiting {
                gap: None,
                gap_result: None,
                build: mpsc::channel().1,
                built: None,
            },
        });
    }
}

/// 始まったばかりのゴーストの切り替え。
pub(crate) fn ghost_switch_in_flight() -> SwitchInFlight {
    SwitchInFlight {
        target: SwitchTarget {
            dir: PathBuf::from("ghost/B"),
            folder: "B".into(),
            name: "B".into(),
            sakura_name: None,
        },
        prev: PrevGhost {
            dir: PathBuf::from("ghost/A"),
            name: None,
            sakura_name: None,
            shell_folder: String::new(),
        },
        stage: SwitchStage::SendOff,
        boot_event: None,
        copy: SwitchCopy::None,
    }
}

/// 最後に出した番号の進み具合を報告する。
pub(crate) fn set_progress(progress: TooltipProgress) {
    fake(|f| report(f, last_shown(f), progress));
}

fn report(fake: &Fake, id: TooltipId, progress: TooltipProgress) {
    fake.reports.send(TooltipReport { id, progress }).unwrap();
}

pub(crate) fn shows() -> Vec<TooltipRequest> {
    fake(|f| f.shows.clone())
}

pub(crate) fn hides() -> Vec<TooltipId> {
    fake(|f| f.hides.clone())
}

pub(crate) fn sequence() -> Vec<(bool, u64)> {
    fake(|f| f.sequence.clone())
}

fn value(text: &str) -> Option<ResourceOutcome> {
    Some(ResourceOutcome::Value(text.into()))
}

/// ツールチップの記録を「段 事象 出どころ 出したか 理由（かきっかけ）」の 1 行にする（無い欄は `-`）。
fn lines(events: &[CapturedEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| {
            let event = e.field_str("event")?.strip_prefix("shell_tooltip_")?;
            let text = |name| e.field_str(name).unwrap_or("-");
            Some(match event {
                "opportunity" => format!(
                    "{} opportunity {} {} [{}]",
                    e.level,
                    text("source"),
                    e.field("shown").unwrap_or("-"),
                    text("reason"),
                ),
                "hidden" => format!("{} hidden {}", e.level, e.field("cause").unwrap_or("-")),
                other => format!("{} {other} [{}]", e.level, text("reason")),
            })
        })
        .collect()
}

pub(crate) fn logged(f: impl FnOnce()) -> Vec<String> {
    lines(&capture(f).1)
}

// ── 機会 ────────────────────────────────────────

#[test]
fn an_opportunity_while_leaving_neither_asks_nor_shows() {
    for (i, (_, start)) in TRIGGERS[..3].iter().enumerate() {
        for defined in [false, true] {
            let mut r = rig();
            if defined {
                r.define("Head", "定義");
            }
            start(&mut r);
            let log = logged(|| r.opportunity());
            assert_eq!(log, ["DEBUG opportunity none false [leaving]"], "{i}");
            assert!(r.query().is_none(), "{i}");
            assert_eq!(shows(), [], "{i}");
            assert!(r.is_idle(), "{i}");
        }
    }
}

#[test]
fn a_balloon_switch_does_not_refuse_the_opportunity() {
    let mut r = rig();
    r.start_skin_switch(SkinKind::Balloon);
    r.opportunity();
    assert!(r.query().is_some());
}

#[test]
fn an_unusable_or_starting_foundation_neither_asks_nor_shows_later() {
    let cases = [
        (Some(TooltipAvailability::Starting), "starting", 0),
        (
            Some(TooltipAvailability::Unavailable("absent".into())),
            "unavailable",
            1,
        ),
        (None, "unavailable", 0),
    ];
    for (mark, reason, declined) in cases {
        for defined in [false, true] {
            let mut r = rig();
            if defined {
                r.define("Head", "定義");
            }
            match mark.clone() {
                Some(mark) => r.world.insert_resource(mark),
                None => {
                    r.world.remove_resource::<TooltipAvailability>();
                }
            }
            let log = logged(|| r.opportunity());
            assert_eq!(log, [format!("DEBUG opportunity none false [{reason}]")]);
            r.world.insert_resource(TooltipAvailability::Ready);
            r.advance();
            assert!(r.query().is_none(), "{reason}");
            assert_eq!(shows(), [], "{reason}");
            assert_eq!(fake(|f| f.declined), declined, "{reason}");
        }
    }
}

#[test]
fn a_defined_text_is_shown_without_asking() {
    let mut r = rig();
    r.define("HEAD", r"痛い\nです");
    let log = logged(|| r.opportunity());
    assert_eq!(log, [""; 0], "結果が決まるまで記録しない");
    assert!(r.query().is_none());
    let size = cursor_size_for_dpi(144);
    assert!(size > 0);
    let extent = size_with_setting(size, cursor_base_size(), 144) as i32;
    assert_eq!(
        shows(),
        [TooltipRequest {
            text: "痛い\nです".into(),
            at: (-1490, -35),
            avoid: cursor_box((-1490, -35), extent),
        }]
    );
}

#[test]
fn an_undefined_region_is_asked_once_with_six_references() {
    let mut r = rig();
    r.define("Face", "ほかの当たり判定");
    r.opportunity();
    let query = r.query().expect("問い合わせが 1 件");
    assert_eq!(query.id, ResourceId::Fixed("tooltip"));
    assert_eq!(query.references, ["20", "10", "0", "1", "Head", "0"]);
    r.advance();
    assert!(r.query().is_none());
    assert_eq!(shows(), []);
}

#[test]
fn a_definition_of_another_scope_is_not_used() {
    let mut r = rig();
    let wiring = headless_runtime_wiring(empty_runtime());
    let table = wiring.shell_tooltips();
    table.set_by_name(0, "Head", "スコープ 0").unwrap();
    r.world.put_first_seat_map(wiring);
    r.opportunity();
    assert!(r.query().is_some());
    assert_eq!(shows(), []);
}

#[test]
fn a_region_whose_definition_was_removed_is_asked() {
    let mut r = rig();
    r.define("Head", "定義");
    let wiring = r.world.first_seat_map::<RuntimeWiring>().unwrap();
    wiring.shell_tooltips().set_by_name(1, "Head", "").unwrap();
    r.opportunity();
    assert!(r.query().is_some());
    assert_eq!(shows(), []);
}

#[test]
fn a_stopped_kanade_is_recorded_as_not_sent() {
    let mut r = rig();
    drop(std::mem::replace(&mut r.rx, mpsc::channel().1));
    let log = logged(|| r.opportunity());
    assert_eq!(log, ["DEBUG opportunity none false [not_sent]"]);
    assert!(r.is_idle());
}

#[test]
fn an_opportunity_of_another_seat_ends_the_previous_turn_first() {
    let mut r = Rig::shown();
    let names = || GhostSeatNames {
        name: String::new(),
        sakura_name: String::new(),
    };
    assert_eq!(GhostSeatIndex::allocate(&mut r.world, names()).0, SEAT);
    let (other, _) = GhostSeatIndex::allocate(&mut r.world, names());
    let (tx, rx) = mpsc::channel();
    let wiring = MouseWiring::with_clock(tx, RegionSource::Mock(no_hit), Box::new(|| 0));
    put_in_seat_map(&mut r.world, other, wiring);
    let over = r.over;
    let log = logged(|| opportunity(&mut r.world, other, &over, (0, 0), "Head".into()));
    assert_eq!(log, ["DEBUG hidden Replaced"]);
    assert_eq!(hides(), [TooltipId(1)]);
    assert!(rx.try_recv().is_ok(), "新しい番は自分の席へ聞く");
    r.advance();
    assert!(!r.is_idle(), "ほかの席の刻みは番を進めない");
}

// ── 答え待ち ────────────────────────────────────

#[test]
fn an_answered_text_is_shown_at_the_present_cursor() {
    let (mut r, reply) = Rig::asking();
    let log = logged(|| r.advance());
    assert_eq!(log, [""; 0]);
    assert_eq!(shows(), [], "答えの前");
    r.over.client = (12, 7);
    reply.send(value(r"なでる\nかも")).unwrap();
    r.advance();
    let shows = shows();
    assert_eq!(shows.len(), 1);
    assert_eq!(shows[0].text, "なでる\nかも");
    assert_eq!(shows[0].at, (-1488, -33));
    set_progress(TooltipProgress::Shown);
    let log = logged(|| {
        r.advance();
        r.advance();
    });
    assert_eq!(log, ["DEBUG opportunity shiori true []"]);
}

#[test]
fn answers_without_text_end_the_turn_with_their_own_reason() {
    let failed = Some(ResourceOutcome::Failed("timeout".into()));
    let cases: [(Option<Option<ResourceOutcome>>, &[&str]); 5] = [
        (
            Some(value("")),
            &["DEBUG opportunity none false [no_answer]"],
        ),
        (
            Some(Some(ResourceOutcome::NoContent)),
            &["DEBUG opportunity none false [no_answer]"],
        ),
        (Some(None), &["DEBUG opportunity none false [not_sent]"]),
        (
            Some(failed),
            &[
                "WARN query_failed [timeout]",
                "DEBUG opportunity none false [query_failed]",
            ],
        ),
        // 送り口だけが落ちた（kanade が終わった）。
        (None, &["DEBUG opportunity none false [not_sent]"]),
    ];
    for (answer, expected) in cases {
        let (mut r, reply) = Rig::asking();
        match answer.clone() {
            Some(answer) => reply.send(answer).unwrap(),
            None => drop(reply),
        }
        let log = logged(|| {
            r.advance();
            r.advance();
        });
        assert_eq!(log, expected, "{answer:?}");
        assert_eq!(shows(), [], "{answer:?}");
        assert!(r.is_idle(), "{answer:?}");
    }
}

// ── 開き待ちと表示 ──────────────────────────────

#[test]
fn an_opened_tooltip_is_recorded_as_shown_once() {
    let mut r = Rig::opening();
    assert_eq!(logged(|| r.advance()), [""; 0], "まだ開いていない");
    set_progress(TooltipProgress::Shown);
    let log = logged(|| {
        for x in 0..100 {
            r.over.client = (x, 5);
            r.advance();
        }
    });
    assert_eq!(log, ["DEBUG opportunity definition true []"]);
    assert_eq!(shows().len(), 1);
    assert_eq!(hides(), []);
}

#[test]
fn a_failed_opening_warns_and_ends_the_turn() {
    let mut r = Rig::opening();
    set_progress(TooltipProgress::Failed("place".into()));
    let log = logged(|| {
        r.advance();
        r.advance();
    });
    assert_eq!(
        log,
        [
            "WARN show_failed [place]",
            "DEBUG opportunity definition false [show_failed]",
        ]
    );
    assert!(r.is_idle());
    assert_eq!(hides(), []);
}

#[test]
fn a_report_about_an_earlier_tooltip_is_dropped() {
    let mut r = Rig::opening();
    r.opportunity();
    assert_eq!(hides(), [TooltipId(1)], "替わった");
    let old = |progress| fake(|f| report(f, TooltipId(1), progress));
    old(TooltipProgress::Failed("古い".into()));
    assert_eq!(logged(|| r.advance()), [""; 0], "まだ開いていない");
    set_progress(TooltipProgress::Shown);
    old(TooltipProgress::Closed);
    let log = logged(|| r.advance());
    assert_eq!(log, ["DEBUG opportunity definition true []"]);
    old(TooltipProgress::Closed);
    assert_eq!(logged(|| r.advance()), [""; 0]);
    assert!(!r.is_idle());
}

/// 開いた報告を読む前に土台が止まった。
#[test]
fn the_last_of_the_unread_reports_decides() {
    let mut r = Rig::opening();
    set_progress(TooltipProgress::Shown);
    set_progress(TooltipProgress::Failed("Stopped".into()));
    assert_eq!(
        logged(|| r.advance()),
        [
            "WARN show_failed [Stopped]",
            "DEBUG opportunity definition false [show_failed]",
        ]
    );
    assert!(r.is_idle());
}

#[test]
fn a_tooltip_that_closed_by_itself_ends_the_turn_without_a_hide() {
    let mut r = Rig::opening();
    set_progress(TooltipProgress::Closed);
    assert_eq!(
        logged(|| r.advance()),
        [
            "DEBUG opportunity definition false [ended_before_shown]",
            "DEBUG hidden Dismissed",
        ]
    );
    assert!(r.is_idle());

    let mut r = Rig::shown();
    set_progress(TooltipProgress::Closed);
    assert_eq!(logged(|| r.advance()), ["DEBUG hidden Dismissed"]);
    assert!(r.is_idle());
    assert_eq!(hides(), []);
}

#[test]
fn a_failure_after_showing_warns_without_a_second_opportunity_record() {
    let mut r = Rig::shown();
    set_progress(TooltipProgress::Failed("stopped".into()));
    assert_eq!(logged(|| r.advance()), ["WARN show_failed [stopped]"]);
    assert!(r.is_idle());
}

// ── 消すきっかけ ────────────────────────────────

type Trigger = (&'static str, fn(&mut Rig));

/// 席が在る間のきっかけと、記録に残る名前（先の 3 つは切り替えと終わりの始まり）。
const TRIGGERS: [Trigger; 11] = [
    ("Leaving", |r| r.start_skin_switch(SkinKind::Shell)),
    ("Leaving", Rig::start_ghost_switch),
    ("Leaving", |r| {
        r.world
            .get_resource_or_init::<SeatClosing>()
            .accept(SEAT, CloseScope::One, false)
    }),
    ("Hidden", |r| {
        r.world.entity_mut(r.over.window).insert(WindowHidden);
    }),
    ("Hidden", |r| {
        let window = r.over.window;
        r.world.entity_mut(window).remove::<CharWindowMarker>();
        r.mouse().hover.remove(&window);
    }),
    ("Pressed", |r| r.over.pressed = true),
    ("Pressed", |r| r.mouse().buttons_held = || true),
    ("InputClosed", |r| r.gate = Some(hold::engage())),
    ("InputClosed", |r| r.mouse().muted = true),
    ("LeftRegion", |r| {
        let window = r.over.window;
        r.mouse().hover.remove(&window);
    }),
    ("LeftRegion", |r| {
        let window = r.over.window;
        r.mouse().hover.get_mut(&window).unwrap().rest = RestClock::default();
    }),
];

#[test]
fn each_trigger_hides_a_shown_tooltip_exactly_once() {
    for (i, (cause, trigger)) in TRIGGERS.into_iter().enumerate() {
        let mut r = Rig::shown();
        trigger(&mut r);
        let log = logged(|| {
            r.advance();
            r.advance();
        });
        assert_eq!(log, [format!("DEBUG hidden {cause}")], "{i} {cause}");
        assert_eq!(hides(), [TooltipId(1)], "{i} {cause}");
        assert!(r.is_idle(), "{i} {cause}");
    }
}

#[test]
fn each_trigger_takes_back_an_opening_tooltip_exactly_once() {
    for (i, (cause, trigger)) in TRIGGERS.into_iter().enumerate() {
        let mut r = Rig::opening();
        trigger(&mut r);
        let log = logged(|| {
            r.advance();
            r.advance();
        });
        assert_eq!(
            log,
            [
                "DEBUG opportunity definition false [ended_before_shown]".to_string(),
                format!("DEBUG hidden {cause}"),
            ],
            "{i} {cause}"
        );
        assert_eq!(hides(), [TooltipId(1)], "{i} {cause}");
    }
}

/// 答えが同じ刻みに届いていても、後から届いても、出さない。
#[test]
fn each_trigger_discards_the_answer_of_the_same_tick_and_later() {
    for (i, (cause, trigger)) in TRIGGERS.into_iter().enumerate() {
        for same_tick in [true, false] {
            let (mut r, reply) = Rig::asking();
            trigger(&mut r);
            let mut reply = Some(reply);
            if same_tick {
                reply.take().unwrap().send(value("遅い")).unwrap();
            }
            let log = logged(|| r.advance());
            assert_eq!(
                log,
                ["DEBUG opportunity none false [ended_before_shown]"],
                "{i} {cause}"
            );
            if let Some(reply) = reply {
                assert!(reply.send(value("遅い")).is_err(), "受け口が落ちている");
            }
            r.advance();
            assert_eq!(shows(), [], "{i} {cause}");
            assert_eq!(hides(), [], "{i} {cause}");
            assert!(r.is_idle(), "{i} {cause}");
        }
    }
}

#[test]
fn opening_and_leaving_in_the_same_tick_records_shown_and_hides_once() {
    let mut r = Rig::opening();
    set_progress(TooltipProgress::Shown);
    r.over.pressed = true;
    let log = logged(|| r.advance());
    assert_eq!(
        log,
        [
            "DEBUG opportunity definition true []",
            "DEBUG hidden Pressed"
        ]
    );
    assert_eq!(hides(), [TooltipId(1)]);
}

#[test]
fn failing_and_leaving_in_the_same_tick_keeps_the_warning() {
    let mut r = Rig::opening();
    set_progress(TooltipProgress::Failed("place".into()));
    r.over.pressed = true;
    let log = logged(|| r.advance());
    assert_eq!(
        log,
        [
            "WARN show_failed [place]",
            "DEBUG opportunity definition false [show_failed]",
        ]
    );
    assert!(r.is_idle());
}

#[test]
fn closing_by_itself_and_a_press_in_the_same_tick_hides_once_as_pressed() {
    let mut r = Rig::shown();
    set_progress(TooltipProgress::Closed);
    r.over.pressed = true;
    let log = logged(|| {
        r.advance();
        r.advance();
    });
    assert_eq!(log, ["DEBUG hidden Pressed"]);
    assert_eq!(hides(), [TooltipId(1)]);
}

/// 滞在の覚えが残っていても、カーソルの居る窓の並びに無ければ出たとみなす。
#[test]
fn a_window_missing_from_the_present_cursors_hides_once_as_left() {
    let mut r = Rig::shown();
    let log = logged(|| {
        advance(&mut r.world, SEAT, &[]);
        advance(&mut r.world, SEAT, &[]);
    });
    assert_eq!(log, ["DEBUG hidden LeftRegion"]);
    assert_eq!(hides(), [TooltipId(1)]);
}

#[test]
fn a_turn_whose_seat_is_gone_ends_and_one_whose_seat_remains_continues() {
    let mut r = Rig::shown();
    drop_orphan(&mut r.world);
    assert!(!r.is_idle(), "席が在る");
    r.world.take_first_seat_map::<MouseWiring>();
    let log = logged(|| {
        drop_orphan(&mut r.world);
        drop_orphan(&mut r.world);
    });
    assert_eq!(log, ["DEBUG hidden SeatGone"]);
    assert_eq!(hides(), [TooltipId(1)]);
    assert!(r.is_idle());

    let (mut r, reply) = Rig::asking();
    r.world.take_first_seat_map::<MouseWiring>();
    drop_orphan(&mut r.world);
    assert!(reply.send(value("遅い")).is_err());
    assert_eq!(shows(), []);
}

#[test]
fn the_first_matching_trigger_is_the_cause() {
    let all = TurnSighting {
        seat_gone: true,
        leaving: true,
        hidden: true,
        pressed: true,
        closed: true,
        same_stay: false,
    };
    type Clear = fn(&mut TurnSighting);
    let peel: [(EndCause, Clear); 6] = [
        (EndCause::SeatGone, |s| s.seat_gone = false),
        (EndCause::Leaving, |s| s.leaving = false),
        (EndCause::Hidden, |s| s.hidden = false),
        (EndCause::Pressed, |s| s.pressed = false),
        (EndCause::InputClosed, |s| s.closed = false),
        (EndCause::LeftRegion, |s| s.same_stay = true),
    ];
    let mut seen = all;
    for (cause, clear) in peel {
        assert_eq!(end_cause(seen), Some(cause));
        clear(&mut seen);
    }
    assert_eq!(end_cause(seen), None);
}

#[test]
fn every_record_names_the_seat_the_scope_and_the_region() {
    let (_, events) = capture(|| {
        let mut r = Rig::shown();
        r.over.pressed = true;
        r.advance();
        let mut r = Rig::opening();
        set_progress(TooltipProgress::Failed("place".into()));
        r.advance();
        let (mut r, reply) = Rig::asking();
        let failed = Some(ResourceOutcome::Failed("timeout".into()));
        reply.send(failed).unwrap();
        r.advance();
    });
    let mut names = Vec::new();
    for e in &events {
        let Some(name) = e
            .field_str("event")
            .and_then(|n| n.strip_prefix("shell_tooltip_"))
        else {
            continue;
        };
        assert_eq!(e.field("seat"), Some("1"), "{name}");
        assert_eq!(e.field("scope"), Some("1"), "{name}");
        assert_eq!(e.field_str("region"), Some("Head"), "{name}");
        assert!(e.level <= Level::DEBUG, "{name}");
        names.push(name);
    }
    assert_eq!(
        names,
        [
            "opportunity",
            "hidden",
            "show_failed",
            "opportunity",
            "query_failed",
            "opportunity",
        ]
    );
}
