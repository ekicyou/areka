//! 席の止まりの振り分けの結合テスト（同じ World に偽の SHIORI のゴーストを 2 体起こす）。
//!
//! 止まりの知らせは、終わる相と同じく席を起きた順に汲み、予約の無い止まりを [`on_seat_stopped`] へ渡す。

use std::sync::mpsc;
use std::time::{Duration, Instant};

use areka_ghost::dispatcher::DispatcherMsg;
use areka_kanade::{KanadeNotice, WaitBudget};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, take_from_seat_map};
use areka_runtime::spine::{Progress, RecordedCall, run_bounded_watching, wait_until};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::boot_resolve::{read_last_ghost, read_session_mark};
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_seats_test_support::first_seat;
use crate::ghost_session::{GhostSeatOrigin, GhostSeats};
use crate::ghost_switch::switch_in_flight;
use crate::ghost_switch_test_support::{FakeShiori, Stall, SwitchRig, standard_script};

fn script(on_boot: &str) -> Box<dyn Fn() -> areka_runtime::spine::ScriptedShioriBackendBuilder> {
    let text = on_boot.to_owned();
    Box::new(move || {
        standard_script(&text)
            .get("OnCloseAll", Ok(None))
            .get("OnClose", Ok(None))
    })
}

fn ghost(folder: &str) -> FakeShiori {
    FakeShiori::Scripted(script(&format!(r"\0{folder}\e")))
}

fn rig(scripts: Vec<(&str, FakeShiori)>) -> SwitchRig {
    let mut rig = SwitchRig::new(scripts);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig
}

fn calls(rig: &SwitchRig, folder: &str) -> Vec<RecordedCall> {
    rig.calls(folder).last().cloned().unwrap_or_default()
}

fn got(rig: &SwitchRig, folder: &str, want: &str) -> bool {
    calls(rig, folder).iter().any(|c| match c {
        RecordedCall::Get { id, .. } | RecordedCall::Notify { id, .. } => id == want,
        _ => false,
    })
}

fn booted(rig: &SwitchRig, folder: &str) -> bool {
    got(rig, folder, "basewareversion")
}

fn unloaded(rig: &SwitchRig, folder: &str) -> bool {
    calls(rig, folder)
        .iter()
        .any(|c| matches!(c, RecordedCall::Unload))
}

fn gets(rig: &SwitchRig, folder: &str) -> Vec<String> {
    calls(rig, folder)
        .iter()
        .filter_map(|c| match c {
            RecordedCall::Get { id, .. } if id.starts_with("OnClose") => Some(id.clone()),
            _ => None,
        })
        .collect()
}

/// 全部の席の届いた知らせを席を起きた順に汲み、予約の無い止まりを判定へ渡す。
fn route(world: &mut World) {
    drain_reaped(world);
    let drained: Vec<(GhostSeatId, KanadeNotice)> = match (
        world.get_resource::<GhostSeatIndex>(),
        world.get_non_send::<GhostSeats>(),
    ) {
        (Some(index), Some(seats)) => seats
            .in_boot_order(index)
            .flat_map(|(seat, s)| s.notices().try_iter().map(move |n| (seat, n)))
            .collect(),
        _ => Vec::new(),
    };
    for (seat, notice) in drained {
        match notice {
            KanadeNotice::Stopped(stopped) if switch_in_flight(world, seat).is_none() => {
                on_seat_stopped(world, seat, stopped)
            }
            KanadeNotice::Stopped(stopped) => {
                crate::ghost_switch::on_ghost_stopped(world, seat, stopped)
            }
            notice => crate::ghost_switch::on_notice(world, seat, notice),
        }
    }
}

/// 台詞の時計を `held` でない席へ進めながら、止まりを判定へ渡して `done` まで回す。
#[track_caller]
fn pump_holding(
    rig: &mut SwitchRig,
    held: &[GhostSeatId],
    mut done: impl FnMut(&SwitchRig) -> bool,
) -> bool {
    let probe = rig.progress_probe();
    let what = format!("{}", std::panic::Location::caller());
    let mut clock = dola::now();
    let result = wait_until(&what, Progress::Count(&probe), || {
        clock = clock + dola::TimeSpan::from_millis(100);
        for seat in seats(rig).into_iter().filter(|s| !held.contains(s)) {
            tick(rig, seat, clock);
        }
        route(&mut rig.world);
        done(rig)
    });
    if let Err(failure) = &result {
        eprintln!("{failure}");
    }
    result.is_ok()
}

#[track_caller]
fn pump(rig: &mut SwitchRig, done: impl FnMut(&SwitchRig) -> bool) -> bool {
    pump_holding(rig, &[], done)
}

/// `first` を起動の席で、`second` をふつうの 2 体目で起こす。
fn boot_pair(rig: &mut SwitchRig, first: &str, second: &str) -> (GhostSeatId, GhostSeatId) {
    rig.boot(first);
    assert!(pump(rig, |rig| booted(rig, first)), "{first} が起きない");
    let a = first_seat(&rig.world).expect("1 体目の席");
    let dir = rig.root.ghost_dir(second);
    let b = boot_extra_seat(&mut rig.world, &dir, GhostSeatOrigin::Startup).expect("2 体目");
    (a, b)
}

fn seats(rig: &SwitchRig) -> Vec<GhostSeatId> {
    rig.world
        .get_resource::<GhostSeatIndex>()
        .map(|index| index.in_boot_order().collect())
        .unwrap_or_default()
}

fn alive(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    rig.world
        .non_send::<GhostSeats>()
        .get(seat)
        .is_some_and(|s| s.runtime().is_some())
}

/// 起動中の印・最後に使ったゴースト。
fn memory(rig: &SwitchRig) -> (Option<String>, Option<String>) {
    (
        read_session_mark(&rig.app_dir()),
        read_last_ghost(&rig.app_dir()),
    )
}

fn some(mark: &str, last: &str) -> (Option<String>, Option<String>) {
    (Some(mark.to_owned()), Some(last.to_owned()))
}

fn count(events: &[CapturedEvent], name: &str) -> usize {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .count()
}

/// 背景で降ろし中の席を待ち切り、残った席を有界に降ろす。
fn finish(rig: &mut SwitchRig) {
    if let Some(mut reaper) = rig.world.get_non_send_mut::<SeatReaper>() {
        let waited = reaper.wait(WaitBudget {
            started: Instant::now(),
            limit: Duration::from_secs(30),
        });
        assert!(waited.cut.is_empty(), "背景の降ろしが終わらない");
        assert!(
            waited.finished.iter().all(|d| d.ok),
            "{:?}",
            waited.finished
        );
    }
    for seat in seats(rig) {
        let Some(session) = rig.world.non_send_mut::<GhostSeats>().take(seat) else {
            continue;
        };
        let (session, _wiring) = session.into_sendable_for_test();
        let (tx, rx) = mpsc::channel();
        let probe = rig.progress_probe();
        run_bounded_watching(
            "席のゴーストを降ろす",
            Progress::Count(&probe),
            move || {
                let _ = tx.send(session.into_inner().shutdown(CloseReason::System).is_ok());
            },
        );
        assert!(rx.recv().unwrap_or(false), "席 {seat} を降ろせる");
    }
}

fn tick(rig: &SwitchRig, seat: GhostSeatId, now: dola::TimePoint) {
    if let Some(dispatcher) = rig
        .world
        .non_send::<GhostSeats>()
        .get(seat)
        .and_then(|s| s.dispatcher())
    {
        let _ = dispatcher.send(DispatcherMsg::Tick { now });
    }
}

#[test]
fn a_handshake_takes_down_only_that_seat_and_the_app_keeps_running() {
    let mut rig = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")));

    let (_, events) = capture(|| {
        request_close(&mut rig.world, a, 0);
        assert!(
            pump(&mut rig, |rig| !seats(rig).contains(&a)),
            "A が降りない"
        );
    });

    let observed = (
        rig.exit_requested(),
        seats(&rig),
        alive(&rig, b),
        gets(&rig, "A"),
        memory(&rig),
        count(&events, "seat_unseated"),
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            false,
            vec![b],
            true,
            vec!["OnClose".to_owned()],
            some("B", "B"),
            1
        ),
        "終了の指示・残った席・B が動く・A の握手・印と記憶・降ろした記録: {events:?}"
    );
}

#[test]
fn a_script_end_takes_down_only_that_seat() {
    let mut rig = rig(vec![
        ("A", ghost("A")),
        ("B", FakeShiori::Scripted(script(r"\0B\-"))),
    ]);
    let (a, b) = boot_pair(&mut rig, "A", "B");

    let (_, events) = capture(|| {
        assert!(
            pump(&mut rig, |rig| !seats(rig).contains(&b)),
            "B が降りない"
        );
    });

    let observed = (
        rig.exit_requested(),
        seats(&rig),
        alive(&rig, a),
        gets(&rig, "B"),
        memory(&rig),
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (false, vec![a], true, Vec::<String>::new(), some("A", "A")),
        "終了の指示・残った席・A が動く・B に終了のイベントを足さない・印と記憶: {events:?}"
    );
}

/// 台詞の時計を進めるだけで知らせは汲まずに `done` まで待つ（同じ巡で汲む止まりを溜める）。
#[track_caller]
fn settle(rig: &mut SwitchRig, mut done: impl FnMut(&SwitchRig) -> bool) -> bool {
    let probe = rig.progress_probe();
    let what = format!("{}", std::panic::Location::caller());
    let mut clock = dola::now();
    let result = wait_until(&what, Progress::Count(&probe), || {
        clock = clock + dola::TimeSpan::from_millis(100);
        for seat in seats(rig) {
            tick(rig, seat, clock);
        }
        done(rig)
    });
    if let Err(failure) = &result {
        eprintln!("{failure}");
    }
    result.is_ok()
}

fn stalled(folder: &str, stall: &Stall) -> FakeShiori {
    FakeShiori::ScriptedStalled(script(&format!(r"\0{folder}\e")), stall.clone())
}

fn quit_seat(rig: &SwitchRig) -> Option<GhostSeatId> {
    rig.world
        .get_resource::<crate::ghost_quit::QuitSeat>()
        .map(|q| q.0)
}

#[test]
fn the_app_ends_after_the_closing_seat_handshake_when_the_rest_ends_by_script() {
    let stall = Stall::at("OnClose");
    let mut rig = rig(vec![
        ("A", stalled("A", &stall)),
        ("B", FakeShiori::Scripted(script(r"\0B\-"))),
    ]);
    let (a, b) = boot_pair(&mut rig, "A", "B");

    let (before, events) = capture(|| {
        request_close(&mut rig.world, a, 0);
        assert!(pump_holding(&mut rig, &[b], |_| stall.entered()));
        assert!(
            pump(&mut rig, |rig| !seats(rig).contains(&b)),
            "B が降りない"
        );
        let before = rig.exit_requested();
        stall.release();
        assert!(
            pump(&mut rig, SwitchRig::exit_requested),
            "A の握手の後に終わらない"
        );
        before
    });

    let observed = (
        before,
        gets(&rig, "A"),
        quit_seat(&rig),
        count(&events, "app_exit"),
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (false, vec!["OnClose".to_owned()], Some(a), 1),
        "B が止まった時点で終えない・A に OnCloseAll を足さない・終わりを起こした席・終了の指示: {events:?}"
    );
}

#[test]
fn close_all_stopping_both_in_one_pass_quits_exactly_once() {
    let mut rig = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")));

    request_close_all(&mut rig.world, b, 2);
    assert!(settle(&mut rig, |rig| unloaded(rig, "A") && unloaded(rig, "B")));
    let (_, events) = capture(|| route(&mut rig.world));

    let observed = (
        rig.exit_requested(),
        count(&events, "app_exit"),
        seats(&rig),
        (gets(&rig, "A"), gets(&rig, "B")),
        memory(&rig).1,
    );
    finish(&mut rig);
    let all = vec!["OnCloseAll".to_owned(), "OnClose".to_owned()];
    assert_eq!(
        observed,
        (true, 1, vec![b], (all.clone(), all), Some("A|B".to_owned())),
        "終了の指示・ちょうど 1 回・先に汲んだ A だけを降ろす・握手・記憶: {events:?} {a}"
    );
}

#[test]
fn close_all_stopping_in_separate_passes_keeps_both_in_last_in_boot_order() {
    let stall = Stall::at("OnClose");
    let mut rig = rig(vec![("A", ghost("A")), ("B", stalled("B", &stall))]);
    let (a, _b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")));

    let (_, events) = capture(|| {
        request_close_all(&mut rig.world, a, 0);
        assert!(pump(&mut rig, |rig| !seats(rig).contains(&a) && stall.entered()));
        let first = (rig.exit_requested(), memory(&rig));
        stall.release();
        assert!(pump(&mut rig, SwitchRig::exit_requested));
        first
    });

    let observed = (count(&events, "app_exit"), memory(&rig).1);
    finish(&mut rig);
    assert_eq!(
        observed,
        (1, Some("A|B".to_owned())),
        "終了の指示は 1 回・記憶は起きた順の 2 体: {events:?}"
    );
}

#[test]
fn near_simultaneous_closes_take_only_the_user_seat_out_of_last() {
    for user_first in ["A", "B"] {
        let mut rig = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
        let (a, b) = boot_pair(&mut rig, "A", "B");
        assert!(pump(&mut rig, |rig| booted(rig, "B")));
        let (first, second, kept) = if user_first == "A" {
            (a, b, "B")
        } else {
            (b, a, "A")
        };

        request_close(&mut rig.world, first, 0);
        request_close(&mut rig.world, second, 0);
        assert!(settle(&mut rig, |rig| unloaded(rig, "A") && unloaded(rig, "B")));
        let (_, events) = capture(|| route(&mut rig.world));

        let observed = (rig.exit_requested(), memory(&rig).1);
        finish(&mut rig);
        assert_eq!(
            observed,
            (true, Some(kept.to_owned())),
            "{user_first} が先: 終了の指示・記憶に残るのは OnCloseAll の席だけ: {events:?}"
        );
    }
}

fn on_boot_refs(rig: &SwitchRig, folder: &str) -> Option<Vec<String>> {
    calls(rig, folder).into_iter().find_map(|c| match c {
        RecordedCall::Get { id, references } if id == "OnBoot" => Some(references),
        _ => None,
    })
}

#[test]
fn a_faulted_seat_falls_back_to_the_default_ghost_with_halt() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        ("A", ghost("A")),
        ("B", FakeShiori::ConnectFail),
        (default, ghost(default)),
    ]);
    let (a, b) = boot_pair(&mut rig, "A", "B");

    let (_, events) = capture(|| {
        assert!(pump(&mut rig, |rig| !rig.calls(default).is_empty()
            && switch_in_flight(&rig.world, b).is_none()));
    });

    let refs = on_boot_refs(&rig, default).unwrap_or_default();
    let observed = (
        rig.exit_requested(),
        seats(&rig),
        (refs.get(6).cloned(), refs.get(7).cloned()),
        memory(&rig),
        count(&events, "seat_fault_fall_back"),
    );
    finish(&mut rig);
    let both = format!("A|{default}");
    assert_eq!(
        observed,
        (
            false,
            vec![a, b],
            (Some("halt".to_owned()), Some("B".to_owned())),
            some(&both, &both),
            1,
        ),
        "終えない・席を保つ・OnBoot の Reference6／7・halt で伝えた B は印から外れる・記録: {events:?}"
    );
}

#[test]
fn a_faulted_seat_is_taken_down_without_an_exit_when_the_default_runs_elsewhere() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        (default, ghost(default)),
        ("B", FakeShiori::ConnectFail),
    ]);
    let (a, b) = boot_pair(&mut rig, default, "B");

    let (_, events) = capture(|| {
        assert!(pump(&mut rig, |rig| !seats(rig).contains(&b)));
    });

    let observed = (
        rig.exit_requested(),
        rig.world.contains_resource::<FirstExit>(),
        seats(&rig),
        memory(&rig),
        rig.calls(default).len(),
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            false,
            false,
            vec![a],
            some(&format!("{default}|B"), default),
            1
        ),
        "終えない・終了の出所が無い・B だけを降ろす・落ちた B は印に残る・既定を起こし直さない: {events:?}"
    );
}

#[test]
fn an_unwired_alt_f4_takes_down_only_that_seat_while_others_remain() {
    let mut rig = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")));
    take_from_seat_map::<MouseWiring>(&mut rig.world, b);

    let (_, events) = capture(|| on_unwired_close(&mut rig.world, b, 0));

    let observed = (
        rig.exit_requested(),
        seats(&rig),
        alive(&rig, a),
        memory(&rig),
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (false, vec![a], true, some("A", "A")),
        "終えない・B だけを降ろす・A が動く・印と記憶: {events:?}"
    );

    let mut last = rig_one();
    let only = first_seat(&last.world).expect("席");
    take_from_seat_map::<MouseWiring>(&mut last.world, only);
    on_unwired_close(&mut last.world, only, 0);
    let origin = last.world.get_resource::<FirstExit>().map(|f| f.0.clone());
    finish(&mut last);
    assert_eq!(
        origin,
        Some(ExitOrigin::OsClose),
        "最後の席なら今どおり終える"
    );
}

fn rig_one() -> SwitchRig {
    let mut rig = rig(vec![("A", ghost("A"))]);
    rig.boot("A");
    assert!(pump(&mut rig, |rig| booted(rig, "A")));
    rig
}

#[test]
fn a_seat_whose_background_teardown_fails_goes_back_into_the_mark() {
    let mut rig = rig_one();
    let (gone, _) = GhostSeatIndex::allocate(
        &mut rig.world,
        areka_placement::seat::GhostSeatNames {
            name: "X".to_owned(),
            sakura_name: String::new(),
        },
    );
    let mut reaper = SeatReaper::default();
    reaper.reap_with(gone, "X".to_owned(), || {
        Err(windows::core::Error::from_hresult(
            windows::Win32::Foundation::E_FAIL,
        ))
    });
    rig.world.insert_non_send(reaper);
    rig.world
        .get_resource_or_init::<SeatClosing>()
        .reaping
        .push((gone, "X".to_owned()));

    let back = wait_until("背景の失敗を汲む", Progress::Unknown, || {
        drain_reaped(&mut rig.world);
        memory(&rig).0.as_deref() == Some("A|X")
    });

    let left = rig.world.resource::<SeatClosing>().reaping.len();
    finish(&mut rig);
    assert_eq!(
        (back.is_ok(), left),
        (true, 0),
        "印へ戻る・降ろし中の控えを外す"
    );
}

#[test]
fn a_seat_taken_down_mid_reload_records_the_dropped_work_with_the_same_seat_id() {
    let mut rig = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")));
    areka_placement::seat::put_in_seat_map(
        &mut rig.world,
        b,
        crate::reload::ReloadInFlight {
            target: areka_runtime::reload_args::ReloadTarget::Ghost,
            origin: crate::reload::ReloadOrigin::Script,
            ghost: String::new(),
            stage: crate::reload::ReloadStage::Switching {
                reserved: std::path::PathBuf::from("b"),
            },
        },
    );

    let (_, events) = capture(|| {
        request_close(&mut rig.world, b, 0);
        assert!(
            pump(&mut rig, |rig| !seats(rig).contains(&b)),
            "B が降りない"
        );
    });

    let field = |name: &str, field: &str| {
        events
            .iter()
            .find(|e| e.field_str("event") == Some(name))
            .and_then(|e| e.field_str(field).map(str::to_owned))
    };
    let observed = (
        field("seat_work_dropped", "kind"),
        field("seat_work_dropped", "stage"),
        field("seat_work_dropped", "ghost"),
        field("seat_work_dropped", "seat") == field("seat_unseated", "seat"),
        alive(&rig, a),
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            Some("reload".to_owned()),
            Some("switching".to_owned()),
            Some("B".to_owned()),
            true,
            true
        ),
        "{events:?}"
    );
}
