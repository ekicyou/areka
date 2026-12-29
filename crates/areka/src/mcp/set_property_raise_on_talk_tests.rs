//! `set_property` の「話すときに手前に出る」の名前の決定論テスト（本物の実行系で書いて読み返す）。

use std::cell::RefCell;
use std::sync::mpsc;

use areka_interface::reload_in_flight::{ReloadOrigin, ReloadTarget};
use areka_mcp::tools::{Pending, ToolCall, ToolRequest, get_property};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_reactor::EditSerial;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_seats_test_support::first_seat;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_session::reload::{ReloadRequest, ReloadVerdict, request_reload};
use areka_sylphya::persist::withhold::WithholdGuard;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;
use wintf::ecs::widget::bitmap_source::systems::drain_task_pool_commands;

use super::set_property_tests::documented;
use super::*;
use crate::mcp::kanade_fake_test_support::try_outcome;
use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;
use crate::settings::raise_on_talk::tests::{Fake, fields, open_desk, shutdown, two_seats, values};
use crate::settings::raise_on_talk::written_outside;

const NAME: &str = "areka.window.raiseontalk";

fn doc(case: &str) -> ToolOutcome {
    let (is_error, text) = documented(case, Layer::Ghost);
    match text.split_once(':') {
        Some(("NG", text)) if is_error => outcome::ng(text),
        Some(("OK", text)) if !is_error => outcome::ok(text),
        _ => panic!("（{case}）の答えの形が読めない: {text}"),
    }
}

/// 席 2 つ（起きた順に A、B）と、各席の一覧の名前。A は省いた宛先ではない方。
fn rig() -> (SwitchRig, [GhostSeatId; 2], Fake, [String; 2]) {
    let (mut rig, seats, fake) = two_seats();
    crate::mcp::install(&mut rig.world, mpsc::channel().1);
    rig.world
        .insert_non_send(crate::settings::SettingsDesk::default());
    let active = crate::mcp::resolve::active(&rig.world);
    let labels = seats.map(|seat| {
        let ghost = active.iter().find(|g| g.seat == seat).expect("起動中の席");
        listed_value(ghost)
    });
    (rig, seats, fake, labels)
}

fn call(world: &mut World, call: ToolCall) -> Pending {
    let (req, pending) = ToolRequest::new(call);
    let active = crate::mcp::resolve::active(world);
    crate::mcp::dispatch(world, active.as_ref(), req);
    pending
}

fn set(world: &mut World, value: &str, layer: Layer, ghost: &str) -> Option<ToolOutcome> {
    let pending = call(
        world,
        ToolCall::SetProperty(Args {
            property_name: NAME.to_string(),
            value: value.to_string(),
            layer,
            ghost_name: Some(ghost.to_string()),
        }),
    );
    let (tx, rx) = mpsc::channel();
    push(
        world,
        Box::new(move || {
            let _ = tx.send(());
        }),
    )
    .expect("積める");
    rx.recv_timeout(SPIN_WAIT).expect("合図が届く");
    crate::mcp::drain(world);
    try_outcome(&pending)
}

fn get(world: &mut World, ghost: &str) -> Option<ToolOutcome> {
    try_outcome(&call(
        world,
        ToolCall::GetProperty(get_property::Args {
            property_name: NAME.to_string(),
            ghost_name: Some(ghost.to_string()),
        }),
    ))
}

#[test]
fn only_the_raise_name_takes_this_path() {
    let got = [
        NAME,
        "areka.window",
        "areka.window.other",
        "areka.window.raiseontalk.scope(0)",
        "areka.scaling.balloonsync",
        "areka.log.keepdays",
        "",
    ]
    .map(is_raise_on_talk);
    assert_eq!(got, [true, false, false, false, false, false, false]);
}

#[test]
fn a_written_value_goes_to_the_named_ghost_and_is_read_back() {
    let (mut rig, seats, _, [a, _]) = rig();

    let default = get(&mut rig.world, &a);
    let rounds = ["false", "true"].map(|value| {
        (
            set(&mut rig.world, value, Layer::Ghost, &a),
            get(&mut rig.world, &a),
            values(&rig.world, seats),
            crate::settings::written_for_test(&rig.world),
        )
    });
    let down = shutdown(&mut rig, seats);

    assert_eq!(
        (default, rounds, down),
        (
            Some(outcome::value("true")),
            [false, true].map(|on| (
                Some(doc("書けた")),
                Some(outcome::value(on.to_string())),
                [(Some(on.to_string()), on), (None, true)],
                vec![written_outside(seats[0], on)],
            )),
            true
        ),
        "（既定・答えと読み返しと席ごとの値と知らせ・降ろせた）"
    );
}

#[test]
fn refusals_leave_the_value_and_one_warn_each() {
    let (mut rig, seats, _, [a, _]) = rig();
    assert_eq!(
        set(&mut rig.world, "false", Layer::Ghost, &a),
        Some(doc("書けた")),
        "前もって覚えさせる"
    );
    crate::settings::written_for_test(&rig.world);

    let value_refusal = doc("「話すときに手前に出る」の値の誤り");
    let layer_refusal = doc("「話すときに手前に出る」をほかの層へ書いた");
    let mut cases: Vec<(&str, Layer, &ToolOutcome)> = ["True", "TRUE", "1", "0", "", " true", "on"]
        .into_iter()
        .map(|value| (value, Layer::Ghost, &value_refusal))
        .collect();
    for layer in [Layer::App, Layer::Shell, Layer::Balloon] {
        cases.push(("true", layer, &layer_refusal));
        cases.push(("1", layer, &layer_refusal));
    }

    for (value, layer, want) in cases {
        let (answered, events) = capture(|| set(&mut rig.world, value, layer, &a));
        let warned: Vec<_> = events_named(&events, "mcp_set_property_raise_on_talk_refused")
            .into_iter()
            .map(|e| {
                (
                    e.level,
                    ["ghost", "property_name", "layer", "value"]
                        .map(|name| e.field_str(name).map(str::to_owned)),
                )
            })
            .collect();
        assert_eq!(
            (
                answered.as_ref(),
                warned,
                events.len(),
                values(&rig.world, seats),
                crate::settings::written_for_test(&rig.world).len(),
            ),
            (
                Some(want),
                vec![(
                    tracing::Level::WARN,
                    [a.as_str(), NAME, layer.as_str(), value].map(|text| Some(text.to_owned()))
                )],
                1,
                [(Some("false".to_owned()), false), (None, true)],
                0
            ),
            "（{value:?}・{} の層）",
            layer.as_str()
        );
    }
    assert!(shutdown(&mut rig, seats));
}

#[test]
fn a_read_only_run_answers_withheld_and_keeps_the_seat_value() {
    let (mut rig, seats, _, [a, _]) = rig();
    let guard = WithholdGuard::under(rig.root.dir());

    let answered = set(&mut rig.world, "false", Layer::Ghost, &a);
    let on = values(&rig.world, seats)[0].1;
    let notices = crate::settings::written_for_test(&rig.world).len();
    drop(guard);
    let down = shutdown(&mut rig, seats);

    assert_eq!(
        (answered, on, notices, down),
        (Some(doc("控えた")), true, 0, true)
    );
}

#[test]
fn the_field_of_an_open_settings_window_follows_the_written_value() {
    let (mut rig, seats, fake, [a, _]) = rig();
    rig.world.insert_non_send(open_desk(seats[0]));

    let answered = set(&mut rig.world, "false", Layer::Ghost, &a);
    crate::settings::drain_written(&mut rig.world);
    let sent = fields(&fake);
    let down = shutdown(&mut rig, seats);

    assert_eq!(
        (answered, sent, down),
        (
            Some(doc("書けた")),
            vec![(false, true, EditSerial(0))],
            true
        )
    );
}

/// ゴーストを起こし直している間に届いた書きは、窓が着いた後も席に残る。
#[test]
fn a_write_that_arrives_while_the_ghost_boots_again_survives_the_arrival_of_its_windows() {
    let (inbox, requests) = mpsc::channel();
    let (request, pending) = ToolRequest::new(ToolCall::SetProperty(Args {
        property_name: NAME.to_string(),
        value: "false".to_string(),
        layer: Layer::Ghost,
        ghost_name: None,
    }));
    // 1 回目の起動では送らず、2 回目（読み直し）の起動の最中に送る。
    let on_boot = RefCell::new(vec![Some(request), None]);
    let script = FakeShiori::Scripted(Box::new(move || {
        if let Some(Some(request)) = on_boot.borrow_mut().pop() {
            inbox.send(request).expect("受け口へ送る");
        }
        standard_script(r"\0A\e")
    }));
    let mut rig = switch_rig(vec![("A", script)]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.plant_boot_record("A");
    crate::mcp::install(&mut rig.world, requests);
    rig.boot("A");
    let steady = rig.wait_steady();
    let seat = first_seat(&rig.world).expect("席");

    let verdict = request_reload(
        &mut rig.world,
        seat,
        ReloadRequest {
            target: ReloadTarget::Ghost,
            origin: ReloadOrigin::Mcp,
            notes: DescriptNotes::default(),
        },
    );
    let mut answered = None;
    rig.pump_talking_until(|_| {
        answered = try_outcome(&pending);
        answered.is_some()
    });
    let windows_before_answer = seat_windows(&rig.world, seat).is_some();
    let deadline = std::time::Instant::now() + SPIN_WAIT;
    while seat_windows(&rig.world, seat).is_none() && std::time::Instant::now() < deadline {
        drain_task_pool_commands(&mut rig.world);
        std::thread::yield_now();
    }
    let windows_arrived = seat_windows(&rig.world, seat).is_some();
    let [value, _] = values(&rig.world, [seat, seat]);
    let down = rig.shutdown();

    assert_eq!(
        (
            (steady, verdict, answered),
            (windows_before_answer, windows_arrived),
            value,
            down
        ),
        (
            (true, ReloadVerdict::Accepted, Some(doc("書けた"))),
            (false, true),
            (Some("false".to_owned()), false),
            true
        ),
        "（定常・読み直しの判定・答え／答えの前の窓・着いた窓／覚えた値と席の値・降ろせた）"
    );
}
