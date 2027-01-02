//! リンクの滞在の見張りの檻。
//!
//! 実の提示で作った当たりの行の上へ偽の `PointerState` を置き、注入の時計（止まったと見なす時間は
//! 400 ミリ秒）で見張りの系を回して、kanade の受け口に届いたイベントを見る。

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{MutexGuard, mpsc};
use std::time::Duration;

use areka_emo_text::actor::{TextLayerRuntime, present_frame, spawn_emo_text};
use areka_emo_text::place::PlaceKey;
use areka_emo_text::sink::EmoTextSink;
use areka_interface::seat_closing::{CloseScope, SeatClosing};
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_interface::tooltip::TooltipAvailability;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::spawn::GhostWindowMarker;
use areka_runtime::hit_region::HitRegion;
use areka_runtime::hold::{self, HoldGuard};
use areka_runtime::spine::{GpuPermit, finish_ui_task, pump_until_idle};
use areka_runtime::user_break_cue::NoUserBreakSignal;
use dola::cue::{ActorKey, CueCommand, CueSink as _};
use dola::time::testing::at_ms;
use dola::{TimePoint, TimeSpan};
use log_capture_kit::capture;
use tracing::Level;
use wintf::ecs::world::tick_waker::testing;
use wintf::ecs::{Point, Window, WindowDragging, WindowHidden, WindowPos};
use wintf::executor::JoinHandle;

use super::super::char_watch;
use super::super::tooltip_turn::state_tests::ghost_switch_in_flight;
use super::*;
use crate::RegionSource;
use crate::balloon::hit_choice_row;
use crate::balloon::test_support::{
    empty_runtime, events_named, gpu_balloon_world, headless_runtime_wiring, row_center, zero_clock,
};
use crate::shell_box_handler::box_place;
use crate::shell_box_handler::margin_tests::{Stage, cue, stage};
use crate::user_break::{UserBreakWiring, drain_no_user_break_signals};

#[path = "tooltip_turn_link_tests.rs"]
mod tooltip;

#[derive(Clone, Copy, Debug)]
enum Where {
    Balloon,
    ShellBox,
}

const PLACES: [Where; 2] = [Where::Balloon, Where::ShellBox];

enum Windowed {
    Balloon {
        world: Box<World>,
        window: Entity,
        runtime: Rc<RefCell<TextLayerRuntime>>,
        /// World の装置より後に返す。
        _permit: GpuPermit,
    },
    ShellBox(Box<Stage>),
}

/// リンクを出している窓 1 つと、kanade の受け口。
struct Scene {
    shown: Windowed,
    rx: mpsc::Receiver<KanadeMsg>,
    clock: Rc<Cell<u64>>,
    talk: mpsc::Sender<NoUserBreakSignal>,
    /// 最後に提示した時刻。
    frame: u32,
    /// 起こしの跡はプロセスに 1 つなので、読むテストと順に回す。
    _serial: MutexGuard<'static, ()>,
}

fn choice(id: &str, text: &str, references: &[&str]) -> CueCommand {
    CueCommand::Choice {
        id: id.into(),
        text: text.into(),
        references: references.iter().map(|r| r.to_string()).collect(),
    }
}

fn anchor_begin(id: &str, references: &[&str]) -> CueCommand {
    CueCommand::AnchorBegin {
        id: id.into(),
        references: references.iter().map(|r| r.to_string()).collect(),
    }
}

fn text(text: &str) -> CueCommand {
    CueCommand::Text(text.into())
}

/// アンカー `x`（題「あ」）と選択肢 `OnYes`（題「い」）。
fn both_links() -> Vec<CueCommand> {
    vec![
        anchor_begin("x", &[]),
        text("あ"),
        CueCommand::AnchorEnd,
        choice("OnYes", "い", &[]),
    ]
}

/// 種類 `kind` のリンクを 1 つだけ出す合図。
fn one_link(kind: SpanKind, id: &str, references: &[&str]) -> Vec<CueCommand> {
    match kind {
        SpanKind::Choice => vec![choice(id, "い", references)],
        SpanKind::Anchor => vec![
            anchor_begin(id, references),
            text("い"),
            CueCommand::AnchorEnd,
        ],
    }
}

fn hovered(kind: SpanKind, references: &[&str]) -> Vec<(String, Vec<String>)> {
    let event = match kind {
        SpanKind::Choice => "OnChoiceHover",
        SpanKind::Anchor => "OnAnchorHover",
    };
    let references = references.iter().map(|r| r.to_string()).collect();
    vec![(event.to_owned(), references)]
}

fn after(ms: u64) -> TimePoint {
    dola::now() + TimeSpan::try_from(Duration::from_millis(ms)).unwrap()
}

impl Scene {
    fn new(place: Where, commands: Vec<CueCommand>) -> Scene {
        let serial = testing::lock();
        let shown = match place {
            Where::Balloon => {
                let runtime = empty_runtime();
                for command in commands {
                    runtime.borrow_mut().apply_cue(&cue(command));
                }
                let (permit, mut world, window) =
                    gpu_balloon_world(&runtime, 1.0, (120, 60), (0, 0));
                world.entity_mut(window).insert(Window::default());
                world.put_first_seat_map(headless_runtime_wiring(Rc::clone(&runtime)));
                Windowed::Balloon {
                    world: Box::new(world),
                    window,
                    runtime,
                    _permit: permit,
                }
            }
            Where::ShellBox => {
                let stage = stage(None);
                {
                    let mut runtime = stage.f.runtime.borrow_mut();
                    let select = CueCommand::BalloonSurface { key: "r".into() };
                    for command in [select, CueCommand::Clear].into_iter().chain(commands) {
                        runtime.apply_cue(&cue(command));
                    }
                }
                Windowed::ShellBox(Box::new(stage))
            }
        };
        let clock = Rc::new(Cell::new(0));
        let (tx, rx) = mpsc::channel();
        let (talk, signals) = mpsc::channel();
        let mut scene = Scene {
            shown,
            rx,
            clock: Rc::clone(&clock),
            talk,
            frame: 10_000,
            _serial: serial,
        };
        // 当たり判定を無しにして、キャラクターの側の待ちが起こしを預けないようにする。
        let no_region = |scope, x, y| HitRegion {
            scope,
            region: None,
            surface_point: (x, y),
        };
        scene.world().put_first_seat_map(MouseWiring::with_clock(
            tx,
            RegionSource::Mock(no_region),
            Box::new(move || clock.get()),
        ));
        scene.world().put_first_seat_map(UserBreakWiring::new(
            signals,
            mpsc::channel().0,
            mpsc::channel().0,
            zero_clock(),
        ));
        scene.present();
        scene
    }

    fn world(&mut self) -> &mut World {
        match &mut self.shown {
            Windowed::Balloon { world, .. } => world,
            Windowed::ShellBox(stage) => &mut stage.f.world,
        }
    }

    fn window(&self) -> Entity {
        match &self.shown {
            Windowed::Balloon { window, .. } => *window,
            Windowed::ShellBox(stage) => stage.f.entity,
        }
    }

    fn runtime(&self) -> &Rc<RefCell<TextLayerRuntime>> {
        match &self.shown {
            Windowed::Balloon { runtime, .. } => runtime,
            Windowed::ShellBox(stage) => &stage.f.runtime,
        }
    }

    fn place(&self) -> PlaceKey {
        match &self.shown {
            Windowed::Balloon { .. } => PlaceKey::balloon(&ActorKey::from("0")),
            Windowed::ShellBox(stage) => box_place(0, &stage.r),
        }
    }

    /// 合図を当てて描き直す。
    fn apply(&mut self, commands: Vec<CueCommand>) {
        for command in commands {
            self.runtime().borrow_mut().apply_cue(&cue(command));
        }
        self.present();
    }

    fn present(&mut self) {
        self.frame += 1_000;
        let at = self.frame;
        match &mut self.shown {
            Windowed::Balloon { world, runtime, .. } => {
                present_frame(&mut runtime.borrow_mut(), world, at_ms(at.into())).expect("提示");
            }
            Windowed::ShellBox(stage) => stage.frame(at),
        }
    }

    fn rows(&self) -> Vec<ChoiceHitRow> {
        let runtime = self.runtime().borrow();
        runtime.choice_hit_rows_at(&self.place()).to_vec()
    }

    /// 種類 `kind` のリンクの真ん中。
    fn on(&self, kind: SpanKind) -> (i32, i32) {
        let rows = self.rows();
        row_center(rows.iter().find(|r| r.kind == kind).expect("当たりの行"))
    }

    /// 窓の中の、リンクの外。
    fn off(&self) -> (i32, i32) {
        let at = match self.shown {
            Windowed::Balloon { .. } => (118, 58),
            Windowed::ShellBox(_) => (190, 90),
        };
        let hit = hit_choice_row(&self.rows(), at.0 as f32, at.1 as f32);
        assert_eq!(hit, None, "前提: リンクの外");
        at
    }

    fn point(&mut self, at: (i32, i32)) {
        let window = self.window();
        self.point_in(window, at);
    }

    fn point_in(&mut self, window: Entity, (x, y): (i32, i32)) {
        self.world().entity_mut(window).insert(PointerState {
            client_point: Point { x, y },
            ..Default::default()
        });
    }

    fn leave(&mut self, window: Entity) {
        self.world().entity_mut(window).remove::<PointerState>();
    }

    fn move_window(&mut self, window: Entity, (x, y): (i32, i32)) {
        let pos = self.world().get::<WindowPos>(window).cloned();
        let mut pos = pos.unwrap_or_default();
        pos.position = Some(Point { x, y });
        self.world().entity_mut(window).insert(pos);
    }

    /// リンクの無い、別の種類の窓を `at` に足す（バルーンの横ならキャラクターの窓、箱の横ならバルーン）。
    fn beside(&mut self, at: (i32, i32)) -> Entity {
        let on_balloon = matches!(self.shown, Windowed::Balloon { .. });
        let marker = GhostWindowMarker {
            seat: GhostSeatId::FIRST,
        };
        let world = self.world();
        let other = world.spawn((marker, Window::default())).id();
        if on_balloon {
            world
                .entity_mut(other)
                .insert(CharWindowMarker { scope: 1 });
        } else {
            world
                .entity_mut(other)
                .insert(BalloonWindowMarker { scope: 1 });
        }
        self.move_window(other, at);
        other
    }

    fn mouse(&mut self) -> &mut MouseWiring {
        self.world().first_seat_map_mut::<MouseWiring>().unwrap()
    }

    /// 止まったままでは何も届かず、`on` から 1 px 動いて 400 ミリ秒で 1 回届く。
    fn silent_until_nudged(&mut self, on: (i32, i32), ms: u64, what: &str) {
        for later in [0, 400, 5_000] {
            assert_eq!(self.at(ms + later), [], "{what}: {later}");
        }
        self.point((on.0 + 1, on.1));
        for later in [6_000, 6_399] {
            assert_eq!(self.at(ms + later), [], "{what}: {later}");
        }
        assert_eq!(self.at(ms + 6_400).len(), 1, "{what}: 動いた後");
    }

    /// 時計を `ms` に合わせて 1 刻み回し、届いたイベントの名前と Reference を返す。
    fn at(&mut self, ms: u64) -> Vec<(String, Vec<String>)> {
        self.clock.set(ms);
        char_watch(self.world());
        self.rx
            .try_iter()
            .filter_map(|msg| match msg {
                KanadeMsg::RaiseEvent {
                    id,
                    references,
                    method,
                    reply,
                } => {
                    assert_eq!(method, ShioriMethod::Get);
                    assert!(reply.is_none());
                    Some((id, references))
                }
                KanadeMsg::Mouse(_) => None,
                _ => panic!("イベントとマウスのほかの知らせが届いた"),
            })
            .collect()
    }

    /// リンクの外から `to` へ `ms` の刻みに動かす。
    fn enter(&mut self, to: (i32, i32), ms: u64) {
        let off = self.off();
        self.point(off);
        assert_eq!(self.at(ms), []);
        self.point(to);
        assert_eq!(self.at(ms), []);
    }

    /// 入ってから 400 ミリ秒で届いた物を返す（399 ミリ秒では何も届かない）。
    fn rest(&mut self, to: (i32, i32), ms: u64) -> Vec<(String, Vec<String>)> {
        self.enter(to, ms);
        assert_eq!(self.at(ms + 399), []);
        self.at(ms + 400)
    }

    fn signal(&mut self, signal: NoUserBreakSignal) {
        self.talk.send(signal).unwrap();
        drain_no_user_break_signals(self.world());
    }

    /// 選択待ちに入る。返す受け口を落とすと、文字の層のトークが終わる。
    fn wait_for_a_choice(&self) -> (EmoTextSink, JoinHandle<()>) {
        let (mut sink, join) = spawn_emo_text(Rc::clone(self.runtime()));
        sink.choice_wait_began();
        pump_until_idle();
        (sink, join)
    }
}

/// ツールチップの土台の無い World で、どの ID でも種類に合う 1 語だけが、題・ID・引数を載せて 1 回届く。
#[test]
fn resting_on_a_link_sends_one_event_exactly_at_the_deadline() {
    let ids = ["x", "OnYes", r"script:\j[https://example.com/]"];
    for place in PLACES {
        for kind in [SpanKind::Choice, SpanKind::Anchor] {
            let links = ids.map(|id| one_link(kind, id, &["a", "", "c"]));
            let mut s = Scene::new(place, links.concat());
            assert!(!s.world().contains_resource::<TooltipAvailability>());
            let rows = s.rows();
            assert_eq!(rows.len(), ids.len(), "前提: 全部のリンクが見えている");
            let mut entered = 0;
            for (row, id) in rows.iter().zip(ids) {
                let what = format!("{place:?} {kind:?} {id}");
                let expected = hovered(kind, &["い", id, "a", "", "c"]);
                assert_eq!(s.rest(row_center(row), entered), expected, "{what}");
                for later in [401, 800, 60_000] {
                    assert_eq!(s.at(entered + later), [], "{what}: {later}");
                }
                entered += 100_000;
            }
        }
    }
}

#[test]
fn a_link_without_arguments_sends_only_its_label_and_id() {
    for place in PLACES {
        for kind in [SpanKind::Choice, SpanKind::Anchor] {
            let mut s = Scene::new(place, one_link(kind, "x", &[]));
            let on = s.on(kind);
            assert_eq!(s.rest(on, 0), hovered(kind, &["い", "x"]), "{place:?}");
        }
    }
}

#[test]
fn waiting_books_a_wake_at_the_deadline_and_sending_does_not() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let on = s.on(SpanKind::Choice);
        let off = s.off();
        s.point(off);
        testing::clear();
        s.at(0);
        assert!(
            !testing::due_by(TimePoint::MAX),
            "前提: ほかに待つ仕事が無い: {place:?}"
        );
        s.point(on);
        s.at(0);
        assert!(!testing::due_by(after(300)), "{place:?}");
        assert!(testing::due_by(after(400)), "{place:?}");

        testing::clear();
        s.at(150);
        assert!(!testing::due_by(after(200)), "{place:?}");
        assert!(testing::due_by(after(250)), "{place:?}: 残り 250 ミリ秒");

        testing::clear();
        assert_eq!(s.at(400).len(), 1, "{place:?}");
        assert!(!testing::due_by(TimePoint::MAX), "{place:?}: 送った後");
    }
}

#[test]
fn moving_inside_a_link_restarts_the_wait_until_the_event_is_sent() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let on = s.on(SpanKind::Choice);
        s.enter(on, 0);
        s.point((on.0 + 1, on.1));
        assert_eq!(s.at(300), [], "{place:?}");
        assert_eq!(s.at(699), [], "{place:?}");
        assert_eq!(s.at(700).len(), 1, "{place:?}");
        s.point(on);
        assert_eq!(s.at(800), [], "{place:?}");
        assert_eq!(s.at(5_000), [], "{place:?}: 同じ滞在では 1 回だけ");
    }
}

#[test]
fn a_redraw_and_a_growing_anchor_keep_the_deadline_and_the_stay() {
    for place in PLACES {
        for (kind, grown) in [(SpanKind::Choice, "い"), (SpanKind::Anchor, "いう")] {
            let what = format!("{place:?} {kind:?}");
            let mut commands = one_link(kind, "x", &[]);
            commands.retain(|c| *c != CueCommand::AnchorEnd);
            let mut s = Scene::new(place, commands);
            let on = s.on(kind);
            s.enter(on, 0);
            assert_eq!(s.at(200), [], "{what}");
            s.apply(vec![text("う")]);
            assert_eq!(s.at(399), [], "{what}");
            assert_eq!(s.at(400), hovered(kind, &[grown, "x"]), "{what}");
            s.apply(vec![text("え")]);
            assert_eq!(s.at(500), [], "{what}");
            assert_eq!(s.at(5_000), [], "{what}");
        }
    }
}

#[test]
fn leaving_and_entering_again_gives_a_new_opportunity() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let (choice, anchor) = (s.on(SpanKind::Choice), s.on(SpanKind::Anchor));
        let on_choice = hovered(SpanKind::Choice, &["い", "OnYes"]);
        let on_anchor = hovered(SpanKind::Anchor, &["あ", "x"]);
        assert_eq!(s.rest(choice, 0), on_choice, "{place:?}");
        assert_eq!(s.rest(choice, 1_000), on_choice, "{place:?}: 同じリンク");

        s.point(anchor);
        assert_eq!(s.at(2_000), [], "{place:?}");
        assert_eq!(s.at(2_399), [], "{place:?}");
        assert_eq!(s.at(2_400), on_anchor, "{place:?}: 隣のリンク");

        let window = s.window();
        s.enter(choice, 3_000);
        s.world().entity_mut(window).remove::<PointerState>();
        assert_eq!(s.at(3_400), [], "{place:?}: 窓を出た");
        assert_eq!(s.rest(choice, 4_000), on_choice, "{place:?}");
    }
}

/// 消してから同じ台本で出し直したリンクは、身元が同じでも新しいリンクになる。
#[test]
fn the_same_link_written_again_after_a_clear_is_a_new_link() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let on = s.on(SpanKind::Choice);
        assert_eq!(s.rest(on, 0).len(), 1, "{place:?}");
        let again = std::iter::once(CueCommand::Clear).chain(both_links());
        s.apply(again.collect());
        assert_eq!(s.on(SpanKind::Choice), on, "前提: 同じ所: {place:?}");
        s.point((on.0 + 1, on.1));
        assert_eq!(s.at(1_000), [], "{place:?}");
        assert_eq!(s.at(1_400).len(), 1, "{place:?}");
    }
}

/// メニューが閉じた後の数え直しも、カーソルが動いて入ったリンクだけで起きる。
#[test]
fn a_link_that_came_under_a_still_cursor_waits_for_a_move() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let on = s.on(SpanKind::Choice);
        s.apply(vec![CueCommand::Clear]);
        s.point(on);
        s.at(0);
        s.apply(both_links());
        let menu = hold::engage();
        assert_eq!(s.at(100), [], "{place:?}");
        drop(menu);
        for ms in [200, 600, 5_000] {
            assert_eq!(s.at(ms), [], "{place:?}: {ms}");
        }
        s.point((on.0 + 1, on.1));
        assert_eq!(s.at(6_000), [], "{place:?}");
        assert_eq!(s.at(6_400).len(), 1, "{place:?}");
    }
}

#[test]
fn the_event_arrives_while_talking_while_waiting_and_after_the_talk() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let (choice, anchor) = (s.on(SpanKind::Choice), s.on(SpanKind::Anchor));
        let on_choice = hovered(SpanKind::Choice, &["い", "OnYes"]);
        let on_anchor = hovered(SpanKind::Anchor, &["あ", "x"]);
        s.signal(NoUserBreakSignal::TalkStarted);
        assert_eq!(s.rest(choice, 0), on_choice, "{place:?}: 再生中");
        assert_eq!(s.rest(anchor, 1_000), on_anchor, "{place:?}: 再生中");

        let (sink, _join) = s.wait_for_a_choice();
        assert_eq!(s.rest(choice, 2_000), on_choice, "{place:?}: 待ちの間");
        assert_eq!(s.rest(anchor, 3_000), on_anchor, "{place:?}: 待ちの間");

        drop(sink);
        pump_until_idle();
        s.signal(NoUserBreakSignal::TalkEnded);
        s.present();
        assert_eq!(s.rest(anchor, 4_000), on_anchor, "{place:?}: 台詞の後");
    }
}

#[test]
fn a_settled_choice_sends_nothing() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let (choice, anchor) = (s.on(SpanKind::Choice), s.on(SpanKind::Anchor));
        let (sink, join) = s.wait_for_a_choice();
        let place_key = s.place();
        s.runtime().borrow_mut().settle_choices_at(&place_key);
        s.present();
        assert_eq!(s.rest(choice, 0), [], "{place:?}");
        assert_eq!(s.at(5_000), [], "{place:?}");
        assert_eq!(s.rest(anchor, 6_000).len(), 1, "対照: {place:?}");
        drop(sink);
        finish_ui_task("emo-text", join);
    }
}

#[test]
fn only_the_choice_sends_where_it_overlaps_an_anchor() {
    for place in PLACES {
        let commands = vec![
            anchor_begin("x", &[]),
            choice("OnYes", "い", &[]),
            CueCommand::AnchorEnd,
        ];
        let mut s = Scene::new(place, commands);
        let on = s.on(SpanKind::Choice);
        assert_eq!(s.on(SpanKind::Anchor), on, "前提: 重なっている");
        let expected = hovered(SpanKind::Choice, &["い", "OnYes"]);
        assert_eq!(s.rest(on, 0), expected, "{place:?}");
        assert_eq!(s.at(5_000), [], "{place:?}");
    }
}

#[test]
fn each_opportunity_leaves_one_record() {
    for (kind, name, event) in [
        (SpanKind::Choice, "choice", "OnChoiceHover"),
        (SpanKind::Anchor, "anchor", "OnAnchorHover"),
    ] {
        for sent in [true, false] {
            let mut s = Scene::new(Where::Balloon, one_link(kind, "x", &[]));
            let on = s.on(kind);
            s.enter(on, 0);
            if !sent {
                drop(std::mem::replace(&mut s.rx, mpsc::channel().1));
            }
            let ((), logs) = capture(|| {
                s.at(400);
                s.at(5_000);
            });
            let records = events_named(&logs, "link_hover_opportunity");
            assert_eq!(records.len(), 1, "{name}: 送れなくても使い切る");
            assert_eq!(records[0].level, Level::DEBUG);
            assert_eq!(records[0].field("seat"), Some("1"));
            let (event, reason) = if sent { (event, "") } else { ("", "not_sent") };
            for (field, value) in [
                ("kind", name),
                ("id", "x"),
                ("sent", event),
                ("reason", reason),
            ] {
                assert_eq!(records[0].field_str(field), Some(value), "{field}");
            }
        }
    }
}

/// リンクのある窓の左上。
const ORIGIN: (i32, i32) = (1000, 500);

/// 画面の `cursor` が窓の中の (5, 5) になる左上から、左へ `back` ずらした所。
fn origin_under(cursor: (i32, i32), back: i32) -> (i32, i32) {
    (cursor.0 - 5 - back, cursor.1 - 5)
}

/// 窓を `ORIGIN` に置き、選択肢の真ん中の、窓の中と画面の位置を返す。
fn placed(s: &mut Scene) -> ((i32, i32), (i32, i32)) {
    let window = s.window();
    s.move_window(window, ORIGIN);
    let on = s.on(SpanKind::Choice);
    (on, (ORIGIN.0 + on.0, ORIGIN.1 + on.1))
}

/// 放した刻みの最後の動きも、押さえたままの動きも、カーソルが動いたとは数えない。
#[test]
fn a_link_that_appears_after_dragging_a_window_waits_for_a_move() {
    for place in PLACES {
        for released in [true, false] {
            let mut s = Scene::new(place, both_links());
            let (on, cursor) = placed(&mut s);
            let other = s.beside(origin_under(cursor, 40));
            s.point_in(other, (5, 5));
            assert_eq!(s.at(0), []);
            s.world().entity_mut(other).insert(WindowDragging);
            s.move_window(other, origin_under(cursor, 20));
            assert_eq!(s.at(10), []);
            s.move_window(other, origin_under(cursor, 0));
            if released {
                s.world().entity_mut(other).remove::<WindowDragging>();
            }
            assert_eq!(s.at(20), []);
            s.leave(other);
            s.point(on);
            s.silent_until_nudged(on, 30, &format!("{place:?} 放した={released}"));
        }
    }
}

/// 前の窓の `PointerState` が 1 刻み遅れて外れても、ほかの所に別の控えが残っていても変わらない。
#[test]
fn a_window_that_appears_under_a_still_cursor_waits_for_a_move() {
    for place in PLACES {
        for late in [false, true] {
            let mut s = Scene::new(place, both_links());
            let (on, cursor) = placed(&mut s);
            let under = s.beside(origin_under(cursor, 0));
            let far = s.beside((0, 0));
            s.point_in(under, (5, 5));
            s.point_in(far, (5, 5));
            assert_eq!(s.at(0), []);
            if !late {
                s.leave(under);
            }
            s.point(on);
            assert_eq!(s.at(10), []);
            s.leave(under);
            s.silent_until_nudged(on, 20, &format!("{place:?} 遅れ={late}"));
        }
    }
}

#[test]
fn coming_in_from_outside_every_window_waits_for_a_move() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let (on, _) = placed(&mut s);
        s.point(on);
        s.silent_until_nudged(on, 0, &format!("{place:?}"));
    }
}

#[test]
fn moving_in_from_another_window_counts_unless_that_window_is_hidden() {
    for place in PLACES {
        for hidden in [false, true] {
            let what = format!("{place:?} 隠れ={hidden}");
            let mut s = Scene::new(place, both_links());
            let (on, cursor) = placed(&mut s);
            let other = s.beside(origin_under(cursor, 40));
            s.point_in(other, (5, 5));
            assert_eq!(s.at(0), []);
            s.leave(other);
            s.point(on);
            if hidden {
                s.world().entity_mut(other).insert(WindowHidden);
                s.silent_until_nudged(on, 10, &what);
            } else {
                assert_eq!(s.at(10), [], "{what}");
                assert_eq!(s.at(409), [], "{what}");
                assert_eq!(s.at(410).len(), 1, "{what}");
            }
        }
    }
}

#[test]
fn a_window_moving_under_a_still_cursor_is_not_a_move() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let (on, _) = placed(&mut s);
        let window = s.window();
        s.point(on);
        assert_eq!(s.at(0), []);
        s.move_window(window, (ORIGIN.0 - 30, ORIGIN.1));
        assert_eq!(s.at(5), []);
        s.move_window(window, ORIGIN);
        s.silent_until_nudged(on, 10, &format!("{place:?}"));
    }
}

/// 窓が動いてリンクがカーソルの下へ来たとき、窓の中の位置は後の刻みに届く。
#[test]
fn a_late_client_position_after_the_window_moved_is_not_a_move() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let (on, _) = placed(&mut s);
        let (window, off) = (s.window(), s.off());
        s.point(off);
        assert_eq!(s.at(0), []);
        s.move_window(window, (ORIGIN.0 + off.0 - on.0, ORIGIN.1 + off.1 - on.1));
        assert_eq!(s.at(10), []);
        s.point(on);
        s.silent_until_nudged(on, 20, &format!("{place:?}"));
    }
}

#[test]
fn a_link_replaced_by_the_next_talk_waits_for_a_move() {
    for place in PLACES {
        for gone_first in [true, false] {
            let what = format!("{place:?} 先に消える={gone_first}");
            let mut s = Scene::new(place, both_links());
            let on = s.on(SpanKind::Choice);
            s.enter(on, 0);
            assert_eq!(s.at(200), [], "{what}");
            s.apply(vec![CueCommand::Clear]);
            if gone_first {
                assert_eq!(s.at(300), [], "{what}");
                assert_eq!(s.at(400), [], "{what}");
            }
            s.apply(both_links());
            assert_eq!(s.on(SpanKind::Choice), on, "前提: 同じ所: {what}");
            s.silent_until_nudged(on, 500, &what);
        }
    }
}

/// 動いて入る前の押下（窓の外から入った刻みのまま押す）も、その滞在を使い切る。
#[test]
fn a_press_over_a_link_spends_the_stay_until_leaving() {
    let buttons: [fn(&mut PointerState); 5] = [
        |p| p.left_down = true,
        |p| p.right_down = true,
        |p| p.middle_down = true,
        |p| p.xbutton1_down = true,
        |p| p.xbutton2_down = true,
    ];
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let (on, window) = (s.on(SpanKind::Choice), s.window());
        let mut ms = 0;
        for entered in [true, false] {
            for (i, press) in buttons.iter().enumerate() {
                let what = format!("{place:?} 動いて入った={entered} {i}");
                if entered {
                    s.enter(on, ms);
                } else {
                    s.leave(window);
                    assert_eq!(s.at(ms), [], "{what}");
                    s.point(on);
                    assert_eq!(s.at(ms), [], "{what}");
                }
                press(&mut s.world().get_mut::<PointerState>(window).unwrap());
                s.mouse().buttons_held = || true;
                assert_eq!(s.at(ms + 100), [], "{what}");
                s.point(on);
                s.mouse().buttons_held = || false;
                for later in [200, 600, 5_000] {
                    assert_eq!(s.at(ms + later), [], "{what}: {later}");
                }
                s.point((on.0 + 1, on.1));
                assert_eq!(s.at(ms + 6_000), [], "{what}");
                assert_eq!(s.at(ms + 7_000), [], "{what}: 動いても");
                ms += 10_000;
            }
        }
        assert_eq!(s.rest(on, ms).len(), 1, "{place:?}: 出て入り直した");
    }
}

#[test]
fn a_button_held_since_the_previous_link_pauses_the_next_one_until_released() {
    for place in PLACES {
        for moved_while_held in [false, true] {
            let what = format!("{place:?} 押したまま動いた={moved_while_held}");
            let mut s = Scene::new(place, both_links());
            let (on, window) = (s.on(SpanKind::Choice), s.window());
            s.enter(on, 0);
            s.world().get_mut::<PointerState>(window).unwrap().left_down = true;
            s.mouse().buttons_held = || true;
            assert_eq!(s.at(100), [], "{what}");
            let next = std::iter::once(CueCommand::Clear).chain(both_links());
            s.apply(next.collect());
            s.point(on);
            assert_eq!(s.at(200), [], "{what}");
            if moved_while_held {
                s.point((on.0 + 1, on.1));
            }
            assert_eq!(s.at(300), [], "{what}");
            assert_eq!(s.at(5_000), [], "{what}");
            s.mouse().buttons_held = || false;
            if moved_while_held {
                assert_eq!(s.at(6_000), [], "{what}");
                assert_eq!(s.at(6_399), [], "{what}");
                assert_eq!(s.at(6_400).len(), 1, "{what}: 放した時刻から");
            } else {
                s.silent_until_nudged(on, 6_000, &what);
            }
        }
    }
}

/// 送れない場面 1 つ: 名前・始め方・終わり方（メニューは預かりを落として終わる）。
type Shut = (
    &'static str,
    fn(&mut Scene) -> Option<HoldGuard>,
    fn(&mut Scene),
);

const SHUTS: [Shut; 5] = [
    ("メニュー", |_| Some(hold::engage()), |_| {}),
    (
        "閉じ中",
        |s| {
            s.mouse().muted = true;
            None
        },
        |s| s.mouse().muted = false,
    ),
    (
        "隠れ",
        |s| {
            let window = s.window();
            s.world().entity_mut(window).insert(WindowHidden);
            None
        },
        |s| {
            let window = s.window();
            s.world().entity_mut(window).remove::<WindowHidden>();
        },
    ),
    (
        "ゴーストの切り替え",
        |s| {
            s.world().put_first_seat_map(ghost_switch_in_flight());
            None
        },
        |s| {
            s.world().take_first_seat_map::<SwitchInFlight>();
        },
    ),
    (
        "終わり",
        |s| {
            s.world().get_resource_or_init::<SeatClosing>().accept(
                GhostSeatId::FIRST,
                CloseScope::One,
                false,
            );
            None
        },
        |s| {
            let mut closing = s.world().resource_mut::<SeatClosing>();
            closing.release(GhostSeatId::FIRST);
        },
    ),
];

#[test]
fn a_shut_scene_restarts_the_wait_from_its_end_and_keeps_a_spent_stay_spent() {
    for place in PLACES {
        let mut s = Scene::new(place, both_links());
        let on = s.on(SpanKind::Choice);
        let mut ms = 0;
        for (name, begin, end) in SHUTS {
            let what = format!("{place:?} {name}");
            s.enter(on, ms);
            assert_eq!(s.at(ms + 200), [], "{what}");
            let menu = begin(&mut s);
            for later in [300, 400, 5_000] {
                assert_eq!(s.at(ms + later), [], "{what}: {later}");
            }
            drop(menu);
            end(&mut s);
            assert_eq!(s.at(ms + 6_000), [], "{what}");
            assert_eq!(s.at(ms + 6_399), [], "{what}");
            assert_eq!(s.at(ms + 6_400).len(), 1, "{what}");

            let menu = begin(&mut s);
            assert_eq!(s.at(ms + 7_000), [], "{what}");
            drop(menu);
            end(&mut s);
            for later in [8_000, 9_000] {
                assert_eq!(s.at(ms + later), [], "{what}: 使った後 {later}");
            }
            ms += 10_000;
        }
    }
}
