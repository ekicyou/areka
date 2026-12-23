//! `set_property` の記録を残す日数の名前の決定論テスト（本物の実行系で書いて読み返す）。

use std::path::Path;
use std::sync::mpsc;

use areka_mcp::tools::{Pending, ToolCall, ToolRequest, get_property};
use areka_placement::seat::GhostSeatIndex;
use areka_reactor::EditSerial;
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_seats_test_support::{first_seat, session_for_test};
use areka_session::ghost_session::GhostSeatOrigin;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_session::log_file::retention::read_keep_days;
use areka_sylphya::persist::withhold::WithholdGuard;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::set_property_tests::documented;
use super::*;
use crate::mcp::kanade_fake_test_support::try_outcome;
use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;
use crate::settings::log_keep::tests::{take_turn, watch_days_field};
use crate::settings::log_keep::{shown, written_outside};

const DAYS: &str = "areka.log.keepdays";

fn doc(case: &str) -> ToolOutcome {
    let (is_error, text) = documented(case, Layer::App);
    match text.split_once(':') {
        Some(("NG", text)) if is_error => outcome::ng(text),
        Some(("OK", text)) if !is_error => outcome::ok(text),
        _ => panic!("（{case}）の答えの形が読めない: {text}"),
    }
}

fn value_refusal() -> ToolOutcome {
    doc("残す日数の値の誤り")
}

fn layer_refusal() -> ToolOutcome {
    doc("残す日数をほかの層へ書いた")
}

fn rig() -> SwitchRig {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.boot("A");
    crate::mcp::install(&mut rig.world, mpsc::channel().1);
    rig.world
        .insert_non_send(crate::settings::SettingsDesk::default());
    rig
}

fn call(world: &mut World, call: ToolCall) -> Pending {
    let (req, pending) = ToolRequest::new(call);
    let active = crate::mcp::resolve::active(world);
    crate::mcp::dispatch(world, active.as_ref(), req);
    pending
}

fn set(world: &mut World, value: &str, layer: Layer) -> Option<ToolOutcome> {
    let pending = call(
        world,
        ToolCall::SetProperty(Args {
            property_name: DAYS.to_string(),
            value: value.to_string(),
            layer,
            ghost_name: None,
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

fn get(world: &mut World) -> Option<ToolOutcome> {
    try_outcome(&call(
        world,
        ToolCall::GetProperty(get_property::Args {
            property_name: DAYS.to_string(),
            ghost_name: None,
        }),
    ))
}

/// 覚えている日数・窓に出す値・窓口へ届いた知らせの数。
fn traces(world: &World, app_dir: &Path) -> (Option<u64>, u64, usize) {
    (
        read_keep_days(app_dir),
        shown(),
        crate::settings::written_for_test(world).len(),
    )
}

#[test]
fn only_the_days_name_takes_this_path() {
    let got = [
        DAYS,
        "areka.log",
        "areka.log.other",
        "areka.log.keepdays.scope(0)",
        "areka.scaling.shell",
        "keepdays",
        "test.free_key",
        "a..b",
        "",
    ]
    .map(is_log_keep);
    assert_eq!(
        got,
        [true, false, false, false, false, false, false, false, false]
    );
}

#[test]
fn the_refusal_texts_are_the_documented_ones() {
    assert_eq!(
        [value_refusal(), layer_refusal()],
        [
            outcome::ng(
                "areka.log.keepdays must be an integer from 1 to 9999999999 (digits only, without sign, spaces or leading zeros); nothing was written"
            ),
            outcome::ng("this property can be written only to the app layer; nothing was written"),
        ]
    );
}

#[test]
fn accepted_days_are_remembered_for_all_ghosts_and_read_back() {
    let _turn = take_turn();
    let mut rig = rig();
    let app_dir = rig.app_dir();
    let seat = first_seat(&rig.world).expect("A の席");

    let default = get(&mut rig.world);
    let rounds = ["1", "30", "9999999999"].map(|days| {
        (
            set(&mut rig.world, days, Layer::App),
            get(&mut rig.world),
            read_keep_days(&app_dir),
            shown(),
            crate::settings::written_for_test(&rig.world),
        )
    });
    let down = rig.shutdown();

    assert_eq!(
        (default, rounds, down),
        (
            Some(outcome::value("7")),
            [1, 30, 9_999_999_999].map(|days: u64| (
                Some(doc("書けた")),
                Some(outcome::value(&days.to_string())),
                Some(days),
                days,
                vec![written_outside(seat, days)],
            )),
            true
        ),
        "（既定・答えと読み返しと記憶と窓に出す値と知らせ・降ろせた）"
    );
}

#[test]
fn refusals_come_first_even_in_a_read_only_run_and_leave_one_warn_each() {
    let _turn = take_turn();
    let mut rig = rig();
    let app_dir = rig.app_dir();
    assert_eq!(
        set(&mut rig.world, "30", Layer::App),
        Some(doc("書けた")),
        "前もって覚えさせる"
    );
    crate::settings::written_for_test(&rig.world);
    let label = listed_value(&crate::mcp::resolve::active(&rig.world)[0]);

    let mut cases: Vec<(&str, Layer, ToolOutcome)> = [
        "0",
        "-1",
        "1.5",
        "abc",
        "",
        "10000000000",
        "99999999999999999999999",
        "+7",
        "007",
        " 7",
        "7 ",
        "７",
    ]
    .into_iter()
    .map(|value| (value, Layer::App, value_refusal()))
    .collect();
    for layer in [Layer::Ghost, Layer::Shell, Layer::Balloon] {
        cases.push(("14", layer, layer_refusal()));
        cases.push(("abc", layer, layer_refusal()));
    }

    for readonly in [false, true] {
        let _guard = readonly.then(|| WithholdGuard::under(rig.root.dir()));
        for (value, layer, want) in &cases {
            let (answered, events) = capture(|| set(&mut rig.world, value, *layer));
            let warned: Vec<_> = events_named(&events, "mcp_set_property_log_keep_refused")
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
                    traces(&rig.world, &app_dir)
                ),
                (
                    Some(want),
                    vec![(
                        tracing::Level::WARN,
                        [label.as_str(), DAYS, layer.as_str(), value]
                            .map(|text| Some(text.to_owned()))
                    )],
                    1,
                    (Some(30), 30, 0)
                ),
                "（{value:?}・{} の層・読み取りだけ {readonly}）",
                layer.as_str()
            );
        }
    }
    assert!(rig.shutdown());
}

#[test]
fn a_read_only_run_answers_withheld_and_keeps_the_days() {
    let _turn = take_turn();
    let mut rig = rig();
    let app_dir = rig.app_dir();
    let guard = WithholdGuard::under(rig.root.dir());

    let answered = set(&mut rig.world, "30", Layer::App);
    // 控えている間の読みは、書かずに持っている値を返す。放してから、ファイルの中身を読む。
    drop(guard);
    let after = traces(&rig.world, &app_dir);
    let down = rig.shutdown();

    assert_eq!(
        (answered, after, down),
        (Some(doc("控えた")), (Some(7), 7, 0), true)
    );
}

#[test]
fn without_a_writer_seat_the_answer_is_failed_with_one_warn() {
    let _turn = take_turn();
    let mut rig = rig();
    let app_dir = rig.app_dir();
    let seat = first_seat(&rig.world).expect("A の席");
    let entity = rig
        .world
        .resource::<GhostSeatIndex>()
        .entity(seat)
        .expect("席の entity");
    rig.world
        .entity_mut(entity)
        .insert(GhostSeatOrigin::TestEntry);

    let (answered, events) = capture(|| set(&mut rig.world, "30", Layer::App));
    let warned: Vec<_> = events_named(&events, "mcp_set_property_log_keep_unavailable")
        .into_iter()
        .map(|e| e.level)
        .collect();
    let after = traces(&rig.world, &app_dir);
    let down = rig.shutdown();

    assert_eq!(
        (answered, warned, after, down),
        (
            Some(doc("書けなかった")),
            vec![tracing::Level::WARN],
            (Some(7), 7, 0),
            true
        )
    );
}

#[test]
fn a_failed_write_answers_failed_and_keeps_the_days() {
    let _turn = take_turn();
    let mut rig = rig();
    let app_dir = rig.app_dir();
    session_for_test(&rig.world)
        .and_then(|session| session.runtime())
        .expect("置き場に実行系がある")
        .sylphya_publisher()
        .close();

    let answered = set(&mut rig.world, "30", Layer::App);
    let after = traces(&rig.world, &app_dir);
    let down = rig.shutdown();

    assert_eq!(
        (answered, after, down),
        (Some(doc("書けなかった")), (Some(7), 7, 0), true)
    );
}

#[test]
fn the_field_of_an_open_settings_window_follows_the_written_days() {
    let _turn = take_turn();
    let mut rig = rig();
    let seat = first_seat(&rig.world).expect("A の席");
    let days_field = watch_days_field(&mut rig.world, seat);

    let answered = set(&mut rig.world, "30", Layer::App);
    crate::settings::drain_written(&mut rig.world);
    let fields = days_field();
    let down = rig.shutdown();

    assert_eq!(
        (answered, fields, down),
        (Some(doc("書けた")), vec![(30, true, EditSerial(0))], true)
    );
}
