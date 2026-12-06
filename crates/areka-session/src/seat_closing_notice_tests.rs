//! 1 体の終了で周りへ送る `OnOtherGhostClosed` と、呼び出しの起動の途中で止まった席の結合テスト。

use areka_placement::seat::put_in_seat_map;
use areka_runtime::spine::RecordedCall;
use log_capture_kit::{CapturedEvent, capture};

use super::stop_tests::{
    boot_pair, booted, calls, finish, ghost, memory, pump, rig, route, script, seats, settle,
    unloaded,
};
use super::*;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::seat_arrival::ArrivalPending;

fn farewell(folder: &str, close: &str) -> FakeShiori {
    let (boot, close) = (format!(r"\0{folder}\e"), close.to_owned());
    FakeShiori::Scripted(Box::new(move || {
        standard_script(&boot)
            .get("OnClose", Ok(Some(close.clone())))
            .get("OnOtherGhostClosed", Ok(None))
    }))
}

/// `folder` の最後の起動が受けた `OnOtherGhostClosed` の (Ref0, Ref1, Ref2)。
fn closed(rig: &SwitchRig, folder: &str) -> Vec<(String, String, String)> {
    calls(rig, folder)
        .into_iter()
        .filter_map(|c| match c {
            RecordedCall::Get { id, references } if id == "OnOtherGhostClosed" => Some((
                references[0].clone(),
                references[1].clone(),
                references[2].clone(),
            )),
            _ => None,
        })
        .collect()
}

fn face(folder: &str, script: &str) -> Vec<(String, String, String)> {
    vec![(
        format!("{folder}のさくら"),
        script.to_owned(),
        folder.to_owned(),
    )]
}

fn position(events: &[CapturedEvent], name: &str, notice: Option<&str>) -> Option<usize> {
    events.iter().position(|e| {
        e.field_str("event") == Some(name)
            && notice.is_none_or(|n| e.field_str("notice") == Some(n))
    })
}

fn count(events: &[CapturedEvent], name: &str) -> usize {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .count()
}

#[test]
fn a_handshake_tells_the_rest_with_the_farewell_before_the_seat_is_unseated() {
    let mut rig = rig(vec![("A", farewell("A", r"\0bye\-")), ("B", ghost("B"))]);
    let (a, _b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")));

    let (_, events) = capture(|| {
        request_close(&mut rig.world, a, 0);
        assert!(pump(&mut rig, |rig| !seats(rig).contains(&a)
            && !closed(rig, "B").is_empty()));
    });

    let sent = position(
        &events,
        "other_ghost_notice_sent",
        Some("OnOtherGhostClosed"),
    );
    let unseated = position(&events, "seat_unseated", None);
    let observed = (closed(&rig, "B"), sent.is_some() && sent < unseated);
    finish(&mut rig);
    assert_eq!(
        observed,
        (face("A", r"\0bye\-"), true),
        "B へ A の顔と別れの台本・送るのは席を外す前: {events:?}"
    );
}

#[test]
fn a_script_end_tells_the_rest_with_the_ending_script() {
    let mut rig = rig(vec![
        ("A", ghost("A")),
        ("B", FakeShiori::Scripted(script(r"\0B\-"))),
    ]);
    let (_a, b) = boot_pair(&mut rig, "A", "B");

    assert!(pump(&mut rig, |rig| !seats(rig).contains(&b)
        && !closed(rig, "A").is_empty()));

    let observed = closed(&rig, "A");
    finish(&mut rig);
    assert_eq!(observed, face("B", r"\0B\-"), "A へ B の顔と `\\-` の台本");
}

#[test]
fn a_faulted_seat_tells_the_rest_with_an_empty_script_when_the_default_runs_elsewhere() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        (default, ghost(default)),
        ("B", FakeShiori::ConnectFail),
    ]);
    let (_a, b) = boot_pair(&mut rig, default, "B");

    assert!(pump(&mut rig, |rig| !seats(rig).contains(&b)
        && !closed(rig, default).is_empty()));

    let observed = closed(&rig, default);
    finish(&mut rig);
    assert_eq!(observed, face("B", ""), "既定へ B の顔と空の台本");
}

#[test]
fn a_seat_that_cannot_fall_back_tells_the_rest_with_an_empty_script() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        ("A", ghost("A")),
        ("B", FakeShiori::ConnectFail),
        (default, FakeShiori::ConnectFail),
    ]);
    let (_a, b) = boot_pair(&mut rig, "A", "B");

    let (_, events) = capture(|| {
        assert!(pump(&mut rig, |rig| !seats(rig).contains(&b)
            && !closed(rig, "A").is_empty()));
    });

    let seen: Vec<_> = closed(&rig, "A")
        .into_iter()
        .map(|(sakura, script, name)| (!sakura.is_empty(), script, !name.is_empty()))
        .collect();
    let observed = (seen, rig.exit_requested());
    finish(&mut rig);
    assert_eq!(
        observed,
        (vec![(true, String::new(), true)], false),
        "既定も起きず戻せない席: A へ席の顔と空の台本・終えない: {events:?}"
    );
}

#[test]
fn close_all_the_last_seat_and_the_app_end_tell_no_one() {
    let mut all = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
    let (a, _) = boot_pair(&mut all, "A", "B");
    assert!(pump(&mut all, |rig| booted(rig, "B")));
    request_close_all(&mut all.world, a, 0);
    assert!(pump(&mut all, SwitchRig::exit_requested));
    let close_all = (closed(&all, "A").len(), closed(&all, "B").len());
    finish(&mut all);

    let mut last = rig(vec![("A", ghost("A")), ("B", ghost("B"))]);
    let (a, b) = boot_pair(&mut last, "A", "B");
    assert!(pump(&mut last, |rig| booted(rig, "B")));
    request_close(&mut last.world, a, 0);
    assert!(pump(&mut last, |rig| !seats(rig).contains(&a)));
    request_close(&mut last.world, b, 0);
    assert!(pump(&mut last, SwitchRig::exit_requested));
    let last_one = (closed(&last, "A").len(), closed(&last, "B").len());
    finish(&mut last);

    let mut ending = rig(vec![
        ("A", ghost("A")),
        ("B", FakeShiori::Scripted(script(r"\0B\-"))),
    ]);
    let (a, _) = boot_pair(&mut ending, "A", "B");
    begin_app_ending(&mut ending.world);
    assert!(settle(&mut ending, |rig| unloaded(rig, "B")));
    let (_, events) = capture(|| route(&mut ending.world));
    let app_end = (
        closed(&ending, "A").len(),
        count(&events, "seat_stop_left_for_exit"),
        seats(&ending).contains(&a),
    );
    finish(&mut ending);

    assert_eq!(
        (close_all, last_one, app_end),
        ((0, 0), (0, 1), (0, 1, true)),
        "すべて終了で 0・最後の 1 体は誰へも送らない（先に降りた A の分だけ B が受ける）・アプリの終わりで 0"
    );
}

#[test]
fn a_called_seat_stopping_before_its_boot_talk_ends_leaves_without_falling_back() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        ("A", ghost("A")),
        ("B", FakeShiori::ConnectFail),
        (default, ghost(default)),
    ]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    put_in_seat_map(
        &mut rig.world,
        b,
        ArrivalPending::Called {
            caller: a,
            caller_folder: "A".into(),
        },
    );

    let (_, events) = capture(|| {
        assert!(pump(&mut rig, |rig| !seats(rig).contains(&b)));
    });

    let failed: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_call_failed"))
        .map(|e| (e.field_str("reason"), e.field("how")))
        .collect();
    let observed = (
        rig.exit_requested(),
        seats(&rig),
        rig.calls(default).len(),
        memory(&rig),
        closed(&rig, "A").len(),
        failed,
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            false,
            vec![a],
            0,
            (Some("A".to_owned()), Some("A".to_owned())),
            0,
            vec![(Some("stopped_before_boot_talk_end"), Some("Fault"))],
        ),
        "終えない・B だけ降りる・既定を起こさない・名簿から外れる・周りへ送らない・呼べなかった記録 1 本: {events:?}"
    );
}
