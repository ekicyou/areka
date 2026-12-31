//! 終了の後始末での窓口の片付けのテスト。`desk_tests.rs` の子（道具立ての `Rig`・根・書庫を借りる）。
//!
//! 確かめること: 終了が始まると待っている依頼を始めずに捨て、捨てた書庫の件数とパスを `warn!` に
//! 1 件残す・終了の後に届いたイベントの頼みは kanade へ 0 件で、返信端は落ちる・預かった書庫
//! （起動中のゴーストへ入れる一周）は捨てて背景のスレッドを閉じた扱いで放す・展開し終えた書庫は
//! 返信端を落とし、書く前にやめた書庫として記録しない・終了が始まったかの問いへの答え・OS のセッションの終了では、降ろす待ちと同じ
//! 出発点から数えて合計が上限を超えない。

use std::time::{Duration, Instant};

use areka_input::{MouseWiring, RegionSource};
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_kanade::WaitBudget;
use areka_placement::seat::{forget_seat, put_in_seat_map};
use areka_runtime::app_exit::quit_app;
use areka_runtime::hit_region::HitRegion;
use areka_session::seat_closing::request_close_all;
use wintf::AppExit;

use super::*;
use crate::session_tests::position_of;
use areka_session::exit_wait::EXIT_WAIT_LIMIT;
use areka_session::session_end::end_session_from;

/// 待っている依頼（2 本の依頼と 1 本の依頼）は始めずに捨て、`warn!(install_pending_discarded)` を
/// 1 件残す。件数は捨てた書庫の数（まだ始めていない書庫）で、パスと
/// 数が揃う。背景のスレッドへは 1 件も渡らない。
#[test]
fn exit_discards_waiting_orders_with_archive_count_and_paths() {
    let mut rig = Rig::new();
    with_desk(&mut rig.world, |desk| desk.busy = true);
    let two = InstallOrder {
        seat: None,
        archives: vec![PathBuf::from("C:/a.nar"), PathBuf::from("C:/b.nar")],
        origin: InstallOrigin::Script,
    };
    assert_eq!(submit(&mut rig.world, two), SubmitVerdict::Queued);
    assert_eq!(
        submit(&mut rig.world, order_of(&[Path::new("C:/c.nar")])),
        SubmitVerdict::Queued
    );

    let (_, events) = capture(|| begin_close(&mut rig.world));
    let discarded = events_named(&events, "install_pending_discarded");
    assert_eq!(discarded.len(), 1, "{events:?}");
    assert_eq!(discarded[0].level, Level::WARN);
    assert_eq!(discarded[0].field("count"), Some("3"), "件数は書庫の数");
    let paths = discarded[0].field("paths").unwrap_or_default();
    for path in ["C:/a.nar", "C:/b.nar", "C:/c.nar"] {
        assert!(paths.contains(path), "{path} が載る: {paths}");
    }
    assert!(rig.world.non_send::<InstallDesk>().queue.is_empty());

    with_desk(&mut rig.world, |desk| desk.busy = false);
    rig.drain();
    assert!(rig.orders.try_recv().is_err(), "捨てた依頼は渡らない");
}

/// 終了の前に手元に置いた頼みも、終了の後に届いた頼み（イベント・素性）も、kanade へは 0 件で、
/// 返信端は落ちる（背景のスレッドは閉じた扱いで止まる）。予約が下りた後も送らない。
#[test]
fn asks_after_exit_reach_kanade_zero_times() {
    let tmp = TempPath::new("desk-exit-asks");
    let mut rig = Rig::new();
    let kanade = rig.put_ghost(tmp.path().to_path_buf());
    rig.world
        .put_first_seat_map(reservation(SwitchStage::SendOff));
    let before = rig.ask_raise("OnInstallBegin", false);
    rig.drain();
    assert!(
        matches!(before.try_recv(), Ok(None)),
        "予約の間は手元に置く"
    );

    let (_, events) = capture(|| begin_close(&mut rig.world));
    let discarded = events_named(&events, "install_pending_discarded");
    assert_eq!(discarded.len(), 1, "{events:?}");
    assert_eq!(discarded[0].field("count"), Some("0"));
    assert!(
        discarded[0]
            .field("held")
            .is_some_and(|h| h.contains("OnInstallBegin")),
        "{events:?}"
    );

    let after = rig.ask_raise("OnInstallComplete", false);
    let (facts_reply, facts) = reply_channel();
    rig.asks
        .send(DeskAsk::Facts { reply: facts_reply })
        .unwrap();
    rig.world.take_first_seat_map::<SwitchInFlight>();
    rig.drain();
    rig.drain();

    assert_eq!(kanade.try_iter().count(), 0, "kanade へは 1 件も送らない");
    assert!(before.try_recv().is_err(), "手元の頼みの返信端は落ちる");
    assert!(after.try_recv().is_err(), "終了の後の頼みの返信端は落ちる");
    assert!(facts.try_recv().is_err(), "素性の頼みの返信端も落ちる");
}

/// 「切替を頼んだ」まま終了が始まった預かった書庫は捨てる: 背景のスレッドの返信端が落ち（閉じた
/// 扱い）、捨てた宛先が `warn!(install_pending_discarded)` に載る。書く前なので、門の名前（書庫の
/// パス）は `exit_wait_abandoned` に残る。切替の道筋から後で呼ばれても展開しない。
#[test]
fn exit_discards_a_parked_overwrite_and_releases_the_worker() {
    let tmp = TempPath::new("desk-exit-parked");
    let root = root_with_ghost(&tmp, "A");
    let mut rig = Rig::new();
    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    let _kanade = rig.put_ghost(root.ghost_dir("A"));
    let answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    rig.drain();
    assert!(matches!(answer.try_recv(), Ok(None)), "切替を頼んで預かる");
    let gate = rig.world.non_send::<InstallDesk>().gate.clone();
    assert!(gate.begin("C:/A.nar".to_owned()));

    let (_, events) = capture(|| begin_close(&mut rig.world));
    assert!(
        answer.try_recv().is_err(),
        "背景のスレッドは閉じた扱いで放す"
    );
    let discarded = events_named(&events, "install_pending_discarded");
    assert_eq!(discarded.len(), 1, "{events:?}");
    assert!(
        discarded[0]
            .field("overwrite")
            .is_some_and(|o| o.contains("\"A\"") && o.contains("requested")),
        "{events:?}"
    );
    let abandoned = events_named(&events, "exit_wait_abandoned");
    assert_eq!(abandoned.len(), 1, "{events:?}");
    assert_eq!(abandoned[0].field_str("label"), Some("C:/A.nar"));

    run_overwrite_between(&mut rig.world, GhostSeatId::FIRST);
    assert!(
        !root
            .ghost_dir("A")
            .join("ghost/master/overwritten.txt")
            .exists(),
        "捨てた書庫は展開しない"
    );
}

/// 展開し終えて起こし直した（定常到達を待っている）書庫は、終了で返信端を落とし、書く前にやめた
/// 書庫として記録しない（門は展開した背景のスレッドが手放している）。
#[test]
fn exit_after_the_overwrite_was_extracted_drops_the_reply_without_abandoning() {
    let tmp = TempPath::new("desk-exit-ran");
    let root = root_with_ghost(&tmp, "A");
    let mut rig = Rig::new();
    rig.world
        .insert_resource(areka_session::reload::test_support::boot_context(
            root.dir(),
            &root,
        ));
    let _kanade = rig.put_ghost(root.ghost_dir("A"));
    let answer = rig.ask_overwrite(ghost_archive(&tmp, "A"));
    let gate = rig.world.non_send::<InstallDesk>().gate.clone();
    assert!(gate.begin("C:/A.nar".to_owned()));
    rig.drain();
    run_overwrite_between(&mut rig.world, GhostSeatId::FIRST);
    assert!(
        matches!(answer.try_recv(), Ok(Some(OverwriteAnswer::Down { .. }))),
        "降ろしたと返す"
    );
    gate.end();
    let (reply, extracted) = reply_channel();
    rig.asks.send(DeskAsk::Extracted { reply }).unwrap();
    rig.drain();
    assert!(
        matches!(extracted.try_recv(), Ok(None)),
        "定常到達まで答えない"
    );

    let (_, events) = capture(|| begin_close(&mut rig.world));
    assert!(
        events_named(&events, "exit_wait_abandoned").is_empty(),
        "書き終えた書庫を書く前にやめたと記録しない: {events:?}"
    );
    assert!(extracted.try_recv().is_err(), "返信端を落とす");
    let discarded = events_named(&events, "install_pending_discarded");
    assert_eq!(discarded.len(), 1, "{events:?}");
    assert!(
        discarded[0]
            .field("overwrite")
            .is_some_and(|o| o.contains("resumed")),
        "{events:?}"
    );
}

impl Rig {
    fn ask_exit_started(&self) -> ReplyReceiver<bool> {
        let (reply, answer) = reply_channel();
        self.asks
            .send(DeskAsk::ExitStarted { reply })
            .expect("窓口の頼みの受信端は生きている");
        answer
    }

    fn exit_started(&mut self) -> Option<bool> {
        let answer = self.ask_exit_started();
        self.drain();
        answer.try_recv().expect("返信端は落ちていない")
    }
}

#[test]
fn exit_started_is_false_before_and_true_after_the_exit_is_requested() {
    let mut rig = Rig::new();
    assert_eq!(rig.exit_started(), Some(false));

    quit_app(&mut rig.world, ExitOrigin::Escape);

    assert_eq!(rig.exit_started(), Some(true));
}

/// 「すべて終了」の途中は、依頼の席が先に降りていて、アプリの終了がまだでも真。
#[test]
fn exit_started_is_true_during_close_all_after_the_requesting_seat_left() {
    fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
        HitRegion {
            scope,
            region: None,
            surface_point: (0, 0),
        }
    }
    let mut rig = Rig::new();
    let mut seat = |name: &str| {
        let (kanade, kanade_rx) = mpsc::channel();
        let (notice_tx, notices) = mpsc::channel();
        let id = add_seat_for_test(
            &mut rig.world,
            SeatFixture {
                name: name.to_owned(),
                sakura_name: String::new(),
                ghost_dir: PathBuf::from(format!("ghost/{name}")),
                kanade: kanade.clone(),
                notices,
                scopes: vec![0],
            },
        );
        put_in_seat_map(
            &mut rig.world,
            id,
            MouseWiring::new(kanade, RegionSource::Mock(no_hit)),
        );
        (id, kanade_rx, notice_tx)
    };
    let a = seat("a");
    let _b = seat("b");
    with_desk(&mut rig.world, |desk| {
        desk.busy = true;
        desk.order_seat = Some(a.0);
    });

    request_close_all(&mut rig.world, a.0, 0);
    forget_seat(&mut rig.world, a.0);

    assert!(!rig.world.contains_resource::<FirstExit>());
    assert_eq!(rig.exit_started(), Some(true));
}

#[test]
fn exit_started_gets_no_reply_once_the_desk_is_closing() {
    let mut rig = Rig::new();
    let _ = begin_close(&mut rig.world);

    let answer = rig.ask_exit_started();
    rig.drain();

    assert!(answer.try_recv().is_err(), "返信端は落ちる");
}

/// OS のセッションの終了: 展開の最中（門が書いている最中のまま）でも、後始末に入った時点から
/// 数えて上限で待つのをやめ、`warn!(exit_wait_timeout)` を 1 件残して後始末を終える。出発点を上限
/// だけ過去に置いた予算（前の段が上限を使い切った形）では待たずに戻る＝降ろす待ちの後に上限を
/// 数え直さず、合計は上限を超えない。数え直すと 3 秒待つ。
#[test]
fn os_session_end_waits_within_the_shared_budget() {
    let mut rig = Rig::new();
    rig.world.insert_non_send(AppExit::new());
    let gate = rig.world.non_send::<InstallDesk>().gate.clone();
    assert!(gate.begin("C:/A.nar → 根".to_owned()));
    assert!(gate.enter_write());

    let budget = WaitBudget {
        started: Instant::now() - EXIT_WAIT_LIMIT,
        limit: EXIT_WAIT_LIMIT,
    };
    let t0 = Instant::now();
    let ((), events) = capture(|| {
        end_session_from(&mut rig.world, budget)
            .expect("1 通目")
            .done()
    });
    let spent = t0.elapsed();

    let timeout = events_named(&events, "exit_wait_timeout");
    assert_eq!(timeout.len(), 1, "{events:?}");
    assert_eq!(timeout[0].field_str("label"), Some("C:/A.nar → 根"));
    let position = |name: &str| position_of(&events, name);
    assert!(
        position("exit_wait_timeout") < position("os_session_end_done"),
        "待ちは後始末の記録の前: {events:?}"
    );
    assert!(
        spent < Duration::from_secs(1),
        "使い切った予算では待たない（数え直すと上限まで待つ）: {spent:?}"
    );
    assert!(gate.is_closing());
}
