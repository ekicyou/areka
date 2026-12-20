//! `set_property` の表示倍率の 2 つの名前の決定論テスト（検査の関数と、本物の実行系で書いて読み返す）。

use std::sync::mpsc;

use areka_emo_present::DisplayZoom;
use areka_ghost::sylphya_wiring::ghost_asker_id;
use areka_mcp::tools::{Pending, ToolCall, ToolRequest, get_property};
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::scaling_write::ScalingChange;
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_seats_test_support::session_for_test;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_sylphya::persist::withhold::WithholdGuard;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::set_property_tests::{documented, text_of};
use super::*;
use crate::mcp::kanade_fake_test_support::try_outcome;
use crate::mcp::set_property_scaling::{ScalingKey, check_scaling, scaling_key};
use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;

const SHELL: &str = "areka.scaling.shell";
const SYNC: &str = "areka.scaling.balloonsync";
const OTHER_LAYERS: [Layer; 3] = [Layer::App, Layer::Shell, Layer::Balloon];

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).unwrap()
}

fn doc(case: &str) -> ToolOutcome {
    let (is_error, text) = documented(case, Layer::Ghost);
    assert!(is_error, "（{case}）");
    outcome::ng(text.strip_prefix("NG:").expect("NG: で始まる"))
}

fn shell_refusal() -> ToolOutcome {
    doc("表示倍率の値の誤り")
}

fn sync_refusal() -> ToolOutcome {
    doc("連携の値の誤り")
}

fn layer_refusal() -> ToolOutcome {
    doc("表示倍率の 2 つの名前をほかの層へ書いた")
}

#[test]
fn only_the_two_names_take_the_scaling_path() {
    let got: Vec<_> = [
        SHELL,
        SYNC,
        "areka.scaling.other",
        "areka.balloon.offset.scope(0).scaling",
        "test.free_key",
        "a..b",
    ]
    .into_iter()
    .map(scaling_key)
    .collect();
    assert_eq!(
        got,
        vec![
            Some(ScalingKey::Shell),
            Some(ScalingKey::BalloonSync),
            None,
            None,
            None,
            None
        ]
    );
}

#[test]
fn accepted_values_become_the_change_to_write() {
    let shell: Vec<_> = ["25", "26", "100", "150", "399", "400"]
        .into_iter()
        .map(|v| check_scaling(ScalingKey::Shell, Layer::Ghost, v))
        .collect();
    let sync: Vec<_> = ["true", "false"]
        .into_iter()
        .map(|v| check_scaling(ScalingKey::BalloonSync, Layer::Ghost, v))
        .collect();
    assert_eq!(
        shell,
        [25, 26, 100, 150, 399, 400]
            .map(|p| Ok(ScalingChange::Shell(zoom(p))))
            .to_vec()
    );
    assert_eq!(
        sync,
        vec![
            Ok(ScalingChange::BalloonSync(true)),
            Ok(ScalingChange::BalloonSync(false))
        ]
    );
}

#[test]
fn values_just_outside_the_range_are_refused_with_the_range() {
    for value in ["24", "401", "0", "999", "1000"] {
        assert_eq!(
            check_scaling(ScalingKey::Shell, Layer::Ghost, value),
            Err(shell_refusal()),
            "（{value}）"
        );
    }
}

#[test]
fn empty_values_are_refused() {
    assert_eq!(
        (
            check_scaling(ScalingKey::Shell, Layer::Ghost, ""),
            check_scaling(ScalingKey::BalloonSync, Layer::Ghost, "")
        ),
        (Err(shell_refusal()), Err(sync_refusal()))
    );
}

#[test]
fn unparsable_values_are_refused() {
    for value in [
        "abc",
        "+100",
        "-100",
        "0100",
        "100%",
        " 100",
        "100 ",
        "1e2",
        "100.0",
        "１００",
    ] {
        assert_eq!(
            check_scaling(ScalingKey::Shell, Layer::Ghost, value),
            Err(shell_refusal()),
            "（{value}）"
        );
    }
    for value in ["TRUE", "False", "1", "0", "yes", " true", "true "] {
        assert_eq!(
            check_scaling(ScalingKey::BalloonSync, Layer::Ghost, value),
            Err(sync_refusal()),
            "（{value}）"
        );
    }
}

#[test]
fn the_other_three_layers_are_refused_before_the_value_is_read() {
    for layer in OTHER_LAYERS {
        for (key, value) in [
            (ScalingKey::Shell, "150"),
            (ScalingKey::Shell, "abc"),
            (ScalingKey::BalloonSync, "false"),
        ] {
            assert_eq!(
                check_scaling(key, layer, value),
                Err(layer_refusal()),
                "（{key:?}・{value}・{} の層）",
                layer.as_str()
            );
        }
    }
}

#[test]
fn the_refusal_texts_are_the_documented_ones() {
    assert_eq!(
        [
            text_of(&shell_refusal()),
            text_of(&sync_refusal()),
            text_of(&layer_refusal())
        ],
        [
            (
                true,
                "NG:areka.scaling.shell must be an integer from 25 to 400 (digits only, without sign, spaces, leading zeros or %); nothing was written".to_owned()
            ),
            (
                true,
                "NG:areka.scaling.balloonsync must be true or false (lower case); nothing was written".to_owned()
            ),
            (
                true,
                "NG:this property can be written only to the ghost layer; nothing was written".to_owned()
            ),
        ]
    );
}

// ---- 本物の実行系で書いて読み返す ----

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

fn settle(world: &mut World) {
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
}

fn call(world: &mut World, call: ToolCall) -> Pending {
    let (req, pending) = ToolRequest::new(call);
    let active = crate::mcp::resolve::active(world);
    crate::mcp::dispatch(world, active.as_ref(), req);
    pending
}

fn set(world: &mut World, name: &str, value: &str, layer: Layer) -> Option<ToolOutcome> {
    let pending = call(
        world,
        ToolCall::SetProperty(Args {
            property_name: name.to_string(),
            value: value.to_string(),
            layer,
            ghost_name: None,
        }),
    );
    settle(world);
    try_outcome(&pending)
}

fn get(world: &mut World, name: &str) -> Option<ToolOutcome> {
    try_outcome(&call(
        world,
        ToolCall::GetProperty(get_property::Args {
            property_name: name.to_string(),
            ghost_name: None,
        }),
    ))
}

fn notices(world: &World) -> Vec<ScalingChange> {
    world
        .first_seat_map::<RuntimeWiring>()
        .expect("席の結線がある")
        .scaling_notices()
        .collect()
}

fn written() -> Option<ToolOutcome> {
    Some(outcome::ok("written to the ghost layer"))
}

#[test]
fn accepted_values_are_written_read_back_and_reach_the_seat() {
    let mut rig = rig();

    let answers = [
        set(&mut rig.world, SHELL, "25", Layer::Ghost),
        set(&mut rig.world, SHELL, "400", Layer::Ghost),
        set(&mut rig.world, SYNC, "false", Layer::Ghost),
    ];
    let read = [get(&mut rig.world, SHELL), get(&mut rig.world, SYNC)];
    let got = notices(&rig.world);
    let down = rig.shutdown();

    assert_eq!(
        (answers, read, got, down),
        (
            [written(), written(), written()],
            [Some(outcome::value("400")), Some(outcome::value("false"))],
            vec![
                ScalingChange::Shell(zoom(25)),
                ScalingChange::Shell(zoom(400)),
                ScalingChange::BalloonSync(false)
            ],
            true
        ),
        "（答え・読み返し・席への知らせ・降ろせた）"
    );
}

#[test]
fn refusals_write_nothing_notify_nothing_and_leave_one_warn_each() {
    let mut rig = rig();
    let label = listed_value(
        &crate::mcp::resolve::active(&rig.world)
            .into_iter()
            .next()
            .expect("A が起きている"),
    );
    let cases = [
        (SHELL, "24", Layer::Ghost, shell_refusal()),
        (SHELL, "401", Layer::Ghost, shell_refusal()),
        (SHELL, "", Layer::Ghost, shell_refusal()),
        (SHELL, "abc", Layer::Ghost, shell_refusal()),
        (SYNC, "TRUE", Layer::Ghost, sync_refusal()),
        (SHELL, "150", Layer::App, layer_refusal()),
        (SYNC, "false", Layer::Shell, layer_refusal()),
        (SHELL, "150", Layer::Balloon, layer_refusal()),
    ];
    for (name, value, layer, want) in cases {
        let (answered, events) = capture(|| set(&mut rig.world, name, value, layer));
        let warned: Vec<_> = events_named(&events, "mcp_set_property_scaling_refused")
            .into_iter()
            .map(|e| {
                (
                    e.level,
                    e.field_str("ghost").map(str::to_owned),
                    e.field_str("property_name").map(str::to_owned),
                    e.field_str("layer").map(str::to_owned),
                    e.field_str("value").map(str::to_owned),
                )
            })
            .collect();
        assert_eq!(
            (answered, warned, events.len()),
            (
                Some(want),
                vec![(
                    tracing::Level::WARN,
                    Some(label.clone()),
                    Some(name.to_owned()),
                    Some(layer.as_str().to_owned()),
                    Some(value.to_owned())
                )],
                1
            ),
            "（{name}={value:?}・{} の層）",
            layer.as_str()
        );
    }
    let read = [get(&mut rig.world, SHELL), get(&mut rig.world, SYNC)];
    let got = notices(&rig.world);
    let down = rig.shutdown();

    assert_eq!(
        (read, got, down),
        (
            [Some(outcome::value("100")), Some(outcome::value("true"))],
            Vec::new(),
            true
        ),
        "（既定のまま・席への知らせ無し・降ろせた）"
    );
}

#[test]
fn a_read_only_run_answers_withheld_and_notifies_nothing() {
    let mut rig = rig();
    let guard = WithholdGuard::under(rig.root.dir());

    let answered = set(&mut rig.world, SHELL, "200", Layer::Ghost);
    let got = notices(&rig.world);
    drop(guard);
    let down = rig.shutdown();

    assert_eq!(
        (answered, got, down),
        (
            Some(outcome::ng(
                "areka is running read-only; nothing was written"
            )),
            Vec::new(),
            true
        ),
        "（控えた・席への知らせ無し・降ろせた）"
    );
}

#[test]
fn a_failed_write_answers_failed_and_notifies_nothing() {
    let mut rig = rig();
    session_for_test(&rig.world)
        .and_then(|session| session.runtime())
        .expect("置き場に実行系がある")
        .sylphya_publisher()
        .close();

    let answered = set(&mut rig.world, SYNC, "false", Layer::Ghost);
    let got = notices(&rig.world);
    let down = rig.shutdown();

    assert_eq!(
        (answered, got, down),
        (
            Some(outcome::ng("failed to write the property")),
            Vec::new(),
            true
        ),
        "（書けなかった・席への知らせ無し・降ろせた）"
    );
}

#[test]
fn a_written_scaling_reaches_the_settings_window_without_a_serial() {
    let mut rig = rig();
    let seat = areka_session::ghost_seats_test_support::first_seat(&rig.world).expect("A の席");

    set(&mut rig.world, SHELL, "150", Layer::Ghost);
    set(&mut rig.world, SYNC, "false", Layer::Ghost);
    let written = crate::settings::written_for_test(&rig.world);
    let guard = WithholdGuard::under(rig.root.dir());
    set(&mut rig.world, SHELL, "200", Layer::Ghost);
    let withheld = crate::settings::written_for_test(&rig.world);
    drop(guard);
    let down = rig.shutdown();

    assert_eq!(
        (written, withheld, down),
        (
            vec![
                crate::settings::written_outside(seat, ScalingChange::Shell(zoom(150))),
                crate::settings::written_outside(seat, ScalingChange::BalloonSync(false)),
            ],
            Vec::new(),
            true
        ),
        "（書けた 2 件だけが番号なしで届く・控えたときは届かない・降ろせた）"
    );
}

#[test]
fn get_property_answers_the_default_and_then_the_remembered_text_as_is() {
    let mut rig = rig();
    let defaults = [get(&mut rig.world, SHELL), get(&mut rig.world, SYNC)];
    let kvs = {
        let runtime = session_for_test(&rig.world)
            .and_then(|session| session.runtime())
            .expect("置き場に実行系がある");
        runtime
            .sylphya_reader()
            .kvs(ghost_asker_id(&runtime.mount().shiori.dir))
    };
    let put = kvs.put(PersistScope::Ghost, &[(SHELL, "abc"), (SYNC, "nope")]);
    let remembered = [get(&mut rig.world, SHELL), get(&mut rig.world, SYNC)];
    let down = rig.shutdown();

    assert_eq!(
        (defaults, put, remembered, down),
        (
            [Some(outcome::value("100")), Some(outcome::value("true"))],
            WriteOutcome::Written,
            [Some(outcome::value("abc")), Some(outcome::value("nope"))],
            true
        ),
        "（既定・覚えさせた・覚えた文字のまま・降ろせた）"
    );
}
