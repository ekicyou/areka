//! 普通のバルーンのリンクの右の押下と離しのテスト。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use areka_emo_text::actor::{TextLayerRuntime, spawn_emo_text};
use areka_emo_text::sink::EmoTextSink;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::spawn::{BalloonWindowMarker, GhostWindowMarker};
use areka_runtime::hold;
use areka_runtime::spine::{GpuPermit, PumpOnDrop, pump_until_idle};
use areka_runtime::user_break_cue::NoUserBreakSignal;
use dola::cue::{ActorKey, CueSink as _};
use wintf::ecs::Point;
use wintf::ecs::pointer::{ButtonReleased, DoubleClick, Phase};
use wintf::ecs::world::tick_waker;
use wintf::executor::JoinHandle;

use super::*;
use crate::balloon::test_support::{
    anchor_cues, capture_logs, choice_cue, empty_runtime, gpu_balloon_world,
    headless_runtime_wiring, insert_wiring, row_center, zero_clock,
};
use crate::balloon::{ChoiceSelection, on_balloon_pointer_pressed};
use crate::pointer_test_support::first_seat_char;
use crate::user_break::{UserBreakWiring, drain_no_user_break_signals};

const OFF_LINK: (i32, i32) = (118, 58);

/// 選択待ちに入った選択肢 1 つとアンカー 1 つを出している、普通のバルーンの窓。
struct Rig {
    world: World,
    window: Entity,
    runtime: Rc<RefCell<TextLayerRuntime>>,
    selections: mpsc::Receiver<ChoiceSelection>,
    text: (EmoTextSink, JoinHandle<()>),
    _pump: PumpOnDrop,
    /// GPU の装置の許可。World の装置より後に返すので欄の最後。
    _permit: GpuPermit,
}

fn rig() -> Rig {
    let mut rig = rig_before_the_choice_wait();
    rig.text.0.choice_wait_began();
    pump_until_idle();
    rig
}

fn rig_before_the_choice_wait() -> Rig {
    let runtime = empty_runtime();
    runtime.borrow_mut().apply_cue(&choice_cue("0"));
    for cue in anchor_cues("0") {
        runtime.borrow_mut().apply_cue(&cue);
    }
    let text = spawn_emo_text(Rc::clone(&runtime));
    let (permit, mut world, window) = gpu_balloon_world(&runtime, 1.0, (120, 60), (0, 0));
    world.put_first_seat_map(headless_runtime_wiring(Rc::clone(&runtime)));
    let selections = insert_wiring(&mut world);
    Rig {
        world,
        window,
        runtime,
        selections,
        text,
        _pump: PumpOnDrop,
        _permit: permit,
    }
}

fn left((x, y): (i32, i32)) -> PointerState {
    PointerState {
        client_point: Point { x, y },
        left_down: true,
        ..Default::default()
    }
}

fn right((x, y): (i32, i32)) -> PointerState {
    PointerState {
        client_point: Point { x, y },
        right_down: true,
        ..Default::default()
    }
}

impl Rig {
    fn point_of(&self, kind: SpanKind) -> (i32, i32) {
        let rt = self.runtime.borrow();
        let rows = rt.choice_hit_rows(&ActorKey::from("0"));
        row_center(
            rows.iter()
                .find(|r| r.kind == kind)
                .expect("当たりの行が在る"),
        )
    }

    fn press(&mut self, state: PointerState) -> (bool, Vec<String>) {
        let mut taken = false;
        let logs = capture_logs(|| {
            taken = on_balloon_pointer_pressed(
                &mut self.world,
                self.window,
                self.window,
                &Phase::Bubble(state),
            );
        });
        (taken, logs)
    }

    fn release_on(&mut self, window: Entity, (x, y): (i32, i32)) -> (LinkRelease, Vec<String>) {
        let state = PointerState {
            client_point: Point { x, y },
            released: ButtonReleased {
                right: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut answer = LinkRelease::NoLink;
        let logs = capture_logs(|| answer = take_link_release(&mut self.world, window, &state));
        assert!(!self.world.contains_resource::<PressedLink>());
        (answer, logs)
    }

    fn release(&mut self, at: (i32, i32)) -> LinkRelease {
        self.release_on(self.window, at).0
    }

    fn pressed_link(&self) -> Option<(SpanKind, &str)> {
        self.world.get_resource::<PressedLink>().map(|p| {
            assert_eq!(
                (p.seat, &p.place),
                (GhostSeatId::FIRST, &PlaceKey::balloon(&ActorKey::from("0")))
            );
            (p.kind, p.id.as_str())
        })
    }

    fn selected(&self) -> Option<(SpanKind, String)> {
        self.selections.try_recv().ok().map(|s| (s.kind, s.id))
    }

    fn choice_is_live(&self) -> bool {
        self.runtime.borrow().choice_active(&ActorKey::from("0"))
    }
}

fn same(candidate: &str) -> LinkRelease {
    LinkRelease::Same {
        seat: GhostSeatId::FIRST,
        scope: 0,
        candidates: vec![candidate.to_owned()],
    }
}

fn has(logs: &[String], event: &str) -> bool {
    logs.iter().any(|l| l.contains(event))
}

/// 中断の持ち物が無いと、中断の入口は呼ばれるたびに `balloon_break_no_wiring` を残す。
#[test]
fn a_right_press_on_a_link_is_recorded_without_selecting_or_breaking() {
    let mut rig = rig();
    for (kind, id) in [(SpanKind::Choice, "OnYes"), (SpanKind::Anchor, "x")] {
        let (taken, logs) = rig.press(right(rig.point_of(kind)));
        assert!(taken, "{kind:?}");
        assert_eq!(rig.pressed_link(), Some((kind, id)));
        assert_eq!(rig.selected(), None, "{kind:?}");
        assert!(rig.choice_is_live(), "{kind:?}: 選択肢を済みにしない");
        assert!(!has(&logs, "balloon_break_no_wiring"), "{kind:?}: {logs:?}");
    }
    let (_, logs) = rig.press(left(OFF_LINK));
    assert!(has(&logs, "balloon_break_no_wiring"), "対照: {logs:?}");
}

#[test]
fn a_right_click_works_both_while_talking_and_after() {
    let mut rig = rig();
    let (flag_tx, flag_rx) = mpsc::channel();
    let (lifecycle_tx, lifecycle_rx) = mpsc::channel();
    let (kanade_tx, kanade_rx) = mpsc::channel();
    rig.world.put_first_seat_map(UserBreakWiring::new(
        flag_rx,
        lifecycle_tx,
        kanade_tx,
        zero_clock(),
    ));
    let point = rig.point_of(SpanKind::Choice);
    for signal in [NoUserBreakSignal::TalkStarted, NoUserBreakSignal::TalkEnded] {
        rig.world.remove_resource::<PressedLink>();
        flag_tx.send(signal).unwrap();
        drain_no_user_break_signals(&mut rig.world);
        assert!(rig.press(right(point)).0);
        assert_eq!(rig.pressed_link(), Some((SpanKind::Choice, "OnYes")));
        assert_eq!(rig.release(point), same("はい"));
    }
    assert!(lifecycle_rx.try_recv().is_err(), "中断を知らせない");
    assert!(kanade_rx.try_recv().is_err(), "中断を求めない");
}

#[test]
fn a_right_press_off_the_links_only_forgets_the_last_one() {
    let mut rig = rig();
    assert!(rig.press(right(rig.point_of(SpanKind::Choice))).0);
    let (taken, logs) = rig.press(right(OFF_LINK));
    assert!(!taken);
    assert_eq!(rig.pressed_link(), None);
    assert_eq!(rig.selected(), None);
    assert!(
        !has(&logs, "choice_click_rejected") && !has(&logs, "balloon_break_no_wiring"),
        "左の処理へ流れない: {logs:?}"
    );
}

#[test]
fn a_closed_gate_discards_the_press_and_an_open_one_lets_it_through() {
    let _lock = tick_waker::testing::lock();
    let mut rig = rig();
    let choice = rig.point_of(SpanKind::Choice);
    let off_link = PointerState {
        double_click: DoubleClick::Left,
        ..left(OFF_LINK)
    };
    assert!(rig.press(right(choice)).0);

    let guard = hold::engage();
    assert!(rig.press(left(choice)).0);
    assert_eq!(rig.selected(), None);
    assert!(rig.choice_is_live());
    let (taken, logs) = rig.press(off_link.clone());
    assert!(taken);
    assert!(!has(&logs, "balloon_break_no_wiring"), "{logs:?}");
    assert!(rig.pressed_link().is_some(), "左の押下は控えに触れない");
    assert!(rig.press(right(choice)).0);
    assert_eq!(rig.pressed_link(), None, "前の控えは消え、新しく控えない");
    drop(guard);

    let (_, logs) = rig.press(off_link);
    assert!(has(&logs, "balloon_break_no_wiring"), "{logs:?}");
    assert!(rig.press(left(choice)).0);
    assert_eq!(rig.selected(), Some((SpanKind::Choice, "OnYes".to_owned())));
}

/// 離しがバルーンの外へ行っても、次の押下が飲む印を引き直す。
#[test]
fn a_discarded_press_marks_only_its_own_release() {
    let _lock = tick_waker::testing::lock();
    let mut rig = rig();
    let released = PointerState {
        released: ButtonReleased {
            left: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let guard = hold::engage();
    rig.press(left(OFF_LINK));
    drop(guard);
    assert!(hold::take_swallowed_release(&released));
    assert!(!hold::take_swallowed_release(&released));

    let guard = hold::engage();
    rig.press(left(OFF_LINK));
    drop(guard);
    rig.press(left(OFF_LINK));
    assert!(!hold::take_swallowed_release(&released));
}

#[test]
fn left_presses_work_as_before_when_no_menu_was_opened() {
    let mut rig = rig();
    for (kind, id) in [(SpanKind::Anchor, "x"), (SpanKind::Choice, "OnYes")] {
        assert!(rig.press(left(rig.point_of(kind))).0, "{kind:?}");
        assert_eq!(rig.selected(), Some((kind, id.to_owned())));
    }
    assert!(!rig.choice_is_live(), "選んだ選択肢は済む");
    let (taken, logs) = rig.press(left(OFF_LINK));
    assert!(!taken);
    assert_eq!(rig.selected(), None);
    assert!(
        has(&logs, "choice_click_rejected") && has(&logs, "balloon_break_no_wiring"),
        "{logs:?}"
    );
    assert_eq!(rig.pressed_link(), None);
}

#[test]
fn pressing_both_buttons_at_once_records_and_selects() {
    let mut rig = rig();
    let both = PointerState {
        right_down: true,
        ..left(rig.point_of(SpanKind::Choice))
    };
    assert!(rig.press(both).0);
    assert_eq!(rig.pressed_link(), Some((SpanKind::Choice, "OnYes")));
    assert_eq!(rig.selected(), Some((SpanKind::Choice, "OnYes".to_owned())));
}

#[test]
fn a_right_press_without_the_text_layer_logs_an_error_and_records_nothing() {
    let mut rig = rig();
    let point = rig.point_of(SpanKind::Choice);
    let runtime = Rc::clone(&rig.runtime);
    let held = runtime.borrow_mut();
    let (taken, logs) = rig.press(right(point));
    drop(held);
    assert!(!taken);
    assert_eq!(rig.pressed_link(), None);
    let errors = logs.iter().filter(|l| l.contains("level=ERROR")).count();
    assert_eq!(errors, 1, "{logs:?}");
    assert!(has(&logs, "balloon_runtime_borrow_failed"), "{logs:?}");
    assert!(has(&logs, "scope=0"), "{logs:?}");
}

#[test]
fn a_right_click_works_before_the_choice_wait_begins() {
    let mut rig = rig_before_the_choice_wait();
    let point = rig.point_of(SpanKind::Choice);
    assert!(rig.press(right(point)).0);
    assert_eq!(rig.release(point), same("はい"));
    assert_eq!(rig.selected(), None);
    assert!(rig.choice_is_live());
}

#[test]
fn releasing_on_the_pressed_link_answers_its_candidates_once() {
    let mut rig = rig();
    for (kind, label) in [(SpanKind::Choice, "はい"), (SpanKind::Anchor, "あい")] {
        let point = rig.point_of(kind);
        assert!(rig.press(right(point)).0);
        assert_eq!(rig.release(point), same(label));
        assert_eq!(rig.release(point), LinkRelease::NoLink);
    }
}

#[test]
fn releasing_off_the_pressed_link_is_left() {
    let mut rig = rig();
    let (choice, anchor) = (
        rig.point_of(SpanKind::Choice),
        rig.point_of(SpanKind::Anchor),
    );
    for (what, at) in [("リンクの外", OFF_LINK), ("別のリンク", anchor)] {
        assert!(rig.press(right(choice)).0);
        assert_eq!(rig.release(at), LinkRelease::Left, "{what}");
    }

    let character = rig.world.spawn(first_seat_char(0)).id();
    let next_scope = rig
        .world
        .spawn((
            BalloonWindowMarker { scope: 1 },
            GhostWindowMarker {
                seat: GhostSeatId::FIRST,
            },
        ))
        .id();
    let seatless = rig.world.spawn(BalloonWindowMarker { scope: 0 }).id();
    for (what, window) in [
        ("キャラクターの窓", character),
        ("別のスコープのバルーン", next_scope),
        ("席の引けない窓", seatless),
    ] {
        assert!(rig.press(right(choice)).0);
        let (answer, _) = rig.release_on(window, choice);
        assert_eq!(answer, LinkRelease::Left, "{what}");
    }
}

#[test]
fn a_release_without_the_text_layer_is_left_and_logs_an_error() {
    let mut rig = rig();
    let point = rig.point_of(SpanKind::Choice);
    assert!(rig.press(right(point)).0);
    let runtime = Rc::clone(&rig.runtime);
    let held = runtime.borrow_mut();
    let (answer, logs) = rig.release_on(rig.window, point);
    drop(held);
    assert_eq!(answer, LinkRelease::Left);
    let errors: Vec<_> = logs.iter().filter(|l| l.contains("level=ERROR")).collect();
    assert_eq!(errors.len(), 1, "{logs:?}");
    assert!(
        errors[0].contains("balloon_runtime_borrow_failed") && errors[0].contains("scope=0"),
        "{logs:?}"
    );
}
