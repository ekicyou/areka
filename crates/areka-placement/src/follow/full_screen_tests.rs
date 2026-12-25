//! 全画面のアプリの判定（[`super::judge`]・[`super::full_screen_over`]）の檻。

use std::cell::RefCell;
use std::rc::Rc;

use log_capture_kit::{capture, expect_one};
use wintf::ecs::window::{Notices, OtherWindowPort, WatchError, WatchPlan, WindowFacts, WindowId};
use wintf::ecs::{Point, RectI, SizeI, WindowPos};

use super::*;
use crate::follow::test_support::rect;
use crate::follow::{MonitorDpiEntry, MonitorId};
use crate::test_support::other_windows::{FakePort, OWN_PROCESS, Os, app};

const APP: WindowId = WindowId(500);
const LEFT: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1080,
};
const LEFT_WORK: RectPx = RectPx {
    bottom: 1032,
    ..LEFT
};
const RIGHT: RectPx = RectPx {
    left: 1920,
    top: 0,
    right: 4480,
    bottom: 1440,
};

fn monitor(id: isize, bounds: RectPx, work_area: RectPx) -> MonitorFrame {
    MonitorFrame {
        id: MonitorId(id),
        bounds,
        work_area,
        dpi: 96,
        is_primary: id == 1,
    }
}

/// 左はタスクバーのあるモニタ、右は作業領域が全体と同じモニタ。
fn monitors() -> [MonitorFrame; 2] {
    [monitor(1, LEFT, LEFT_WORK), monitor(2, RIGHT, RIGHT)]
}

/// 枠が `frame` の、題名バーの無いほかのアプリの窓。
fn window(frame: RectPx) -> WindowFacts {
    WindowFacts {
        frame: Some(RectI {
            left: frame.left,
            top: frame.top,
            right: frame.right,
            bottom: frame.bottom,
        }),
        ..app(APP, 0, "")
    }
}

fn captioned(frame: RectPx) -> WindowFacts {
    WindowFacts {
        captioned: true,
        ..window(frame)
    }
}

fn on_left() -> RectPx {
    rect(1500, 700, 1700, 1032)
}

fn on_right() -> RectPx {
    rect(4000, 1000, 4200, 1440)
}

fn judged(facts: WindowFacts, ghost: &[RectPx]) -> Result<bool, FullScreenUnreadable> {
    let view = WindowView {
        own_process: OWN_PROCESS,
        foreground: Some(facts.id),
        windows: vec![facts],
    };
    judge(&view, &monitors(), ghost)
}

#[test]
fn a_window_over_the_whole_monitor_is_full_screen_with_or_without_a_caption() {
    assert_eq!(judged(window(LEFT), &[on_left()]), Ok(true));
    assert_eq!(judged(captioned(LEFT), &[on_left()]), Ok(true));
    assert_eq!(
        judged(window(rect(-8, -8, 1928, 1088)), &[on_left()]),
        Ok(true),
        "モニタからはみ出す枠"
    );
}

#[test]
fn a_window_short_of_any_edge_is_not_full_screen() {
    for frame in [
        rect(1, 0, 1920, 1080),
        rect(0, 1, 1920, 1080),
        rect(0, 0, 1919, 1080),
        rect(0, 0, 1920, 1079),
    ] {
        assert_eq!(judged(window(frame), &[on_left()]), Ok(false), "{frame:?}");
    }
}

#[test]
fn a_window_maximized_to_the_work_area_is_not_full_screen() {
    assert_eq!(judged(captioned(LEFT_WORK), &[on_left()]), Ok(false));
    assert_eq!(judged(window(LEFT_WORK), &[on_left()]), Ok(false));
}

#[test]
fn a_caption_separates_maximized_from_full_screen_where_the_work_area_is_the_whole_monitor() {
    assert_eq!(judged(captioned(RIGHT), &[on_right()]), Ok(false));
    assert_eq!(judged(window(RIGHT), &[on_right()]), Ok(true));
}

#[test]
fn only_a_ghost_on_the_covered_monitor_counts() {
    assert_eq!(judged(window(LEFT), &[on_right()]), Ok(false));
    assert_eq!(judged(window(RIGHT), &[on_left()]), Ok(false));
    assert_eq!(judged(window(LEFT), &[]), Ok(false));
    assert_eq!(
        judged(window(LEFT), &[on_right(), on_left()]),
        Ok(true),
        "1 つでも同じモニタに在れば足りる"
    );
}

#[test]
fn a_ghost_window_across_monitors_is_on_each_of_them_down_to_one_pixel() {
    let one_pixel_left = rect(1919, 1079, 2100, 1300);
    assert_eq!(judged(window(LEFT), &[one_pixel_left]), Ok(true));
    assert_eq!(judged(window(RIGHT), &[one_pixel_left]), Ok(true));
    let touching = rect(1920, 700, 2100, 1032);
    assert_eq!(judged(window(LEFT), &[touching]), Ok(false));
}

#[test]
fn a_window_over_both_monitors_covers_each_by_its_own_rule() {
    let both = rect(0, 0, 4480, 1440);
    assert_eq!(judged(window(both), &[on_left()]), Ok(true));
    assert_eq!(judged(window(both), &[on_right()]), Ok(true));
    assert_eq!(judged(captioned(both), &[on_left()]), Ok(true));
    assert_eq!(judged(captioned(both), &[on_right()]), Ok(false));
}

#[test]
fn an_owned_window_can_be_full_screen() {
    let owned = WindowFacts {
        owned: true,
        ..window(LEFT)
    };
    assert_eq!(judged(owned, &[on_left()]), Ok(true));
}

#[test]
fn shell_own_and_unseen_windows_are_never_full_screen_even_without_a_frame() {
    let shell = |exe: Option<&str>| WindowFacts {
        class: "Progman".to_owned(),
        exe: exe.map(str::to_owned),
        ..window(LEFT)
    };
    let cases = [
        shell(Some("explorer.exe")),
        shell(None),
        WindowFacts {
            process: OWN_PROCESS,
            ..window(LEFT)
        },
        WindowFacts {
            visible: false,
            ..window(LEFT)
        },
        WindowFacts {
            minimized: true,
            ..window(LEFT)
        },
        WindowFacts {
            cloaked: true,
            ..window(LEFT)
        },
    ];
    for facts in cases {
        assert_eq!(judged(facts.clone(), &[on_left()]), Ok(false), "{facts:?}");
        let unread = WindowFacts {
            frame: None,
            ..facts
        };
        assert_eq!(
            judged(unread.clone(), &[on_left()]),
            Ok(false),
            "{unread:?}"
        );
    }
    assert_eq!(
        judged(shell(Some("game.exe")), &[on_left()]),
        Ok(true),
        "同じクラス名のふつうのアプリ"
    );
}

#[test]
fn no_foreground_window_means_no_full_screen_app() {
    let view = |foreground| WindowView {
        own_process: OWN_PROCESS,
        foreground,
        windows: Vec::new(),
    };
    for foreground in [None, Some(APP)] {
        assert_eq!(
            judge(&view(foreground), &monitors(), &[on_left()]),
            Ok(false),
            "{foreground:?}"
        );
    }
}

#[test]
fn an_unreadable_frame_is_a_failure() {
    let unread = WindowFacts {
        frame: None,
        ..window(LEFT)
    };
    assert_eq!(
        judged(unread, &[on_left()]),
        Err(FullScreenUnreadable::NoFrame)
    );
}

/// 頼みの番号の列・題名を頼んだか・`Progman` と `App` の実行ファイルの名を読むか。
type Request = (Vec<WindowId>, bool, [bool; 2]);

/// 頼みの中身も控える口。
struct RecordingPort {
    inner: FakePort,
    requests: Rc<RefCell<Vec<Request>>>,
}

impl OtherWindowPort for RecordingPort {
    fn look(&self, request: LookRequest<'_>) -> WindowView {
        self.requests.borrow_mut().push((
            request.ids.to_vec(),
            request.titles,
            ["Progman", "App"].map(request.needs_exe),
        ));
        self.inner.look(request)
    }

    fn watch(&mut self, plan: &WatchPlan) -> Result<bool, WatchError> {
        self.inner.watch(plan)
    }

    fn take_notice(&self) -> Notices {
        self.inner.take_notice()
    }
}

fn insert_monitors(world: &mut World, frames: &[MonitorFrame]) {
    world.insert_resource(MonitorSnapshot {
        work_areas: frames.iter().map(|frame| frame.work_area).collect(),
    });
    world.insert_resource(MonitorDpiTable {
        entries: frames
            .iter()
            .map(|frame| MonitorDpiEntry {
                bounds: frame.bounds,
                dpi: frame.dpi,
                handle: frame.id.0,
                is_primary: frame.is_primary,
            })
            .collect(),
    });
}

/// 左のモニタを全画面の窓が覆う World と、偽の OS。
fn covered_world() -> (World, Rc<RefCell<Os>>) {
    let os = Rc::new(RefCell::new(Os {
        windows: vec![window(LEFT)],
        foreground: Some(APP),
        ..Os::default()
    }));
    let mut world = World::new();
    world.insert_non_send(OtherWindows::new(FakePort(os.clone())));
    insert_monitors(&mut world, &monitors());
    (world, os)
}

fn ghost_window(world: &mut World, at: RectPx) -> Entity {
    world
        .spawn(WindowPos {
            position: Some(Point {
                x: at.left,
                y: at.top,
            }),
            size: Some(SizeI {
                width: at.right - at.left,
                height: at.bottom - at.top,
            }),
            ..Default::default()
        })
        .id()
}

#[test]
fn the_world_supplies_the_monitors_and_the_ghost_rects_and_only_the_foreground_is_read_once() {
    let (mut world, os) = covered_world();
    let requests = Rc::new(RefCell::new(Vec::new()));
    world.insert_non_send(OtherWindows::new(RecordingPort {
        inner: FakePort(os.clone()),
        requests: requests.clone(),
    }));
    let left = ghost_window(&mut world, on_left());
    let right = ghost_window(&mut world, on_right());

    assert_eq!(full_screen_over(&world, &[right, left]), Ok(true));
    assert_eq!(
        requests.take(),
        [(Vec::new(), false, [true, false])],
        "前面の窓だけを 1 回・実行ファイルの名はシェルのクラスだけ"
    );
    assert_eq!(os.borrow().calls, ["look"]);
    assert_eq!(full_screen_over(&world, &[right]), Ok(false));
}

#[test]
fn a_ghost_window_without_a_rect_is_on_no_monitor_and_is_logged() {
    let (mut world, _os) = covered_world();
    let unplaced = world.spawn(WindowPos::default()).id();
    let placed = ghost_window(&mut world, on_left());

    let (answer, events) = capture(|| full_screen_over(&world, &[unplaced]));
    assert_eq!(answer, Ok(false));
    expect_one(&events, "[full-screen]");
    assert_eq!(full_screen_over(&world, &[unplaced, placed]), Ok(true));
}

#[test]
fn a_missing_port_or_monitor_table_is_a_failure() {
    let (mut world, _os) = covered_world();
    let ghost = [ghost_window(&mut world, on_left())];

    insert_monitors(&mut world, &[]);
    assert_eq!(
        full_screen_over(&world, &ghost),
        Err(FullScreenUnreadable::NoMonitors),
        "0 台"
    );
    insert_monitors(&mut world, &monitors());
    world.remove_resource::<MonitorDpiTable>();
    assert_eq!(
        full_screen_over(&world, &ghost),
        Err(FullScreenUnreadable::NoMonitors),
        "拡大率の表が無い"
    );
    insert_monitors(&mut world, &monitors());
    world.remove_resource::<MonitorSnapshot>();
    assert_eq!(
        full_screen_over(&world, &ghost),
        Err(FullScreenUnreadable::NoMonitors),
        "作業領域の写しが無い"
    );
    insert_monitors(&mut world, &monitors());
    world.remove_non_send::<OtherWindows>();
    assert_eq!(
        full_screen_over(&world, &ghost),
        Err(FullScreenUnreadable::NoWindowPort)
    );
}
