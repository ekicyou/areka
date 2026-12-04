// =============================================================================
// 可視性の相が時間切れの知らせを kanade へ送る配線の檻
//
// 判断（`decide`）は親の観測表の道具（`Frame`）で 1 フレームずつ進め、相と同じく判断の後に
// [`notify_timeout`] へ知らせを渡す。送り先は置き場（`GhostSeats`）のゴーストの kanade で、
// 檻はその受け端を直に読む。
//
// headless の表示層は表示が一度も確立しないので、相そのものでは時間切れに至らない
// （`crates/areka-runtime/src/balloon_visibility_phase_reappear_tests.rs` と同じ事情）。可視は観測表に書き込む。
// =============================================================================

use areka_session::ghost_seats_test_support::{seat_for_test, seat_slot_for_test};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_kanade::KanadeMsg;
use areka_sakura::TalkId;
use dola::{TimePoint, TimeSpan};
use tracing::Level;

use super::super::test_support::{Frame, TALK_ID, seen};
use super::*;
use areka_runtime::frame::shared_test_support::wiring;
use areka_session::ghost_session::GhostSession;
use log_capture_kit::{CapturedEvent, ExpectField, capture};

/// 待ち時間と前の台詞の占有終端。
const WAIT: TimeSpan = TimeSpan::from_millis(2_000);
const END: TimePoint = TimePoint::from_ticks(1_000 * 10_000);

/// 置き場にゴースト（kanade への送出端を持つか持たないか）を据えた World。
fn world_with_ghost(kanade: Option<Sender<KanadeMsg>>) -> World {
    let mut world = World::new();
    areka_session::hooks::install(&mut world);
    seat_for_test(
        &mut world,
        GhostSession::for_test(
            kanade,
            PathBuf::from("balloon_visibility_phase_notice_tests"),
        ),
    );
    world
}

/// 受け端に届いた時間切れの知らせの番号（他のメッセージが届いたら檻の誤り）。
fn received(rx: &Receiver<KanadeMsg>) -> Vec<TalkId> {
    rx.try_iter()
        .map(|msg| match msg {
            KanadeMsg::BalloonTimeout { talk_id } => talk_id,
            _ => panic!("時間切れの知らせ以外のメッセージが届いた"),
        })
        .collect()
}

/// 相の 1 フレーム（判断 → 知らせの送出）。
fn frame(state: &mut BalloonVisibilityState, world: &World, frame: Frame) {
    let decision = frame.timeout(WAIT).run(state);
    notify_timeout(world, decision.timeout_notice);
}

/// トーク 1 を出して終わらせ、満了の直前まで進める（ここまで知らせは立たない）。
fn talk_until_just_before_timeout(state: &mut BalloonVisibilityState, world: &World) {
    frame(
        state,
        world,
        Frame::new(&[(0, seen(3, false))])
            .at(TimePoint::ZERO)
            .talk_started()
            .display_end(END),
    );
    frame(
        state,
        world,
        Frame::new(&[(0, seen(3, true))]).at(END).ended_at(END),
    );
    frame(
        state,
        world,
        Frame::new(&[(0, seen(3, true))]).at(END + TimeSpan::from_millis(1_999)),
    );
}

/// 満了のフレーム。
fn expiry_frame() -> Frame {
    Frame::new(&[(0, seen(3, true))]).at(END + WAIT)
}

/// 可視性の相が書いた行だけを拾う。
fn notice_lines(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.message().contains("[balloon-visibility]"))
        .collect()
}

/// 時間切れで隠したフレームにだけ、置き場のゴーストの kanade へ知らせが 1 通届き、番号つきで
/// 1 行記録される。満了の前後のフレームでは送らない。
#[test]
fn timeout_frame_sends_one_notice_to_the_ghost_in_the_slot() {
    let (tx, rx) = mpsc::channel();
    let world = world_with_ghost(Some(tx));
    let mut state = BalloonVisibilityState::default();

    talk_until_just_before_timeout(&mut state, &world);
    assert_eq!(received(&rx), vec![], "満了の前は送らない");

    let ((), events) = capture(|| frame(&mut state, &world, expiry_frame()));
    assert_eq!(received(&rx), vec![TALK_ID], "満了のフレームに 1 通");
    let lines = notice_lines(&events);
    assert_eq!(lines.len(), 1, "送ったら 1 行: {events:?}");
    assert_eq!(lines[0].level, Level::INFO);
    assert_eq!(
        lines[0].expect_field("event"),
        "\"balloon_timeout_notified\""
    );
    assert_eq!(lines[0].expect_field("talk_id"), "1");

    frame(
        &mut state,
        &world,
        Frame::new(&[(0, seen(3, false))]).at(END + WAIT + TimeSpan::from_millis(1_000)),
    );
    assert_eq!(received(&rx), vec![], "隠した後のフレームは送らない");
}

/// 置き場にゴーストが無い（置き場そのものが無い・空・kanade への送出端が無い）ときは送らず、
/// 送れなかった理由を番号つきで警告 1 行に残す。
#[test]
fn notice_without_a_ghost_in_the_slot_is_not_sent_and_logged() {
    let mut no_slot = World::new();
    areka_session::hooks::install(&mut no_slot);
    let mut empty_slot = World::new();
    areka_session::hooks::install(&mut empty_slot);
    seat_slot_for_test(&mut empty_slot, None);
    let no_kanade = world_with_ghost(None);

    for (case, world) in [
        ("置き場が無い", &no_slot),
        ("置き場が空（切替の最中）", &empty_slot),
        ("kanade への送出端が無い", &no_kanade),
    ] {
        let ((), events) = capture(|| notify_timeout(world, Some(TALK_ID)));
        let lines = notice_lines(&events);
        assert_eq!(lines.len(), 1, "{case}: 理由を 1 行: {events:?}");
        assert_eq!(lines[0].level, Level::WARN, "{case}");
        assert_eq!(
            lines[0].expect_field("event"),
            "\"balloon_timeout_notice_failed\"",
            "{case}"
        );
        assert_eq!(lines[0].expect_field("reason"), "\"no_ghost\"", "{case}");
        assert_eq!(lines[0].expect_field("talk_id"), "1", "{case}");
    }
}

/// 受け手（kanade）が消えていれば送れず、理由を誤り 1 行に残す。
#[test]
fn notice_to_a_gone_receiver_is_logged_as_an_error() {
    let (tx, rx) = mpsc::channel();
    let world = world_with_ghost(Some(tx));
    drop(rx);

    let ((), events) = capture(|| notify_timeout(&world, Some(TALK_ID)));

    let lines = notice_lines(&events);
    assert_eq!(lines.len(), 1, "理由を 1 行: {events:?}");
    assert_eq!(lines[0].level, Level::ERROR);
    assert_eq!(
        lines[0].expect_field("event"),
        "\"balloon_timeout_notice_failed\""
    );
    assert_eq!(lines[0].expect_field("reason"), "\"receiver_gone\"");
    assert_eq!(lines[0].expect_field("talk_id"), "1");
}

/// 知らせの無いフレームは何も送らず、何も書かない。
#[test]
fn frame_without_a_notice_is_silent() {
    let (tx, rx) = mpsc::channel();
    let world = world_with_ghost(Some(tx));

    let ((), events) = capture(|| {
        notify_timeout(&world, None);
        tracing::info!("[balloon-visibility] 較正（捕捉窓の生存確認）");
    });

    assert_eq!(received(&rx), vec![]);
    assert_eq!(
        notice_lines(&events).len(),
        1,
        "較正の 1 行だけ（知らせの行は無い）: {events:?}"
    );
}

/// ゴーストの切替の直後のフレームに、前のゴーストのトークの番号の知らせが新しいゴーストの
/// kanade へ届かない（トークの番号はゴーストごとに 1 から数え直すので、届くと偶然に合いうる）。
///
/// 切替は置き場の中身とゴーストごとの結線を一緒に入れ替える。ここでは入れ替えを手で行い、新しい
/// ゴーストの可視性の状態には本番の作り口 `RuntimeWiring::new` が組んだ結線の欄を使う（切替が結線を
/// 入れ替えること自体は確かめない）。その状態は自分のトークの合図からしか番号を持たないので、前の
/// ゴーストの満了の時刻を過ぎても知らせは立たず、新しいゴーストが同じ番号 1 のトークを終えて
/// 時間切れになったときだけ、その kanade へ 1 通届く。
///
/// # 非空虚性
/// 新しいゴーストの状態が前のゴーストのトークの番号を持っていると、較正（前のゴーストの状態）と同じ
/// 満了のフレームで番号 1 が新しいゴーストへ届いて赤。
#[test]
fn notice_of_the_previous_ghost_does_not_reach_the_new_ghost_after_a_switch() {
    let (old_tx, old_rx) = mpsc::channel();
    let mut world = world_with_ghost(Some(old_tx));
    let mut old_state = BalloonVisibilityState::default();
    talk_until_just_before_timeout(&mut old_state, &world);

    // 切替: 置き場は新しいゴーストへ、可視性の状態は新しい結線のものへ。
    let (new_tx, new_rx) = mpsc::channel();
    seat_for_test(
        &mut world,
        GhostSession::for_test(
            Some(new_tx),
            PathBuf::from("balloon_visibility_phase_notice_tests/new"),
        ),
    );
    let new_state = &mut wiring().1.balloon_visibility;

    // 較正: 前のゴーストの状態のままなら、このフレームで番号 1 の知らせが立つ（判断だけ・送らない）。
    assert_eq!(
        expiry_frame()
            .timeout(WAIT)
            .run(&mut old_state)
            .timeout_notice,
        Some(TALK_ID),
        "較正: 切替が無ければ満了のフレーム"
    );

    frame(new_state, &world, expiry_frame());
    frame(
        new_state,
        &world,
        Frame::new(&[(0, seen(3, true))]).at(END + WAIT + TimeSpan::from_millis(5_000)),
    );
    assert_eq!(
        received(&new_rx),
        vec![],
        "前のゴーストの番号は新しいゴーストへ届かない"
    );
    assert_eq!(
        received(&old_rx),
        vec![],
        "降ろした前のゴーストへも送らない"
    );

    // 新しいゴーストが自分のトーク（番号 1）を終えて時間切れになれば、その kanade へ 1 通。
    talk_until_just_before_timeout(new_state, &world);
    frame(new_state, &world, expiry_frame());
    assert_eq!(received(&new_rx), vec![TALK_ID]);
}
