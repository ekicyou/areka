//! 呼び出しの筋を、本物の kanade と偽の SHIORI の 3 席でつないで通しで確かめる結合テスト。

use areka_kanade::ChangeOrigin;
use areka_placement::seat::in_seat_map;
use areka_runtime::spine::{RecordedCall, ScriptedShioriBackendBuilder};
use log_capture_kit::{CapturedEvent, capture};
use sample_ghost_kit::SampleRoot;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::race_tests::{call, count, pump};
use super::stop_tests::{boot_pair, booted, finish, seats, unloaded};
use super::*;
use crate::body_systems::NO_BODY;
use crate::ghost_call::CallVerdict;
use crate::ghost_switch::{
    GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch, switch_in_flight,
};
use crate::ghost_switch_test_support::{
    FakeShiori, RigSample, SwitchRig, standard_script, with_boot_default_positions,
};
use crate::seat_arrival::ArrivalPending;

const X: &str = "C";

const CALL_EVENTS: [&str; 6] = [
    "OnGhostCalling",
    "OnGhostCalled",
    "OnGhostCallComplete",
    "OnOtherGhostBooted",
    "OnOtherGhostChanged",
    "OnOtherGhostClosed",
];

const CALLING_TALK: &str = r"\0呼ぶよ\e";
const CALLED_TALK: &str = r"\0来たよ\e";

/// 起動の台本は `\0<folder>\e`、`answers` は先に答える GET、残りの GET は 204 で答える台本。
fn ghost_with(folder: &str, answers: &[(&'static str, &'static str)]) -> FakeShiori {
    let on_boot = format!(r"\0{folder}\e");
    let answers = answers.to_vec();
    FakeShiori::Scripted(Box::new(move || {
        let script = answers
            .iter()
            .fold(standard_script(&on_boot), |s, (id, talk)| {
                s.get(*id, Ok(Some((*talk).to_owned())))
            });
        CALL_EVENTS
            .iter()
            .chain(&["OnGhostChanging", "OnGhostChanged", "OnClose", "OnCloseAll"])
            .fold(script, |s: ScriptedShioriBackendBuilder, id| {
                s.get(*id, Ok(None)).get(*id, Ok(None))
            })
    }))
}

fn rig_with(scripts: Vec<(&str, FakeShiori)>) -> SwitchRig {
    let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let mut rig = SwitchRig::with(RigSample::of(sample), NO_BODY, scripts);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.add_ghost_copy(X);
    rig.plant_boot_record(X);
    rig
}

/// `folder` の最後の起動が受けた GET（id と Reference）。
fn gets(rig: &SwitchRig, folder: &str) -> Vec<(String, Vec<String>)> {
    rig.calls(folder)
        .last()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| match c {
            RecordedCall::Get { id, references } => Some((id, references)),
            _ => None,
        })
        .collect()
}

fn got(rig: &SwitchRig, folder: &str, id: &str) -> Option<Vec<String>> {
    gets(rig, folder)
        .into_iter()
        .find_map(|(i, refs)| (i == id).then_some(refs))
}

/// `folder` の全部の起動が受けた呼び出しの id（GET と NOTIFY）。
fn ids(rig: &SwitchRig, folder: &str) -> Vec<Vec<String>> {
    rig.calls(folder)
        .into_iter()
        .map(|calls| {
            calls
                .into_iter()
                .filter_map(|c| match c {
                    RecordedCall::Get { id, .. } => Some(format!("GET {id}")),
                    RecordedCall::Notify { id, .. } => Some(format!("NOTIFY {id}")),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// 記録の (event, notice, seat) の並び（呼び出しの筋の行だけ）。
fn trail(events: &[CapturedEvent]) -> Vec<(String, String, String)> {
    events
        .iter()
        .filter_map(|e| {
            let event = e.field_str("event")?;
            matches!(
                event,
                "ghost_call_requested" | "ghost_call_booted" | "other_ghost_notice_sent"
            )
            .then(|| {
                (
                    event.to_owned(),
                    e.field_str("notice").unwrap_or_default().to_owned(),
                    e.field("seat")
                        .or_else(|| e.field("caller"))
                        .unwrap_or_default()
                        .to_owned(),
                )
            })
        })
        .collect()
}

fn line(event: &str, notice: &str, seat: GhostSeatId) -> (String, String, String) {
    (event.to_owned(), notice.to_owned(), seat.to_string())
}

fn dir_of(rig: &SwitchRig, folder: &str) -> String {
    let dir = rig.root.ghost_dir(folder);
    std::path::absolute(&dir)
        .unwrap_or(dir)
        .display()
        .to_string()
}

/// 3 席（起動の席 A・2 体目 B）で A が C を `OnGhostCalling` つきで呼ぶと、A の台詞の後に C が `OnGhostCalled`
/// で起き、C の起動の台詞の後に A へ `OnGhostCallComplete`、続けて B へ `OnOtherGhostBooted` が届く。
/// C が `OnGhostCalled` に 204 で答えれば `OnBoot` へ落ち、その台詞が起き終わりの知らせに載る。
#[test]
fn a_raised_call_reaches_the_called_seat_then_the_caller_then_the_others_in_order() {
    for called_talks in [true, false] {
        let x_answers: &[(&str, &str)] = if called_talks {
            &[("OnGhostCalled", CALLED_TALK)]
        } else {
            &[]
        };
        let mut rig = rig_with(vec![
            ("A", ghost_with("A", &[("OnGhostCalling", CALLING_TALK)])),
            ("B", ghost_with("B", &[])),
            (X, ghost_with(X, x_answers)),
        ]);
        let (a, b) = boot_pair(&mut rig, "A", "B");
        let mut peak = 0;
        assert!(
            pump(&mut rig, &mut peak, |rig| booted(rig, "B")),
            "B が起きない"
        );

        let (verdict, events) = capture(|| {
            let verdict = call(&mut rig, a, X, true);
            assert!(
                pump(&mut rig, &mut peak, |rig| {
                    got(rig, "A", "OnGhostCallComplete").is_some()
                        && got(rig, "B", "OnOtherGhostBooted").is_some()
                }),
                "A と B へ起き終わりの知らせが届かない"
            );
            verdict
        });
        let x = seats(&rig).get(2).copied().expect("呼ばれた席");
        let x_gets: Vec<String> = gets(&rig, X)
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| ["OnGhostCalled", "OnBoot", "OnFirstBoot"].contains(&id.as_str()))
            .collect();
        let called_refs = got(&rig, X, "OnGhostCalled").unwrap_or_default();
        let a_notices: Vec<String> = gets(&rig, "A")
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| CALL_EVENTS.contains(&id.as_str()))
            .collect();
        let complete = got(&rig, "A", "OnGhostCallComplete").unwrap_or_default();
        let booted_refs = got(&rig, "B", "OnOtherGhostBooted").unwrap_or_default();
        let observed = (
            verdict,
            peak,
            seats(&rig),
            trail(&events),
            x_gets,
            a_notices,
        );
        finish(&mut rig);

        let (x_roots, boot_talk) = if called_talks {
            (vec!["OnGhostCalled"], CALLED_TALK.to_owned())
        } else {
            (vec!["OnGhostCalled", "OnBoot"], format!(r"\0{X}\e"))
        };
        assert_eq!(
            observed,
            (
                CallVerdict::Accepted,
                1,
                vec![a, b, x],
                vec![
                    line("ghost_call_requested", "", a),
                    line("ghost_call_booted", "", x),
                    line("other_ghost_notice_sent", "OnGhostCallComplete", a),
                    line("other_ghost_notice_sent", "OnOtherGhostBooted", b),
                ],
                x_roots.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>(),
                vec![
                    "OnGhostCalling".to_owned(),
                    "OnGhostCallComplete".to_owned()
                ],
            ),
            "C が台本で答える={called_talks}: (受け付け, 同じゴーストの席の最大, 席, 筋の記録, C の起動の根, \
             A が受けた知らせ): {events:?}"
        );
        assert_eq!(
            called_refs[..4],
            ["Aのさくら", CALLING_TALK, "A", dir_of(&rig, "A").as_str()],
            "OnGhostCalled の Ref0〜3"
        );
        assert_eq!(
            [&complete[0], &complete[1], &complete[2]],
            [&format!("{X}のさくら"), &boot_talk, &X.to_owned()],
            "OnGhostCallComplete の Ref0〜2"
        );
        assert_eq!(
            complete[7], called_refs[7],
            "Ref7 は呼ばれたゴーストのシェル"
        );
        assert_eq!(
            booted_refs, complete,
            "OnOtherGhostBooted は OnGhostCallComplete と同じ Reference"
        );
    }
}

/// 動いていたゴーストが SHIORI の失敗で落ちて既定へ戻った席は、既定の起動の台詞の後に周りへ
/// `OnOtherGhostChanged` を送る（前の欄は落ちたゴースト・切り替え時の台本は空）。
#[test]
fn a_seat_fallen_back_to_the_default_tells_the_others_it_changed() {
    let default = DEFAULT_GHOST_FOLDER;
    let mut rig = rig_with(vec![
        ("A", ghost_with("A", &[])),
        ("B", FakeShiori::ConnectFail),
        (default, ghost_with(default, &[])),
    ]);
    let (a, b) = boot_pair(&mut rig, "A", "B");
    let mut peak = 0;

    let (_, events) = capture(|| {
        assert!(
            pump(&mut rig, &mut peak, |rig| got(
                rig,
                "A",
                "OnOtherGhostChanged"
            )
            .is_some()),
            "A へ OnOtherGhostChanged が届かない"
        );
    });
    let changed = got(&rig, "A", "OnOtherGhostChanged").unwrap_or_default();
    let default_talk = gets(&rig, default)
        .into_iter()
        .find_map(|(id, _)| (id == "OnBoot").then_some(()))
        .map(|()| format!(r"\0{default}\e"));
    let observed = (
        seats(&rig),
        count(&events, "seat_fault_fall_back"),
        [&changed[0], &changed[2], &changed[3], &changed[4]].map(String::clone),
        Some(changed[3].clone()) == default_talk,
        switch_in_flight(&rig.world, b).is_none(),
    );
    finish(&mut rig);
    assert_eq!(
        observed,
        (
            vec![a, b],
            1,
            [
                "Bのさくら".to_owned(),
                String::new(),
                format!(r"\0{default}\e"),
                "B".to_owned(),
            ],
            true,
            true,
        ),
        "(席, 既定へ戻した記録, OnOtherGhostChanged の Ref0・2・3・4, Ref3 は既定の起動の台詞, 切り替えが終わった): \
         {events:?}"
    );
}

/// 1 体だけで呼び出しを使わないとき、起動・切り替え・終了の呼び出しの並びは今のとおりで、6 つのイベントは
/// どれも送られず、切り替えの知らせは受け手が居ないことだけが記録される。
#[test]
fn with_one_ghost_and_no_call_the_six_events_are_never_sent() {
    let mut rig = rig_with(vec![("A", ghost_with("A", &[])), (X, ghost_with(X, &[]))]);
    rig.boot("A");
    let mut peak = 0;
    assert!(
        pump(&mut rig, &mut peak, |rig| booted(rig, "A")),
        "A が起きない"
    );
    let a = seats(&rig)[0];

    let (verdict, events) = capture(|| {
        let verdict = request_ghost_switch(
            &mut rig.world,
            a,
            SwitchRequest {
                ghost: GhostSpec::Folder(X.to_owned()),
                raise_event: true,
                origin: ChangeOrigin::Automatic,
                boot_event: None,
            },
        );
        assert!(
            pump(&mut rig, &mut peak, |rig| switch_in_flight(&rig.world, a)
                .is_none()
                && booted(rig, X)
                && in_seat_map::<ArrivalPending>(&rig.world, a).is_none()),
            "C へ切り替わらない"
        );
        request_close(&mut rig.world, a, 0);
        assert!(
            pump(&mut rig, &mut peak, |rig| unloaded(rig, X)
                && rig.exit_requested()),
            "C が降りて終了が指示されない"
        );
        verdict
    });
    let observed = (
        verdict,
        ids(&rig, "A"),
        ids(&rig, X),
        rig.exit_requested(),
        events
            .iter()
            .filter_map(|e| {
                Some((
                    e.field_str("event")?,
                    e.field_str("notice").unwrap_or_default(),
                ))
            })
            .filter(|(e, _)| e.starts_with("ghost_call") || e.starts_with("other_ghost_notice"))
            .map(|(e, n)| (e.to_owned(), n.to_owned()))
            .collect::<Vec<_>>(),
    );
    finish(&mut rig);

    let strings = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        observed,
        (
            SwitchVerdict::Accepted,
            vec![with_boot_default_positions(strings(&[
                "NOTIFY OnInitialize",
                "GET username",
                "GET OnFirstBoot",
                "GET OnBoot",
                "GET OnTranslate",
                "NOTIFY basewareversion",
                "GET OnGhostChanging",
                "GET OnClose",
            ]))],
            vec![with_boot_default_positions(strings(&[
                "NOTIFY OnInitialize",
                "GET username",
                "GET OnGhostChanged",
                "GET OnBoot",
                "GET OnTranslate",
                "NOTIFY basewareversion",
                "GET OnCloseAll",
                "GET OnClose",
            ]))],
            true,
            vec![(
                "other_ghost_notice_none".to_owned(),
                "OnOtherGhostChanged".to_owned()
            )],
        ),
        "(受け付け, A の呼び出し, C の呼び出し, 終了の指示, 呼び出し・周りへの知らせの記録（受け手なしの 1 件だけ）): {events:?}"
    );
}
