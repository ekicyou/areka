//! 「シェル位置初期化」の葉の檻。
//!
//! 並べ直したかは [`reset_window_positions`] の記録で見る: 材料の無い World では
//! `reset_window_pos_skipped` が必ず 1 行出るので、その行の有無が「呼んだか」になる。

use areka_session::ghost_seats_test_support::seat_for_test;
use std::path::PathBuf;
use std::sync::mpsc;

use areka_actor::{ReplyError, reply_channel};
use areka_kanade::{KanadeMsg, RaiseOutcome, ShioriMethod};
use bevy_ecs::world::World;

use super::{
    PendingResetRaise, ResetDecision, decide_reset, poll_reset_raise, raise_reset_window_pos,
};
use crate::session_tests::events_named;
use areka_session::ghost_session::GhostSession;
use log_capture_kit::{CapturedEvent, capture};

fn outcome_of(events: &[CapturedEvent]) -> Vec<(tracing::Level, String)> {
    events_named(events, "reset_pos_menu_outcome")
        .into_iter()
        .map(|e| {
            let o = e
                .field_str("outcome")
                .map(str::to_owned)
                .or_else(|| e.field("outcome").map(str::to_owned))
                .unwrap_or_default();
            (e.level, o)
        })
        .collect()
}

#[test]
fn decide_reset_classifies_all_seven_answers() {
    use ResetDecision::*;
    assert_eq!(decide_reset(Ok(None)), Wait, "まだ");
    assert_eq!(decide_reset(Ok(Some(RaiseOutcome::Script))), Leave, "台本");
    assert_eq!(
        decide_reset(Ok(Some(RaiseOutcome::NoReply))),
        Reset,
        "返事なし"
    );
    assert_eq!(
        decide_reset(Ok(Some(RaiseOutcome::NotSteady))),
        Reset,
        "NotSteady"
    );
    assert_eq!(
        decide_reset(Ok(Some(RaiseOutcome::NotAllowed))),
        Reset,
        "NotAllowed"
    );
    assert_eq!(
        decide_reset(Ok(Some(RaiseOutcome::Failed))),
        Reset,
        "Failed"
    );
    assert_eq!(
        decide_reset(Err(ReplyError::Dropped)),
        Leave,
        "受け手が切れた"
    );
}

#[test]
fn raise_without_sender_resets_at_once() {
    let mut world = World::new();
    let (_, events) =
        capture(|| raise_reset_window_pos(&mut world, areka_placement::seat::GhostSeatId::FIRST));
    assert!(world.get_non_send::<PendingResetRaise>().is_none());
    assert_eq!(
        outcome_of(&events),
        vec![(tracing::Level::WARN, "not_sent".to_owned())]
    );
    assert_eq!(
        events_named(&events, "default_pos_query_failed").len(),
        1,
        "{events:?}"
    );
    assert!(
        !events_named(&events, "reset_window_pos_skipped").is_empty(),
        "並べ直しを呼ぶ: {events:?}"
    );
}

#[test]
fn raise_with_closed_sender_resets_at_once() {
    let (tx, rx) = mpsc::channel();
    drop(rx);
    let mut world = World::new();
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), PathBuf::from("ghost/A")),
    );
    let (_, events) =
        capture(|| raise_reset_window_pos(&mut world, areka_placement::seat::GhostSeatId::FIRST));
    assert!(world.get_non_send::<PendingResetRaise>().is_none());
    assert!(
        !events_named(&events, "reset_window_pos_skipped").is_empty(),
        "並べ直しを呼ぶ: {events:?}"
    );
}

#[test]
fn reset_answer_sends_default_pos_query_before_resetting() {
    let (tx, rx) = mpsc::channel();
    let mut world = World::new();
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), PathBuf::from("ghost/A")),
    );
    areka_session::hooks::install(&mut world);
    let (reply, answer_rx) = reply_channel::<RaiseOutcome>();
    reply
        .send(RaiseOutcome::NoReply)
        .expect("受け手は生きている");
    world.insert_non_send(PendingResetRaise(vec![(
        areka_placement::seat::GhostSeatId::FIRST,
        answer_rx,
    )]));
    let (_, events) = capture(|| poll_reset_raise(&mut world));
    assert!(
        matches!(rx.try_recv(), Ok(KanadeMsg::ResourceQuery { .. })),
        "並べ直す前に照会が届く"
    );
    assert_eq!(
        events_named(&events, "reset_window_pos_skipped").len(),
        0,
        "答えが来るまで並べ直さない"
    );
    assert_eq!(events_named(&events, "default_pos_query_failed").len(), 0);
}

#[test]
fn reset_without_query_path_warns_and_resets_at_once() {
    let (_, events) = poll_with(Some(RaiseOutcome::NoReply), false);
    assert_eq!(
        events_named(&events, "default_pos_query_failed").len(),
        1,
        "{events:?}"
    );
    assert!(
        !events_named(&events, "reset_window_pos_skipped").is_empty(),
        "{events:?}"
    );
}

#[test]
fn raise_sends_event_and_holds_one_pending_receiver() {
    let (tx, rx) = mpsc::channel();
    let mut world = World::new();
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), PathBuf::from("ghost/A")),
    );
    let (_, events) =
        capture(|| raise_reset_window_pos(&mut world, areka_placement::seat::GhostSeatId::FIRST));
    assert_eq!(
        events_named(&events, "reset_window_pos_skipped").len(),
        0,
        "送れたら並べ直さない"
    );
    assert!(world.get_non_send::<PendingResetRaise>().is_some());
    match rx.try_recv().expect("kanade へ届く") {
        KanadeMsg::RaiseEvent {
            id,
            references,
            method,
            reply,
        } => {
            assert_eq!(id, "OnResetWindowPos");
            assert!(references.is_empty());
            assert_eq!(method, ShioriMethod::Get);
            assert!(reply.is_some(), "答えの受け手つき");
        }
        _ => panic!("RaiseEvent でない"),
    }
}

/// 答えを置いた保留で 1 tick 回し、（保留が残ったか, 記録）を返す。`None` は答えを送らない。
fn poll_with(answer: Option<RaiseOutcome>, drop_sender: bool) -> (bool, Vec<CapturedEvent>) {
    let (tx, rx) = reply_channel::<RaiseOutcome>();
    let mut world = World::new();
    world.insert_non_send(PendingResetRaise(vec![(
        areka_placement::seat::GhostSeatId::FIRST,
        rx,
    )]));
    let _alive;
    if let Some(a) = answer {
        tx.send(a).expect("受け手は生きている");
    } else if drop_sender {
        drop(tx);
    } else {
        _alive = tx;
    }
    let (_, events) = capture(|| poll_reset_raise(&mut world));
    (world.get_non_send::<PendingResetRaise>().is_some(), events)
}

#[test]
fn poll_waits_while_no_answer() {
    let (pending, events) = poll_with(None, false);
    assert!(pending, "まだなら保留を残す");
    assert!(outcome_of(&events).is_empty());
    assert_eq!(events_named(&events, "reset_window_pos_skipped").len(), 0);
}

#[test]
fn poll_script_leaves_positions_and_clears_pending() {
    let (pending, events) = poll_with(Some(RaiseOutcome::Script), false);
    assert!(!pending);
    assert_eq!(
        outcome_of(&events),
        vec![(tracing::Level::INFO, "script".to_owned())]
    );
    assert_eq!(
        events_named(&events, "reset_window_pos_skipped").len(),
        0,
        "並べ直さない"
    );
}

#[test]
fn poll_no_reply_resets_and_clears_pending() {
    let (pending, events) = poll_with(Some(RaiseOutcome::NoReply), false);
    assert!(!pending);
    assert_eq!(
        outcome_of(&events),
        vec![(tracing::Level::INFO, "no_reply".to_owned())]
    );
    assert!(
        !events_named(&events, "reset_window_pos_skipped").is_empty(),
        "並べ直す"
    );
}

#[test]
fn poll_failures_reset_with_warn_and_clear_pending() {
    for answer in [
        RaiseOutcome::NotSteady,
        RaiseOutcome::NotAllowed,
        RaiseOutcome::Failed,
    ] {
        let (pending, events) = poll_with(Some(answer), false);
        assert!(!pending, "{answer:?}");
        assert_eq!(
            outcome_of(&events),
            vec![(tracing::Level::WARN, format!("{answer:?}"))],
            "{answer:?}"
        );
        assert!(
            !events_named(&events, "reset_window_pos_skipped").is_empty(),
            "{answer:?} は並べ直す"
        );
    }
}

#[test]
fn poll_dropped_receiver_warns_without_reset_and_clears_pending() {
    let (pending, events) = poll_with(None, true);
    assert!(!pending);
    assert_eq!(
        outcome_of(&events),
        vec![(tracing::Level::WARN, "dropped".to_owned())]
    );
    assert_eq!(
        events_named(&events, "reset_window_pos_skipped").len(),
        0,
        "並べ直さない"
    );
}

// ---------------------------------------------------------------- 項目の登記

/// メニューを結線し「シェル位置初期化」枠を登記した World（`windows` が真なら窓の組も置く）。
/// 運行への送り口は `GhostSeats` に置き、その受信端を返す。
fn wired_world(windows: bool) -> (World, mpsc::Receiver<KanadeMsg>) {
    let mut world = World::new();
    world.init_resource::<bevy_ecs::schedule::Schedules>();
    let (tx, rx) = mpsc::channel();
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), PathBuf::from("ghost/A")),
    );
    crate::menu::wire_menu(&mut world, mpsc::channel().0);
    super::register(&mut world);
    if windows {
        areka_placement::test_support::spawn_first_seat_windows(
            &mut world,
            &[],
            &areka_placement::source::GhostTitles::from_scope_titles(Vec::<(usize, String)>::new()),
        );
    }
    (world, rx)
}

/// メニューを出したときの「シェル位置初期化」枠の項目（登記が無ければ None）。
fn reset_item(world: &World) -> Option<crate::menu::MenuItem> {
    crate::menu::staged_menu(world)
        .registry
        .snapshot(
            world,
            &crate::menu::MenuContext {
                seat: areka_placement::seat::GhostSeatId::FIRST,
                scope: 0,
            },
        )
        .into_iter()
        .find_map(|(frame, item)| (frame == crate::menu::Frame::ResetPosition).then_some(item))
}

/// 写しを計画にして「シェル位置初期化」の葉の（文言・選べるか）を返す。
fn planned(world: &World, captions: &crate::menu::captions::CaptionMap) -> (String, bool) {
    let item = reset_item(world).expect("登記されている");
    let plan = crate::menu::plan::build(vec![(crate::menu::Frame::ResetPosition, item)], captions);
    use crate::menu::plan::PlanEntry;
    let [PlanEntry::Submenu { children, .. }] = &plan.entries[..] else {
        panic!("まとめの見出し 1 つでない: {:?}", plan.entries);
    };
    match &children[..] {
        [PlanEntry::Item { label, enabled, .. }] => (label.clone(), *enabled),
        other => panic!("葉 1 つでない: {other:?}"),
    }
}

/// 既定の名前「シェル位置初期化」とゴーストの返す名前（`switchmovetodefaultpositionbutton.caption`）の
/// 両方で出て、窓の組が在り答えを待っていなければ選べる。
#[test]
fn item_shows_with_default_and_ghost_names() {
    let (world, _rx) = wired_world(true);
    let mut ghost = crate::menu::captions::CaptionMap::default();
    ghost.insert(
        "switchmovetodefaultpositionbutton.caption",
        "位置を戻す(&P)".to_owned(),
    );
    assert_eq!(
        (
            planned(&world, &Default::default()),
            planned(&world, &ghost)
        ),
        (
            ("シェル位置初期化".to_owned(), true),
            ("位置を戻す(&P)".to_owned(), true)
        )
    );
}

/// 選ぶと `OnResetWindowPos` が送られて保留が置かれ、保留がある間は選べない。
#[test]
fn choosing_places_pending_and_greys_the_item_until_answered() {
    let (mut world, rx) = wired_world(true);
    let crate::menu::ItemBody::Action(action) = reset_item(&world).expect("登記されている").body
    else {
        panic!("葉でない");
    };
    action(
        &mut world,
        &crate::menu::MenuContext {
            seat: areka_placement::seat::GhostSeatId::FIRST,
            scope: 0,
        },
    );
    assert!(matches!(
        rx.try_recv(),
        Ok(KanadeMsg::RaiseEvent { ref id, .. }) if id == "OnResetWindowPos"
    ));
    assert!(world.get_non_send::<PendingResetRaise>().is_some());
    assert_eq!(reset_item(&world).map(|i| i.enabled), Some(false));
    world.remove_non_send::<PendingResetRaise>();
    assert_eq!(reset_item(&world).map(|i| i.enabled), Some(true));
}

/// 窓の組が無ければ選べない（枠は出る）。
#[test]
fn item_is_disabled_without_ghost_windows() {
    let (world, _rx) = wired_world(false);
    assert_eq!(reset_item(&world).map(|i| i.enabled), Some(false));
}
