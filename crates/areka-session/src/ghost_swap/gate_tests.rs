//! ゴーストごとの門のテスト（待ち行列の出し入れの記録・鍵の寿命・進行役を起こす時）。

use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicUsize, Ordering};

use areka_talk::{StartKind, StartTalk, TalkId};
use dola::TimePoint;
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, capture};

use super::super::GhostSwap;
use super::*;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::seat_roster::tests::seats;
use areka_interface::swap_board::board::{OCCUPANCY, SwitchCause, Turn};

thread_local! {
    static WAKES: Cell<usize> = const { Cell::new(0) };
    /// [`watched_clock`] を最後に読んだスレッドの、足場ごとの控え。
    static SHARED: RefCell<Option<Arc<AtomicUsize>>> = const { RefCell::new(None) };
}

fn count_wake() {
    WAKES.with(|w| w.set(w.get() + 1));
    let _ = SHARED.try_with(|shared| {
        if let Some(wakes) = &*shared.borrow() {
            wakes.fetch_add(1, Ordering::SeqCst);
        }
    });
}

/// `now` を読む時計と、その時計を読む門（dispatcher のスレッドに在る物も）が刻みを起こした数。
///
/// 門は起こす前に同じスレッドで時計を読むので、並んで走るほかのテストの起こしは数に入らない。
pub(in crate::ghost_swap) fn watched_clock(
    now: &Arc<Mutex<TimePoint>>,
) -> (TalkClock, Arc<AtomicUsize>) {
    let _ = areka_actor::install_delivery_hook(count_wake);
    let wakes = Arc::<AtomicUsize>::default();
    let (now, shared) = (Arc::clone(now), Arc::clone(&wakes));
    let clock = TalkClock::new(Arc::new(move || {
        SHARED.with(|s| *s.borrow_mut() = Some(Arc::clone(&shared)));
        *now.lock().expect("時計")
    }));
    (clock, wakes)
}

/// `f` の間に、このスレッドが刻みを起こした数と記録。
fn watched<R>(f: impl FnOnce() -> R) -> (R, usize, Vec<CapturedEvent>) {
    let _ = areka_actor::install_delivery_hook(count_wake);
    let before = WAKES.with(Cell::get);
    let (answer, events) = capture(f);
    (answer, WAKES.with(Cell::get) - before, events)
}

/// 時刻を差し替えた置き場。
pub(in crate::ghost_swap) fn world_at(now: &Arc<Mutex<TimePoint>>) -> World {
    let mut world = World::new();
    super::super::install(&mut world);
    let now = Arc::clone(now);
    world.resource_mut::<GhostSwap>().clock =
        TalkClock::new(Arc::new(move || *now.lock().expect("時計")));
    world
}

/// 鍵を発行して席へ結び、起動を終えたことにする。
fn gate_at(world: &mut World, seat: GhostSeatId) -> Box<dyn TalkGate> {
    let gate = enroll(world).expect("置き場が在る");
    bind_pending(world, seat);
    crate::ghost_swap::boot_ended(world, seat);
    gate
}

/// 交代モードが入で、最初の席が表示中の 2 体。
fn pair(now: &Arc<Mutex<TimePoint>>) -> (World, [Box<dyn TalkGate>; 2], [GhostSeatId; 2]) {
    let mut world = world_at(now);
    board_of(&world).enter_remembered();
    let ids = [seats(2)[0], seats(2)[1]];
    let gates = ids.map(|seat| gate_at(&mut world, seat));
    (world, gates, ids)
}

fn board_of(world: &World) -> MutexGuard<'_, Board> {
    lock(&world.resource::<SwapBoard>().0)
}

pub(in crate::ghost_swap) fn start(talk_id: u64, ghost: &str, kind: StartKind) -> StartTalk {
    let mut start = StartTalk {
        kind,
        ..StartTalk::new(TalkId(talk_id), "x")
    };
    start.meta.runner.name = ghost.to_owned();
    start
}

/// 席の実行系と同じ鍵の門へ開始を尋ね、答えと、その間に門が刻みを起こした数を返す。
pub(in crate::ghost_swap) fn admit_at(
    world: &World,
    seat: GhostSeatId,
    start: &StartTalk,
) -> (Admission, usize) {
    let board = &world.resource::<SwapBoard>().0;
    let key = lock(board).key_at(seat).expect("結んだ鍵");
    // 落とすと、席の実行系が使っている鍵が退く。
    let gate = ManuallyDrop::new(SeatGate {
        board: Arc::clone(board),
        key,
        clock: world.resource::<GhostSwap>().clock.clone(),
        ghost: RefCell::default(),
    });
    let (answer, wakes, _) = watched(|| gate.admit(start));
    (answer, wakes)
}

/// 記録の欄の綴り（数の欄も読む・無い欄は `None`）。
pub(in crate::ghost_swap) fn fields<const N: usize>(
    event: &CapturedEvent,
    names: [&str; N],
) -> [Option<String>; N] {
    names.map(|name| {
        event
            .field_str(name)
            .or(event.field(name))
            .map(str::to_owned)
    })
}

pub(in crate::ghost_swap) fn some<const N: usize>(values: [&str; N]) -> [Option<String>; N] {
    values.map(|v| Some(v.to_owned()))
}

const START_FIELDS: [&str; 4] = ["seat", "ghost", "talk_id", "position"];

/// 持たれた開始は、席・ゴースト・番号・位置つきで記録され、番が変わっても変わらなくても 1 回だけ起こす。
#[test]
fn every_held_start_is_recorded_and_wakes_once() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let (mut world, [shown, hidden], [_, seat]) = pair(&now);
    let other = gate_at(&mut world, seats(3)[2]);

    let (answer, wakes, events) = watched(|| hidden.admit(&start(1, "B", StartKind::Replacing)));
    assert_eq!((answer, wakes), (Admission::Hold, 1));
    let queued = events_named(&events, "ghost_swap_queued");
    assert_eq!(queued.len(), 1);
    assert_eq!(
        fields(queued[0], START_FIELDS),
        some([&seat.to_string(), "B", "1", "1"])
    );

    // 番は先頭の持ち主のまま。
    let (answer, wakes, events) = watched(|| other.admit(&start(2, "C", StartKind::Replacing)));
    assert_eq!((answer, wakes), (Admission::Hold, 1));
    assert_eq!(
        fields(events_named(&events, "ghost_swap_queued")[0], ["position"]),
        some(["2"])
    );

    let (answer, wakes, events) = watched(|| hidden.admit(&start(3, "B", StartKind::WhenIdle)));
    assert_eq!((answer, wakes), (Admission::Hold, 1));
    let superseded = events_named(&events, "ghost_swap_superseded");
    assert_eq!(superseded.len(), 1);
    assert_eq!(
        fields(superseded[0], START_FIELDS),
        some([&seat.to_string(), "B", "1", "1"])
    );
    assert_eq!(fields(superseded[0], ["new_talk_id"]), some(["3"]));
    drop(shown);
}

/// 別のゴーストへの返事は、位置と捨てた番号つきで返事の列の記録だけを残す。
#[test]
fn held_answer_is_recorded_with_its_position_and_the_dropped_start() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let (_world, [_shown, hidden], [_, seat]) = pair(&now);
    let mut answer = start(2, "B", StartKind::WhenIdle);
    answer.meta.sender = areka_talk::TalkSender::Ghost("A".into());

    let (_, _, events) = watched(|| hidden.admit(&answer));
    let queued = events_named(&events, "ghost_swap_answer_queued");
    assert_eq!(queued.len(), 1);
    assert_eq!(
        fields(queued[0], START_FIELDS),
        some([&seat.to_string(), "B", "2", "1"])
    );
    assert_eq!(fields(queued[0], ["dropped"]), [None]);

    hidden.admit(&start(3, "B", StartKind::WhenIdle));
    answer.talk_id = TalkId(4);
    let (_, _, events) = watched(|| hidden.admit(&answer));
    assert_eq!(
        fields(
            events_named(&events, "ghost_swap_answer_queued")[0],
            ["dropped"]
        ),
        some(["3"])
    );
    assert!(events_named(&events, "ghost_swap_superseded").is_empty());
    assert!(events_named(&events, "ghost_swap_queued").is_empty());
}

/// 表示中のゴーストの再生中に隠れているゴーストの「置き換える」開始が持たれたら、番が変わらなくても
/// 1 回だけ起こす。通した開始は、番が変わらなければ起こさない。
#[test]
fn start_held_while_the_displayed_ghost_plays_wakes_once() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let (world, [shown, hidden], _) = pair(&now);
    shown.admit(&start(1, "A", StartKind::Replacing));

    let (answer, wakes, _) = watched(|| hidden.admit(&start(2, "B", StartKind::Replacing)));
    assert_eq!((answer, wakes), (Admission::Hold, 1));
    assert_eq!(board_of(&world).turn_due(at_ms(0)), Turn::Playing);

    let (answer, wakes, _) = watched(|| shown.admit(&start(3, "A", StartKind::Replacing)));
    assert_eq!((answer, wakes), (Admission::Pass, 0));
}

/// 「話していないときだけ」の開始が持たれた時も、番が変わらなくても起こす。
#[test]
fn held_idle_start_wakes_even_behind_others() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let (_world, [shown, hidden], _) = pair(&now);
    shown.admit(&start(1, "A", StartKind::Replacing));
    shown.ended(TalkId(1));
    hidden.admit(&start(2, "B", StartKind::Replacing));

    let (answer, wakes, _) = watched(|| shown.admit(&start(3, "A", StartKind::WhenIdle)));
    assert_eq!((answer, wakes), (Admission::Hold, 1));
}

/// 表示中のゴーストの終わりは、門の時計の時刻から占有を数え始めて起こす。古い終わりは起こさない。
#[test]
fn end_of_the_displayed_talk_starts_the_occupancy_at_the_gate_clock() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let (world, [shown, hidden], _) = pair(&now);
    assert_eq!(
        shown.admit(&start(1, "A", StartKind::Replacing)),
        Admission::Pass
    );
    assert_eq!(
        hidden.admit(&start(2, "B", StartKind::Replacing)),
        Admission::Hold
    );

    *now.lock().expect("時計") = at_ms(4_000);
    assert_eq!(watched(|| shown.ended(TalkId(9))).1, 0);
    assert_eq!(watched(|| shown.ended(TalkId(1))).1, 1);
    assert_eq!(
        board_of(&world).turn_due(at_ms(4_000)),
        Turn::Until(at_ms(4_000) + OCCUPANCY)
    );
}

/// 再生中のトークを 0 文字の開始が置き換えると終わりの知らせが来ないので、開始の時に起こす。
#[test]
fn silent_start_replacing_the_displayed_talk_wakes() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let (_world, [shown, hidden], _) = pair(&now);
    shown.admit(&start(1, "A", StartKind::Replacing));
    hidden.admit(&start(2, "B", StartKind::Replacing));

    let silent = StartTalk::new(TalkId(3), "");
    let (answer, wakes, _) = watched(|| shown.admit(&silent));
    assert_eq!((answer, wakes), (Admission::Pass, 1));
}

/// 門が落ちると鍵が退き、待っていた台本と予約が理由つきの記録になる。
#[test]
fn dropped_gate_retires_its_key_and_records_what_it_held() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let (world, [_shown, hidden], [_, seat]) = pair(&now);
    hidden.admit(&start(7, "B", StartKind::Replacing));
    let key = board_of(&world).key_at(seat).expect("結んだ鍵");
    board_of(&world)
        .request_handover(key, SwitchCause::GhostCall)
        .expect("予約できる");

    let ((), wakes, events) = watched(|| drop(hidden));
    assert_eq!(wakes, 1);
    assert_eq!(board_of(&world).key_at(seat), None);
    assert_eq!(board_of(&world).held_by(key), None);
    let dropped = events_named(&events, "ghost_swap_dropped");
    assert_eq!(dropped.len(), 1);
    assert_eq!(
        fields(dropped[0], ["seat", "ghost", "talk_id", "reason"]),
        some([&seat.to_string(), "B", "7", "owner_stopped"])
    );
    let refused = events_named(&events, "ghost_swap_switch_refused");
    assert_eq!(refused.len(), 1);
    assert_eq!(
        fields(refused[0], ["seat", "ghost", "reason"]),
        some([&seat.to_string(), "B", "target_stopped"])
    );
}

/// 結ぶ前に持たれた表示中の席の開始は、結んだ時に番になるので、結ぶ側が起こす。
#[test]
fn binding_wakes_for_a_start_held_before_the_seat() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let mut world = world_at(&now);
    board_of(&world).enter_remembered();
    let gate = enroll(&mut world).expect("置き場が在る");
    let seat = seats(1)[0];
    assert_eq!(
        gate.admit(&start(1, "A", StartKind::Replacing)),
        Admission::Hold
    );

    let ((), wakes, _) = watched(|| bind_pending(&mut world, seat));
    assert_eq!(wakes, 1);
    assert_eq!(board_of(&world).displayed_seat(), Some(seat));
    assert!(matches!(
        board_of(&world).turn_due(at_ms(0)),
        Turn::PlayOwn { .. }
    ));
}

/// 置き場の無い World では門なしになり、結ぶ所も何もしない。
#[test]
fn world_without_the_place_gets_no_gate() {
    let mut world = World::new();
    assert!(enroll(&mut world).is_none());
    bind_pending(&mut world, seats(1)[0]);
    discard_pending(&mut world);
}

/// 据えた直後は切で、門はどの開始も記録を出さずに通す。
#[test]
fn gate_passes_silently_while_the_mode_is_off() {
    let now = Arc::new(Mutex::new(at_ms(0)));
    let mut world = world_at(&now);
    let gate = gate_at(&mut world, seats(1)[0]);
    for kind in [StartKind::Replacing, StartKind::WhenIdle] {
        let (answer, _, events) = watched(|| gate.admit(&start(1, "A", kind)));
        assert_eq!((answer, events.len()), (Admission::Pass, 0));
    }
}
