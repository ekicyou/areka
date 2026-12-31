//! 切り替えの途中の「終了」: 切り替えで `OnClose` を送った後に届いた終了の指示は、切り替え先を起こさずにその握手で止める。

use areka_kanade::{ChangeOrigin, KanadeStopCause};
use areka_runtime::spine::RecordedCall;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::stop_tests::{alive, boot_pair, booted, finish, ghost, memory, pump, rig, seats};
use super::*;
use crate::ghost_seats_test_support::first_seat;
use crate::ghost_switch::{
    GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch, switch_in_flight,
};
use crate::ghost_switch_test_support::{FakeShiori, Stall, SwitchRig, standard_script};
use areka_interface::exit::FirstExit;
use areka_interface::switch_in_flight::{SwitchStage, WelcomeAttempt};

fn count(events: &[CapturedEvent], name: &str) -> usize {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .count()
}

fn close_gets(rig: &SwitchRig, folder: &str) -> Vec<String> {
    rig.calls(folder)
        .last()
        .into_iter()
        .flatten()
        .filter_map(|c| match c {
            RecordedCall::Get { id, .. } if id.starts_with("OnClose") => Some(id.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_close_after_the_switch_on_close_ends_the_app_without_booting_the_target() {
    let stall = Stall::at("OnClose");
    let mut rig = SwitchRig::new(vec![
        (
            "A",
            FakeShiori::ScriptedStalled(
                Box::new(|| {
                    standard_script(r"\0A\e")
                        .get("OnGhostChanging", Ok(None))
                        .get("OnClose", Ok(None))
                }),
                stall.clone(),
            ),
        ),
        (
            "B",
            FakeShiori::Scripted(Box::new(|| standard_script(r"\0B\e"))),
        ),
    ]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.plant_boot_record("A");
    rig.plant_boot_record("B");
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    let a = first_seat(&rig.world).expect("A の席");

    let (outcome, events) = capture(|| {
        let verdict = request_ghost_switch(
            &mut rig.world,
            a,
            SwitchRequest {
                ghost: GhostSpec::Name("B".to_owned()),
                raise_event: true,
                origin: ChangeOrigin::Automatic,
                boot_event: None,
            },
        );
        let entered = rig.pump_talking_until(|_| stall.entered());
        request_close(&mut rig.world, a, 0);
        let closing = is_closing(&rig.world, a);
        stall.release();
        let exited = rig.pump_talking_until(SwitchRig::exit_requested);
        (verdict, entered, closing, exited)
    });

    let first_exit = rig
        .world
        .get_resource::<FirstExit>()
        .map(|f| matches!(f.0, ExitOrigin::KanadeStopped(KanadeStopCause::CloseSilent)));
    let observed = (
        outcome,
        close_gets(&rig, "A"),
        rig.calls("B").len(),
        count(&events, "switch_dropped_for_close"),
        first_exit,
    );
    let shutdown_ok = rig.shutdown();
    assert_eq!(
        (observed, shutdown_ok),
        (
            (
                (SwitchVerdict::Accepted, true, true, true),
                vec!["OnClose".to_owned()],
                0,
                1,
                Some(true),
            ),
            true
        ),
        "((受理, OnClose に入った, 止まりかけ, 終了の指示), A の閉じの GET, B を起こした回数, \
         切り替えを捨てた記録, 最初の出所が kanade の止まり), 降ろせた: {events:?}"
    );
}

fn leaving(folder: &str) -> FakeShiori {
    let text = format!(r"\0{folder}\e");
    FakeShiori::Scripted(Box::new(move || {
        standard_script(&text)
            .get("OnGhostChanging", Ok(None))
            .get("OnClose", Ok(None))
    }))
}

fn switch(rig: &mut SwitchRig, seat: GhostSeatId, folder: &str) -> SwitchVerdict {
    request_ghost_switch(
        &mut rig.world,
        seat,
        SwitchRequest {
            ghost: GhostSpec::Name(folder.to_owned()),
            raise_event: true,
            origin: ChangeOrigin::Automatic,
            boot_event: None,
        },
    )
}

fn other_ghost_changed(rig: &SwitchRig, folder: &str) -> Vec<Vec<String>> {
    rig.calls(folder)
        .last()
        .into_iter()
        .flatten()
        .filter_map(|c| match c {
            RecordedCall::Get { id, references } if id == "OnOtherGhostChanged" => {
                Some(references.clone())
            }
            _ => None,
        })
        .collect()
}

fn without_notice(boots: Vec<Vec<RecordedCall>>) -> Vec<Vec<RecordedCall>> {
    boots
        .into_iter()
        .map(|calls| {
            calls
                .into_iter()
                .filter(
                    |c| !matches!(c, RecordedCall::Get { id, .. } if id == "OnOtherGhostChanged"),
                )
                .collect()
        })
        .collect()
}

fn unseated(events: &[CapturedEvent]) -> Vec<(String, String)> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("seat_unseated"))
        .map(|e| {
            (
                e.field("ghost").unwrap_or_default().to_owned(),
                e.field("how").unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// 既定のゴーストがほかの席で動いているとき、切り替え先が起きない／迎え入れで失敗した席は既定を起こさずに降ろす。
#[test]
fn a_failed_switch_target_takes_down_the_seat_when_the_default_runs_elsewhere() {
    let default = DEFAULT_GHOST_FOLDER;
    // 起きなかった切替先は席に入らないので、降ろした席の名前は送り出したゴーストのまま。
    for (label, target, seated) in [
        ("welcome_fault", FakeShiori::ConnectFail, "A"),
        ("boot_failed", FakeShiori::WiringFail, "B"),
    ] {
        let mut rig = rig(vec![
            (default, ghost(default)),
            ("B", leaving("B")),
            ("A", target),
        ]);
        let (a, b) = boot_pair(&mut rig, default, "B");
        assert!(
            pump(&mut rig, |rig| booted(rig, "B")),
            "{label}: B が起きない"
        );

        let (verdict, events) = capture(|| {
            let verdict = switch(&mut rig, b, "A");
            assert!(
                pump(&mut rig, |rig| !seats(rig).contains(&b)),
                "{label}: B の席が降りない"
            );
            verdict
        });

        let observed = (
            verdict,
            rig.exit_requested(),
            rig.world.contains_resource::<FirstExit>(),
            seats(&rig),
            alive(&rig, a),
            rig.calls(default).len(),
            unseated(&events),
            count(&events, "ghost_switch_default_elsewhere"),
            memory(&rig).0,
        );
        finish(&mut rig);
        assert_eq!(
            observed,
            (
                SwitchVerdict::Accepted,
                false,
                false,
                vec![a],
                true,
                1,
                vec![(seated.to_owned(), "Lost".to_owned())],
                1,
                Some(format!("{default}|A")),
            ),
            "{label}: (受理, 終えない, 終了の出所が無い, B の席だけを降ろす, 既定の席が動く, 既定を起こした回数, \
             降ろした席, 記録, 落ちた A は印に残る): {events:?}"
        );
    }
}

/// 迎え入れの途中に「終了」を受け付けた席の切り替え先が失敗したら、既定へ戻さずに降ろし印に残す。
#[test]
fn a_closing_seat_whose_switch_target_fails_is_taken_down_without_the_default() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        ("A", ghost("A")),
        ("B", leaving("B")),
        ("C", FakeShiori::ConnectFail),
        (default, ghost(default)),
    ]);
    rig.add_ghost_copy("C");
    let (a, b) = boot_pair(&mut rig, "A", "B");
    assert!(pump(&mut rig, |rig| booted(rig, "B")), "B が起きない");

    let (closing, events) = capture(|| {
        switch(&mut rig, b, "C");
        let welcoming = |rig: &SwitchRig| {
            matches!(
                switch_in_flight(&rig.world, b).map(|f| f.stage),
                Some(SwitchStage::Welcoming {
                    attempt: WelcomeAttempt::Target
                })
            )
        };
        assert!(pump(&mut rig, welcoming), "切り替え先を迎え入れない");
        request_close(&mut rig.world, b, 0);
        let closing = is_closing(&rig.world, b);
        assert!(
            pump(&mut rig, |rig| !seats(rig).contains(&b)),
            "止まりかけの席が降りない"
        );
        closing
    });

    let observed = (
        closing,
        rig.exit_requested(),
        seats(&rig),
        alive(&rig, a),
        rig.calls(default).len(),
        unseated(&events),
        memory(&rig).0,
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            true,
            false,
            vec![a],
            true,
            0,
            vec![("C".to_owned(), "Fault".to_owned())],
            Some("A|C".to_owned()),
        ),
        "(止まりかけ, 終えない, 残った席, 残った席が動く, 既定を起こした回数, 降ろした席, 落ちた C は印に残る): {events:?}"
    );
}

fn welcoming_target(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    matches!(
        switch_in_flight(&rig.world, seat).map(|f| f.stage),
        Some(SwitchStage::Welcoming {
            attempt: WelcomeAttempt::Target
        })
    )
}

/// 1 体だけの止まりかけの席の切り替え先が迎え入れで失敗したら、その失敗の種類のままアプリを終える。
#[test]
fn a_lone_closing_seat_whose_switch_target_fails_ends_the_app_with_that_fault() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig(vec![
        ("A", leaving("A")),
        ("C", FakeShiori::ConnectFail),
        (default, ghost(default)),
    ]);
    rig.add_ghost_copy("C");
    rig.boot("A");
    assert!(pump(&mut rig, |rig| booted(rig, "A")), "A が起きない");
    let a = first_seat(&rig.world).expect("A の席");

    let (closing, events) = capture(|| {
        switch(&mut rig, a, "C");
        assert!(
            pump(&mut rig, |rig| welcoming_target(rig, a)),
            "切り替え先を迎え入れない"
        );
        request_close(&mut rig.world, a, 0);
        let closing = is_closing(&rig.world, a);
        assert!(
            pump(&mut rig, SwitchRig::exit_requested),
            "アプリが終わらない"
        );
        closing
    });

    let first_exit = rig.world.get_resource::<FirstExit>().map(|f| match &f.0 {
        ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault)) => Some(fault.kind),
        _ => None,
    });
    let observed = (
        closing,
        first_exit,
        rig.calls(default).len(),
        count(&events, "ghost_switch_default_skipped_closing"),
    );
    let shutdown_ok = rig.shutdown();
    assert_eq!(
        (observed, shutdown_ok),
        (
            (true, Some(Some(ShioriFaultKind::ConnectFailed)), 0, 1),
            true
        ),
        "((止まりかけ, 最初の出所の失敗の種類, 既定を起こした回数, 既定へ戻さなかった記録), 降ろせた): {events:?}"
    );
}

/// 2 体のとき、切り替え先が起きない／迎え入れで失敗した席だけを既定のゴーストへ戻し、ほかの席は変えない。
#[test]
fn a_failed_switch_target_falls_back_only_its_seat_to_the_default() {
    let default = DEFAULT_GHOST_FOLDER;
    for (label, target) in [
        ("welcome_fault", FakeShiori::ConnectFail),
        ("boot_failed", FakeShiori::WiringFail),
    ] {
        let mut rig = rig(vec![
            ("A", ghost("A")),
            ("B", leaving("B")),
            ("C", target),
            (default, ghost(default)),
        ]);
        rig.add_ghost_copy("C");
        let (a, b) = boot_pair(&mut rig, "A", "B");
        assert!(
            pump(&mut rig, |rig| booted(rig, "B")),
            "{label}: B が起きない"
        );
        let a_before = rig.calls("A");

        let (verdict, events) = capture(|| {
            let verdict = switch(&mut rig, b, "C");
            assert!(
                pump(&mut rig, |rig| booted(rig, default)
                    && switch_in_flight(&rig.world, b).is_none()
                    && !other_ghost_changed(rig, "A").is_empty()),
                "{label}: 既定へ戻らない"
            );
            verdict
        });

        let folder = |seat| seat_current(&rig.world, seat).and_then(|c| c.ghost.folder.clone());
        let observed = (
            verdict,
            rig.exit_requested(),
            seats(&rig),
            (alive(&rig, a), alive(&rig, b)),
            (folder(a), folder(b)),
            without_notice(rig.calls("A")) == a_before,
            other_ghost_changed(&rig, "A")
                .iter()
                .map(|refs| (refs[2].clone(), refs[4].clone()))
                .collect::<Vec<_>>(),
            rig.calls(default).len(),
            unseated(&events),
        );
        finish(&mut rig);
        assert_eq!(
            observed,
            (
                SwitchVerdict::Accepted,
                false,
                vec![a, b],
                (true, true),
                (Some("A".to_owned()), Some(default.to_owned())),
                true,
                vec![(String::new(), "B".to_owned())],
                1,
                vec![],
            ),
            "{label}: (受理, 終えない, 席を保つ, 両方動く, B の席だけ既定, A へは知らせのほか何も届かない, \
             A への OnOtherGhostChanged の (Ref2 空, 前＝切り替えの元 B), 既定を起こした回数, \
             降ろした席は無い): {events:?}"
        );
    }
}
