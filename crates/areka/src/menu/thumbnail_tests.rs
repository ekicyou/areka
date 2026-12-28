//! 指している行に合わせて絵の窓を出し入れする系の決定論テスト（土台の代役・窓なしの World）。

use std::cell::RefCell;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use areka_emo_atlas::LoopCount;
use areka_placement::seat::GhostSeatId;
use areka_placement::test_support::with_com_initialized;
use areka_reactor::{FoundationState, ItemId, Outcome, PointedRow, ScreenRect, UnavailableReason};
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use wintf::WindowCreationFailed;
use wintf::ecs::widget::bitmap_source::{BoxedCommand, WintfTaskPool};
use wintf::ecs::{
    AlwaysClickThrough, BitmapSourceResource, Input, Monitor, Point, RectI, SizeI, WicCore,
    WindowHandle, WindowPos,
};

use super::load::{Loaded, Report};
use super::{PointKey, Step, ThumbnailDesk, arrive_at, follow, follow_at, step};
use crate::menu::captions::CaptionMap;
use crate::menu::reactor_show::{FakeFoundation, begin};
use crate::menu::trigger::{InFlightGuard, MenuOrigin, MenuRequest, ReadyMenu};
use crate::menu::{
    Frame, ItemBody, MenuItem, desk, plan, register_menu_poll, use_spawn_win32_for_test,
};
use crate::session_tests::events_named;

type Fake = Rc<RefCell<FakeFoundation>>;

/// 絵の在る 3 行（番号 1〜3・大きさはどれも違う）。
const A: u32 = 1;
const B: u32 = 2;
const C: u32 = 3;
const PICTURES: [(&str, u32, u32); 3] = [("a", 20, 10), ("b", 30, 40), ("c", 50, 20)];
/// 探すフォルダに絵の無い行。
const EMPTY: u32 = 4;
/// サムネイルの対象でない行。
const PLAIN: u32 = 5;

fn put_pictures() -> TempPath {
    let root = TempPath::new("thumbnail-desk");
    for (name, width, height) in PICTURES {
        std::fs::create_dir(root.child(name)).unwrap();
        image::RgbaImage::new(width, height)
            .save(root.child(name).join("thumbnail.png"))
            .unwrap();
    }
    root
}

fn put_screen(world: &mut World, (left, top, right, bottom): (i32, i32, i32, i32), dpi: u32) {
    let bounds = RectI {
        left,
        top,
        right,
        bottom,
    };
    world.spawn(Monitor {
        handle: left as isize,
        bounds,
        work_area: RectI {
            bottom: bottom - 40,
            ..bounds
        },
        dpi,
        is_primary: left == 0,
    });
}

/// 指せる土台と、100% の画面 1 枚と、絵を読む土台の在る World。
fn world() -> (World, Fake) {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    register_menu_poll(&mut world);
    use_spawn_win32_for_test(&mut world, |_, _| {});
    let fake = Rc::new(RefCell::new(FakeFoundation {
        state: FoundationState::Usable,
        outcome: None,
        opened: Vec::new(),
        closes: 0,
        releases: 0,
        shown: Vec::new(),
        settings: Vec::new(),
        refreshed: Vec::new(),
        pointed: None,
    }));
    world.insert_non_send(Rc::clone(&fake));
    world.insert_resource(WicCore::new().unwrap());
    // 1 本なら、仕事は渡した順に終わる。
    world.insert_resource(WintfTaskPool::with_threads(1));
    put_screen(&mut world, (0, 0, 1920, 1080), 96);
    (world, fake)
}

fn item(label: &str, body: ItemBody) -> MenuItem {
    MenuItem {
        label: label.to_owned(),
        caption_resource: None,
        enabled: true,
        checked: None,
        icon: None,
        body,
    }
}

fn open_menu(world: &mut World, root: &TempPath) {
    let rows = ["a", "b", "c", "empty"]
        .map(|name| {
            let body = ItemBody::Choice {
                action: Rc::new(|_, _| {}),
                thumbnail_dirs: vec![root.child(name)],
            };
            item(name, body)
        })
        .into_iter()
        .chain([item("plain", ItemBody::Action(Rc::new(|_, _| {})))])
        .collect();
    let list = item("ghosts", ItemBody::Submenu(rows));
    let raw = 0x1234 as *mut std::ffi::c_void;
    let entity = world.spawn(WindowHandle::from_raw(raw)).id();
    let flag = Rc::clone(&desk(world).in_flight);
    let ready = ReadyMenu {
        request: MenuRequest {
            scope: 0,
            seat: GhostSeatId::FIRST,
            origin: MenuOrigin::Window {
                entity,
                hwnd: crate::handle_from_raw(raw),
            },
            screen_pos: (0, 0),
        },
        plan: plan::build(vec![(Frame::Ghost, list)], &CaptionMap::default()),
        guard: InFlightGuard::engage(&flag),
    };
    begin(world, ready);
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRect {
    ScreenRect {
        left,
        top,
        right,
        bottom,
    }
}

/// 親の段と、その右に開いた子の段。行は子の段に在る。
fn row(id: u32, top: i32) -> Option<PointedRow> {
    Some(PointedRow {
        id: ItemId(id),
        row: rect(210, top, 390, top + 30),
        stages: vec![rect(0, 0, 200, 500), rect(200, 0, 400, 500)],
    })
}

type Shown = (Entity, Point, SizeI);

fn thumbnails(world: &mut World) -> Vec<Shown> {
    world
        .query_filtered::<(Entity, &WindowPos), With<AlwaysClickThrough>>()
        .iter(world)
        .map(|(entity, pos)| (entity, pos.position.unwrap(), pos.size.unwrap()))
        .collect()
}

fn tick(world: &mut World) -> Vec<Shown> {
    world.run_schedule(Input);
    thumbnails(world)
}

/// 走っている仕事が終わるのを待ち、届いた命令を当てずに返す。
fn arrivals(world: &World) -> Vec<BoxedCommand> {
    let pool = world.resource::<WintfTaskPool>();
    let (done, wait) = mpsc::channel();
    pool.spawn(move |_| async move { done.send(()).unwrap() });
    wait.recv_timeout(Duration::from_secs(60))
        .expect("the pool runs every job");
    pool.drain_commands()
}

/// 届いた命令を当てて、出ている窓を返す。
fn deliver(world: &mut World, commands: Vec<BoxedCommand>) -> Vec<Shown> {
    for command in commands {
        command(world);
    }
    thumbnails(world)
}

/// 仕事が 1 つだけ届くのを確かめて当てる。
#[track_caller]
fn deliver_one(world: &mut World) -> Vec<Shown> {
    let commands = arrivals(world);
    assert_eq!(commands.len(), 1, "one job at a time");
    deliver(world, commands)
}

/// `id` の絵 1 つだけが、行の段の右端に、行の上端をそろえて出ていること。窓の実体を返す。
#[track_caller]
fn assert_only(shown: &[Shown], id: u32, top: i32) -> Entity {
    let (_, width, height) = PICTURES[id as usize - 1];
    let size = SizeI::new(width as i32, height as i32);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!((shown[0].1, shown[0].2), (Point { x: 400, y: top }, size));
    shown[0].0
}

/// 窓も、読んだ絵も、走っている仕事も無いこと。
#[track_caller]
fn assert_nothing_kept(world: &mut World) {
    assert_eq!(thumbnails(world), []);
    let mut pictures = world.query::<&BitmapSourceResource>();
    assert_eq!(pictures.iter(world).count(), 0);
    assert_eq!(arrivals(world).len(), 0);
    let desk = world.resource::<ThumbnailDesk>();
    assert!(desk.arrived.is_none());
    assert!(!desk.loading);
}

#[test]
fn only_another_row_changes_what_is_shown() {
    let key = |menu, item| Some(PointKey { menu, item });
    for (before, now, target, expected) in [
        (None, None, false, Step::Keep),
        (key(1, 2), key(1, 2), true, Step::Keep),
        (key(1, 2), key(1, 2), false, Step::Keep),
        (None, key(1, 2), true, Step::Load),
        (key(1, 2), key(1, 3), true, Step::Load),
        (key(1, 2), key(2, 2), true, Step::Load),
        (key(1, 2), key(1, 3), false, Step::Clear),
        (key(1, 2), None, false, Step::Clear),
    ] {
        assert_eq!(step(before, now, target), expected, "{before:?} {now:?}");
    }
}

#[test]
fn the_picture_of_the_pointed_row_comes_and_goes_with_it() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        assert_eq!(tick(&mut world), []);

        fake.borrow_mut().pointed = row(A, 50);
        assert_eq!(tick(&mut world), [], "nothing is shown before it is read");
        let (first, events) = capture(|| deliver_one(&mut world));
        let a = assert_only(&first, A, 50);
        let logged = events_named(&events, "menu_thumbnail_shown");
        assert_eq!(logged.len(), 1, "{events:?}");
        let path = root.child("a").join("thumbnail.png");
        assert_eq!(logged[0].field("path"), path.to_str());
        assert_eq!(tick(&mut world), first);
        assert_eq!(arrivals(&world).len(), 0, "a shown row is not read again");

        fake.borrow_mut().pointed = row(B, 80);
        let (between, events) = capture(|| tick(&mut world));
        assert_eq!(between, []);
        assert_eq!(events_named(&events, "menu_thumbnail_hidden").len(), 1);
        let b = assert_only(&deliver_one(&mut world), B, 80);
        assert_ne!(a, b);

        fake.borrow_mut().pointed = None;
        assert_eq!(tick(&mut world), []);
        assert_nothing_kept(&mut world);
    });
}

#[test]
fn a_row_without_a_picture_clears_the_one_before() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        for (id, jobs) in [(PLAIN, 0), (EMPTY, 1)] {
            fake.borrow_mut().pointed = row(A, 50);
            tick(&mut world);
            assert_only(&deliver_one(&mut world), A, 50);

            fake.borrow_mut().pointed = row(id, 80);
            let (left, events) = capture(|| {
                assert_eq!(tick(&mut world), []);
                let commands = arrivals(&world);
                assert_eq!(commands.len(), jobs, "{id}");
                deliver(&mut world, commands)
            });
            assert_eq!(left, []);
            assert!(!events.iter().any(|e| e.level == tracing::Level::WARN));
        }
    });
}

#[test]
fn a_picture_that_comes_after_the_row_changed_is_dropped_and_the_new_row_is_read() {
    with_com_initialized(|| {
        let root = put_pictures();
        for arrives_first in [true, false] {
            let (mut world, fake) = world();
            open_menu(&mut world, &root);
            fake.borrow_mut().pointed = row(A, 50);
            tick(&mut world);
            let late = arrivals(&world);
            assert_eq!(late.len(), 1);

            fake.borrow_mut().pointed = row(B, 80);
            let (left, events) = capture(|| {
                if arrives_first {
                    deliver(&mut world, late);
                    tick(&mut world)
                } else {
                    tick(&mut world);
                    deliver(&mut world, late)
                }
            });
            assert_eq!(left, [], "arrives_first={arrives_first}");
            assert_eq!(events_named(&events, "menu_thumbnail_dropped").len(), 1);

            assert_only(&deliver_one(&mut world), B, 80);
        }
    });
}

#[test]
fn only_the_last_of_three_quick_rows_is_read() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        // 仕事を走らせずに止めておく。
        let (open, gate) = mpsc::channel::<()>();
        let pool = world.resource::<WintfTaskPool>();
        pool.spawn(move |_| async move { gate.recv().unwrap() });
        for (id, top) in [(A, 50), (B, 80), (A, 50), (C, 110)] {
            fake.borrow_mut().pointed = row(id, top);
            assert_eq!(tick(&mut world), []);
        }
        open.send(()).unwrap();

        assert_eq!(deliver_one(&mut world), []);
        assert_only(&deliver_one(&mut world), C, 110);
        assert_eq!(arrivals(&world).len(), 0);
    });
}

#[test]
fn closing_removes_the_picture() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        fake.borrow_mut().pointed = row(A, 50);
        tick(&mut world);
        assert_only(&deliver_one(&mut world), A, 50);

        fake.borrow_mut().outcome = Some(Outcome::Dismissed);
        assert_eq!(tick(&mut world), []);
        assert_nothing_kept(&mut world);
    });
}

#[test]
fn a_picture_that_comes_as_the_menu_closes_is_not_kept() {
    with_com_initialized(|| {
        let root = put_pictures();
        for arrives_first in [true, false] {
            let (mut world, fake) = world();
            open_menu(&mut world, &root);
            fake.borrow_mut().pointed = row(A, 50);
            tick(&mut world);
            let late = arrivals(&world);
            assert_eq!(late.len(), 1);

            fake.borrow_mut().outcome = Some(Outcome::Dismissed);
            if arrives_first {
                deliver(&mut world, late);
                tick(&mut world);
            } else {
                tick(&mut world);
                deliver(&mut world, late);
            }
            assert_nothing_kept(&mut world);
        }
    });
}

#[test]
fn the_same_item_number_in_the_next_menu_is_another_row() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        fake.borrow_mut().pointed = row(A, 50);
        tick(&mut world);
        let first = assert_only(&deliver_one(&mut world), A, 50);

        // 閉じた刻みのうちに次のメニューが開く。
        desk(&mut world).open = None;
        open_menu(&mut world, &root);
        assert_eq!(tick(&mut world), []);
        let second = assert_only(&deliver_one(&mut world), A, 50);
        assert_ne!(second, first);
    });
}

#[test]
fn a_moved_row_takes_its_window_along() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        fake.borrow_mut().pointed = row(C, 50);
        tick(&mut world);
        let window = assert_only(&deliver_one(&mut world), C, 50);

        fake.borrow_mut().pointed = row(C, 60);
        let moved = tick(&mut world);
        assert_eq!(assert_only(&moved, C, 60), window);

        // 行と段の高さだけが変わり、置く所は同じ。
        let mut taller = row(C, 60).unwrap();
        taller.row.bottom += 10;
        taller.stages[1].bottom += 100;
        fake.borrow_mut().pointed = Some(taller);
        let (same, events) = capture(|| tick(&mut world));
        assert_eq!(same, moved);
        assert_eq!(events_named(&events, "menu_thumbnail_pointed").len(), 1);
        assert_eq!(events_named(&events, "menu_thumbnail_moved").len(), 0);

        // 左右に 30 px ずつしか空いていない段では、縮めた大きさで出し直す。
        let mut wide = row(C, 60).unwrap();
        wide.stages = vec![rect(30, 0, 1890, 500)];
        fake.borrow_mut().pointed = Some(wide);
        let narrow = tick(&mut world);
        assert_eq!(narrow.len(), 1);
        assert_eq!(narrow[0].1, Point { x: 1890, y: 60 });
        assert_eq!(narrow[0].2, SizeI::new(30, 12));
        assert_eq!(arrivals(&world).len(), 0, "the same row is not read again");
    });
}

#[test]
fn a_picture_is_placed_by_where_its_row_is_when_it_comes() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        fake.borrow_mut().pointed = row(A, 50);
        tick(&mut world);
        let commands = arrivals(&world);

        fake.borrow_mut().pointed = row(A, 90);
        let shown = deliver(&mut world, commands);
        assert_only(&shown, A, 90);
        assert_eq!(tick(&mut world), shown);
    });
}

#[test]
fn a_row_outside_every_stage_has_no_window_until_it_comes_back() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);

        let ((), events) = capture(|| {
            fake.borrow_mut().pointed = row(A, 600);
            tick(&mut world);
            assert_eq!(deliver_one(&mut world), []);

            fake.borrow_mut().pointed = row(A, 50);
            assert_only(&tick(&mut world), A, 50);

            fake.borrow_mut().pointed = row(A, -100);
            assert_eq!(tick(&mut world), []);

            fake.borrow_mut().pointed = row(A, 70);
            assert_only(&tick(&mut world), A, 70);
        });
        assert!(!events.iter().any(|e| e.level == tracing::Level::WARN));
        assert_eq!(arrivals(&world).len(), 0, "the picture is read once");
    });
}

#[test]
fn the_screen_under_the_row_decides_the_size() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        put_screen(&mut world, (-1920, 0, 0, 1080), 144);
        open_menu(&mut world, &root);
        let at = |left: i32| {
            Some(PointedRow {
                id: ItemId(A),
                row: rect(left + 10, 50, left + 190, 80),
                stages: vec![rect(left, 0, left + 200, 500)],
            })
        };
        fake.borrow_mut().pointed = at(-1800);
        tick(&mut world);
        let shown = deliver_one(&mut world);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].1, Point { x: -1600, y: 50 });
        assert_eq!(shown[0].2, SizeI::new(30, 15));

        fake.borrow_mut().pointed = at(3000);
        assert_eq!(tick(&mut world), [], "no screen is there");
    });
}

#[test]
fn the_win32_menu_shows_no_thumbnail() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        let reason = UnavailableReason::RuntimeMissing;
        fake.borrow_mut().state = FoundationState::Unavailable(reason);
        fake.borrow_mut().pointed = row(A, 50);
        open_menu(&mut world, &root);
        assert_eq!(tick(&mut world), []);
        assert_eq!(arrivals(&world).len(), 0);
    });
}

/// `delays_ms` のコマの、行 A の絵と同じ大きさの絵。
fn moving_report(world: &World, delays_ms: &[u32], loop_count: LoopCount) -> Report {
    let wic = world.resource::<WicCore>();
    let make = |_| BitmapSourceResource::from_pbgra(wic, 20, 10, 80, &[0; 800]).unwrap();
    Report {
        path: Some(PathBuf::from("moving.png")),
        warnings: Vec::new(),
        loaded: Some(Loaded {
            size: (20, 10),
            frames: delays_ms.iter().map(make).collect(),
            delays_ms: delays_ms.to_vec(),
            loop_count,
        }),
    }
}

/// 走っている仕事の結果の代わりに `report` を `ms` に届ける。次に起きる時刻を返す。
fn deliver_instead(world: &mut World, report: Report, ms: i64) -> Option<dola::TimePoint> {
    drop(arrivals(world));
    let desk = world.resource::<ThumbnailDesk>();
    let generation = desk.generation.load(Ordering::Relaxed);
    arrive_at(world, generation, report, at_ms(ms))
}

/// 行 A の絵として `delays_ms` のコマの絵が 1000 ms に届いた World と、各コマの絵と、返った次の時刻。
struct Playing {
    world: World,
    fake: Fake,
    frames: Vec<BitmapSourceResource>,
    next: Option<dola::TimePoint>,
    _root: TempPath,
}

fn playing(delays_ms: &[u32], loop_count: LoopCount, top: i32) -> Playing {
    let root = put_pictures();
    let (mut world, fake) = world();
    open_menu(&mut world, &root);
    fake.borrow_mut().pointed = row(A, top);
    assert_eq!(follow_at(&mut world, at_ms(900)), None);
    let report = moving_report(&world, delays_ms, loop_count);
    let loaded = report.loaded.as_ref().unwrap();
    let frames = loaded
        .frames
        .iter()
        .map(|f| BitmapSourceResource::new(f.source().clone()))
        .collect();
    let next = deliver_instead(&mut world, report, 1000);
    Playing {
        world,
        fake,
        frames,
        next,
        _root: root,
    }
}

impl Playing {
    /// 出ている絵のコマの番号。窓が無ければ `None`。
    fn frame(&mut self) -> Option<usize> {
        let mut pictures = self.world.query::<&BitmapSourceResource>();
        let shown = pictures.iter(&self.world).next()?.source();
        self.frames.iter().position(|f| f.source() == shown)
    }

    /// `ms` の刻みの後に出ているコマと、次に起きる時刻。
    fn at(&mut self, ms: i64) -> (Option<usize>, Option<dola::TimePoint>) {
        let next = follow_at(&mut self.world, at_ms(ms));
        (self.frame(), next)
    }
}

fn laps(count: u32) -> LoopCount {
    LoopCount::Finite(NonZeroU32::new(count).unwrap())
}

#[test]
fn a_moving_picture_changes_frames_on_time_and_stops_after_its_last_lap() {
    with_com_initialized(|| {
        let mut p = playing(&[100, 50, 30], laps(2), 50);
        assert_eq!((p.frame(), p.next), (Some(0), Some(at_ms(1100))));
        for (ms, frame, next) in [
            (1099, 0, Some(1100)),
            (1100, 1, Some(1150)),
            (1150, 2, Some(1180)),
            (1180, 0, Some(1280)),
            // 刻みが遅れた分だけ飛ぶ。
            (1335, 2, Some(1360)),
            (1360, 2, None),
            (9000, 2, None),
        ] {
            assert_eq!(p.at(ms), (Some(frame), next.map(at_ms)), "{ms}");
        }
    });
}

#[test]
fn an_endless_picture_goes_back_to_its_first_frame() {
    with_com_initialized(|| {
        let mut p = playing(&[100, 50], LoopCount::Infinite, 50);
        assert_eq!(p.at(1000 + 150 * 1000), (Some(0), Some(at_ms(151_100))));
        assert_eq!(p.at(1000 + 150 * 1000 + 100).0, Some(1));
    });
}

#[test]
fn the_picture_is_swapped_only_when_the_frame_changes() {
    with_com_initialized(|| {
        // 2 枚目の待ち時間が 0 なので、1 周ごとに次の時刻が来ても 1 枚目のまま。
        let mut p = playing(&[100, 0], LoopCount::Infinite, 50);
        p.world.clear_trackers();
        assert_eq!(p.at(1100), (Some(0), Some(at_ms(1200))));
        let mut swapped = p
            .world
            .query_filtered::<Entity, Changed<BitmapSourceResource>>();
        assert_eq!(swapped.iter(&p.world).count(), 0);
    });
}

#[test]
fn a_window_made_again_for_the_same_picture_goes_on_from_the_elapsed_time() {
    with_com_initialized(|| {
        let mut p = playing(&[100, 100, 100], LoopCount::Infinite, 50);
        let before = thumbnails(&mut p.world)[0].0;
        // 一覧がスクロールして行が隠れている間は、起きる時刻を預けない。
        p.fake.borrow_mut().pointed = row(A, -100);
        assert_eq!(p.at(1100), (None, None));
        p.fake.borrow_mut().pointed = row(A, 70);
        assert_eq!(p.at(1250), (Some(2), Some(at_ms(1300))));

        // 左右に 10 px ずつしか空いていない段では、縮めた大きさで出し直す。
        let mut wide = row(A, 70).unwrap();
        wide.stages = vec![rect(10, 0, 1910, 500)];
        p.fake.borrow_mut().pointed = Some(wide);
        assert_eq!(p.at(1450), (Some(1), Some(at_ms(1500))));
        assert_ne!(thumbnails(&mut p.world)[0].0, before);
    });
}

#[test]
fn a_picture_that_comes_while_its_row_is_hidden_starts_when_it_is_first_shown() {
    with_com_initialized(|| {
        let mut p = playing(&[100, 100], laps(1), 600);
        assert_eq!((p.frame(), p.next), (None, None));
        p.fake.borrow_mut().pointed = row(A, 50);
        assert_eq!(p.at(5000), (Some(0), Some(at_ms(5100))));
    });
}

#[test]
fn nothing_wakes_the_tick_after_the_moving_picture_is_gone() {
    with_com_initialized(|| {
        let mut p = playing(&[100, 100], LoopCount::Infinite, 50);
        p.fake.borrow_mut().pointed = None;
        assert_eq!(p.at(1050), (None, None));
        assert_eq!(p.at(1100), (None, None));
        drop(p);

        let mut p = playing(&[0], laps(1), 50);
        assert_eq!((p.frame(), p.next), (Some(0), None));
        assert_eq!(p.at(2000), (Some(0), None));
    });
}

#[test]
fn a_picture_whose_delays_are_all_zero_stays_on_its_first_frame_with_a_warning() {
    with_com_initialized(|| {
        for (delays, warnings) in [(&[0, 0, 0][..], 1), (&[0], 0), (&[0, 10], 0)] {
            let (mut p, events) = capture(|| playing(delays, LoopCount::Infinite, 50));
            let logged = events_named(&events, "menu_thumbnail_no_delay");
            assert_eq!(logged.len(), warnings, "{delays:?}");
            if let Some(warning) = logged.first() {
                assert_eq!(warning.level, tracing::Level::WARN);
                assert_eq!(warning.field("path"), Some("moving.png"));
                assert_eq!(p.at(9000), (Some(0), None));

                let ((), events) = capture(|| {
                    point_and_read(&mut p.world, &p.fake, B);
                    p.fake.borrow_mut().pointed = row(A, 50);
                    follow_at(&mut p.world, at_ms(9100));
                    let again = moving_report(&p.world, delays, LoopCount::Infinite);
                    deliver_instead(&mut p.world, again, 9200);
                });
                assert_only(&thumbnails(&mut p.world), A, 50);
                assert_warned(&events, "menu_thumbnail_no_delay", &[]);
            }
        }
    });
}

#[test]
fn a_shown_moving_picture_leaves_its_next_time_with_the_waker() {
    use wintf::ecs::world::tick_waker::testing;
    with_com_initialized(|| {
        let mut p = playing(&[100, 100], LoopCount::Infinite, 50);
        let _guard = testing::lock();
        testing::clear();
        follow(&mut p.world);
        let margin = dola::TimeSpan::from_millis(100);
        assert!(testing::due_by(dola::now() + margin));
    });
}

/// `id` の行を指し、届いた結果を当てて、出ている窓を返す。
#[track_caller]
fn point_and_read(world: &mut World, fake: &Fake, id: u32) -> Vec<Shown> {
    fake.borrow_mut().pointed = row(id, 50);
    assert_eq!(tick(world), []);
    deliver_one(world)
}

/// 警告が `name` の物だけで、その `path` の欄が順に `paths` と同じこと。
#[track_caller]
fn assert_warned(events: &[CapturedEvent], name: &str, paths: &[Option<&str>]) {
    let warned: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .map(|e| (e.field_str("event"), e.field("path")))
        .collect();
    let expected: Vec<_> = paths.iter().map(|path| (Some(name), *path)).collect();
    assert_eq!(warned, expected);
}

/// 行 A の PNG を壊し、読める次の候補を隣に置く。壊したファイルを返す。
fn break_a(root: &TempPath) -> PathBuf {
    let broken = root.child("a").join("thumbnail.png");
    std::fs::rename(&broken, root.child("a").join("thumbnail.jpg")).unwrap();
    std::fs::write(&broken, b"not a picture").unwrap();
    broken
}

#[test]
fn an_unreadable_picture_is_warned_once_in_a_menu_and_the_other_rows_are_shown() {
    with_com_initialized(|| {
        let root = put_pictures();
        let broken = break_a(&root);
        let (mut world, fake) = world();
        let ((), events) = capture(|| {
            for _ in 0..2 {
                desk(&mut world).open = None;
                open_menu(&mut world, &root);
                for _ in 0..3 {
                    assert_eq!(point_and_read(&mut world, &fake, A), []);
                    assert_only(&point_and_read(&mut world, &fake, B), B, 50);
                    // どの行も指していない間を挟んでも、同じメニューである。
                    fake.borrow_mut().pointed = None;
                    assert_eq!(tick(&mut world), []);
                }
            }
        });
        let path = broken.to_str();
        assert_warned(&events, "menu_thumbnail_load_warning", &[path, path]);
        let warned = events_named(&events, "menu_thumbnail_load_warning");
        assert!(warned[0].field_str("reason").is_some_and(|r| !r.is_empty()));
    });
}

#[test]
fn a_warning_that_comes_after_the_row_changed_is_still_logged() {
    with_com_initialized(|| {
        let root = put_pictures();
        let broken = break_a(&root);
        for arrives_first in [true, false] {
            let (mut world, fake) = world();
            open_menu(&mut world, &root);
            fake.borrow_mut().pointed = row(A, 50);
            tick(&mut world);
            let late = arrivals(&world);

            fake.borrow_mut().pointed = row(B, 50);
            let (_, events) = capture(|| {
                if !arrives_first {
                    tick(&mut world);
                }
                deliver(&mut world, late)
            });
            assert_warned(&events, "menu_thumbnail_load_warning", &[broken.to_str()]);
            assert_only(&deliver_one(&mut world), B, 50);
        }
    });
}

#[test]
fn a_late_warning_of_the_closed_menu_does_not_silence_the_next_menu() {
    with_com_initialized(|| {
        let root = put_pictures();
        let broken = break_a(&root);
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        fake.borrow_mut().pointed = row(A, 50);
        tick(&mut world);
        let late = arrivals(&world);

        desk(&mut world).open = None;
        open_menu(&mut world, &root);
        let ((), events) = capture(|| {
            deliver(&mut world, late);
            deliver_one(&mut world);
        });
        let path = broken.to_str();
        assert_warned(&events, "menu_thumbnail_load_warning", &[path, path]);
    });
}

#[test]
fn each_reason_is_warned_once_and_a_shrunk_picture_is_shown() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        let ((), events) = capture(|| {
            for _ in 0..2 {
                fake.borrow_mut().pointed = row(A, 50);
                tick(&mut world);
                let mut report = moving_report(&world, &[0], LoopCount::Infinite);
                report.warnings = vec!["over the limit".to_owned(), "broken frame".to_owned()];
                deliver_instead(&mut world, report, 0);
                assert_only(&thumbnails(&mut world), A, 50);
                assert_only(&point_and_read(&mut world, &fake, B), B, 50);
            }
        });
        let path = Some("moving.png");
        assert_warned(&events, "menu_thumbnail_load_warning", &[path, path]);
    });
}

#[test]
fn a_job_that_panicked_leaves_a_warning_without_a_path_and_the_next_row_is_shown() {
    with_com_initialized(|| {
        let root = put_pictures();
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        fake.borrow_mut().pointed = row(A, 50);
        tick(&mut world);
        let report = Report {
            warnings: vec!["panicked".to_owned()],
            ..Report::default()
        };
        let (_, events) = capture(|| deliver_instead(&mut world, report, 0));
        assert_warned(&events, "menu_thumbnail_load_warning", &[None]);
        assert_eq!(thumbnails(&mut world), []);
        assert_only(&point_and_read(&mut world, &fake, B), B, 50);
    });
}

#[test]
fn a_window_that_could_not_be_created_is_removed_and_warned_once() {
    with_com_initialized(|| {
        let root = put_pictures();
        let path = root.child("a").join("thumbnail.png");
        let (mut world, fake) = world();
        open_menu(&mut world, &root);
        let ((), events) = capture(|| {
            for _ in 0..2 {
                let window = assert_only(&point_and_read(&mut world, &fake, A), A, 50);
                world.entity_mut(window).insert(WindowCreationFailed);
                assert_eq!(tick(&mut world), [], "the row itself did not change");
                fake.borrow_mut().pointed = row(A, 60);
                assert_eq!(tick(&mut world), []);
                assert_nothing_kept(&mut world);

                assert_only(&point_and_read(&mut world, &fake, B), B, 50);
            }
        });
        assert_warned(&events, "menu_thumbnail_window_failed", &[path.to_str()]);
    });
}

#[test]
fn a_window_failure_is_warned_even_when_the_row_changes_in_the_same_tick() {
    with_com_initialized(|| {
        let root = put_pictures();
        let path = root.child("a").join("thumbnail.png");
        for next in [row(B, 50), None] {
            let (mut world, fake) = world();
            open_menu(&mut world, &root);
            let window = assert_only(&point_and_read(&mut world, &fake, A), A, 50);
            world.entity_mut(window).insert(WindowCreationFailed);
            fake.borrow_mut().pointed = next;
            let (left, events) = capture(|| tick(&mut world));
            assert_eq!(left, []);
            assert_warned(&events, "menu_thumbnail_window_failed", &[path.to_str()]);
        }
    });
}

#[test]
fn a_row_on_no_screen_is_warned_once_and_the_next_row_is_shown() {
    with_com_initialized(|| {
        let root = put_pictures();
        let path = root.child("a").join("thumbnail.png");
        let (mut world, fake) = world();
        let mut screens = world.query_filtered::<Entity, With<Monitor>>();
        let screen = screens.single(&world).unwrap();
        world.despawn(screen);
        open_menu(&mut world, &root);
        let ((), events) = capture(|| {
            assert_eq!(point_and_read(&mut world, &fake, A), []);
            for top in [60, 70] {
                fake.borrow_mut().pointed = row(A, top);
                assert_eq!(tick(&mut world), []);
            }
        });
        assert_warned(&events, "menu_thumbnail_no_screen", &[path.to_str()]);

        put_screen(&mut world, (0, 0, 1920, 1080), 96);
        assert_only(&point_and_read(&mut world, &fake, B), B, 50);
    });
}

#[test]
fn a_row_with_no_place_for_its_picture_is_noted_once_without_a_warning() {
    with_com_initialized(|| {
        let root = put_pictures();
        let stages = [
            // 一覧がスクロールして、行がどの段にも見えていない。
            rect(200, 700, 400, 800),
            // 段が画面の幅いっぱいで、左右に空きが無い。
            rect(0, 0, 1920, 500),
        ];
        for stage in stages {
            let (mut world, fake) = world();
            open_menu(&mut world, &root);
            let ((), events) = capture(|| {
                for top in [50, 60, 70] {
                    let mut hidden = row(A, top).unwrap();
                    hidden.stages = vec![stage];
                    fake.borrow_mut().pointed = Some(hidden);
                    assert_eq!(tick(&mut world), []);
                    let commands = arrivals(&world);
                    assert_eq!(deliver(&mut world, commands), []);
                }
            });
            assert_warned(&events, "", &[]);
            let noted = events_named(&events, "menu_thumbnail_unplaced");
            assert_eq!(noted.len(), 1, "{events:?}");
            assert_eq!(noted[0].level, tracing::Level::DEBUG);
        }
    });
}
