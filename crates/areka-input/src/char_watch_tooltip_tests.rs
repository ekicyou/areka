//! 見張りにつないだツールチップの番の檻。
//!
//! 出入りの檻の偽の窓と注入の時計（止まったと見なす時間は 400 ミリ秒）で系を回し、
//! 番の檻の代役が受けた出し消しと、kanade の受け口に届いた順を見る。

use super::super::{MouseWiring, on_char_pointer_moved};
use super::char_watch;
use super::tests::{Rig, rig, set_surface};
use super::tooltip_turn::state_tests::{hides, install_fake, logged, set_progress, shows};
use crate::balloon::test_support::{empty_runtime, headless_runtime_wiring, zero_clock};
use crate::shell_box_handler::margin_tests::shell_assets;
use crate::user_break::{UserBreakWiring, drain_no_user_break_signals};
use areka_actor::ReplySender;
use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::PresentCommand;
use areka_interface::tooltip::{TooltipId, TooltipProgress};
use areka_kanade::resources::ResourceOutcome;
use areka_kanade::{HoverEdge, KanadeMsg, MouseEventKind};
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::spawn::CharWindowMarker;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::frame::test_support::gpu_on;
use areka_runtime::hold::{self, HoldGuard};
use areka_runtime::target_map::shell_target;
use areka_runtime::user_break_cue::NoUserBreakSignal;
use bevy_ecs::prelude::*;
use std::cell::Cell;
use std::sync::mpsc;
use wintf::ecs::pointer::{Phase, PointerState};
use wintf::ecs::{Point, SizeI, Window, WindowHidden, WindowPos};

thread_local! {
    static HELD: Cell<bool> = const { Cell::new(false) };
    static HELD_READS: Cell<u32> = const { Cell::new(0) };
}

fn held() -> bool {
    HELD_READS.with(|c| c.set(c.get() + 1));
    HELD.with(Cell::get)
}

fn place(world: &mut World, window: Entity, (x, y): (i32, i32), size: i32) {
    world.entity_mut(window).insert(WindowPos {
        position: Some(Point { x, y }),
        size: Some(SizeI {
            width: size,
            height: size,
        }),
        ..Default::default()
    });
}

struct Stay {
    rig: Rig,
    window: Entity,
    child: Entity,
    /// 答えていない問い合わせ（落とすと「送り口が落ちた」になるので持ち続ける）。
    replies: Vec<ReplySender<Option<ResourceOutcome>>>,
    menu: Option<HoldGuard>,
}

/// 代役を据えた World の、スコープ 1 の窓（カーソルはまだ居ない）。
fn stay() -> Stay {
    HELD.with(|c| c.set(false));
    let mut rig = rig();
    install_fake(&mut rig.world);
    rig.world
        .first_seat_map_mut::<MouseWiring>()
        .unwrap()
        .buttons_held = held;
    let (window, child) = rig.window(1);
    place(&mut rig.world, window, (1_000, -300), 200);
    Stay {
        rig,
        window,
        child,
        replies: Vec::new(),
        menu: None,
    }
}

/// 定義の文字を `Head` の上で出した所（時計は 400）。
fn shown() -> Stay {
    let mut s = stay();
    s.define("Head", "頭");
    s.rest_at(10, 5);
    set_progress(TooltipProgress::Shown);
    s.at(400);
    assert_eq!(shows().len(), 1);
    assert_eq!(hides(), []);
    s
}

impl Stay {
    fn define(&mut self, name: &str, text: &str) {
        let world = &mut self.rig.world;
        if world.first_seat_map::<RuntimeWiring>().is_none() {
            world.put_first_seat_map(headless_runtime_wiring(empty_runtime()));
        }
        let wiring = world.first_seat_map::<RuntimeWiring>().unwrap();
        wiring.shell_tooltips().set_by_name(1, name, text).unwrap();
    }

    fn point(&mut self, x: i32, y: i32) {
        self.rig.point(self.child, x, y);
    }

    fn pointer(&mut self) -> Mut<'_, PointerState> {
        self.rig.world.get_mut(self.child).unwrap()
    }

    /// 時計を `ms` に合わせて 1 刻み回し、届いた知らせのうち止まり・移動・問い合わせを順に返す。
    fn at(&mut self, ms: u64) -> Vec<String> {
        self.rig.clock.set(ms);
        char_watch(&mut self.rig.world);
        self.received()
    }

    fn received(&mut self) -> Vec<String> {
        let replies = &mut self.replies;
        self.rig
            .rx
            .try_iter()
            .filter_map(|msg| match msg {
                KanadeMsg::Mouse(m) => {
                    let name = match m.kind {
                        MouseEventKind::Hover(HoverEdge::Rest) => "hover",
                        MouseEventKind::Move => "move",
                        _ => return None,
                    };
                    let region = m.region.unwrap_or_default();
                    Some(format!("{name} {},{},0,{},{region},0", m.x, m.y, m.scope))
                }
                KanadeMsg::ReferencedResourceQuery(q) => {
                    replies.push(q.reply);
                    Some(format!("tooltip {}", q.references.join(",")))
                }
                _ => panic!("マウスと問い合わせ以外の知らせが届いた"),
            })
            .collect()
    }

    /// 時計 0 で入り、期限の手前（399）まで何も起きないことを確かめ、期限の刻み（400）で届いた知らせを返す。
    fn rest_at(&mut self, x: i32, y: i32) -> Vec<String> {
        self.point(x, y);
        for ms in [0, 399] {
            assert_eq!(self.at(ms), [""; 0], "{ms}");
            assert_eq!(shows(), [], "{ms}");
        }
        self.at(400)
    }

    /// 今の所に止まったまま長く待っても、止まりも問い合わせも出し消しも無い。
    fn assert_nothing_happens_until(&mut self, ms: [u64; 3]) {
        for ms in ms {
            assert_eq!(self.at(ms), [""; 0], "{ms}");
            assert_eq!(shows(), [], "{ms}");
        }
    }

    /// 1 刻みで `cause` を理由に 1 回だけ消え、続く刻みでは何も起きない。
    fn assert_hidden_once_as(&mut self, ms: u64, cause: &str) {
        let log = logged(|| {
            self.at(ms);
            self.at(ms + 1);
        });
        assert_eq!(log, [format!("DEBUG hidden {cause}")]);
        assert_eq!(hides(), [TooltipId(1)], "{cause}");
    }
}

// ── 出す機会 ────────────────────────────────────

#[test]
fn a_defined_text_appears_exactly_at_the_deadline_and_only_once_in_the_stay() {
    let mut s = stay();
    s.define("Head", "頭");
    assert_eq!(s.rest_at(10, 5), ["hover 20,10,0,1,Head,0"]);
    assert_eq!(shows().len(), 1);
    assert_eq!(shows()[0].text, "頭");

    set_progress(TooltipProgress::Closed);
    for ms in [500, 900, 60_000] {
        s.point(10 + (ms / 100 % 7) as i32, 5);
        assert_eq!(s.at(ms), [""; 0], "{ms}");
        assert_eq!(s.at(ms + 400), [""; 0], "{ms}");
    }
    assert_eq!(shows().len(), 1, "消えた後も、同じ滞在では出さない");

    s.rig.away(s.child);
    s.at(70_000);
    s.point(10, 5);
    s.at(70_100);
    assert_eq!(s.at(70_500), ["hover 20,10,0,1,Head,0"]);
    assert_eq!(shows().len(), 2, "入り直すと出す");
}

#[test]
fn the_hover_goes_out_before_the_query_with_the_same_values() {
    let mut s = stay();
    assert_eq!(
        s.rest_at(60, 5),
        ["hover 120,10,0,1,Face,0", "tooltip 120,10,0,1,Face,0"]
    );
    assert_eq!(s.at(5_000), [""; 0], "聞くのは 1 回");
}

#[test]
fn an_answer_is_shown_at_the_cursor_of_the_tick_that_reads_it() {
    let mut s = stay();
    s.rest_at(10, 5);
    s.point(12, 7);
    let answer = Some(ResourceOutcome::Value("答え".into()));
    s.replies.remove(0).send(answer).unwrap();
    s.at(450);
    let shows = shows();
    assert_eq!(shows.len(), 1);
    assert_eq!(
        (shows[0].text.as_str(), shows[0].at),
        ("答え", (1_012, -293))
    );
}

#[test]
fn nothing_appears_outside_a_hit_region_or_on_a_transparent_spot() {
    let mut s = stay();
    s.define("Head", "頭");
    s.point(200, 5);
    s.assert_nothing_happens_until([0, 400, 5_000]);
    s.rig.away(s.child);
    s.rig.point(s.window, 10, 5);
    s.assert_nothing_happens_until([5_100, 5_500, 10_000]);
}

#[test]
fn nothing_appears_while_a_button_is_held() {
    for arrived_in_the_window in [true, false] {
        let mut s = stay();
        s.define("Head", "頭");
        s.point(10, 5);
        s.at(0);
        if arrived_in_the_window {
            s.pointer().left_down = true;
        } else {
            HELD.with(|c| c.set(true));
        }
        s.assert_nothing_happens_until([399, 400, 5_000]);
    }
}

#[test]
fn nothing_appears_while_the_menu_is_open_and_the_wait_restarts_when_it_closes() {
    let mut s = stay();
    s.define("Head", "頭");
    s.point(10, 5);
    s.menu = Some(hold::engage());
    s.assert_nothing_happens_until([0, 400, 5_000]);
    s.menu = None;
    s.assert_nothing_happens_until([6_000, 6_100, 6_399]);
    assert_eq!(s.at(6_400), ["hover 20,10,0,1,Head,0"]);
    assert_eq!(shows().len(), 1);
}

#[test]
fn a_hover_that_was_not_sent_gives_no_opportunity() {
    let mut s = stay();
    s.define("Head", "頭");
    s.point(10, 5);
    s.at(0);
    drop(std::mem::replace(&mut s.rig.rx, mpsc::channel().1));
    assert_eq!(logged(|| drop(s.at(400))), [""; 0]);
    assert_eq!(shows(), []);
}

#[test]
fn a_running_talk_changes_nothing() {
    for defined in [true, false] {
        let mut s = stay();
        let (signals, received) = mpsc::channel();
        s.rig.world.put_first_seat_map(UserBreakWiring::new(
            received,
            mpsc::channel().0,
            mpsc::channel().0,
            zero_clock(),
        ));
        signals.send(NoUserBreakSignal::TalkStarted).unwrap();
        drain_no_user_break_signals(&mut s.rig.world);
        let expected: &[&str] = if defined {
            s.define("Head", "頭");
            &["hover 20,10,0,1,Head,0"]
        } else {
            &["hover 20,10,0,1,Head,0", "tooltip 20,10,0,1,Head,0"]
        };
        assert_eq!(s.rest_at(10, 5), expected);
        assert_eq!(shows().len(), usize::from(defined));
    }
}

#[test]
fn a_surface_changed_before_the_opportunity_decides_the_text_by_the_present_name() {
    let mut s = stay();
    s.define("Head", "頭");
    s.define("Swap", "替わった後");
    s.point(10, 5);
    s.at(0);
    set_surface(true, false);
    assert_eq!(s.at(399), [""; 0]);
    assert_eq!(s.at(400), ["hover 20,10,0,1,Swap,0"]);
    assert_eq!(shows()[0].text, "替わった後");
    set_progress(TooltipProgress::Shown);
    s.at(5_000);
    assert_eq!(hides(), [], "動くまでは出したまま");

    s.point(11, 5);
    s.assert_hidden_once_as(5_100, "LeftRegion");
    assert_eq!(s.at(5_500), ["hover 22,10,0,1,Swap,0"], "新しい滞在");
    assert_eq!(shows().len(), 2);
}

// ── 出したまま ──────────────────────────────────

#[test]
fn a_text_set_while_shown_is_used_from_the_next_opportunity() {
    let mut s = shown();
    s.define("Head", "新しい");
    s.at(500);
    s.at(5_000);
    assert_eq!(shows().len(), 1);
    assert_eq!(shows()[0].text, "頭");
    assert_eq!(hides(), []);
    s.rig.away(s.child);
    s.at(6_000);
    s.point(10, 5);
    s.at(6_100);
    s.at(6_500);
    assert_eq!(shows()[1].text, "新しい");
}

#[test]
fn moving_inside_a_new_surface_a_new_window_place_and_time_keep_the_tooltip() {
    let mut s = shown();
    let log = logged(|| {
        s.at(500);
        for x in 11..49 {
            s.point(x, 5);
            s.at(500 + x as u64);
        }
        set_surface(true, false);
        s.at(600);
        set_surface(false, true);
        s.at(700);
        set_surface(false, false);
        for (at, size) in [((300, 200), 300), ((-900, -400), 100)] {
            place(&mut s.rig.world, s.window, at, size);
            s.at(800);
        }
        s.at(24 * 60 * 60 * 1_000);
    });
    assert_eq!(log, [""; 0]);
    assert_eq!(hides(), []);
    assert_eq!(shows().len(), 1);
}

// ── 答えの無い SHIORI ───────────────────────────

#[test]
fn an_unanswered_query_stops_neither_the_ticks_nor_the_moves() {
    let mut s = stay();
    assert_eq!(s.rest_at(10, 5).len(), 2);
    let log = logged(|| {
        for i in 1..=20 {
            let x = 10 + i as i32;
            s.point(x, 5);
            assert_eq!(s.at(400 + i * 100), [""; 0], "{i}");
            let state = s.rig.world.get::<PointerState>(s.child).unwrap().clone();
            on_char_pointer_moved(&mut s.rig.world, s.window, s.window, &Phase::Bubble(state));
            assert_eq!(s.received(), [format!("move {},10,0,1,Head,0", x * 2)]);
        }
    });
    assert_eq!(log, [""; 0], "まだ待っている");
    assert_eq!(shows(), []);

    s.point(60, 5);
    s.at(3_000);
    let late = Some(ResourceOutcome::Value("遅い".into()));
    assert!(s.replies.remove(0).send(late).is_err(), "受け口は捨てた");
    assert_eq!(
        s.at(3_400),
        ["hover 120,10,0,1,Face,0", "tooltip 120,10,0,1,Face,0"],
        "次の滞在はまた聞く"
    );
    assert_eq!(shows(), []);
}

// ── 消すきっかけ ────────────────────────────────

#[test]
fn each_way_out_hides_the_tooltip_in_that_tick() {
    type Leave = fn(&mut Stay);
    let ways: [(&str, Leave); 8] = [
        ("LeftRegion", |s| s.rig.away(s.child)),
        ("LeftRegion", |s| s.point(60, 5)),
        ("LeftRegion", |s| s.point(200, 5)),
        ("Pressed", |s| s.pointer().right_down = true),
        ("Pressed", |_| HELD.with(|c| c.set(true))),
        ("InputClosed", |s| s.menu = Some(hold::engage())),
        ("Hidden", |s| {
            s.rig.world.entity_mut(s.window).insert(WindowHidden);
        }),
        ("Hidden", |s| {
            let mut window = s.rig.world.entity_mut(s.window);
            window.remove::<CharWindowMarker>();
        }),
    ];
    for (cause, leave) in ways {
        let mut s = shown();
        s.at(500);
        leave(&mut s);
        s.assert_hidden_once_as(600, cause);
    }
}

/// 台本の `\s[-1]` は窓に隠れの印を付けず、表示層の絵だけを隠す。
#[test]
fn hiding_only_the_shell_picture_hides_the_tooltip() {
    // World より後に捨てる。
    let _gpu;
    let mut s = shown();
    _gpu = gpu_on(&mut s.rig.world);
    s.rig.world.entity_mut(s.window).insert(Window::default());
    let (emo_world, atlas) = shell_assets();
    let target = shell_target(1);
    let show = PresentCommand::ShowSurface {
        target,
        surface_id: 1000,
        binds: BindSet::default(),
        pattern: PatternState::default(),
        reply: None,
    };
    let hide = PresentCommand::Hide {
        target,
        reply: None,
    };
    let world = &mut s.rig.world;
    let mut wiring = world.take_first_seat_map::<RuntimeWiring>().unwrap();
    wiring
        .presenter
        .attach_target(target, s.window, emo_world, atlas, 96);
    wiring.presenter.apply(world, show);
    assert_eq!(wiring.presenter.target_visible(target), Some(true), "前提");
    world.put_first_seat_map(wiring);
    s.at(500);
    assert_eq!(hides(), [], "見えている間は残る");

    let world = &mut s.rig.world;
    let mut wiring = world.take_first_seat_map::<RuntimeWiring>().unwrap();
    wiring.presenter.apply(world, hide);
    world.put_first_seat_map(wiring);
    s.assert_hidden_once_as(600, "Hidden");
}

#[test]
fn a_seat_that_went_away_hides_its_tooltip_after_the_seats() {
    let mut s = shown();
    s.at(500);
    s.rig.world.take_first_seat_map::<MouseWiring>();
    s.assert_hidden_once_as(600, "SeatGone");
}

#[test]
fn leaving_and_an_opportunity_elsewhere_in_the_same_tick_end_the_old_turn_first() {
    let mut s = shown();
    s.at(500);
    let (window, other) = s.rig.window(1);
    place(&mut s.rig.world, window, (0, 0), 200);
    s.rig.point(other, 10, 5);
    s.at(600);
    s.rig.away(s.child);
    let log = logged(|| drop(s.at(1_000)));
    assert_eq!(log, ["DEBUG hidden LeftRegion"]);
    assert_eq!(hides(), [TooltipId(1)]);
    assert_eq!(shows().len(), 2);
}

/// 滞在を使い切った後の OS のボタンの読みは、番が在る間だけ。
#[test]
fn buttons_are_read_after_the_stay_is_spent_only_while_a_turn_exists() {
    let mut s = shown();
    let mut reads = |ms| {
        HELD_READS.with(|c| c.set(0));
        s.at(ms);
        HELD_READS.with(Cell::get)
    };
    assert_eq!(reads(500), 1);
    set_progress(TooltipProgress::Closed);
    assert_eq!(reads(600), 1, "自分で消えたと読む刻み");
    assert_eq!(reads(700), 0);
}
