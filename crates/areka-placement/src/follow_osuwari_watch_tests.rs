//! お座りの相手の読み直しと見張り（[`super::refresh_osuwari_targets`]）を、偽の窓の口で固定する檻。

use std::cell::RefCell;
use std::rc::Rc;

use bevy_ecs::prelude::*;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::RectI;
use wintf::ecs::window::{
    LookRequest, Notices, OtherWindowPort, OtherWindows, WatchError, WatchPlan, WindowFacts,
    WindowHidden, WindowId, WindowView,
};

use super::test_support::fake_handle;
use super::{ClipState, OsuwariSeat, RectPx, Retargeted, SeatTarget, refresh_osuwari_targets};
use crate::osuwari_args::parse_osuwari_tokens;
use crate::resolver::{PointPx, SizePx};
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames, forget_seat};
use crate::shared_test_support::{events_with, one_event_with, placement_sized};
use crate::source::GhostTitles;
use crate::spawn::{GhostWindows, spawn_ghost_windows};
use crate::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};

const OWN_PROCESS: u32 = 10;
const APP_PROCESS: u32 = 20;
const EDITOR: WindowId = WindowId(500);
const BROWSER: WindowId = WindowId(501);
const DESKTOP: WindowId = WindowId(1);
const ACTIVE: &[&str] = &["--target=active"];
const FIX: &[&str] = &["--target=fix"];
const TITLED: &[&str] = &["--target=@memo"];

const REFUSED: Option<WatchError> = Some(WatchError {
    event_min: 3,
    code: 0x8007_0005,
});

/// 偽の OS に起きる変化。
type Step = fn(&mut Os);
/// お座りを止める道。
type Stop = fn(&mut World, GhostSeatId, Entity);

/// 偽の OS。窓は手前から奥の順。
#[derive(Default)]
struct Os {
    windows: Vec<WindowFacts>,
    /// 子の窓（トップレベルの列に入らない）。
    children: Vec<WindowFacts>,
    foreground: Option<WindowId>,
    raised: Notices,
    plan: WatchPlan,
    calls: Vec<&'static str>,
    /// 新しい登録を断る理由。断っても前の登録は残る。解くだけの計画は断らない。
    refuse: Option<WatchError>,
    /// 次からの読みの最中に 1 つずつ起きる変化。
    while_looking: Vec<Step>,
    /// 次からの登録の最中に 1 つずつ起きる変化。
    while_watching: Vec<Step>,
}

impl Os {
    fn window(&mut self, id: WindowId) -> &mut WindowFacts {
        self.windows
            .iter_mut()
            .chain(&mut self.children)
            .find(|facts| facts.id == id)
            .expect("偽の OS に無い窓")
    }

    fn move_to(&mut self, id: WindowId, left: i32) {
        self.window(id).frame = Some(frame_at(left));
    }

    fn close(&mut self, id: WindowId) {
        self.windows.retain(|facts| facts.id != id);
    }

    fn takes(steps: &mut Vec<Step>) -> Option<Step> {
        (!steps.is_empty()).then(|| steps.remove(0))
    }
}

struct FakePort(Rc<RefCell<Os>>);

impl OtherWindowPort for FakePort {
    fn look(&self, request: LookRequest<'_>) -> WindowView {
        let mut os = self.0.borrow_mut();
        os.calls.push("look");
        let mut ids = Vec::new();
        if request.titles {
            ids.extend(os.windows.iter().filter(|w| w.visible).map(|w| w.id));
        }
        ids.extend(os.foreground);
        ids.extend(request.ids);
        let mut windows: Vec<WindowFacts> = Vec::new();
        for id in ids {
            let found = os.windows.iter().chain(&os.children).find(|w| w.id == id);
            if let Some(facts) = found
                && windows.iter().all(|seen| seen.id != id)
            {
                let mut facts = facts.clone();
                facts.title = facts.title.filter(|_| request.titles);
                windows.push(facts);
            }
        }
        let view = WindowView {
            own_process: OWN_PROCESS,
            foreground: os.foreground,
            windows,
        };
        if let Some(step) = Os::takes(&mut os.while_looking) {
            step(&mut os);
        }
        view
    }

    fn watch(&mut self, plan: &WatchPlan) -> Result<bool, WatchError> {
        let mut os = self.0.borrow_mut();
        os.calls.push("watch");
        let added = plan.foreground && !os.plan.foreground
            || plan.any_window && !os.plan.any_window
            || plan.windows.iter().any(|id| !os.plan.windows.contains(id));
        if let Some(error) = os.refuse.filter(|_| added) {
            return Err(error);
        }
        os.plan = plan.clone();
        if let Some(step) = Os::takes(&mut os.while_watching) {
            step(&mut os);
        }
        Ok(added)
    }

    fn take_notice(&self) -> Notices {
        let mut os = self.0.borrow_mut();
        os.calls.push("notice");
        std::mem::take(&mut os.raised)
    }
}

fn frame_at(left: i32) -> RectI {
    RectI {
        left,
        top: 300,
        right: left + 600,
        bottom: 900,
    }
}

fn on(id: WindowId, left: i32) -> Option<SeatTarget> {
    let f = frame_at(left);
    Some(SeatTarget {
        id,
        frame: RectPx {
            left: f.left,
            top: f.top,
            right: f.right,
            bottom: f.bottom,
        },
    })
}

fn app(id: WindowId, left: i32, title: &str) -> WindowFacts {
    WindowFacts {
        id,
        process: APP_PROCESS,
        owned: false,
        visible: true,
        minimized: false,
        cloaked: false,
        frame: Some(frame_at(left)),
        class: "App".to_owned(),
        exe: None,
        title: Some(title.to_owned()),
    }
}

fn desktop() -> WindowFacts {
    WindowFacts {
        class: "Progman".to_owned(),
        exe: Some("explorer.exe".to_owned()),
        ..app(DESKTOP, 0, "Program Manager")
    }
}

struct Rig {
    world: World,
    os: Rc<RefCell<Os>>,
}

impl Rig {
    /// 手前から EDITOR・BROWSER・デスクトップが並び、EDITOR が前面。
    fn new() -> Self {
        let os = Rc::new(RefCell::new(Os {
            windows: vec![
                app(EDITOR, 400, "memo - Editor"),
                app(BROWSER, 1000, "Browser"),
                desktop(),
            ],
            foreground: Some(EDITOR),
            ..Os::default()
        }));
        let mut world = World::new();
        world.insert_non_send(OtherWindows::new(FakePort(os.clone())));
        Self { world, os }
    }

    /// スコープごとのオプションでお座りを始めたゴーストを 1 体足す。窓は OS の側にも在る。
    fn ghost(&mut self, options: &[&[&str]]) -> (GhostSeatId, GhostWindows) {
        let names = GhostSeatNames {
            name: "G".to_owned(),
            sakura_name: String::new(),
        };
        let seat = GhostSeatIndex::allocate(&mut self.world, names).0;
        let size = SizePx { w: 200, h: 300 };
        let zero = PointPx { x: 0, y: 0 };
        let placements: Vec<_> = (0..options.len())
            .map(|scope| placement_sized(scope, zero, zero, false, size, size))
            .collect();
        let titles = GhostTitles::from_scope_titles([(0, "s".to_owned())]);
        let windows = spawn_ghost_windows(&mut self.world, seat, &placements, &titles);
        for (scope, tokens) in options.iter().enumerate() {
            let (spec, notes) = parse_osuwari_tokens(tokens);
            assert!(notes.is_empty(), "{notes:?}");
            let character = windows.char_window(scope).unwrap();
            let balloon = windows.balloon_window(scope).unwrap();
            let id = char_id(seat, scope);
            self.world
                .entity_mut(character)
                .insert((fake_handle(id.0 as usize), OsuwariSeat::new(spec)));
            self.world
                .entity_mut(balloon)
                .insert(fake_handle(balloon_id(seat, scope).0 as usize));
            for id in [id, balloon_id(seat, scope)] {
                self.os.borrow_mut().children.push(WindowFacts {
                    process: OWN_PROCESS,
                    ..app(id, 0, "ghost")
                });
            }
        }
        (seat, windows)
    }

    fn one(&mut self, tokens: &[&str]) -> Entity {
        self.ghost(&[tokens]).1.char_window(0).unwrap()
    }

    /// OS の側で変化を起こし、読み直しの知らせを立ててから 1 フレーム回す。
    fn after(&mut self, change: impl FnOnce(&mut Os)) -> Retargeted {
        {
            let mut os = self.os.borrow_mut();
            change(&mut os);
            os.raised.facts = true;
        }
        self.frame()
    }

    fn frame(&mut self) -> Retargeted {
        self.os.borrow_mut().calls.clear();
        refresh_osuwari_targets(&mut self.world)
    }

    fn calls(&self) -> Vec<&'static str> {
        self.os.borrow().calls.clone()
    }

    fn watched(&self) -> WatchPlan {
        self.os.borrow().plan.clone()
    }

    fn seat(&self, window: Entity) -> &OsuwariSeat {
        self.world.get(window).unwrap()
    }

    fn target(&self, window: Entity) -> Option<SeatTarget> {
        self.seat(window).target
    }

    fn set(&mut self, window: Entity, write: impl FnOnce(&mut OsuwariSeat)) {
        write(&mut self.world.get_mut(window).unwrap());
    }
}

fn char_id(seat: GhostSeatId, scope: usize) -> WindowId {
    WindowId(0x1000 + seat.get() as isize * 0x100 + scope as isize * 0x10)
}

fn balloon_id(seat: GhostSeatId, scope: usize) -> WindowId {
    WindowId(char_id(seat, scope).0 + 1)
}

fn plan(any_window: bool, windows: &[WindowId]) -> WatchPlan {
    WatchPlan {
        foreground: true,
        any_window,
        windows: windows.to_vec(),
    }
}

fn changes(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events_with(events, "osuwari_target_changed")
}

#[test]
fn a_searching_window_gets_the_foreground_window_and_the_watch() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);

    let first = rig.frame();

    assert_eq!(rig.target(window), on(EDITOR, 400));
    assert_eq!(rig.seat(window).last_sat, Some(EDITOR));
    assert_eq!(first.windows, [window]);
    assert!(first.noticed);
    assert_eq!(rig.watched(), plan(false, &[EDITOR]));
    assert_eq!(
        rig.calls(),
        ["notice", "look", "watch", "look", "watch"],
        "印を倒してから読み、登録を足したら 1 回だけ読み直す"
    );
}

#[test]
fn a_frame_without_a_notice_reads_nothing() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.frame();
    rig.os.borrow_mut().move_to(EDITOR, 700);

    let quiet = rig.frame();

    assert_eq!(rig.calls(), ["notice"]);
    assert!(quiet.windows.is_empty() && !quiet.noticed && !quiet.reordered);
    assert_eq!(rig.target(window), on(EDITOR, 400));
}

#[test]
fn a_reorder_alone_is_passed_on_without_reading() {
    let mut rig = Rig::new();
    rig.one(ACTIVE);
    rig.frame();
    rig.os.borrow_mut().raised.order = true;

    let reordered = rig.frame();

    assert_eq!(rig.calls(), ["notice"]);
    assert!(reordered.reordered && !reordered.noticed);
    assert!(reordered.windows.is_empty());

    let quiet = rig.frame();
    assert_eq!(rig.calls(), ["notice"]);
    assert!(!quiet.reordered && !quiet.noticed);
}

#[test]
fn fixed_seats_and_group_children_are_never_watched_for() {
    let mut rig = Rig::new();
    rig.one(FIX);
    let (seat, _) = rig.ghost(&[FIX, ACTIVE]);
    seed_sticky_descript(&mut rig.world, seat, None);
    assert!(apply_set_sticky(
        &mut rig.world,
        seat,
        &["0".into(), "1".into()]
    ));

    let nothing = rig.frame();

    assert_eq!(rig.calls(), ["notice"]);
    assert!(nothing.windows.is_empty() && !nothing.noticed);
}

#[test]
fn the_watch_shrinks_with_the_searchers_and_ends_with_the_last_one() {
    let ways: [(&str, Stop); 4] = [
        ("別の吸着", |world, _, window| {
            world.entity_mut(window).remove::<OsuwariSeat>();
        }),
        ("窓の破棄", |world, _, window| {
            world.despawn(window);
        }),
        ("ゴーストの終了", |world, seat, _| {
            forget_seat(world, seat)
        }),
        ("fix", |world, _, window| {
            let (spec, _) = parse_osuwari_tokens(FIX);
            world.entity_mut(window).insert(OsuwariSeat::new(spec));
        }),
    ];
    for (how, stop) in ways {
        let mut rig = Rig::new();
        let (first_seat, first) = rig.ghost(&[ACTIVE]);
        let (second_seat, second) = rig.ghost(&[TITLED]);
        rig.frame();
        assert_eq!(rig.watched(), plan(true, &[EDITOR]), "{how}");

        stop(&mut rig.world, second_seat, second.char_window(0).unwrap());
        rig.frame();
        assert_eq!(rig.watched(), plan(false, &[EDITOR]), "{how}");

        stop(&mut rig.world, first_seat, first.char_window(0).unwrap());
        let last = rig.frame();
        assert_eq!(rig.watched(), WatchPlan::default(), "{how}");
        assert_eq!(rig.calls(), ["notice", "watch"], "{how}");
        assert!(!last.noticed, "{how}");

        rig.frame();
        assert_eq!(rig.calls(), ["notice"], "{how}");
    }
}

#[test]
fn a_change_between_the_reading_and_the_registration_is_picked_up() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.os.borrow_mut().while_watching = vec![|os| os.move_to(EDITOR, 700)];

    rig.frame();

    assert_eq!(rig.target(window), on(EDITOR, 700));
}

#[test]
fn a_foreground_lost_before_the_second_reading_falls_back_to_the_first_choice() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.os.borrow_mut().while_watching = vec![|os| os.foreground = Some(DESKTOP)];

    rig.frame();

    assert_eq!(rig.target(window), on(EDITOR, 400));
}

#[test]
fn a_notice_raised_while_reading_is_kept_for_the_next_frame() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.frame();
    rig.os.borrow_mut().while_looking = vec![|os| {
        os.move_to(EDITOR, 700);
        os.raised.facts = true;
    }];
    rig.after(|_| {});
    assert_eq!(rig.target(window), on(EDITOR, 400));

    rig.frame();

    assert_eq!(rig.target(window), on(EDITOR, 700));
}

#[test]
fn a_watch_list_that_keeps_changing_is_left_to_the_next_frame() {
    use wintf::ecs::world::tick_waker::testing;
    let _guard = testing::lock();
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.os.borrow_mut().while_watching = vec![|os| os.foreground = Some(BROWSER), |os| {
        os.move_to(BROWSER, 1100)
    }];
    testing::clear();

    rig.frame();
    assert_eq!(rig.calls(), ["notice", "look", "watch", "look", "watch"]);
    assert_eq!(rig.target(window), on(BROWSER, 1000));
    assert!(testing::woken(), "次のフレームを起こしていない");

    rig.frame();
    assert_eq!(rig.calls(), ["notice", "look", "watch"]);
    assert_eq!(rig.target(window), on(BROWSER, 1100));

    rig.frame();
    assert_eq!(rig.calls(), ["notice"], "落ち着いたら読まない");
}

#[test]
fn the_watch_ends_even_if_the_window_goes_before_the_postponed_reading() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.os.borrow_mut().while_watching = vec![|os| os.foreground = Some(BROWSER)];
    rig.frame();
    assert_eq!(rig.watched(), plan(false, &[BROWSER]));

    rig.world.despawn(window);
    rig.frame();

    assert_eq!(rig.watched(), WatchPlan::default());
}

#[test]
fn a_moved_target_is_followed_in_the_noticed_frame_whatever_the_interval() {
    let mut rig = Rig::new();
    let window = rig.one(&["--target=active", "--interval=60000"]);
    rig.frame();

    let moved = rig.after(|os| os.move_to(EDITOR, 700));

    assert_eq!(moved.windows, [window]);
    assert_eq!(rig.target(window), on(EDITOR, 700));
}

#[test]
fn a_hidden_ghost_window_is_followed_like_a_shown_one() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.world.entity_mut(window).insert(WindowHidden);
    rig.frame();
    assert_eq!(rig.watched(), plan(false, &[EDITOR]));

    let moved = rig.after(|os| os.move_to(EDITOR, 700));

    assert_eq!(moved.windows, [window]);
    assert_eq!(rig.target(window), on(EDITOR, 700));
}

#[test]
fn active_follows_the_foreground_and_falls_back_to_the_last_window() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.frame();

    rig.after(|os| os.foreground = Some(BROWSER));
    assert_eq!(rig.target(window), on(BROWSER, 1000));

    let kept = rig.after(|os| os.foreground = Some(DESKTOP));
    assert_eq!(rig.target(window), on(BROWSER, 1000));
    assert!(kept.windows.is_empty() && kept.noticed);

    let lost = rig.after(|os| os.window(BROWSER).minimized = true);
    assert_eq!(rig.target(window), None);
    assert_eq!(lost.windows, [window]);
    assert_eq!(rig.watched(), plan(false, &[BROWSER]), "復帰を待つ");

    rig.after(|os| os.window(BROWSER).minimized = false);
    assert_eq!(rig.target(window), on(BROWSER, 1000));

    rig.after(|os| os.close(BROWSER));
    assert_eq!(rig.target(window), None);
    assert_eq!(rig.seat(window).last_sat, None);
    assert_eq!(rig.watched(), plan(false, &[]));
}

#[test]
fn a_titled_seat_is_chosen_again_when_titles_or_windows_change() {
    let mut rig = Rig::new();
    let window = rig.one(TITLED);
    rig.frame();
    assert_eq!(rig.target(window), on(EDITOR, 400));

    rig.after(|os| os.window(EDITOR).title = Some("other".to_owned()));
    assert_eq!(rig.target(window), None);

    rig.after(|os| os.window(BROWSER).title = Some("MEMO page".to_owned()));
    assert_eq!(rig.target(window), on(BROWSER, 1000));
}

#[test]
fn a_numbered_window_that_appears_later_is_taken() {
    let mut rig = Rig::new();
    let window = rig.one(&["--target=#700"]);
    rig.frame();
    assert_eq!(rig.target(window), None);
    assert_eq!(rig.watched(), plan(true, &[]));

    rig.after(|os| os.windows.push(app(WindowId(700), 200, "late")));

    assert_eq!(rig.target(window), on(WindowId(700), 200));
    assert_eq!(rig.watched(), plan(true, &[WindowId(700)]));
}

#[test]
fn a_title_does_not_match_a_child_window_another_seat_named_by_number() {
    let mut rig = Rig::new();
    let child = WindowId(800);
    rig.os
        .borrow_mut()
        .children
        .push(app(child, 100, "memo pane"));
    rig.after(|os| os.close(EDITOR));
    let by_number = rig.one(&["--target=#800"]);
    let by_title = rig.one(TITLED);

    rig.frame();

    assert_eq!(rig.target(by_number), on(child, 100));
    assert_eq!(rig.target(by_title), None);
}

#[test]
fn a_title_matches_a_top_level_window_another_seat_also_names() {
    let mut rig = Rig::new();
    rig.os.borrow_mut().foreground = Some(DESKTOP);
    rig.one(&["--target=#500"]);
    let by_title = rig.one(TITLED);

    rig.frame();

    assert_eq!(rig.target(by_title), on(EDITOR, 400));
}

#[test]
fn the_last_window_is_read_and_remembered_for_every_target_form() {
    for tokens in [ACTIVE, TITLED, &["--target=#700"]] {
        let mut rig = Rig::new();
        rig.os.borrow_mut().foreground = Some(DESKTOP);
        rig.os.borrow_mut().window(BROWSER).visible = false;
        let window = rig.one(tokens);
        rig.set(window, |seat| seat.last_sat = Some(BROWSER));
        if tokens == TITLED {
            rig.os.borrow_mut().close(EDITOR);
        }

        rig.frame();

        assert_eq!(rig.seat(window).last_sat, Some(BROWSER), "{tokens:?}");
        assert!(rig.watched().windows.contains(&BROWSER), "{tokens:?}");
    }
}

#[test]
fn a_new_target_or_a_new_rectangle_releases_the_held_clip() {
    let changes: [(&str, Step, ClipState); 3] = [
        ("矩形", |os| os.move_to(EDITOR, 700), ClipState::Clear),
        ("番号", |os| os.foreground = Some(BROWSER), ClipState::Clear),
        ("変化なし", |_| {}, ClipState::Held),
    ];
    for (what, change, clip) in changes {
        let mut rig = Rig::new();
        let window = rig.one(ACTIVE);
        rig.frame();
        rig.set(window, |seat| seat.clip = ClipState::Held);

        rig.after(change);

        assert_eq!(rig.seat(window).clip, clip, "{what}");
    }
}

#[test]
fn only_changed_seats_are_written() {
    let mut rig = Rig::new();
    let follower = rig.one(ACTIVE);
    let stayer = rig.one(&["--target=#501"]);
    rig.frame();
    rig.world.clear_trackers();

    let moved = rig.after(|os| os.move_to(EDITOR, 700));

    let written = |window: Entity| {
        rig.world
            .entity(window)
            .get_ref::<OsuwariSeat>()
            .unwrap()
            .is_changed()
    };
    assert_eq!(moved.windows, [follower]);
    assert!(written(follower));
    assert!(!written(stayer));
}

#[test]
fn the_later_of_two_seats_naming_each_other_in_one_frame_is_refused() {
    let mut rig = Rig::new();
    let numbers = [1, 2].map(|n| 0x1000 + n * 0x100);
    let [to_first, to_second] = numbers.map(|n| format!("--target=#{n}"));
    let first = rig.one(&[&to_second]);
    let second = rig.one(&[&to_first]);

    rig.frame();
    assert_eq!(rig.target(first), on(WindowId(numbers[1]), 0));
    assert_eq!(rig.target(second), None);

    rig.after(|_| {});
    assert_eq!(rig.target(first), on(WindowId(numbers[1]), 0));
    assert_eq!(rig.target(second), None, "読み直しても入れ替わらない");
}

#[test]
fn the_later_of_two_scopes_naming_each_other_in_one_frame_is_refused() {
    let mut rig = Rig::new();
    let (_, windows) = rig.ghost(&[&["--target=#4368"], &["--target=#4352"]]);
    let [sakura, kero] = [0, 1].map(|scope| windows.char_window(scope).unwrap());

    rig.frame();

    assert_eq!(rig.target(sakura), on(WindowId(4368), 0));
    assert_eq!(rig.target(kero), None);
}

#[test]
fn the_window_already_sitting_keeps_its_seat() {
    let mut rig = Rig::new();
    let first = rig.one(&["--target=#4608"]);
    let second = rig.one(&["--target=#4352"]);
    let seated = on(WindowId(4352), 0);
    rig.set(second, |seat| seat.target = seated);

    rig.frame();

    assert_eq!(rig.target(first), None);
    assert_eq!(rig.target(second), seated);
}

#[test]
fn a_window_that_joined_a_group_loses_its_target_and_leads_to_its_parent() {
    let mut rig = Rig::new();
    let (seat, windows) = rig.ghost(&[&["--target=#4368"], ACTIVE]);
    let [parent, child] = [0, 1].map(|scope| windows.char_window(scope).unwrap());
    rig.frame();
    assert_eq!(rig.target(parent), on(char_id(seat, 1), 0));
    assert_eq!(rig.target(child), on(EDITOR, 400));
    rig.set(child, |seat| seat.clip = ClipState::Held);
    seed_sticky_descript(&mut rig.world, seat, None);
    assert!(apply_set_sticky(
        &mut rig.world,
        seat,
        &["0".into(), "1".into()]
    ));

    let (_, events) = capture(|| rig.frame());

    assert_eq!(rig.target(child), None);
    assert_eq!(rig.seat(child).clip, ClipState::Clear);
    assert_eq!(rig.target(parent), None, "子の窓は親へ戻る");
    assert_eq!(changes(&events).len(), 2, "{events:?}");
}

#[test]
fn a_group_child_that_still_holds_an_old_target_leads_to_its_parent() {
    let mut rig = Rig::new();
    let (seat, windows) = rig.ghost(&[&["--target=#4368"], ACTIVE]);
    let [parent, child] = [0, 1].map(|scope| windows.char_window(scope).unwrap());
    rig.set(child, |seat| seat.target = on(EDITOR, 400));
    seed_sticky_descript(&mut rig.world, seat, None);
    assert!(apply_set_sticky(
        &mut rig.world,
        seat,
        &["0".into(), "1".into()]
    ));

    rig.frame();

    assert_eq!(rig.target(parent), None);
    assert_eq!(rig.target(child), None);
}

#[test]
fn joining_a_group_ends_the_watch_and_clears_the_target() {
    let mut rig = Rig::new();
    let (seat, windows) = rig.ghost(&[FIX, ACTIVE]);
    let child = windows.char_window(1).unwrap();
    rig.frame();
    assert_eq!(rig.target(child), on(EDITOR, 400));
    seed_sticky_descript(&mut rig.world, seat, None);
    assert!(apply_set_sticky(
        &mut rig.world,
        seat,
        &["0".into(), "1".into()]
    ));

    rig.frame();

    assert_eq!(rig.target(child), None);
    assert_eq!(rig.watched(), WatchPlan::default());
}

#[test]
fn a_changed_target_is_recorded_once_without_its_title() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);

    let (_, events) = capture(|| rig.frame());
    let found = one_event_with(&events, "osuwari_target_changed");
    assert_eq!(found.level, tracing::Level::INFO);
    for (name, value) in [("seat", "1"), ("scope", "0"), ("reason", "Foreground")] {
        assert_eq!(found.field(name), Some(value), "{name}: {found:?}");
    }
    assert_eq!(found.field_str("ghost"), Some("G"));
    assert_eq!(found.field_str("hwnd"), Some("0x1F4"));
    assert!(found.field("frame").is_some_and(|f| f.contains("400")));
    assert!(!format!("{events:?}").contains("memo"), "{events:?}");

    let (_, events) = capture(|| {
        rig.after(|os| os.move_to(EDITOR, 700));
        rig.after(|_| {});
    });
    assert!(changes(&events).is_empty(), "{events:?}");

    let (_, events) = capture(|| rig.after(|os| os.window(EDITOR).minimized = true));
    let lost = one_event_with(&events, "osuwari_target_changed");
    assert_eq!(rig.target(window), None);
    assert_eq!(lost.field_str("hwnd"), Some("-"));
    assert_eq!(lost.field("reason"), Some("NotFound(Minimized)"));
}

#[test]
fn a_world_without_the_port_has_no_target_and_says_so_once() {
    let mut rig = Rig::new();
    rig.world.remove_non_send::<OtherWindows>();
    let first = rig.one(ACTIVE);

    let (_, events) = capture(|| {
        assert!(!rig.frame().noticed);
        rig.frame();
        rig.one(TITLED);
        rig.frame();
    });

    assert_eq!(rig.target(first), None);
    let unavailable = one_event_with(&events, "osuwari_watch_unavailable");
    assert_eq!(unavailable.level, tracing::Level::WARN);
}

#[test]
fn a_world_without_the_port_or_a_searching_seat_stays_silent() {
    let mut world = World::new();
    let (_, events) = capture(|| refresh_osuwari_targets(&mut world));
    assert!(events_with(&events, "osuwari_watch_unavailable").is_empty());
}

#[test]
fn a_refused_registration_is_recorded_once_and_unseats_everyone() {
    let mut rig = Rig::new();
    let follower = rig.one(ACTIVE);
    let titled = rig.one(TITLED);
    rig.frame();
    for window in [follower, titled] {
        assert_eq!(rig.target(window), on(EDITOR, 400));
        rig.set(window, |seat| seat.clip = ClipState::Held);
    }

    let (failed, events) = capture(|| {
        rig.after(|os| {
            os.foreground = Some(BROWSER);
            os.refuse = REFUSED;
        })
    });

    let error = one_event_with(&events, "osuwari_watch_failed");
    assert_eq!(error.level, tracing::Level::ERROR);
    assert_eq!(error.field_str("event_min"), Some("0x3"));
    assert_eq!(error.field_str("code"), Some("0x80070005"));
    assert_eq!(failed.windows, [follower, titled]);
    for window in [follower, titled] {
        assert_eq!(rig.target(window), None);
        assert_eq!(rig.seat(window).clip, ClipState::Clear);
    }
    let changed = changes(&events);
    assert_eq!(changed.len(), 2, "{events:?}");
    for event in changed {
        assert_eq!(event.field("reason"), Some("WatchFailed"));
        assert_eq!(event.field_str("hwnd"), Some("-"));
    }
    assert_eq!(rig.watched(), WatchPlan::default(), "前の登録も残さない");
}

#[test]
fn a_refusal_after_the_second_reading_removes_the_first_registration_too() {
    use wintf::ecs::world::tick_waker::testing;
    let _guard = testing::lock();
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.os.borrow_mut().while_watching = vec![|os| {
        os.foreground = Some(BROWSER);
        os.refuse = REFUSED;
    }];
    testing::clear();

    let (_, events) = capture(|| rig.frame());

    one_event_with(&events, "osuwari_watch_failed");
    assert_eq!(
        rig.calls(),
        ["notice", "look", "watch", "look", "watch", "watch"]
    );
    assert_eq!(rig.target(window), None);
    assert_eq!(rig.watched(), WatchPlan::default());
    assert!(!testing::woken(), "失敗したまま次の刻みを起こした");
}

#[test]
fn a_failed_watch_is_retried_only_when_the_searchers_change() {
    let mut rig = Rig::new();
    let first = rig.one(ACTIVE);
    rig.os.borrow_mut().refuse = REFUSED;
    rig.frame();

    let (_, events) = capture(|| {
        for _ in 0..2 {
            let ignored = rig.after(|os| os.raised.order = true);
            assert_eq!(rig.calls(), ["notice"]);
            assert!(ignored.reordered && !ignored.noticed && ignored.windows.is_empty());
        }
    });
    assert!(events_with(&events, "osuwari_watch_failed").is_empty());

    let second = rig.one(TITLED);
    let (_, events) = capture(|| {
        rig.frame();
        assert_eq!(rig.calls(), ["notice", "look", "watch", "watch"]);
        rig.after(|_| {});
        assert_eq!(rig.calls(), ["notice"], "やり直しは 1 回だけ");
    });
    one_event_with(&events, "osuwari_watch_failed");

    rig.os.borrow_mut().refuse = None;
    rig.world.despawn(second);
    rig.frame();
    assert_eq!(rig.target(first), on(EDITOR, 400));
    assert_eq!(rig.watched(), plan(false, &[EDITOR]));

    rig.after(|os| os.move_to(EDITOR, 700));
    assert_eq!(rig.target(first), on(EDITOR, 700), "知らせをまた読む");
}

#[test]
fn a_failed_watch_keeps_the_last_window_for_the_retry() {
    let mut rig = Rig::new();
    let window = rig.one(ACTIVE);
    rig.os.borrow_mut().refuse = REFUSED;
    rig.frame();
    assert_eq!(rig.target(window), None);
    assert_eq!(rig.seat(window).last_sat, Some(EDITOR));

    rig.os.borrow_mut().refuse = None;
    rig.os.borrow_mut().foreground = Some(DESKTOP);
    rig.one(TITLED);
    rig.frame();

    assert_eq!(rig.target(window), on(EDITOR, 400));
}

#[test]
fn a_closed_window_is_not_a_failed_watch() {
    let close: Step = |os| {
        os.close(EDITOR);
        os.foreground = Some(DESKTOP);
        os.raised.facts = true;
    };
    for while_watching in [false, true] {
        let mut rig = Rig::new();
        let window = rig.one(ACTIVE);
        let (_, events) = capture(|| {
            if while_watching {
                rig.os.borrow_mut().while_watching = vec![close];
                rig.frame();
            } else {
                rig.frame();
                close(&mut rig.os.borrow_mut());
            }
            rig.frame();
        });

        assert!(events_with(&events, "osuwari_watch_failed").is_empty());
        assert_eq!(rig.target(window), None);
        assert_eq!(rig.watched(), plan(false, &[]));

        rig.after(|os| os.foreground = Some(BROWSER));
        assert_eq!(rig.target(window), on(BROWSER, 1000), "{while_watching}");
    }
}
