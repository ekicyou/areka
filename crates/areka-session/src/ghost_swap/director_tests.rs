//! 進行役のテスト（期限・塞がり・同じ刻みの切り替え・放した台本の行き先・居なくなった後）。

use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use areka_interface::seat_ghost::seat_ghost;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use areka_ghost::Admission;
use areka_ghost::dispatcher::DispatcherMsg;
use areka_interface::marks::BusyMarks;
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadStage, ReloadTarget};
use areka_interface::skin::SkinKind;
use areka_kanade::ChangeOrigin;
use areka_placement::follow::begin_char_drag;
use areka_placement::seat::{GhostSeatId, put_in_seat_map, take_from_seat_map};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::skin_switch::SkinSwitchInFlight;
use areka_talk::{StartKind, TalkId};
use dola::time::testing::at_ms;
use dola::{TimePoint, TimeSpan};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::drag::DraggingState;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;
use wintf::ecs::world::tick_waker::testing;

use super::super::gate::tests::{fields, some, start, world_at};
use super::super::gate::{bind_pending, enroll};
use super::super::windows::tests::{Seat, marks, seat};
use super::*;
use crate::body_systems::NO_BODY;
use crate::boot_resolve::boot_resolve_tests::events_named;
use crate::ghost_call::{CallGap, CallInFlight, CallPurpose, CallTarget, CallerFace};
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_seats_test_support::seat_for_test;
use crate::ghost_session::GhostSeatOrigin;
use crate::ghost_switch_test_support::{BALLOON, FakeShiori, SwitchRig, standard_script};
use crate::reload::test_support::plant_skin_switch;
use crate::session_end::test_support::reservation;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute};
use areka_interface::swap_board::board::{Board, OCCUPANCY, SwitchCause, Turn};
use areka_interface::switch_in_flight::{SwitchCopy, SwitchInFlight, SwitchStage};

pub(in crate::ghost_swap) type Now = Arc<Mutex<TimePoint>>;

pub(in crate::ghost_swap) fn clock() -> Now {
    Arc::new(Mutex::new(at_ms(0)))
}

pub(in crate::ghost_swap) fn set(now: &Now, at: TimePoint) {
    *now.lock().expect("時計") = at;
}

fn board(world: &World) -> MutexGuard<'_, Board> {
    lock(&world.resource::<SwapBoard>().0)
}

/// 窓と門を持つ席を `names` の順に据え、最初の席を表示中にして交代モードに入れる。
pub(in crate::ghost_swap) fn on_with<const N: usize>(
    now: &Now,
    names: [&str; N],
) -> (World, [Seat; N]) {
    let mut world = world_at(now);
    world.insert_resource(NO_BODY);
    let seats = names.map(|name| seat(&mut world, name));
    {
        let mut board = board(&world);
        let shown = board.key_at(seats[0].id).expect("結んだ鍵");
        board.enter(shown);
    }
    for seat in &seats {
        super::super::windows::sync_seat(&mut world, seat.id);
    }
    (world, seats)
}

/// `Update` の段を 1 回回し、その間の記録を返す。
pub(in crate::ghost_swap) fn tick(world: &mut World) -> Vec<CapturedEvent> {
    capture(|| world.run_schedule(Update)).1
}

/// 席の窓が全部出ているか（`Some(真)`）、全部隠れているか（`Some(偽)`）。
pub(in crate::ghost_swap) fn shown(world: &World, seat: &Seat) -> Option<bool> {
    let marks = marks(world, seat.id);
    let hidden = marks[0];
    marks.iter().all(|&m| m == hidden).then_some(!hidden)
}

pub(in crate::ghost_swap) fn hold(seat: &Seat, talk_id: u64, ghost: &str) {
    let held = seat
        .gate
        .admit(&start(talk_id, ghost, StartKind::Replacing));
    assert_eq!(held, Admission::Hold);
}

pub(in crate::ghost_swap) fn talk(seat: &Seat, talk_id: u64, ghost: &str) {
    let passed = seat
        .gate
        .admit(&start(talk_id, ghost, StartKind::Replacing));
    assert_eq!(passed, Admission::Pass);
    seat.gate.ended(TalkId(talk_id));
}

/// 占有の終わりに期限を預け、時計が届いた刻みで替わる。どちらのゴーストへも何も送らない。
#[test]
fn director_arms_the_deadline_and_switches_when_the_clock_reaches_it() {
    let _lock = testing::lock();
    let now = clock();
    let (mut world, [a, b]) = on_with(&now, ["A", "B"]);
    talk(&a, 1, "A");
    hold(&b, 2, "B");
    let end = at_ms(0) + OCCUPANCY;

    testing::clear();
    tick(&mut world);
    assert!(testing::due_by(end), "占有の終わりに起きる");
    set(&now, end - TimeSpan::from_millis(1));
    tick(&mut world);
    assert!(testing::due_by(end), "走るたびに預け直す");
    assert_eq!(
        (shown(&world, &a), shown(&world, &b)),
        (Some(true), Some(false))
    );

    set(&now, end);
    let events = tick(&mut world);
    assert_eq!(
        (shown(&world, &a), shown(&world, &b)),
        (Some(false), Some(true))
    );
    let switched = events_named(&events, "ghost_swap_switched");
    assert_eq!(switched.len(), 1);
    assert_eq!(
        fields(
            switched[0],
            ["from_seat", "from_ghost", "to_seat", "to_ghost", "cause"]
        ),
        some([&a.id.to_string(), "A", &b.id.to_string(), "B", "Queue"])
    );
    for seat in [&a, &b] {
        assert_eq!(seat.kanade.try_iter().count(), 0);
        assert_eq!(seat.input.kanade.try_iter().count(), 0);
    }
}

/// 占有も待ちも無ければ、台本が持たれた後の最初の刻みで替わる。待ちが無くなれば、最後に話した
/// ゴーストが出たままになる。
#[test]
fn idle_display_switches_in_the_first_tick_and_the_last_speaker_stays() {
    let now = clock();
    let (mut world, [a, b]) = on_with(&now, ["A", "B"]);
    hold(&b, 1, "B");
    tick(&mut world);
    assert_eq!(
        (shown(&world, &a), shown(&world, &b)),
        (Some(false), Some(true))
    );

    b.gate.ended(TalkId(1));
    set(&now, at_ms(0) + OCCUPANCY + OCCUPANCY);
    assert_eq!(
        events_named(&tick(&mut world), "ghost_swap_switched").len(),
        0
    );
    assert_eq!(
        (shown(&world, &a), shown(&world, &b)),
        (Some(false), Some(true))
    );
}

/// 塞がりを起こす手と、解く手。
type Block = (
    &'static str,
    fn(&mut World, GhostSeatId),
    fn(&mut World, GhostSeatId),
);

fn window(world: &World, seat: GhostSeatId, balloon: bool) -> Entity {
    let windows = seat_windows(world, seat).expect("席の窓");
    let pick = if balloon {
        windows.balloon_window(0)
    } else {
        windows.char_window(0)
    };
    pick.expect("窓")
}

fn call(purpose: CallPurpose) -> CallInFlight {
    CallInFlight {
        purpose,
        target: CallTarget {
            dir: "ghost/X".into(),
            folder: "X".into(),
            name: "X".into(),
            sakura_name: None,
        },
        caller: CallerFace {
            folder: "A".into(),
            name: "A".into(),
            sakura_name: String::new(),
            dir: "ghost/A".into(),
        },
        origin: ChangeOrigin::Automatic,
        gap: CallGap::NotRaised,
        copy: SwitchCopy::None,
    }
}

const SEAT_BLOCKS: [Block; 7] = [
    (
        "drag",
        |world, seat| begin_char_drag(world, window(world, seat, false)),
        |world, _| {
            world.remove_resource::<CharDragSession>();
        },
    ),
    (
        "drag",
        |world, seat| {
            let balloon = window(world, seat, true);
            world.entity_mut(balloon).insert(DraggingState {
                drag_start_pos: Default::default(),
                initial_window_pos: None,
            });
        },
        |world, seat| {
            let balloon = window(world, seat, true);
            world.entity_mut(balloon).remove::<DraggingState>();
        },
    ),
    (
        "skin_switch",
        |world, seat| {
            plant_skin_switch(world, SkinKind::Shell, Path::new("shell/x"));
            let planted = take_from_seat_map::<SkinSwitchInFlight>(world, GhostSeatId::FIRST);
            put_in_seat_map(world, seat, planted.expect("置いた予約"));
        },
        |world, seat| {
            take_from_seat_map::<SkinSwitchInFlight>(world, seat);
        },
    ),
    (
        "reload",
        |world, seat| {
            let reload = ReloadInFlight {
                target: ReloadTarget::Shell,
                origin: ReloadOrigin::Script,
                ghost: "A".into(),
                stage: ReloadStage::Skins {
                    queue: Default::default(),
                    applied: false,
                    reserved: None,
                },
            };
            put_in_seat_map(world, seat, reload);
        },
        |world, seat| {
            take_from_seat_map::<ReloadInFlight>(world, seat);
        },
    ),
    (
        "ghost_switch",
        |world, seat| put_in_seat_map(world, seat, reservation(SwitchStage::SendOff)),
        |world, seat| {
            take_from_seat_map::<SwitchInFlight>(world, seat);
        },
    ),
    (
        "ghost_call",
        |world, seat| put_in_seat_map(world, seat, call(CallPurpose::Call)),
        |world, seat| {
            take_from_seat_map::<CallInFlight>(world, seat);
        },
    ),
    (
        "ghost_switch",
        |world, seat| put_in_seat_map(world, seat, call(CallPurpose::GhostSwap)),
        |world, seat| {
            take_from_seat_map::<CallInFlight>(world, seat);
        },
    ),
];

fn set_busy(world: &mut World, words: &[&'static str], raised: bool) {
    let mut marks = world.get_resource_or_init::<BusyMarks>();
    for word in words {
        marks.set(word, raised);
    }
}

/// 両方の印が立っていれば、理由はインストールになる。
const BUSY_BLOCKS: [Block; 3] = [
    (
        "install",
        |world, _| set_busy(world, &[BUSY_INSTALL], true),
        |world, _| set_busy(world, &[BUSY_INSTALL], false),
    ),
    (
        "update",
        |world, _| set_busy(world, &[BUSY_UPDATE], true),
        |world, _| set_busy(world, &[BUSY_UPDATE], false),
    ),
    (
        "install",
        |world, _| set_busy(world, &[BUSY_UPDATE, BUSY_INSTALL], true),
        |world, _| set_busy(world, &[BUSY_UPDATE, BUSY_INSTALL], false),
    ),
];

/// 番が来ていても塞がっている間は替わらず、見直しの期限を預け、理由を 1 度だけ記録し、解けたら替わる。
#[test]
fn due_turn_waits_for_every_block_and_switches_once_it_clears() {
    let _lock = testing::lock();
    for (reason, block, clear) in SEAT_BLOCKS.into_iter().chain(BUSY_BLOCKS) {
        let (mut world, [a, b]) = on_with(&clock(), ["A", "B"]);
        block(&mut world, a.id);
        let quiet = tick(&mut world);
        assert!(events_named(&quiet, "ghost_swap_turn_blocked").is_empty());

        hold(&b, 1, "B");
        testing::clear();
        let events = tick(&mut world);
        assert!(
            testing::due_by(dola::now() + TimeSpan::from_millis(100)),
            "{reason}: 見直しに起きる"
        );
        let blocked = events_named(&events, "ghost_swap_turn_blocked");
        assert_eq!(blocked.len(), 1, "{reason}");
        assert_eq!(
            fields(blocked[0], ["seat", "ghost", "reason"]),
            some([&a.id.to_string(), "A", reason])
        );
        assert_eq!(shown(&world, &a), Some(true), "{reason}");
        let again = tick(&mut world);
        assert!(
            events_named(&again, "ghost_swap_turn_blocked").is_empty(),
            "{reason}: 同じ理由は重ねて記録しない"
        );

        clear(&mut world, a.id);
        tick(&mut world);
        assert_eq!(
            (shown(&world, &a), shown(&world, &b)),
            (Some(false), Some(true)),
            "{reason}"
        );
    }
}

/// 操作の途中に着いて持たれた開始を、進行役が操作の名前つきで捨てる。ただし「置き換える」開始は、
/// 切り替えの送り出しの段のほかでは残す。
#[test]
fn start_held_after_an_operation_was_accepted_is_dropped() {
    for (reason, block, _) in SEAT_BLOCKS.into_iter().filter(|(name, ..)| *name != "drag") {
        for kind in [StartKind::WhenIdle, StartKind::Replacing] {
            let (mut world, [a, b]) = on_with(&clock(), ["A", "B"]);
            hold(&b, 1, "B");
            block(&mut world, a.id);
            // 席に結ぶ前の開始は、種類を問わず持たれる。
            let gate = enroll(&mut world).expect("置き場が在る");
            assert_eq!(gate.admit(&start(2, "A", kind)), Admission::Hold);
            bind_pending(&mut world, a.id);
            let sending_off = in_seat_map::<SwitchInFlight>(&world, a.id).is_some();

            let events = tick(&mut world);

            let dropped: Vec<_> = events_named(&events, "ghost_swap_dropped")
                .into_iter()
                .map(|e| fields(e, ["seat", "talk_id", "reason", "operation"]))
                .collect();
            if kind == StartKind::WhenIdle || sending_off {
                let seat = a.id.to_string();
                let expected = some([&seat, "2", "operation_started", reason]);
                assert_eq!(dropped, [expected], "{reason} {kind:?}");
            } else {
                assert!(dropped.is_empty(), "{reason} {kind:?}");
            }
            let waiting: Vec<_> = board(&world).waiting().iter().map(|h| h.talk_id).collect();
            assert_eq!(
                waiting.len(),
                2 - dropped.len(),
                "{reason} {kind:?}: {waiting:?}"
            );
        }
    }
}

/// 隠れている席では、切り替えの送り出しの段の開始だけを捨て、ほかの操作と迎え入れの段の開始は番を待つ。
#[test]
fn hidden_seat_loses_its_start_only_while_sending_off() {
    let welcoming = SwitchStage::Welcoming {
        attempt: areka_interface::switch_in_flight::WelcomeAttempt::Target,
    };
    for (stage, dropped) in [(SwitchStage::SendOff, 1), (welcoming, 0)] {
        let (mut world, [_a, b]) = on_with(&clock(), ["A", "B"]);
        set_busy(&mut world, &[BUSY_UPDATE], true);
        put_in_seat_map(&mut world, b.id, reservation(stage));
        hold(&b, 1, "B");
        let events = tick(&mut world);
        assert_eq!(events_named(&events, "ghost_swap_dropped").len(), dropped);
        assert_eq!(board(&world).waiting().len(), 1 - dropped, "{stage:?}");
    }
}

/// メニューを開いている間も替わらず、閉じたら替わる。
#[test]
fn due_turn_waits_for_the_open_menu() {
    let (mut world, [_a, b]) = on_with(&clock(), ["A", "B"]);
    hold(&b, 1, "B");
    let menu = areka_runtime::hold::engage();
    let events = tick(&mut world);
    let blocked = events_named(&events, "ghost_swap_turn_blocked");
    assert_eq!(fields(blocked[0], ["reason"]), some(["menu"]));
    assert_eq!(shown(&world, &b), Some(false));
    drop(menu);
    tick(&mut world);
    assert_eq!(shown(&world, &b), Some(true));
}

/// 隠れている席の操作は、表示の切り替えを塞がない。
#[test]
fn operations_of_a_hidden_seat_do_not_block() {
    for (reason, block, _) in SEAT_BLOCKS {
        let (mut world, [_a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
        block(&mut world, b.id);
        hold(&c, 1, "C");
        tick(&mut world);
        assert_eq!(shown(&world, &c), Some(true), "{reason}");
    }
}

/// 予約の相手は台本を持たなくても占有するので、替えた同じ回で次の期限を預ける。
#[test]
fn switching_to_a_silent_guest_arms_the_next_deadline() {
    let _lock = testing::lock();
    let (mut world, [_a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
    hold(&c, 1, "C");
    {
        let mut board = board(&world);
        let key = board.key_at(b.id).expect("結んだ鍵");
        board
            .request_handover(key, SwitchCause::GhostCall)
            .expect("予約できる");
    }
    testing::clear();
    let events = tick(&mut world);
    let switched = events_named(&events, "ghost_swap_switched");
    assert_eq!(
        fields(switched[0], ["to_ghost", "cause"]),
        some(["B", "GhostCall"])
    );
    assert!(events_named(&events, "ghost_swap_released").is_empty());
    assert_eq!(
        (shown(&world, &b), shown(&world, &c)),
        (Some(true), Some(false))
    );
    assert!(testing::due_by(at_ms(0) + OCCUPANCY));
}

/// 表示中の席が空いたら、待っている台本の持ち主、無ければ最も先に起きたゴーストを出す。
#[test]
fn vacated_display_is_filled_in_the_same_tick() {
    for (waiting, expected) in [(true, [false, true]), (false, [true, false])] {
        let (mut world, [a, b, c]) = on_with(&clock(), ["A", "B", "C"]);
        if waiting {
            hold(&c, 1, "C");
        }
        let removed = board(&world).vacate(a.id);
        assert!(removed.held.is_empty());
        let events = tick(&mut world);
        assert_eq!(
            [shown(&world, &b), shown(&world, &c)],
            expected.map(Some),
            "待ち={waiting}"
        );
        let switched = events_named(&events, "ghost_swap_switched");
        assert_eq!(
            fields(switched[0], ["from_seat", "cause"]),
            [None, Some("Vacancy".to_owned())]
        );
    }
}

/// 放す相手の dispatcher が無ければ、黙らずに記録する。
#[test]
fn release_without_a_dispatcher_is_recorded() {
    let (mut world, [_a, b]) = on_with(&clock(), ["A", "B"]);
    hold(&b, 7, "B");
    let events = tick(&mut world);
    let lost = events_named(&events, "ghost_swap_release_undelivered");
    assert_eq!(lost.len(), 1);
    assert_eq!(
        fields(lost[0], ["seat", "ghost", "talk_id"]),
        some([&b.id.to_string(), "B", "7"])
    );
    assert!(events_named(&events, "ghost_swap_released").is_empty());
}

/// 放したトークの終わりが門へ届くまで、席の dispatcher の時計を進める。
pub(in crate::ghost_swap) fn play_out(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    let dispatcher = seat_ghost(&rig.world, seat)
        .and_then(|s| s.dispatcher().cloned())
        .expect("席の dispatcher");
    let mut at = dola::now();
    rig.wait_for(|| {
        at = at + TimeSpan::from_millis(100);
        let _ = dispatcher.send(DispatcherMsg::Tick { now: at });
        let now = rig.world.resource::<GhostSwap>().clock.now();
        board(&rig.world).turn_due(now) != Turn::Playing
    })
}

/// 本物の実行系の 2 体で、持たれた起動の台本が、番の来た席の dispatcher へ順に放されて再生される。
#[test]
fn released_scripts_play_on_the_dispatcher_of_their_own_seat() {
    let script = || FakeShiori::Scripted(Box::new(|| standard_script(r"\0hello\e")));
    let mut rig = SwitchRig::new(vec![("A", script()), ("B", script())]);
    rig.wire_app_memory();
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    let now = Arc::new(Mutex::new(at_ms(0)));
    let read = Arc::clone(&now);
    rig.world.resource_mut::<GhostSwap>().clock =
        areka_runtime::talk_clock::TalkClock::new(Arc::new(move || *read.lock().expect("時計")));
    board(&rig.world).enter_remembered();
    let waits = |rig: &SwitchRig, key| rig.wait_for(|| board(&rig.world).held_by(key).is_some());

    let a = GhostSeatId::FIRST;
    let balloon = BalloonDecision {
        route: BalloonRoute::Companion,
        dir: rig.cfg("A").balloon_root,
        folder: Some(BALLOON.to_owned()),
    };
    let a_session = rig.boot_unseated("A", balloon);
    let a_key = rig.world.resource::<GhostSwap>().pending.expect("A の鍵");
    // 席に結ぶと A は表示中になり、後から着いた起動の台本は持たれない。
    let a_held = waits(&rig, a_key);
    seat_for_test(&mut rig.world, a_session);
    let own = tick(&mut rig.world);
    let a_played = play_out(&rig, a);

    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B");
    let b_key = board(&rig.world).key_at(b).expect("B の鍵");
    let b_held = waits(&rig, b_key);
    tick(&mut rig.world);
    let before = board(&rig.world).displayed_seat();
    *now.lock().expect("時計") = at_ms(0) + OCCUPANCY;
    let turn = tick(&mut rig.world);
    let after = board(&rig.world).displayed_seat();
    let playing = board(&rig.world).turn_due(at_ms(0) + OCCUPANCY);
    let b_played = play_out(&rig, b);

    let b_session = take_seat_session_for_test(&mut rig.world, b);
    let b_down = b_session.is_some_and(|s| s.shutdown(areka_kanade::CloseReason::System).is_ok());
    let down = (b_down, rig.shutdown());

    assert_eq!(
        (a_held, a_played, b_held, b_played),
        (true, true, true, true)
    );
    assert!(events_named(&own, "ghost_swap_switched").is_empty());
    let released = [&own, &turn].map(|events| {
        let released = events_named(events, "ghost_swap_released");
        assert_eq!(released.len(), 1);
        fields(released[0], ["seat", "position"])
    });
    assert_eq!(
        released,
        [some([&a.to_string(), "1"]), some([&b.to_string(), "1"])]
    );
    assert_eq!((before, after, playing), (Some(a), Some(b), Turn::Playing));
    assert_eq!(down, (true, true));
}
