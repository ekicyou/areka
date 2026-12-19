use std::sync::Mutex;
use std::sync::mpsc;

use areka_emo_atlas::LimitItem;
use areka_placement::seat::SeatMapForTest as _;
use areka_reactor::{FoundationState, SettingsWindowDescription};
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::spine::SPIN_WAIT;
use areka_session::ghost_seats_test_support::first_seat;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_sylphya::WriteOutcome;
use areka_sylphya::persist::PersistScope;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::sample_test_support::switch_rig;
use crate::settings::model::{MAX_FRAMES, MAX_PIXELS, MAX_TOTAL_PIXELS};
use crate::settings::tests::{fake_world, named, refreshed, seat};
use crate::settings::{on_closed, on_opened};
use crate::write_queue::push;

const SHELL: &str = "areka.scaling.shell";
const SYNC: &str = "areka.scaling.balloonsync";
const FRAMES_ENV: &str = "AREKA_ANIMATED_IMAGE_MAX_FRAMES";

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("範囲の中")
}

fn report(frames: LimitSource) -> LimitsReport {
    let item = |source| LimitItem { value: 10, source };
    LimitsReport {
        frames: item(frames),
        pixels: item(LimitSource::Remembered),
        total_pixels: item(LimitSource::Default),
    }
}

#[test]
fn the_zoom_range_is_the_one_mcp_checks() {
    let got: Vec<_> = [24, 25, 400, 401, 65_536 + 100]
        .into_iter()
        .map(check_zoom)
        .collect();
    assert_eq!(
        got,
        vec![
            Err(Rejected::OutOfRange),
            Ok(zoom(25)),
            Ok(zoom(400)),
            Err(Rejected::OutOfRange),
            Err(Rejected::OutOfRange),
        ]
    );
}

#[test]
fn only_exact_integers_of_one_or_more_are_limits() {
    let got: Vec<_> = [
        IntegerEntry::Value(0),
        IntegerEntry::Value(1),
        IntegerEntry::Value(MAX_EXACT_INTEGER),
        IntegerEntry::Value(MAX_EXACT_INTEGER + 1),
        IntegerEntry::NotInteger,
    ]
    .into_iter()
    .map(check_limit)
    .collect();
    assert_eq!(
        got,
        vec![
            Err(Rejected::OutOfRange),
            Ok(1),
            Ok(MAX_EXACT_INTEGER),
            Err(Rejected::OutOfRange),
            Err(Rejected::NotInteger),
        ]
    );
}

#[test]
fn each_preset_is_remembered_as_its_own_percent() {
    for preset in [100, 125, 150, 200] {
        let planned = plan(
            ZOOM,
            &SettingValue::Slider(preset),
            &report(LimitSource::Default),
        );
        assert_eq!(
            planned,
            Ok(Write::Scaling(ScalingChange::Shell(zoom(preset as u16)))),
            "（{preset}）"
        );
    }
}

#[test]
fn each_item_takes_only_its_own_kind_of_value() {
    let limits = report(LimitSource::Default);
    let got: Vec<_> = [
        (BALLOON_SYNC, SettingValue::Toggle(false)),
        (MAX_PIXELS, SettingValue::Integer(IntegerEntry::Value(7))),
        (ZOOM, SettingValue::Toggle(true)),
        (BALLOON_SYNC, SettingValue::Slider(100)),
        (MAX_FRAMES, SettingValue::Slider(100)),
        (SettingId(99), SettingValue::Toggle(true)),
    ]
    .into_iter()
    .map(|(item, value)| plan(item, &value, &limits))
    .collect();
    assert_eq!(
        got,
        vec![
            Ok(Write::Scaling(ScalingChange::BalloonSync(false))),
            Ok(Write::Limit(LimitKind::Pixels, 7)),
            Err(Rejected::Unexpected),
            Err(Rejected::Unexpected),
            Err(Rejected::Unexpected),
            Err(Rejected::Unexpected),
        ]
    );
}

#[test]
fn a_limit_set_by_the_environment_is_not_written() {
    let limits = report(LimitSource::Env(FRAMES_ENV));
    let value = SettingValue::Integer(IntegerEntry::Value(5));
    assert_eq!(
        (
            plan(MAX_FRAMES, &value, &limits),
            plan(MAX_PIXELS, &value, &limits),
            plan(MAX_TOTAL_PIXELS, &value, &limits),
        ),
        (
            Err(Rejected::EnvSet(FRAMES_ENV)),
            Ok(Write::Limit(LimitKind::Pixels, 5)),
            Ok(Write::Limit(LimitKind::TotalPixels, 5)),
        )
    );
}

// ---- 畳みの規則（列の順に仕事を走らせる）----

type Log = Arc<Mutex<Vec<&'static str>>>;

fn writer(log: &Log, name: &'static str) -> impl FnOnce() + Send + 'static {
    let log = Arc::clone(log);
    move || log.lock().unwrap().push(name)
}

fn run_in_order(jobs: Vec<Job>) {
    for job in jobs {
        job();
    }
}

#[test]
fn a_bar_write_with_a_newer_one_queued_writes_nothing() {
    let log = Log::default();
    let latest = Arc::new(AtomicU64::new(0));
    let first = collapsed(&latest, EditSerial(1), writer(&log, "1"));
    let second = collapsed(&latest, EditSerial(2), writer(&log, "2"));

    first();
    let after_first = log.lock().unwrap().clone();
    second();

    assert_eq!(
        (after_first, log.lock().unwrap().clone()),
        (Vec::<&str>::new(), vec!["2"])
    );
}

#[test]
fn the_last_queued_value_is_left_with_mcp_in_between() {
    let log = Log::default();
    let latest = Arc::new(AtomicU64::new(0));
    let jobs: Vec<Job> = vec![
        collapsed(&latest, EditSerial(1), writer(&log, "bar 1")),
        Box::new(writer(&log, "mcp")),
        collapsed(&latest, EditSerial(2), writer(&log, "bar 2")),
    ];
    run_in_order(jobs);
    let bar_last = log.lock().unwrap().split_off(0);

    let jobs: Vec<Job> = vec![
        collapsed(&latest, EditSerial(3), writer(&log, "bar 3")),
        collapsed(&latest, EditSerial(4), writer(&log, "bar 4")),
        Box::new(writer(&log, "mcp")),
    ];
    run_in_order(jobs);

    assert_eq!(
        (bar_last, log.lock().unwrap().clone()),
        (vec!["mcp", "bar 2"], vec!["bar 4", "mcp"])
    );
}

// ---- 書かない値（窓は覚えた値へ戻る）----

fn item_acked(description: &SettingsWindowDescription, item: SettingId) -> Option<EditSerial> {
    description
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.items)
        .find(|i| i.id == item)
        .map(|i| i.acked)
}

#[test]
fn rejected_values_are_not_queued_and_the_window_goes_back() {
    let cases = [
        (MAX_FRAMES, SettingValue::Integer(IntegerEntry::NotInteger)),
        (MAX_PIXELS, SettingValue::Integer(IntegerEntry::Value(0))),
        (ZOOM, SettingValue::Slider(24)),
        (ZOOM, SettingValue::Slider(401)),
        (ZOOM, SettingValue::Toggle(true)),
    ];
    for (item, value) in cases {
        let (mut world, fake) = fake_world(FoundationState::Usable);
        let a = seat(&mut world, "a", 100, true);
        world.insert_non_send(SettingsDesk {
            open: true,
            shown: Some(a),
            ..SettingsDesk::default()
        });

        let ((), events) = capture(|| on_changed(&mut world, item, value.clone(), EditSerial(5)));

        let rejected: Vec<_> = named(&events, "setting_rejected")
            .into_iter()
            .map(|e| (e.level, e.field("item").map(str::to_owned)))
            .collect();
        let sent: Vec<_> = refreshed(&fake)
            .iter()
            .map(|d| item_acked(d, item))
            .collect();
        assert_eq!(
            (
                rejected,
                world.non_send::<SettingsDesk>().acked.get(&item).copied(),
                sent,
                world.get_non_send::<write_queue::WriteQueue>().is_none(),
            ),
            (
                vec![(tracing::Level::WARN, Some(item.0.to_string()))],
                Some(EditSerial(5)),
                vec![Some(EditSerial(5))],
                true,
            ),
            "（{item:?}・{value:?}）"
        );
    }
}

#[test]
fn without_a_place_to_write_the_serial_is_acked() {
    let cases = [
        (ZOOM, SettingValue::Slider(150)),
        (BALLOON_SYNC, SettingValue::Toggle(false)),
        (
            MAX_TOTAL_PIXELS,
            SettingValue::Integer(IntegerEntry::Value(5)),
        ),
    ];
    for (item, value) in cases {
        let (mut world, fake) = fake_world(FoundationState::Usable);
        let a = seat(&mut world, "a", 100, true);
        world.insert_non_send(SettingsDesk {
            open: true,
            shown: Some(a),
            ..SettingsDesk::default()
        });

        let ((), events) = capture(|| on_changed(&mut world, item, value, EditSerial(6)));

        let warned = named(&events, "setting_write_unavailable").len()
            + named(&events, "setting_rejected").len();
        assert_eq!(
            (
                warned,
                world.non_send::<SettingsDesk>().acked.get(&item).copied(),
                refreshed(&fake).len(),
                world.get_non_send::<write_queue::WriteQueue>().is_none(),
            ),
            (1, Some(EditSerial(6)), 1, true),
            "（{item:?}）"
        );
    }
}

#[test]
fn without_a_shown_seat_the_value_is_not_written() {
    let (mut world, _fake) = fake_world(FoundationState::Usable);
    seat(&mut world, "a", 100, true);

    let ((), events) =
        capture(|| on_changed(&mut world, ZOOM, SettingValue::Slider(150), EditSerial(2)));

    assert_eq!(
        (
            named(&events, "setting_rejected").len(),
            world.non_send::<SettingsDesk>().acked.get(&ZOOM).copied(),
        ),
        (1, Some(EditSerial(2)))
    );
}

// ---- 本物の実行系と書きの列で書く ----

fn rig() -> (SwitchRig, GhostSeatId) {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\e"))),
    )]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.boot("A");
    let shown = first_seat(&rig.world).expect("A の席");
    desk_mut(&mut rig.world).shown = Some(shown);
    (rig, shown)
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
}

/// 列を止めておく（返す送り口を落とすか送ると動き出す）。
fn hold(world: &mut World) -> mpsc::Sender<()> {
    let (tx, rx) = mpsc::channel::<()>();
    push(
        world,
        Box::new(move || {
            let _ = rx.recv();
        }),
    )
    .expect("積める");
    tx
}

/// MCP の `set_property` が積むのと同じ表示倍率の書き。
fn mcp_write(world: &mut World, seat: GhostSeatId, percent: u16) {
    let kvs = seat_kvs(world, seat).expect("席の記憶");
    let sender = seat_scaling_sender(world, seat);
    push(
        world,
        Box::new(move || {
            write_scaling(&kvs, &sender, ScalingChange::Shell(zoom(percent)));
        }),
    )
    .expect("積める");
}

fn written(world: &World) -> Vec<SettingsWritten> {
    world
        .non_send::<SettingsDesk>()
        .written
        .try_iter()
        .collect()
}

fn remembered(world: &World, seat: GhostSeatId) -> [Option<String>; 2] {
    let kvs = seat_kvs(world, seat).expect("席の記憶");
    [SHELL, SYNC].map(|key| kvs.get_in(PersistScope::Ghost, key))
}

fn notices(world: &World) -> Vec<ScalingChange> {
    world
        .first_seat_map::<RuntimeWiring>()
        .expect("席の結線がある")
        .scaling_notices()
        .collect()
}

fn bar(seat: GhostSeatId, percent: u32, serial: u64) -> SettingsWritten {
    SettingsWritten {
        seat,
        item: ZOOM,
        serial: Some(EditSerial(serial)),
        value: SettingValue::Slider(percent),
        outcome: WriteOutcome::Written,
    }
}

#[test]
fn the_bar_and_the_toggle_are_remembered_and_reach_the_seat() {
    let (mut rig, seat) = rig();

    on_changed(
        &mut rig.world,
        ZOOM,
        SettingValue::Slider(125),
        EditSerial(1),
    );
    on_changed(
        &mut rig.world,
        BALLOON_SYNC,
        SettingValue::Toggle(false),
        EditSerial(2),
    );
    settle(&mut rig.world);
    let got = (
        written(&rig.world),
        remembered(&rig.world, seat),
        notices(&rig.world),
    );
    let down = rig.shutdown();

    assert_eq!(
        (got, down),
        (
            (
                vec![
                    bar(seat, 125, 1),
                    SettingsWritten {
                        seat,
                        item: BALLOON_SYNC,
                        serial: Some(EditSerial(2)),
                        value: SettingValue::Toggle(false),
                        outcome: WriteOutcome::Written,
                    },
                ],
                [Some("125".to_owned()), Some("false".to_owned())],
                vec![
                    ScalingChange::Shell(zoom(125)),
                    ScalingChange::BalloonSync(false)
                ],
            ),
            true
        )
    );
}

#[test]
fn the_last_queued_zoom_is_remembered_when_mcp_writes_in_between() {
    let (mut rig, seat) = rig();

    let go = hold(&mut rig.world);
    on_changed(
        &mut rig.world,
        ZOOM,
        SettingValue::Slider(150),
        EditSerial(1),
    );
    mcp_write(&mut rig.world, seat, 175);
    on_changed(
        &mut rig.world,
        ZOOM,
        SettingValue::Slider(200),
        EditSerial(2),
    );
    drop(go);
    settle(&mut rig.world);
    let bar_last = (
        written(&rig.world),
        remembered(&rig.world, seat)[0].clone(),
        notices(&rig.world),
    );

    let go = hold(&mut rig.world);
    on_changed(
        &mut rig.world,
        ZOOM,
        SettingValue::Slider(125),
        EditSerial(3),
    );
    on_changed(
        &mut rig.world,
        ZOOM,
        SettingValue::Slider(150),
        EditSerial(4),
    );
    mcp_write(&mut rig.world, seat, 175);
    drop(go);
    settle(&mut rig.world);
    let mcp_last = (
        written(&rig.world),
        remembered(&rig.world, seat)[0].clone(),
        notices(&rig.world),
    );
    let down = rig.shutdown();

    assert_eq!(
        (bar_last, mcp_last, down),
        (
            (
                vec![bar(seat, 200, 2)],
                Some("200".to_owned()),
                vec![
                    ScalingChange::Shell(zoom(175)),
                    ScalingChange::Shell(zoom(200))
                ],
            ),
            (
                vec![bar(seat, 150, 4)],
                Some("175".to_owned()),
                vec![
                    ScalingChange::Shell(zoom(150)),
                    ScalingChange::Shell(zoom(175))
                ],
            ),
            true
        )
    );
}

#[test]
fn a_bar_write_after_the_window_reopens_is_remembered_and_reaches_the_seat() {
    let (mut rig, seat) = rig();

    on_changed(
        &mut rig.world,
        ZOOM,
        SettingValue::Slider(150),
        EditSerial(5),
    );
    settle(&mut rig.world);
    let first = written(&rig.world);
    on_closed(&mut rig.world);
    on_opened(&mut rig.world);
    on_changed(
        &mut rig.world,
        ZOOM,
        SettingValue::Slider(200),
        EditSerial(6),
    );
    settle(&mut rig.world);
    let got = (
        first,
        written(&rig.world),
        remembered(&rig.world, seat)[0].clone(),
        notices(&rig.world),
    );
    let down = rig.shutdown();

    assert_eq!(
        (got, down),
        (
            (
                vec![bar(seat, 150, 5)],
                vec![bar(seat, 200, 6)],
                Some("200".to_owned()),
                vec![
                    ScalingChange::Shell(zoom(150)),
                    ScalingChange::Shell(zoom(200))
                ],
            ),
            true
        )
    );
}
