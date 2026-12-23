//! 見え方の相の檻（偽の表示層・席の窓の足場・差し込んだ時刻）。

use std::sync::mpsc::channel;

use areka_emo_compose::ScaleRatio;
use areka_emo_present::{DisplayZoom, TagScale};
use areka_kanade::talk::FlowId;
use areka_placement::chain_finalize::ChainFinalized;
use areka_placement::chain_realign::ChainRealignPending;
use areka_placement::display_scaling::DisplayScaling;
use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::follow::{Anchored, OsuwariSeat, ShownShellScale, begin_osuwari};
use areka_placement::osuwari_args::OsuwariSpec;
use areka_placement::resolver::{Anchor, PointPx};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatStateForTest, seat_state};
use areka_sakura::{EasingChoice, TalkId};
use dola::TimeSpan;
use dola::time::testing::{at_ms, ms};
use wintf::ecs::{Point, SizeI};

use super::super::display_scaling_test_support::FakeZoomPresenter;
use super::super::scale_notice::{ScaleEvent, plan_scale_notices};
use super::super::test_support::{FakeReports, FrameHarness, capture_logs, pos_of, size_of};
use super::super::timed_window::{Advanced, TimedRequest, TimedWindows};
use super::super::transition_test_support::settle_at;
use super::super::{balloon_target, shell_target};
use crate::look_cue_args::{AlphaDirective, LookValue, ScalingDirective};
use crate::move_cue::{CueStamp, MotionSpec, MoveMode, parse_move_directive};
use crate::scaling_write::ScalingChange;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn tag(x: f64, y: f64) -> TagScale {
    TagScale::from_percent(x, y).expect("有限")
}

fn stamp(fire_ms: i64) -> CueStamp {
    CueStamp {
        fire_time: at_ms(fire_ms),
        flow: Some(FlowId::Main(TalkId(7))),
    }
}

fn motion(duration: TimeSpan) -> MotionSpec {
    MotionSpec {
        duration,
        easing: EasingChoice::Linear,
    }
}

fn scaling(scope: u32, x: f64, y: f64, duration: TimeSpan, fire_ms: i64) -> TimedRequest {
    TimedRequest::SetScaling {
        directive: ScalingDirective {
            scope,
            x: LookValue::Percent(x),
            y: LookValue::Percent(y),
        },
        motion: motion(duration),
        stamp: stamp(fire_ms),
    }
}

fn alpha(scope: u32, to: f64) -> TimedRequest {
    TimedRequest::SetAlpha {
        directive: AlphaDirective {
            scope,
            value: LookValue::Percent(to),
        },
        motion: motion(TimeSpan::ZERO),
        stamp: stamp(0),
    }
}

fn settled_with(scaling: DisplayScaling) -> (FrameHarness, FakeZoomPresenter) {
    let mut harness = FrameHarness::new();
    harness.world.put_first_seat_state(scaling);
    settle_at(&mut harness, &mut FakeReports::default(), 96);
    let fake = FakeZoomPresenter::of(&harness);
    (harness, fake)
}

fn settled() -> (FrameHarness, FakeZoomPresenter) {
    settled_with(DisplayScaling::default())
}

/// 1 フレーム: 時刻 `now_ms` まで進めて見え方を書く。
fn frame(
    timed: &mut TimedWindows,
    harness: &mut FrameHarness,
    fake: &mut FakeZoomPresenter,
    now_ms: i64,
) -> Advanced {
    harness.advance_frame();
    timed.advance_with(&mut harness.world, SEAT, at_ms(now_ms), Some(fake))
}

fn sized(tag: TagScale, scale: ScaleRatio, native: (u32, u32)) -> Option<SizeI> {
    let (w, h) = tag.extent(scale, native);
    Some(SizeI::new(w as i32, h as i32))
}

#[test]
fn a_timed_scaling_resizes_the_window_every_frame_keeping_the_bottom_center() {
    let (mut harness, mut fake) = settled();
    let ground = harness.ground_point(0);
    let native = fake.target(shell_target(0)).native;
    let other = size_of(&harness.world, harness.char_window(1));
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 200.0, 200.0, ms(1000), 0));

    for (now, percent) in [(500, 150.0), (750, 175.0), (1000, 200.0)] {
        assert!(!frame(&mut timed, &mut harness, &mut fake, now).deferred);
        assert_eq!(fake.tags[&shell_target(0)], tag(percent, percent));
        assert_eq!(
            size_of(&harness.world, harness.char_window(0)),
            sized(tag(percent, percent), ScaleRatio::ONE, native),
            "{now}ms"
        );
        assert_eq!(harness.ground_point(0), ground, "{now}ms");
    }
    assert_eq!(size_of(&harness.world, harness.char_window(1)), other);
}

/// 同じ窓の時間つきの移動と倍率: 大きさをそろえた後に移動の位置を書くので、窓はいつも移動の値に
/// あり、着いた知らせの位置はそのフレームの窓の位置と同じ。
#[test]
fn a_timed_move_wins_over_a_timed_scaling_on_the_same_window() {
    let (mut harness, mut fake) = settled();
    let window = harness.char_window(0);
    let start = pos_of(&harness.world, window).expect("位置");
    let mut timed = TimedWindows::default();
    let tokens = [
        format!("--X={}", start.x + 1),
        format!("--Y={}", start.y),
        "--base=global".to_string(),
    ];
    timed.accept(TimedRequest::Move {
        directive: parse_move_directive(0, &tokens).directive,
        motion: motion(ms(1000)),
        mode: MoveMode::Async {
            event: Some("OnDone".into()),
        },
        stamp: stamp(0),
        release: None,
        k: ScaleRatio::ONE,
    });
    timed.accept(scaling(0, 200.0, 200.0, ms(1000), 0));

    for (now, x) in [(100, start.x), (200, start.x), (500, start.x + 1)] {
        let advanced = frame(&mut timed, &mut harness, &mut fake, now);
        assert!(advanced.ended.is_empty(), "{now}ms");
        assert_eq!(
            pos_of(&harness.world, window),
            Some(Point { x, y: start.y }),
            "{now}ms: 移動の値に置かれる"
        );
    }

    let advanced = frame(&mut timed, &mut harness, &mut fake, 1000);
    assert_eq!(advanced.ended.len(), 1);
    let at = pos_of(&harness.world, window).expect("位置");
    assert_eq!(
        advanced.ended[0].position,
        Some(PointPx { x: at.x, y: at.y })
    );
    assert_eq!(
        size_of(&harness.world, window),
        sized(
            tag(200.0, 200.0),
            ScaleRatio::ONE,
            fake.target(shell_target(0)).native
        )
    );
}

#[test]
fn a_user_zoom_change_reapplies_the_zoom_on_top_of_the_tag() {
    let (mut harness, mut fake) = settled();
    let native = fake.target(shell_target(0)).native;
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 200.0, 100.0, TimeSpan::ZERO, 0));
    frame(&mut timed, &mut harness, &mut fake, 0);

    let (tx, rx) = channel();
    tx.send(ScalingChange::Shell(DisplayZoom::new(150).expect("150%")))
        .expect("受け口は生きている");
    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &rx);

    assert_eq!(
        size_of(&harness.world, harness.char_window(0)),
        sized(
            tag(200.0, 100.0),
            ScaleRatio::new(3, 2).expect("0 でない"),
            native
        )
    );
}

#[test]
fn a_seated_window_resits_on_every_frame_of_a_timed_scaling() {
    let (mut harness, mut fake) = settled();
    let window = harness.char_window(1);
    harness
        .world
        .entity_mut(window)
        .insert(ShownShellScale(ScaleRatio::ONE));
    assert!(begin_osuwari(
        &mut harness.world,
        SEAT,
        1,
        window,
        OsuwariSpec::default(),
        true,
        &[]
    ));
    let start = pos_of(&harness.world, window).expect("位置");
    let mut timed = TimedWindows::default();
    timed.accept(scaling(1, 200.0, 200.0, ms(1000), 0));

    let mut last = start;
    for now in [500, 1000] {
        frame(&mut timed, &mut harness, &mut fake, now);
        let at = pos_of(&harness.world, window).expect("位置");
        assert_ne!(at, last, "{now}ms: 大きさに合わせて座り直す");
        assert_eq!(
            harness
                .world
                .get::<OsuwariSeat>(window)
                .unwrap()
                .last_placed,
            Some(PointPx { x: at.x, y: at.y }),
            "{now}ms"
        );
        last = at;
    }
}

#[test]
fn zero_scale_and_alpha_reach_the_shell_and_never_the_balloon_alpha() {
    let (mut harness, mut fake) = settled();
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 0.0, 100.0, TimeSpan::ZERO, 0));
    timed.accept(alpha(0, 0.0));

    let logs = capture_logs(|| {
        frame(&mut timed, &mut harness, &mut fake, 0);
    });

    assert_eq!(fake.tags[&shell_target(0)], tag(0.0, 100.0));
    assert_eq!(fake.opacities[&shell_target(0)], 0.0);
    assert!(!fake.opacities.contains_key(&balloon_target(0)));
    assert!(
        logs.iter()
            .all(|l| !l.contains("level=WARN") && !l.contains("level=ERROR")),
        "{logs:?}"
    );

    timed.accept(alpha(0, 1.0));
    frame(&mut timed, &mut harness, &mut fake, 10);
    assert_eq!(fake.opacities[&shell_target(0)], 0.01);
    assert!(!fake.opacities.contains_key(&balloon_target(0)));
}

#[test]
fn with_balloon_link_the_balloon_takes_the_smaller_magnitude_without_flipping() {
    let (mut harness, mut fake) = settled();
    let native = fake.target(balloon_target(0)).native;
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, -200.0, 150.0, TimeSpan::ZERO, 0));

    frame(&mut timed, &mut harness, &mut fake, 0);

    assert_eq!(fake.tags[&balloon_target(0)], tag(150.0, 150.0));
    assert_eq!(
        size_of(&harness.world, harness.balloon_window(0)),
        sized(tag(150.0, 150.0), ScaleRatio::ONE, native)
    );
}

#[test]
fn without_balloon_link_the_balloon_keeps_its_scale() {
    let (mut harness, mut fake) = settled_with(DisplayScaling {
        balloon_sync: false,
        ..DisplayScaling::default()
    });
    let before = size_of(&harness.world, harness.balloon_window(0));
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 200.0, 200.0, TimeSpan::ZERO, 0));

    frame(&mut timed, &mut harness, &mut fake, 0);

    assert_eq!(fake.tags[&shell_target(0)], tag(200.0, 200.0));
    assert_eq!(
        fake.tags
            .get(&balloon_target(0))
            .copied()
            .unwrap_or(TagScale::ONE),
        TagScale::ONE
    );
    assert_eq!(size_of(&harness.world, harness.balloon_window(0)), before);
}

fn capped_lines(logs: &[String]) -> Vec<&String> {
    logs.iter()
        .filter(|l| l.contains("event=\"tag_scale_capped\""))
        .collect()
}

#[test]
fn a_capped_scaling_warns_once_per_directive() {
    let (mut harness, mut fake) = settled();
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 600.0, 100.0, ms(1000), 0));

    let first = capture_logs(|| {
        for now in [400, 800, 1000] {
            frame(&mut timed, &mut harness, &mut fake, now);
        }
    });
    let lines = capped_lines(&first);
    assert_eq!(lines.len(), 1, "{first:?}");
    assert!(lines[0].starts_with("level=WARN "), "{}", lines[0]);
    for field in [
        "scope=0",
        "requested_x=500",
        "requested_y=100",
        "drawn_x=400",
        "drawn_y=100",
    ] {
        assert!(lines[0].contains(field), "{field}: {}", lines[0]);
    }

    timed.accept(scaling(0, 700.0, 100.0, TimeSpan::ZERO, 1100));
    let second = capture_logs(|| {
        frame(&mut timed, &mut harness, &mut fake, 1100);
        frame(&mut timed, &mut harness, &mut fake, 1200);
    });
    assert_eq!(capped_lines(&second).len(), 1, "{second:?}");
}

#[test]
fn a_hidden_window_is_resized_and_its_cap_is_warned_too() {
    let (mut harness, mut fake) = settled();
    fake.target_mut(shell_target(0)).visible = false;
    let native = fake.target(shell_target(0)).native;
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 500.0, 100.0, TimeSpan::ZERO, 0));

    let logs = capture_logs(|| {
        frame(&mut timed, &mut harness, &mut fake, 0);
    });

    assert_eq!(fake.hidden_resizes, vec![shell_target(0)]);
    assert_eq!(
        size_of(&harness.world, harness.char_window(0)),
        sized(tag(400.0, 100.0), ScaleRatio::ONE, native)
    );
    assert_eq!(capped_lines(&logs).len(), 1, "{logs:?}");
}

#[test]
fn while_a_window_waits_for_the_dpi_reconcile_nothing_is_written_until_it_resolves() {
    let (mut harness, mut fake) = settled();
    let window = harness.char_window(1);
    harness
        .world
        .entity_mut(window)
        .insert(DpiSyncHold { since_frame: 0 });
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 200.0, 200.0, ms(1000), 0));

    assert!(frame(&mut timed, &mut harness, &mut fake, 500).deferred);
    assert!(!fake.tags.contains_key(&shell_target(0)));

    harness.world.entity_mut(window).remove::<DpiSyncHold>();
    assert!(!frame(&mut timed, &mut harness, &mut fake, 750).deferred);
    assert_eq!(fake.tags[&shell_target(0)], tag(175.0, 175.0));
}

/// 本番の表示層（emo2・GPU）で、相がタグの倍率と不透明度を書き、窓の大きさを変える。
#[test]
fn the_phase_writes_the_tag_scale_and_opacity_to_the_presenter() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use areka_emo_compose::{BindSet, PatternState};
    use areka_emo_present::presenter::NativeExtent;
    use areka_emo_present::{EmoPresenter, PresentCommand};
    use areka_emo_text::actor::TextLayerRuntime;
    use areka_emo_text::state::TextLayerConfig;
    use wintf::ecs::{FrameTime, Visual};

    use super::super::run_attach_phase;
    use super::super::shared_test_support::wiring_with;
    use super::super::test_support::gpu_attach_world;
    use super::super::timed_window::run_timed_window_phase;
    use crate::assets::build_boot_assets;
    use crate::sample_test_support::{emo2_balloon_root, emo2_root};

    let (_gpu, mut world, windows) = gpu_attach_world();
    let assets = build_boot_assets(&emo2_root(), &emo2_balloon_root(), &[0, 1], 96, 96)
        .expect("emo2 fixture の BootAssets 組立は成功する");
    let mut wiring = wiring_with(
        assets,
        Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        ))),
        EmoPresenter::new(),
    );
    run_attach_phase(&mut wiring, SEAT, &mut world);
    assert!(wiring.attached, "前提: 装着が走った");
    wiring.presenter.apply(
        &mut world,
        PresentCommand::ShowSurface {
            target: shell_target(0),
            surface_id: 0,
            binds: BindSet::default(),
            pattern: PatternState::default(),
            reply: None,
        },
    );
    assert_eq!(
        wiring.presenter.target_visible(shell_target(0)),
        Some(true),
        "前提: シェルが見えている"
    );
    let char0 = windows.char_window(0).expect("窓");
    let native = *world.get::<NativeExtent>(char0).expect("前提: 元の大きさ");
    let (w, h) = wiring
        .presenter
        .target_physical_size(balloon_target(0))
        .expect("前提: バルーンの大きさがある");
    {
        let timed = wiring.timed.get_mut();
        timed.accept(scaling(0, 150.0, 200.0, TimeSpan::ZERO, 0));
        timed.accept(alpha(0, 0.0));
    }
    world.insert_resource(FrameTime(at_ms(0)));

    run_timed_window_phase(&mut wiring, SEAT, &mut world);

    let presenter = &wiring.presenter;
    assert_eq!(
        presenter.target_tag_scale(shell_target(0)),
        tag(150.0, 200.0)
    );
    let shell_size = tag(150.0, 200.0).extent(ScaleRatio::ONE, (native.w, native.h));
    assert_eq!(
        presenter.target_physical_size(shell_target(0)),
        Some(shell_size)
    );
    assert_eq!(
        size_of(&world, char0),
        Some(SizeI::new(shell_size.0 as i32, shell_size.1 as i32))
    );
    assert_eq!(
        presenter.target_tag_scale(balloon_target(0)),
        tag(150.0, 150.0)
    );
    assert_eq!(
        presenter.target_physical_size(balloon_target(0)),
        Some(tag(150.0, 150.0).extent(ScaleRatio::ONE, (w, h)))
    );
    let look = |world: &bevy_ecs::world::World, e| {
        world.get::<Visual>(e).map(|v| (v.opacity, v.is_visible))
    };
    assert_eq!(look(&world, char0), Some((0.0, false)), "当たりを切る");
    assert_eq!(
        look(&world, windows.balloon_window(0).expect("窓")).map(|l| l.0),
        Some(1.0)
    );

    wiring.timed.get_mut().accept(alpha(0, 1.0));
    run_timed_window_phase(&mut wiring, SEAT, &mut world);
    assert_eq!(look(&world, char0), Some((0.01, true)), "当たりは今のまま");
}

/// 積まれた記録を取り出し、（記録, 倍率の変わりの相が送るイベント）を返す。
fn notices(fake: &mut FakeZoomPresenter) -> (Vec<areka_emo_present::ScaleChange>, Vec<ScaleEvent>) {
    let changes = std::mem::take(&mut fake.scale_changes);
    let events = plan_scale_notices(&changes).events;
    (changes, events)
}

fn tag_changed(
    changes: &[areka_emo_present::ScaleChange],
    target: areka_emo_present::TargetId,
) -> bool {
    changes
        .iter()
        .any(|c| c.target == target && c.before.is_some_and(|b| b.tag != c.after.tag))
}

#[test]
fn an_untimed_tag_scaling_sends_no_scaling_event_to_the_shell_or_the_linked_balloon() {
    let (mut harness, mut fake) = settled();
    notices(&mut fake);
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 200.0, 150.0, TimeSpan::ZERO, 0));

    frame(&mut timed, &mut harness, &mut fake, 0);

    let (changes, events) = notices(&mut fake);
    assert!(tag_changed(&changes, shell_target(0)), "{changes:?}");
    assert!(tag_changed(&changes, balloon_target(0)), "{changes:?}");
    assert!(events.is_empty(), "{events:?}");
}

fn assert_silent_through_a_timed_tag_change(request: TimedRequest) {
    let (mut harness, mut fake) = settled();
    notices(&mut fake);
    let mut timed = TimedWindows::default();
    timed.accept(request);

    let mut changed = 0;
    for now in [0, 250, 500, 1000, 1100] {
        frame(&mut timed, &mut harness, &mut fake, now);
        let (changes, events) = notices(&mut fake);
        assert!(events.is_empty(), "{now}ms: {events:?}");
        if tag_changed(&changes, shell_target(0)) && tag_changed(&changes, balloon_target(0)) {
            changed += 1;
        }
    }
    assert_eq!(fake.tags[&shell_target(0)], tag(200.0, 200.0));
    assert_eq!(changed, 3, "途中と終わりのフレームでタグの倍率が変わった");
}

#[test]
fn a_timed_tag_scaling_sends_no_scaling_event_at_start_middle_or_end() {
    assert_silent_through_a_timed_tag_change(scaling(0, 200.0, 200.0, ms(1000), 0));
}

#[test]
fn a_waited_tag_scaling_sends_no_scaling_event_at_start_middle_or_end() {
    let args: Vec<String> = ["scaling", "--time=1000", "--wait", "200"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let parsed = crate::look_cue_args::parse_scaling_directive(0, &args);
    assert!(parsed.notes.is_empty(), "{:?}", parsed.notes);
    assert_silent_through_a_timed_tag_change(TimedRequest::SetScaling {
        directive: parsed.directive,
        motion: parsed.motion,
        stamp: stamp(0),
    });
}

#[test]
fn a_user_zoom_during_a_timed_tag_change_sends_once_with_references_without_the_tag() {
    let (mut harness, mut fake) = settled();
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 200.0, 200.0, ms(1000), 0));
    frame(&mut timed, &mut harness, &mut fake, 500);
    notices(&mut fake);

    let (tx, rx) = channel();
    tx.send(ScalingChange::Shell(DisplayZoom::new(150).expect("150%")))
        .expect("受け口は生きている");
    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &rx);
    timed.advance_with(&mut harness.world, SEAT, at_ms(750), Some(&mut fake));

    let (changes, events) = notices(&mut fake);
    assert!(tag_changed(&changes, shell_target(0)), "{changes:?}");
    let shell0: Vec<_> = events
        .iter()
        .filter(|e| (e.id, e.scope) == ("OnShellScaling", 0))
        .collect();
    assert_eq!(shell0.len(), 1, "{events:?}");
    assert_eq!(
        shell0[0].references,
        ["150", "100", "150", "100", "0"].map(String::from)
    );
    let mut ids: Vec<_> = events.iter().map(|e| (e.id, e.scope)).collect();
    ids.dedup();
    assert_eq!(ids.len(), events.len(), "窓ごとに 1 回: {events:?}");

    frame(&mut timed, &mut harness, &mut fake, 1000);
    let (changes, events) = notices(&mut fake);
    assert!(tag_changed(&changes, shell_target(0)), "{changes:?}");
    assert!(
        events.is_empty(),
        "終わりのフレームはタグの倍率だけ: {events:?}"
    );
}

/// 窓の位置と大きさから、既定の基準位置（横は幅の半分・縦は下の辺）で読んだシェル原点。
/// 横の倍率が負の間は、基準位置を窓の中で左右に写して読む。
fn origin_of(harness: &FrameHarness, scope: usize, mirrored: bool) -> (i32, i32) {
    let window = harness.char_window(scope);
    let at = pos_of(&harness.world, window).expect("位置");
    let size = size_of(&harness.world, window).expect("大きさ");
    let half = size.width / 2;
    let x = if mirrored { size.width - half } else { half };
    (at.x + x, at.y + size.height)
}

fn anchored(harness: &mut FrameHarness, scope: usize, anchor: Anchor) {
    let window = harness.char_window(scope);
    harness.world.entity_mut(window).insert(Anchored(anchor));
}

#[test]
fn a_timed_scaling_keeps_the_shell_origin_of_a_floating_window_on_every_frame() {
    let (mut harness, mut fake) = settled();
    anchored(&mut harness, 0, Anchor::Free);
    let origin = origin_of(&harness, 0, false);
    let native = fake.target(shell_target(0)).native;
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 200.0, 200.0, ms(1000), 0));
    for (now, percent) in [(250, 125.0), (500, 150.0), (750, 175.0), (1000, 200.0)] {
        frame(&mut timed, &mut harness, &mut fake, now);
        assert_eq!(
            size_of(&harness.world, harness.char_window(0)),
            sized(tag(percent, percent), ScaleRatio::ONE, native),
            "{now}ms"
        );
        assert_eq!(origin_of(&harness, 0, false), origin, "{now}ms");
    }

    timed.accept(scaling(0, 100.0, 100.0, ms(1000), 1000));
    for now in [1250, 1500, 1750, 2000] {
        frame(&mut timed, &mut harness, &mut fake, now);
        assert_eq!(origin_of(&harness, 0, false), origin, "{now}ms");
    }
    assert_eq!(
        size_of(&harness.world, harness.char_window(0)),
        sized(TagScale::ONE, ScaleRatio::ONE, native)
    );
}

#[test]
fn a_tag_scaling_keeps_the_shell_origin_of_top_and_left_snapped_windows() {
    for anchor in [Anchor::Top, Anchor::Left, Anchor::Right] {
        let (mut harness, mut fake) = settled();
        anchored(&mut harness, 0, anchor);
        let origin = origin_of(&harness, 0, false);
        let mut timed = TimedWindows::default();
        timed.accept(scaling(0, 200.0, 200.0, ms(1000), 0));
        for now in [500, 1000] {
            frame(&mut timed, &mut harness, &mut fake, now);
            assert_eq!(origin_of(&harness, 0, false), origin, "{anchor:?} {now}ms");
        }
    }
}

#[test]
fn an_untimed_scaling_with_different_axes_keeps_the_shell_origin() {
    let (mut harness, mut fake) = settled();
    anchored(&mut harness, 0, Anchor::Free);
    let origin = origin_of(&harness, 0, false);
    let native = fake.target(shell_target(0)).native;
    let mut timed = TimedWindows::default();

    timed.accept(scaling(0, 200.0, 50.0, TimeSpan::ZERO, 0));
    frame(&mut timed, &mut harness, &mut fake, 0);

    assert_eq!(
        size_of(&harness.world, harness.char_window(0)),
        sized(tag(200.0, 50.0), ScaleRatio::ONE, native)
    );
    assert_eq!(origin_of(&harness, 0, false), origin);
}

/// 横の裏返しでは、裏返った絵の基準位置（窓の中で左右に写した点）を同じ原点に置く。
#[test]
fn a_negative_horizontal_scaling_keeps_the_mirrored_base_point_on_the_origin() {
    let (mut harness, mut fake) = settled();
    anchored(&mut harness, 0, Anchor::Free);
    let origin = origin_of(&harness, 0, false);
    let native = fake.target(shell_target(0)).native;
    let mut timed = TimedWindows::default();
    let percent = (101..200)
        .map(f64::from)
        .find(|&p| tag(p, p).extent(ScaleRatio::ONE, native).0 % 2 == 1)
        .expect("奇数の幅になる倍率がある");

    timed.accept(scaling(0, -percent, percent, TimeSpan::ZERO, 0));
    frame(&mut timed, &mut harness, &mut fake, 0);
    assert_eq!(origin_of(&harness, 0, true), origin, "{percent}%");

    timed.accept(scaling(0, percent, percent, ms(1000), 10));
    for now in [510, 1010] {
        frame(&mut timed, &mut harness, &mut fake, now);
    }
    assert_eq!(origin_of(&harness, 0, false), origin);
}

/// 遊ぶ人の倍率の変わりは今の決まりのまま（浮いた窓は左上を保つ）。
#[test]
fn a_user_zoom_change_keeps_the_top_left_of_a_floating_window() {
    let (mut harness, mut fake) = settled();
    anchored(&mut harness, 0, Anchor::Free);
    let window = harness.char_window(0);
    let before = pos_of(&harness.world, window);

    let (tx, rx) = channel();
    tx.send(ScalingChange::Shell(DisplayZoom::new(150).expect("150%")))
        .expect("受け口は生きている");
    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &rx);

    assert_ne!(
        size_of(&harness.world, window),
        sized(
            TagScale::ONE,
            ScaleRatio::ONE,
            fake.target(shell_target(0)).native
        )
    );
    assert_eq!(pos_of(&harness.world, window), before);
}

/// タグの倍率では連鎖の解き直しを武装しない（解き直すと原点が動く）。
#[test]
fn a_tag_scaling_does_not_arm_the_chain_realign() {
    let (mut harness, mut fake) = settled();
    harness.world.put_first_seat_state(ChainFinalized);
    let mut timed = TimedWindows::default();
    timed.accept(scaling(0, 200.0, 200.0, ms(1000), 0));
    for now in [500, 1000] {
        frame(&mut timed, &mut harness, &mut fake, now);
        assert!(
            seat_state::<ChainRealignPending>(&harness.world, SEAT).is_none(),
            "{now}ms"
        );
    }
}
