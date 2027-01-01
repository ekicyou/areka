//! 終わりに席をまたいで MAKOTO の DLL を片付ける順のテスト（偽の SHIORI と偽の DLL・実際の窓は作らない）。

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use areka_ghost::MakotoHost;
use areka_kanade::CloseReason;
use areka_runtime::spine::hold_support::HoldAt;
use areka_runtime::spine::{Progress, RecordedCall, ScriptedShioriHandle, wait_until};
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_seats_shutdown::{
    SeatToDown, down_then_wait_makoto, shutdown_all_seats, take_seats_for_exit,
};
use crate::ghost_session::GhostSeatOrigin;
use crate::ghost_switch_test_support::{
    FakeShiori, SwitchRig, script_without_unload, standard_script,
};
use crate::makoto_test_support::{FakeDll, HangAt};

const REASON: CloseReason = CloseReason::User { scope: 0 };
/// 負荷でも先に切れない長さ。越えるのは赤のときだけ。
const WIDE: Duration = Duration::from_secs(60);

/// A（SHIORI は `a`）、B の順に起こし、降ろす順に取り出した足場。
fn two_seats(a: FakeShiori) -> (SwitchRig, Vec<SeatToDown>) {
    let mut rig = SwitchRig::new(vec![
        ("A", a),
        (
            "B",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0B\e"))),
        ),
    ]);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.wire_app_memory();
    rig.boot("A");
    assert!(rig.wait_steady(), "A が起きない");
    let b_dir = rig.root.ghost_dir("B");
    boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B を起こす");
    let booted = |rig: &SwitchRig| {
        rig.calls("B").last().is_some_and(|calls| {
            calls
                .iter()
                .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "basewareversion"))
        })
    };
    assert!(rig.pump_until(booted), "B が起きない");
    let seats = take_seats_for_exit(&mut rig.world);
    assert_eq!(seats.len(), 2);
    (rig, seats)
}

fn chain(seat: &SeatToDown) -> Arc<MakotoHost> {
    let runtime = seat.session.ghost.runtime().expect("席に実行系が在る");
    Arc::clone(runtime.makoto())
}

/// 降ろしの止まった DLL を 2 席に載せて `down` で降ろし、降ろしと DLL の打ち切りの記録を書かれた順に返す。
fn down_with_hung_unloads<R>(
    a: FakeShiori,
    down: impl FnOnce(Vec<SeatToDown>) -> R,
) -> (Vec<(String, String)>, [usize; 2]) {
    let (_rig, seats) = two_seats(a);
    let dll_a = FakeDll::load_into(&chain(&seats[0]), "A", HangAt::Unload);
    let dll_b = FakeDll::load_into(&chain(&seats[1]), "B", HangAt::Unload);

    let (_down, events) = capture(|| down(seats));

    let lines = events
        .iter()
        .filter_map(|e| {
            let event = e.field_str("event")?;
            [
                "seat_shut_down",
                "seat_shut_down_failed",
                "makoto_unload_cut",
            ]
            .contains(&event)
            .then(|| {
                let ghost = e.field_str("ghost").unwrap_or_default();
                (event.to_owned(), ghost.to_owned())
            })
        })
        .collect();
    (lines, [dll_a.kills(), dll_b.kills()])
}

fn lines(expected: [(&str, &str); 4]) -> Vec<(String, String)> {
    expected
        .map(|(event, ghost)| (event.to_owned(), ghost.to_owned()))
        .to_vec()
}

/// 偽の SHIORI が固まるまで待つ。
fn wait_held(shiori: &ScriptedShioriHandle) -> bool {
    wait_until(
        "偽の SHIORI の固まり",
        Progress::Count(&|| shiori.call_count()),
        || shiori.holding(),
    )
    .inspect_err(|failure| eprintln!("{failure}"))
    .is_ok()
}

#[test]
fn hung_unloads_are_waited_for_only_after_every_seat_is_down() {
    let a = FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e")));

    let (events, kills) = down_with_hung_unloads(a, |seats| {
        down_then_wait_makoto(seats, REASON, WIDE, Duration::ZERO)
    });

    assert_eq!(
        events,
        lines([
            ("seat_shut_down", "A"),
            ("seat_shut_down", "B"),
            ("makoto_unload_cut", "A"),
            ("makoto_unload_cut", "B"),
        ])
    );
    assert_eq!(kills, [1, 1]);
}

#[test]
fn a_seat_that_fails_to_go_down_still_has_its_unload_waited_for() {
    let a = FakeShiori::Scripted(Box::new(script_without_unload));

    // 本番の入口から降ろし、入口がこの順につながっていることも見る（降ろしの上限まで待つ）。
    let (events, kills) =
        down_with_hung_unloads(a, |seats| shutdown_all_seats(seats, REASON, None));

    assert_eq!(
        events,
        lines([
            ("seat_shut_down_failed", "A"),
            ("seat_shut_down", "B"),
            ("makoto_unload_cut", "A"),
            ("makoto_unload_cut", "B"),
        ])
    );
    assert_eq!(kills, [1, 1]);
}

/// 先の席が SHIORI の `OnClose` で止まっている間に、後の席の応答待ちが、先の席と同じ猶予で切れる。
#[test]
fn the_reply_grace_of_a_later_seat_runs_while_an_earlier_seat_goes_down() {
    let (rig, seats) = two_seats(FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0A\e").hold_at(HoldAt::Notify("OnClose"))
    })));
    let shiori_a = rig.handle("A");
    let chain_b = chain(&seats[1]);
    let dll_b = FakeDll::load_into(&chain_b, "B", HangAt::Exchange);
    let talk = thread::spawn(move || chain_b.translate("x", "test"));
    dll_b.wait_hanging();
    let watcher = {
        let dll_b = dll_b.clone();
        thread::spawn(move || {
            let held = wait_held(&shiori_a);
            let script = talk.join().expect("翻訳は panic しない");
            let seen = (held, script, dll_b.kills(), shiori_a.holding());
            shiori_a.release();
            seen
        })
    };

    down_then_wait_makoto(seats, REASON, Duration::ZERO, WIDE);

    assert_eq!(
        watcher.join().expect("見張りは panic しない"),
        (true, "x".to_owned(), 1, true),
        "A が固まった・B は元の台詞に戻った・B の DLL を 1 回終わらせた・A はまだ固まっている"
    );
}
