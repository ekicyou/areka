//! 対象をまたぐ動きと、ツールチップが出ている間の操作の檻。
//!
//! 当たり判定・箱のリンク・普通のバルーンのリンクを 1 つの World に並べて渡り歩く。押下・強調・自動で
//! 閉じる決まりは、ツールチップの土台の在る World と無い World で同じ操作をして比べる。

use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::PresentCommand;
use areka_emo_text::actor::{ResolvedBalloonText, TextSlotBinding};
use areka_runtime::balloon_visibility::configured_timeout;
use areka_runtime::balloon_visibility::phase::run_balloon_visibility_phase;
use areka_runtime::shell_box_hover::ShellBoxHover;
use areka_runtime::talk_lifecycle::TalkLifecycleSignal;
use areka_runtime::target_map::balloon_target;
use areka_talk::TalkId;
use dola::cue::TalkCue;
use dola::time::testing::ms as span;
use wintf::ecs::pointer::{ButtonReleased, Phase, PointerLeave};
use wintf::ecs::{FrameTime, Visual};

use super::super::super::super::super::tooltip_turn::state_tests::sequence;
use super::*;
use crate::balloon::test_support::{insert_wiring, plain_model};
use crate::balloon::{
    BalloonWiring, clear_balloon_hover_on_leave, on_balloon_pointer_moved,
    on_balloon_pointer_pressed,
};
use crate::link_press::{LinkRelease, take_link_release};
use crate::shell_box_handler::clear_box_hover_on_leave;
use crate::shell_box_handler::margin_tests::shell_assets;
use crate::{on_char_pointer_moved, on_char_pointer_pressed};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Region,
    BoxLink,
    Choice,
    Anchor,
}

const SPOTS: [Spot; 4] = [Spot::Region, Spot::BoxLink, Spot::Choice, Spot::Anchor];

/// 当たり判定と箱の選択肢の在るシェルの窓の横に、選択肢とアンカーを出しているスコープ 1 のバルーンを置く。
struct Crossing {
    b: Body,
    balloon: Entity,
    choice: (i32, i32),
    anchor: (i32, i32),
    ms: u64,
}

impl Crossing {
    fn new() -> Crossing {
        let mut b = Body::new();
        let actor = ActorKey::from("1");
        let world = b.s.world();
        let marker = GhostWindowMarker {
            seat: GhostSeatId::FIRST,
        };
        let balloon = (BalloonWindowMarker { scope: 1 }, marker, Window::default());
        let balloon = world.spawn(balloon).id();
        let slot = world.spawn((Visual::default(), ChildOf(balloon))).id();
        world.flush();
        let image = (120, 60);
        {
            let mut runtime = b.s.runtime().borrow_mut();
            runtime.register_actor(
                actor.clone(),
                TextSlotBinding::new(slot, balloon, 1.0, image, image),
                ResolvedBalloonText::resolve(&plain_model((0, 0)), image),
            );
            for command in both_links() {
                let at = TimePoint::ZERO;
                let cue = TalkCue::scheduled(at, span(0), actor.clone(), command, span(0));
                runtime.apply_cue(&cue);
            }
        }
        b.s.present();
        let rows = b.s.runtime().borrow().choice_hit_rows(&actor).to_vec();
        let on = |kind| row_center(rows.iter().find(|r| r.kind == kind).expect("当たりの行"));
        Crossing {
            balloon,
            choice: on(SpanKind::Choice),
            anchor: on(SpanKind::Anchor),
            b,
            ms: 0,
        }
    }

    /// カーソルの持ち主と、その中の点。
    fn place(&self, spot: Spot) -> (Entity, (i32, i32)) {
        match spot {
            Spot::Region => (self.b.picture, self.b.off),
            Spot::BoxLink => (self.b.picture, self.b.on),
            Spot::Choice => (self.balloon, self.choice),
            Spot::Anchor => (self.balloon, self.anchor),
        }
    }

    fn tick(&mut self, after: u64) {
        self.ms += after;
        self.b.at(self.ms);
    }

    /// `spot` へ入って止まり、答えの説明を出す。`on_entry` は入った刻みの後に呼ぶ。
    fn show(&mut self, spot: Spot, on_entry: impl FnOnce()) {
        let (owner, (x, y)) = self.place(spot);
        for x in [x, x + 1] {
            self.b.s.point_in(owner, (x, y));
            self.tick(10);
        }
        on_entry();
        self.tick(399);
        assert_eq!(self.b.replies.len(), 0, "{spot:?}");
        self.tick(1);
        let [reply] = &mut std::mem::take(&mut self.b.replies)[..] else {
            panic!("{spot:?}: 止まりの問い合わせは 1 つ");
        };
        let (gone, _) = areka_actor::reply_channel();
        let reply = std::mem::replace(reply, gone);
        reply.send(answered("説明")).unwrap();
        self.tick(10);
        set_progress(TooltipProgress::Shown);
        self.tick(10);
    }
}

/// 前の窓の `PointerState` が残っていても、次が出る前に前の物が消える。
#[test]
fn crossing_between_any_two_targets_hides_the_first_before_showing_the_second() {
    let mut c = Crossing::new();
    let mut expected = Vec::new();
    let mut id = 0;
    for from in SPOTS {
        for to in SPOTS.into_iter().filter(|to| *to != from) {
            let (left, entered) = (c.place(from).0, c.place(to).0);
            for lingers in [false, true] {
                if lingers && left == entered {
                    continue;
                }
                let what = format!("{from:?} → {to:?} 残る={lingers}");
                c.show(from, || {});
                expected.push((true, id + 1));
                assert_eq!(sequence(), expected, "{what}");

                if !lingers && left != entered {
                    c.b.s.leave(left);
                }
                let hidden = (false, id + 1);
                c.show(to, || {
                    let now: Vec<_> = expected.iter().copied().chain([hidden]).collect();
                    let now = if lingers { &expected } else { &now };
                    assert_eq!(&sequence(), now, "{what}: 移った刻み");
                });
                expected.extend([hidden, (true, id + 2)]);
                assert_eq!(sequence(), expected, "{what}");

                c.b.s.leave(left);
                c.b.s.leave(entered);
                c.tick(10);
                expected.push((false, id + 2));
                assert_eq!(sequence(), expected, "{what}: 出た後");
                id += 2;
            }
        }
    }
}

/// もう片方の窓の滞在が使い切りかどうかも、窓を見る順も、番の続きと終わりに響かない。
#[test]
fn a_second_window_with_a_cursor_neither_ends_nor_keeps_the_turn() {
    for turn_on_balloon in [true, false] {
        for turn_first in [true, false] {
            for other_spent in [true, false] {
                let what = format!(
                    "番=バルーン:{turn_on_balloon} 番が先:{turn_first} 使い切り:{other_spent}"
                );
                let mut c = Crossing::new();
                // 窓そのものを指すと、当たり判定は無い。
                let shell = c.b.s.window();
                let shell = (shell, c.b.on, c.b.off);
                let balloon = (c.balloon, c.choice, (118, 58));
                let (turn, other) = if turn_on_balloon {
                    (balloon, shell)
                } else {
                    (shell, balloon)
                };
                // `PointerState` を先に得た窓が、先に見られる。
                let order = if turn_first {
                    [turn, other]
                } else {
                    [other, turn]
                };
                for (window, _, off) in order {
                    c.b.s.point_in(window, off);
                    c.tick(10);
                }
                let seen = link_hover_look(&mut c);
                assert_eq!(seen, order.map(|(window, ..)| window), "前提: {what}");

                if other_spent {
                    c.b.s.point_in(other.0, other.1);
                    let world = c.b.s.world();
                    world.get_mut::<PointerState>(other.0).unwrap().left_down = true;
                    c.tick(10);
                    c.b.s.point_in(other.0, other.1);
                }
                c.b.s.point_in(turn.0, turn.1);
                c.tick(10);
                c.tick(400);
                let reply = c.b.replies.pop().expect("問い合わせ");
                reply.send(answered("説明")).unwrap();
                c.tick(10);
                set_progress(TooltipProgress::Shown);
                for _ in 0..3 {
                    c.tick(1_000);
                }
                assert_eq!(sequence(), [(true, 1)], "{what}: 続く");

                c.b.s.point_in(turn.0, turn.2);
                c.tick(10);
                assert_eq!(sequence(), [(true, 1), (false, 1)], "{what}: 終わる");
            }
        }
    }
}

fn link_hover_look(c: &mut Crossing) -> Vec<Entity> {
    let sights = look(c.b.s.world());
    sights.into_iter().map(|sight| sight.window).collect()
}

/// 選択肢の上に止まって 800 ミリ秒の所。`tooltip` が偽なら土台が無い。
fn rested(place: Where, tooltip: bool) -> Scene {
    if tooltip {
        return Scene::shown(place);
    }
    let mut s = Scene::with_tooltip(
        place,
        one_link(SpanKind::Choice, "x", &["https://a.example/"]),
    );
    s.world().remove_resource::<TooltipAvailability>();
    let on = s.on(SpanKind::Choice);
    assert_eq!(s.rest(on, 0).len(), 1);
    s.quiet(800);
    assert_eq!(shows(), []);
    s
}

/// 本番の順（見張り、受け手）で押下 1 回を配る。返り値は受け手の返り値。
fn press(s: &mut Scene, ms: u64, button: fn(&mut PointerState)) -> bool {
    let window = s.window();
    button(&mut s.world().get_mut::<PointerState>(window).unwrap());
    s.mouse().buttons_held = || true;
    s.quiet(ms);
    let state = s.world().get::<PointerState>(window).unwrap().clone();
    let balloon = matches!(s.shown, Windowed::Balloon { .. });
    let (world, event) = (s.world(), Phase::Bubble(state));
    if balloon {
        on_balloon_pointer_pressed(world, window, window, &event)
    } else {
        on_char_pointer_pressed(world, window, window, &event)
    }
}

#[test]
fn the_first_left_press_selects_the_link_with_and_without_a_tooltip() {
    for place in PLACES {
        for tooltip in [true, false] {
            let what = format!("{place:?} ツールチップ={tooltip}");
            let mut s = rested(place, tooltip);
            let selections = insert_wiring(s.world());
            assert!(press(&mut s, 900, |p| p.left_down = true), "{what}");
            let selected: Vec<_> = selections.try_iter().map(|s| (s.kind, s.id)).collect();
            assert_eq!(selected, [(SpanKind::Choice, "x".to_owned())], "{what}");
            assert_eq!(hides().len(), usize::from(tooltip), "{what}");
        }
    }
}

/// メニューは、離しの結論が同じリンクのときに開く。
#[test]
fn the_first_right_click_offers_the_copies_with_and_without_a_tooltip() {
    for place in PLACES {
        for tooltip in [true, false] {
            let what = format!("{place:?} ツールチップ={tooltip}");
            let mut s = rested(place, tooltip);
            let selections = insert_wiring(s.world());
            assert!(press(&mut s, 900, |p| p.right_down = true), "{what}");
            assert_eq!(hides().len(), usize::from(tooltip), "{what}");
            let window = s.window();
            let state = PointerState {
                released: ButtonReleased {
                    right: true,
                    ..Default::default()
                },
                ..s.world().get::<PointerState>(window).unwrap().clone()
            };
            let expected = LinkRelease::Same {
                seat: GhostSeatId::FIRST,
                scope: 0,
                candidates: vec!["https://a.example/".to_owned()],
            };
            let released = take_link_release(s.world(), window, &state);
            assert_eq!(released, expected, "{what}");
            assert_eq!(selections.try_iter().count(), 0, "{what}");
        }
    }
}

/// 可視性の相を回せるようにした [`Scene`]（スコープ 0 のバルーンは、絵を出して見えている）。
struct Closing {
    s: Scene,
    place: Where,
    balloon: Entity,
    start: TimePoint,
    trace: Vec<Frame>,
}

/// 1 フレームの終わりの様子。
#[derive(Debug, PartialEq)]
struct Frame {
    highlight: Option<usize>,
    /// 強調を文字の層へ入れた回数。
    injected: usize,
    visible: Option<bool>,
    /// 自動で閉じる判断が持ち越す状態の全部（閉じる期限を含む）。
    closing: String,
}

impl Closing {
    fn new(place: Where, tooltip: bool) -> Closing {
        let commands = one_link(SpanKind::Choice, "x", &[]);
        let mut s = Scene::with_tooltip(place, commands);
        if !tooltip {
            s.world().remove_resource::<TooltipAvailability>();
        }
        drop(insert_wiring(s.world()));
        let start = at_ms(100_000);
        let (talk, lifecycle) = mpsc::channel();
        for signal in [
            TalkLifecycleSignal::TalkStarted {
                talk_id: Some(TalkId(1)),
                at: start,
            },
            TalkLifecycleSignal::DisplayEndAt {
                at: start,
                end: start,
            },
            TalkLifecycleSignal::TalkEnded { at: start },
        ] {
            talk.send(signal).unwrap();
        }
        let mut wiring = headless_runtime_wiring(Rc::clone(s.runtime()));
        wiring.lifecycle_rx = lifecycle;
        wiring.balloon_models.insert(0, plain_model((0, 0)));
        let (emo_world, atlas) = shell_assets();
        let target = balloon_target(0);
        let scene_window = s.window();
        let world = s.world();
        let balloon = match place {
            Where::Balloon => scene_window,
            Where::ShellBox => {
                let marker = GhostWindowMarker {
                    seat: GhostSeatId::FIRST,
                };
                let balloon = (BalloonWindowMarker { scope: 0 }, marker, Window::default());
                world.spawn(balloon).id()
            }
        };
        wiring
            .presenter
            .attach_target(target, balloon, emo_world, atlas, 96);
        world.put_first_seat_map(wiring);
        let mut closing = Closing {
            s,
            place,
            balloon,
            start,
            trace: Vec::new(),
        };
        closing.show_balloon();
        closing
    }

    fn show_balloon(&mut self) {
        let show = PresentCommand::ShowSurface {
            target: balloon_target(0),
            surface_id: 1000,
            binds: BindSet::default(),
            pattern: PatternState::default(),
            reply: None,
        };
        self.order(show, true);
    }

    /// 台本の `\b[-1]` と自動で閉じる相が出す、普通の隠し方。
    fn hide_balloon(&mut self) {
        let hide = PresentCommand::Hide {
            target: balloon_target(0),
            reply: None,
        };
        self.order(hide, false);
    }

    fn order(&mut self, command: PresentCommand, visible: bool) {
        let world = self.s.world();
        let mut wiring = world.take_first_seat_map::<RuntimeWiring>().unwrap();
        wiring.presenter.apply(world, command);
        let now = wiring.presenter.target_visible(balloon_target(0));
        assert_eq!(now, Some(visible), "前提");
        world.put_first_seat_map(wiring);
    }

    /// 本番の順（見張り、受け手、離脱の後始末、可視性の相）で 1 フレーム回す。`to` は動いた先。
    fn frame(&mut self, ms: u64, now: TimeSpan, to: Option<(i32, i32)>) -> Vec<KanadeMsg> {
        let window = self.s.window();
        if let Some(at) = to {
            self.s.point(at);
        }
        let now = self.start + now;
        let mut heard = Vec::new();
        let ((), logs) = capture(|| {
            heard = self.s.heard(ms);
            let world = self.s.world();
            if to.is_some() {
                let event = Phase::Bubble(world.get::<PointerState>(window).unwrap().clone());
                match self.place {
                    Where::Balloon => on_balloon_pointer_moved(world, window, window, &event),
                    Where::ShellBox => on_char_pointer_moved(world, window, window, &event),
                };
            }
            clear_balloon_hover_on_leave(world);
            clear_box_hover_on_leave(world);
            world.insert_resource(FrameTime(now));
            let mut wiring = world.take_first_seat_map::<RuntimeWiring>().unwrap();
            run_balloon_visibility_phase(&mut wiring, GhostSeatId::FIRST, world);
            world.put_first_seat_map(wiring);
        });
        let world = self.s.world();
        let wiring = world.first_seat_map::<RuntimeWiring>().unwrap();
        let highlight = match self.place {
            Where::Balloon => world.first_seat_map::<BalloonWiring>().unwrap().hover(0),
            Where::ShellBox => world.first_seat_map::<ShellBoxHover>().unwrap().injected(0),
        };
        self.trace.push(Frame {
            highlight,
            injected: events_named(&logs, "choice_hover_inject").len(),
            visible: wiring.presenter.target_visible(balloon_target(0)),
            closing: format!("{:?}", wiring.balloon_visibility),
        });
        heard
    }

    /// リンクの上で出し、期限を過ぎ、メニューで消し、窓を出て、自動で閉じるまで。
    fn run(mut self) -> (Vec<Frame>, usize) {
        let wait = configured_timeout();
        let (on, off) = (self.s.on(SpanKind::Choice), self.s.off());
        self.frame(0, span(0), Some(off));
        self.frame(10, span(10), Some(on));
        for msg in self.frame(410, span(410), None) {
            if let KanadeMsg::ReferencedResourceQuery(query) = msg {
                query.reply.send(answered("説明")).unwrap();
            }
        }
        self.frame(500, span(500), None);
        let shown = shows().len();
        if shown > 0 {
            set_progress(TooltipProgress::Shown);
        }
        self.frame(600, span(600), None);
        self.frame(700, wait + span(700), None);
        assert_eq!(hides(), []);
        let menu = hold::engage();
        self.frame(800, wait + span(800), None);
        drop(menu);
        assert_eq!(hides().len(), shown, "ツールチップだけがメニューで消える");
        self.frame(900, wait + span(900), None);

        let window = self.s.window();
        self.s.leave(window);
        self.s.world().entity_mut(window).insert(PointerLeave);
        let left = wait + span(1_000);
        self.frame(1_000, left, None);
        self.s.world().entity_mut(window).remove::<PointerLeave>();
        self.frame(1_100, wait + wait + span(999), None);
        self.frame(1_200, left + wait, None);
        (self.trace, shown)
    }
}

/// 滞在の間は期限を過ぎても閉じず、窓を出た時刻から数え直して閉じる。
#[test]
fn a_tooltip_changes_neither_the_highlight_nor_when_the_balloon_closes() {
    for place in PLACES {
        let (with, shown) = Closing::new(place, true).run();
        assert_eq!(shown, 1, "{place:?}");
        let (without, shown) = Closing::new(place, false).run();
        assert_eq!(shown, 0, "{place:?}");
        assert_eq!(with, without, "{place:?}");

        let highlight: Vec<_> = with.iter().map(|f| f.highlight).collect();
        let on = Some(0);
        let expected = [None, on, on, on, on, on, on, on, None, None, None];
        assert_eq!(highlight, expected, "{place:?}");
        let visible: Vec<_> = with.iter().map(|f| f.visible).collect();
        let mut expected = [Some(true); 11];
        expected[10] = Some(false);
        assert_eq!(visible, expected, "{place:?}");
    }
}

/// 普通に隠れたバルーンには窓を隠す印が付かず、当たりの行と `PointerState` も残る。
#[test]
fn a_hidden_balloon_gives_no_opportunity_and_counts_again_from_its_return() {
    let mut c = Closing::new(Where::Balloon, true);
    let on = c.s.on(SpanKind::Choice);
    c.s.enter(on, 0);
    c.s.quiet(200);
    c.hide_balloon();
    for ms in [300, 400, 5_000] {
        c.s.quiet(ms);
    }
    assert_eq!(c.s.on(SpanKind::Choice), on, "前提: 当たりの行が残る");
    c.show_balloon();
    c.s.quiet(6_000);
    c.s.quiet(6_399);
    assert_eq!(c.s.heard(6_400).len(), 2, "イベントと問い合わせ");
}

#[test]
fn hiding_the_balloon_ends_the_query_and_the_shown_tooltip() {
    for shown in [false, true] {
        let mut c = Closing::new(Where::Balloon, true);
        let on = c.s.on(SpanKind::Choice);
        let mut reply = Some(c.s.ask(on, 0).2);
        if shown {
            reply.take().unwrap().send(answered("説明")).unwrap();
            c.s.quiet(500);
            set_progress(TooltipProgress::Shown);
            c.s.quiet(600);
            assert_eq!(sequence(), [(true, 1)], "前提");
        }
        c.hide_balloon();
        let log = logged(|| c.s.quiet(700));
        let expected = if shown {
            "DEBUG link_tooltip_hidden choice/x - - [Hidden]"
        } else {
            "DEBUG link_tooltip_opportunity choice/x none false [ended_before_shown]"
        };
        assert_eq!(log, [expected], "出た後={shown}");

        if let Some(reply) = reply {
            // 番と一緒に受け口が消えていれば、送れない。
            let _ = reply.send(answered("説明"));
        }
        c.show_balloon();
        for ms in [800, 1_200, 5_000] {
            c.s.quiet(ms);
        }
        let expected: &[_] = if shown { &[(true, 1), (false, 1)] } else { &[] };
        assert_eq!(
            sequence(),
            expected,
            "出た後={shown}: 使った滞在では出直さない"
        );
    }
}

#[test]
fn moving_in_from_a_hidden_balloon_waits_for_a_move() {
    for hidden in [false, true] {
        let mut c = Closing::new(Where::ShellBox, false);
        let (on, balloon) = (c.s.on(SpanKind::Choice), c.balloon);
        c.s.point_in(balloon, (on.0 + 40, on.1));
        c.s.quiet(0);
        c.s.leave(balloon);
        c.s.point(on);
        if hidden {
            c.hide_balloon();
            c.s.silent_until_nudged(on, 10, "隠れたバルーンから");
        } else {
            c.s.quiet(10);
            c.s.quiet(409);
            assert_eq!(c.s.heard(410).len(), 1);
        }
    }
}
