//! コピーのメニューの決定論テスト（土台の代役・Win32 の差し替え口・偽のクリップボード）。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use areka_input::{MouseWiring, RegionSource};
use areka_kanade::KanadeMsg;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, forget_seat, put_in_seat_map};
use areka_reactor::{
    FoundationState, ItemId, MenuEntry, Outcome, PartDescription, ScreenPoint, UnavailableReason,
};
use areka_runtime::hit_region::HitRegion;
use areka_runtime::hold::is_held;
use bevy_ecs::prelude::Resource;
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;
use wintf::ecs::drag::{DragState, end_dragging, start_preparing, update_drag_state};
use wintf::ecs::pointer::ButtonReleased;
use wintf::ecs::{Point, WindowHandle};

use super::*;
use crate::bindings::{E_FAIL, HWND};
use crate::menu::plan::PlanEntry;
use crate::menu::reactor_show::{FakeFoundation, poll_menu_outcome};
use crate::menu::trigger::{act, ask, record_result};
use crate::menu::{
    MenuWiring, use_spawn_win32_for_test, use_to_screen_for_test, use_write_clipboard_for_test,
};
use crate::session_tests::events_named;

const RAW_WINDOW: usize = 0x1234;
const SCOPE: u32 = 1;

#[derive(Resource, Default)]
struct Written(Vec<String>);

type Spawned = Vec<ReadyMenu>;

struct Fixture {
    world: World,
    fake: Rc<RefCell<FakeFoundation>>,
    window: Entity,
    seat: GhostSeatId,
    kanade: Receiver<KanadeMsg>,
}

fn record_text(world: &mut World, text: &str) -> windows_core::Result<()> {
    world.resource_mut::<Written>().0.push(text.to_owned());
    Ok(())
}

fn refuse_text(_: &mut World, _: &str) -> windows_core::Result<()> {
    Err(E_FAIL.into())
}

fn record_spawn(world: &mut World, ready: ReadyMenu) {
    world.non_send_mut::<Spawned>().push(ready);
}

fn to_screen(hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    assert_eq!(
        hwnd,
        crate::handle_from_raw(RAW_WINDOW as *mut std::ffi::c_void)
    );
    Some((x + 1000, y + 2000))
}

fn no_region(scope: u32, x: i64, y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: None,
        surface_point: (x, y),
    }
}

fn fixture(state: FoundationState) -> Fixture {
    let mut world = World::new();
    world.init_resource::<Written>();
    world.insert_non_send::<Spawned>(Vec::new());
    use_spawn_win32_for_test(&mut world, record_spawn);
    use_to_screen_for_test(&mut world, to_screen);
    use_write_clipboard_for_test(&mut world, record_text);
    let fake = Rc::new(RefCell::new(FakeFoundation {
        state,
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
    let names = GhostSeatNames {
        name: "A".to_owned(),
        sakura_name: "s".to_owned(),
    };
    let seat = GhostSeatIndex::allocate(&mut world, names).0;
    let (tx, kanade) = channel();
    put_in_seat_map(
        &mut world,
        seat,
        MouseWiring::new(tx.clone(), RegionSource::Mock(no_region)),
    );
    put_in_seat_map(&mut world, seat, MenuWiring::new(tx));
    let window = world
        .spawn(WindowHandle::from_raw(RAW_WINDOW as *mut std::ffi::c_void))
        .id();
    Fixture {
        world,
        fake,
        window,
        seat,
        kanade,
    }
}

impl Fixture {
    fn open(&mut self, candidates: &[&str]) -> bool {
        let state = PointerState {
            client_point: Point { x: 30, y: 40 },
            released: ButtonReleased {
                right: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let candidates = candidates.iter().map(|c| c.to_string()).collect();
        open(
            &mut self.world,
            self.window,
            &state,
            self.seat,
            SCOPE,
            candidates,
        )
    }

    fn finish(&mut self, outcome: Outcome) {
        self.fake.borrow_mut().outcome = Some(outcome);
        poll_menu_outcome(&mut self.world);
    }

    fn written(&self) -> &[String] {
        &self.world.resource::<Written>().0
    }

    fn in_flight(&mut self) -> bool {
        desk(&mut self.world).in_flight.get()
    }

    fn take_spawned(&mut self) -> Spawned {
        std::mem::take(&mut *self.world.non_send_mut::<Spawned>())
    }

    /// 開かずに断り、理由を 1 行だけ残す。
    fn assert_refused(&mut self, reason: &str) {
        let opened_before = self.fake.borrow().opened.len();
        let (opened, events) = capture(|| self.open(&["a"]));
        assert!(!opened);
        assert_eq!(self.fake.borrow().opened.len(), opened_before);
        assert!(self.take_spawned().is_empty());
        let ignored = events_named(&events, "link_menu_ignored");
        assert_eq!(ignored.len(), 1, "{events:?}");
        assert_eq!(ignored[0].level, Level::TRACE);
        assert_eq!(ignored[0].field_str("reason"), Some(reason));
    }
}

fn item(id: u32, label: &str) -> PlanEntry {
    PlanEntry::Item {
        id,
        label: label.to_owned(),
        enabled: true,
        checked: false,
        icon: None,
    }
}

fn assert_nowhere(events: &[CapturedEvent], secret: &str) {
    assert!(!format!("{events:?}").contains(secret), "{events:?}");
}

/// ドラッグの状態を待機へ戻す（テストが途中で落ちても必ず戻す）。
struct ResetDragState;

impl Drop for ResetDragState {
    fn drop(&mut self) {
        end_dragging(Point { x: 0, y: 0 }, true);
        update_drag_state(|state| *state = DragState::Idle);
    }
}

#[test]
fn forty_clusters_are_shown_whole_and_the_forty_first_is_cut() {
    let forty = "あ".repeat(40);
    assert_eq!(item_label(&forty), format!("コピー: {forty}"));
    assert_eq!(item_label(&"あ".repeat(41)), format!("コピー: {forty}…"));
}

#[test]
fn an_emoji_of_several_scalars_is_one_character_and_is_never_split() {
    let family = "👨\u{200D}👩\u{200D}👧";
    let forty = format!("{}{family}", "a".repeat(39));
    assert_eq!(item_label(&forty), format!("コピー: {forty}"));
    assert_eq!(
        item_label(&format!("{forty}{family}")),
        format!("コピー: {forty}…")
    );
}

#[test]
fn line_breaks_and_tabs_become_one_space_each() {
    assert_eq!(item_label("a\r\nb\nc\rd\te\n\nf"), "コピー: a b c d e  f");
}

#[test]
fn a_crlf_counts_as_one_of_the_forty_characters() {
    let text = format!("{}\r\nb", "a".repeat(38));
    assert_eq!(item_label(&text), format!("コピー: {} b", "a".repeat(38)));
}

#[test]
fn ampersands_are_escaped_after_the_cut() {
    assert_eq!(item_label("?a=1&b=2"), "コピー: ?a=1&&b=2");
    assert_eq!(
        item_label(&"&".repeat(41)),
        format!("コピー: {}…", "&".repeat(80))
    );
}

#[test]
fn candidates_become_items_in_order_at_the_released_point() {
    let mut f = fixture(FoundationState::Usable);

    let (opened, events) = capture(|| f.open(&["https://a.example/?x&y", "manual.pdf"]));

    assert!(opened);
    let fake = f.fake.borrow();
    assert_eq!(fake.opened.len(), 1);
    assert_eq!(fake.opened[0].0, ScreenPoint { x: 1030, y: 2040 });
    let PartDescription::Menu(menu) = &fake.opened[0].1 else {
        panic!("メニューを期待: {:?}", fake.opened[0].1);
    };
    let labels: Vec<_> = menu
        .entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Item(item) => (item.id, item.label.text.as_str(), item.enabled),
            other => panic!("項目を期待: {other:?}"),
        })
        .collect();
    assert_eq!(
        labels,
        [
            (ItemId(1), "コピー: https://a.example/?x&y", true),
            (ItemId(2), "コピー: manual.pdf", true),
        ]
    );
    let shown = events_named(&events, "menu_shown");
    assert_eq!(shown.len(), 1, "{events:?}");
    assert_eq!(shown[0].field_str("origin"), Some("link"));
    assert_eq!(shown[0].field("scope"), Some("1"));
}

#[test]
fn nothing_is_sent_to_the_ghost_from_opening_to_copying() {
    let mut f = fixture(FoundationState::Usable);
    assert!(f.open(&["a"]));
    f.finish(Outcome::Selected(ItemId(1)));

    assert_eq!(f.written(), ["a"]);
    assert!(f.kanade.try_recv().is_err());
}

#[test]
fn input_is_held_while_the_menu_is_open() {
    let mut f = fixture(FoundationState::Usable);
    assert!(f.open(&["a"]));
    assert!(is_held());
    assert!(f.in_flight());

    f.finish(Outcome::Dismissed);

    assert!(!is_held());
    assert!(!f.in_flight());
}

#[test]
fn it_does_not_open_while_the_left_button_is_held() {
    let mut f = fixture(FoundationState::Usable);
    let _reset = ResetDragState;
    start_preparing(
        f.window,
        Point { x: 0, y: 0 },
        WindowHandle::from_raw(std::ptr::null_mut()),
    );

    f.assert_refused("dragging");
    assert!(!f.in_flight());

    end_dragging(Point { x: 0, y: 0 }, false);
    assert!(f.open(&["a"]), "左を離した後は開く");
}

#[test]
fn it_does_not_open_over_an_open_menu() {
    let mut f = fixture(FoundationState::Usable);
    assert!(f.open(&["first"]));

    f.assert_refused("menu in flight");

    f.finish(Outcome::Selected(ItemId(1)));
    assert_eq!(f.written(), ["first"]);
}

#[test]
fn it_does_not_open_while_the_context_menu_waits_for_its_reply() {
    let mut f = fixture(FoundationState::Usable);
    let request = MenuRequest {
        scope: SCOPE,
        seat: f.seat,
        origin: MenuOrigin::Link,
        screen_pos: (0, 0),
    };
    assert!(ask(&mut f.world, request, Instant::now()));

    f.assert_refused("menu in flight");
    assert!(f.in_flight(), "先の問い合わせは残る");
}

#[test]
fn it_does_not_open_when_the_point_cannot_be_mapped() {
    let mut f = fixture(FoundationState::Usable);
    use_to_screen_for_test(&mut f.world, |_, _, _| None);
    f.assert_refused("client_to_screen failed");
    assert!(!f.in_flight());
}

#[test]
fn it_does_not_open_from_a_window_without_a_handle() {
    let mut f = fixture(FoundationState::Usable);
    f.world.entity_mut(f.window).remove::<WindowHandle>();
    f.assert_refused("no window handle");
    assert!(!f.in_flight());
}

#[test]
fn without_the_runtime_the_same_items_go_to_win32_without_the_guide_and_copy() {
    let reason = UnavailableReason::RuntimeMissing;
    let mut f = fixture(FoundationState::Unavailable(reason));

    assert!(f.open(&["a&b", "c"]));

    assert!(f.fake.borrow().opened.is_empty());
    assert_win32_menu_copies(&mut f);
}

#[test]
fn a_failed_winui_menu_goes_to_win32_with_the_same_items_and_copies() {
    for outcome in [
        Outcome::Failed { detail: "x".into() },
        Outcome::Unavailable(UnavailableReason::RuntimeMissing),
    ] {
        let mut f = fixture(FoundationState::Usable);
        assert!(f.open(&["a&b", "c"]));
        assert_eq!(f.fake.borrow().opened.len(), 1);

        f.finish(outcome);

        assert_win32_menu_copies(&mut f);
    }
}

/// 候補 `a&b`・`c` のメニューが Win32 の道へ 1 枚渡り、2 つ目を選ぶとその全文が書かれる。
fn assert_win32_menu_copies(f: &mut Fixture) {
    let mut spawned = f.take_spawned();
    assert_eq!(spawned.len(), 1);
    let ready = spawned.remove(0);
    assert_eq!(
        ready.plan.entries,
        [item(1, "コピー: a&&b"), item(2, "コピー: c")]
    );
    assert_eq!(ready.request.screen_pos, (1030, 2040));
    assert_eq!(ready.request.origin, MenuOrigin::Link);

    let selected = record_result(&ready.request, &ready.plan, Ok(Some(2)));
    act(&mut f.world, &ready.request, selected);

    assert_eq!(f.written(), ["c"]);
}

#[test]
fn the_chosen_item_is_written_once_in_full() {
    let text = format!("{}\r\n\t&終わり", "長".repeat(60));
    let mut f = fixture(FoundationState::Usable);
    assert!(f.open(&["other", &text]));

    f.finish(Outcome::Selected(ItemId(2)));
    poll_menu_outcome(&mut f.world);

    assert_eq!(f.written(), [text]);
}

#[test]
fn a_dismissed_menu_writes_nothing() {
    let mut f = fixture(FoundationState::Usable);
    assert!(f.open(&["a"]));
    f.finish(Outcome::Dismissed);
    assert!(f.written().is_empty());
}

#[test]
fn it_stays_open_and_copies_after_the_window_and_the_seat_are_gone() {
    let mut f = fixture(FoundationState::Usable);
    assert!(f.open(&["https://example.com/"]));

    f.world.despawn(f.window);
    forget_seat(&mut f.world, f.seat);
    poll_menu_outcome(&mut f.world);
    assert_eq!(f.fake.borrow().closes, 0);
    assert!(f.in_flight());

    f.finish(Outcome::Selected(ItemId(1)));

    assert_eq!(f.written(), ["https://example.com/"]);
}

#[test]
fn a_failed_write_is_one_error_and_the_next_menu_still_works() {
    let mut f = fixture(FoundationState::Usable);
    use_write_clipboard_for_test(&mut f.world, refuse_text);
    assert!(f.open(&["a"]));

    let ((), events) = capture(|| f.finish(Outcome::Selected(ItemId(1))));

    let failed = events_named(&events, "link_copy_failed");
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].level, Level::ERROR);
    assert_eq!(failed[0].field("hresult"), Some("0x80004005"));
    assert!(failed[0].field("error").is_some_and(|e| !e.is_empty()));
    assert!(events_named(&events, "link_copied").is_empty());
    assert!(!f.in_flight());
    assert!(!is_held());

    use_write_clipboard_for_test(&mut f.world, record_text);
    assert!(f.open(&["b"]));
    f.finish(Outcome::Selected(ItemId(1)));
    assert_eq!(f.written(), ["b"]);
}

#[test]
fn a_copy_is_recorded_with_its_length_only() {
    let mut f = fixture(FoundationState::Usable);
    assert!(f.open(&["秘密の👨\u{200D}👩\u{200D}👧"]));

    let ((), events) = capture(|| f.finish(Outcome::Selected(ItemId(1))));

    let copied = events_named(&events, "link_copied");
    assert_eq!(copied.len(), 1, "{events:?}");
    assert_eq!(copied[0].level, Level::INFO);
    assert_eq!(copied[0].field("chars"), Some("4"));
}

#[test]
fn the_text_appears_in_no_log_line_on_any_path() {
    const SECRET: &str = "himitsu";
    for write in [record_text, refuse_text] {
        for state in [
            FoundationState::Usable,
            FoundationState::Unavailable(UnavailableReason::RuntimeMissing),
        ] {
            let mut f = fixture(state);
            use_write_clipboard_for_test(&mut f.world, write);
            let ((), events) = capture(|| {
                assert!(f.open(&[SECRET]));
                assert!(!f.open(&[SECRET]));
                if let Some(ready) = f.take_spawned().pop() {
                    let selected = record_result(&ready.request, &ready.plan, Ok(Some(1)));
                    act(&mut f.world, &ready.request, selected);
                } else {
                    f.finish(Outcome::Selected(ItemId(1)));
                }
            });
            assert_eq!(events_named(&events, "menu_selected").len(), 1);
            assert_nowhere(&events, SECRET);
        }
    }
}
