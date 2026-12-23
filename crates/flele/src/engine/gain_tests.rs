use super::*;

const MS: i64 = 10_000;

fn ramp(from: f32, to: f32, start: i64, duration: i64) -> Ramp {
    Ramp {
        from,
        to,
        start,
        duration,
    }
}

fn level(volume: f32, muted: bool) -> BusStatus {
    BusStatus { volume, muted }
}

/// `target` に着くまでに書く値の列。
fn steps(mut value: f32, target: f32) -> Vec<f32> {
    let mut written = Vec::new();
    while value != target {
        assert!(written.len() < 10, "{target} に着かない: {written:?}");
        value = limit_step(value, target);
        written.push(value);
    }
    written
}

#[test]
fn ramp_moves_linearly_between_its_ends() {
    let r = ramp(20.0, 80.0, 1_000 * MS, 400 * MS);
    for (time, expected) in [
        (i64::MIN, 20.0),
        (1_000 * MS - 1, 20.0),
        (1_000 * MS, 20.0),
        (1_100 * MS, 35.0),
        (1_200 * MS, 50.0),
        (1_300 * MS, 65.0),
        (1_400 * MS, 80.0),
        (1_400 * MS + 1, 80.0),
        (i64::MAX, 80.0),
    ] {
        assert_eq!(r.value(time), expected, "{time}");
    }
}

#[test]
fn ramp_ends_exactly_on_its_target() {
    let r = ramp(0.1, 33.3, 7, 3);
    assert!(r.value(9) < 33.3);
    assert_eq!(r.value(10), 33.3);
}

#[test]
fn ramp_without_length_switches_at_its_start() {
    for duration in [0, -1, i64::MIN] {
        let r = ramp(70.0, 10.0, 500, duration);
        assert_eq!(r.value(499), 70.0, "{duration}");
        assert_eq!(r.value(500), 10.0, "{duration}");
        assert_eq!(r.value(i64::MAX), 10.0, "{duration}");
    }
}

#[test]
fn ramp_handles_the_whole_time_range() {
    let r = ramp(0.0, 100.0, i64::MIN, i64::MAX);
    assert_eq!(r.value(i64::MIN / 2), 50.0);
    assert_eq!(r.value(i64::MAX), 100.0);

    let late = ramp(0.0, 100.0, i64::MAX, i64::MAX);
    assert_eq!(late.value(i64::MIN), 0.0);
    assert_eq!(late.value(i64::MAX), 0.0);

    let start = i64::MAX - 200 * MS;
    assert_eq!(ramp(0.0, 100.0, start, 400 * MS).value(i64::MAX), 50.0);
    // 時刻を先に小数へ直すと、大きな時刻の 1 刻みが消える。
    assert_eq!(ramp(0.0, 100.0, start, 4).value(start + 1), 25.0);
}

#[test]
fn fade_starts_from_the_current_value() {
    let fade = Ramp::fixed(60.0).fade_to(0.0, 100 * MS, 200 * MS, 100 * MS);
    assert_eq!(fade, ramp(60.0, 0.0, 100 * MS, 200 * MS));
}

#[test]
fn fade_from_the_past_is_already_under_way() {
    let fade = Ramp::fixed(100.0).fade_to(0.0, 100 * MS, 200 * MS, 150 * MS);
    assert_eq!(fade.value(150 * MS), 75.0);
    let finished = Ramp::fixed(100.0).fade_to(0.0, 100 * MS, 200 * MS, 900 * MS);
    assert_eq!(finished.value(900 * MS), 0.0);
}

#[test]
fn fade_in_the_future_holds_the_current_value() {
    let running = ramp(0.0, 100.0, 0, 100 * MS);
    let fade = running.fade_to(20.0, 80 * MS, 100 * MS, 40 * MS);
    assert_eq!(fade.value(40 * MS), 40.0);
    assert_eq!(fade.value(80 * MS), 40.0);
    assert_eq!(fade.value(130 * MS), 30.0);
    assert_eq!(fade.value(180 * MS), 20.0);

    let instant = running.fade_to(20.0, 80 * MS, 0, 40 * MS);
    assert_eq!(instant.value(80 * MS - 1), 40.0);
    assert_eq!(instant.value(80 * MS), 20.0);
}

#[test]
fn fade_replaces_a_running_fade_at_the_command_time() {
    let running = ramp(0.0, 100.0, 0, 100 * MS);
    let now = running.fade_to(0.0, 50 * MS, 100 * MS, 50 * MS);
    assert_eq!(now.value(50 * MS), 50.0);
    assert_eq!(now.value(100 * MS), 25.0);

    let late = running.fade_to(0.0, 20 * MS, 100 * MS, 70 * MS);
    assert_eq!(late.from, 20.0);
    assert_eq!(late.value(70 * MS), 10.0);
}

#[test]
fn fixed_value_leaves_no_trace_of_the_earlier_volume() {
    let direct = Ramp::fixed(30.0);
    for time in [i64::MIN, -1, 0, i64::MAX] {
        assert_eq!(direct.value(time), 30.0, "{time}");
    }
    // 音量を変えた時刻より前を命令の時刻にしたフェードも、変えた後の音量から始まる。
    assert_eq!(direct.fade_to(0.0, -500, 1_000, 0).value(0), 15.0);
}

#[test]
fn voice_gain_is_the_volume_unless_tapered() {
    assert_eq!(voice_gain(100.0, false), 1.0);
    assert_eq!(voice_gain(50.0, false), 0.5);
    assert_eq!(voice_gain(50.0, true), 0.0);
}

#[test]
fn ducking_applies_to_the_bgm_bus_only() {
    assert_eq!(bus_gain(Bus::Bgm, level(50.0, false), 50.0), 0.25);
    for bus in [Bus::Voice, Bus::Effect, Bus::Ambient] {
        assert_eq!(bus_gain(bus, level(50.0, false), 50.0), 0.5, "{bus:?}");
    }
}

#[test]
fn untouched_levels_are_full_scale() {
    assert_eq!(bus_gain(Bus::Bgm, BusStatus::default(), 100.0), 1.0);
    assert_eq!(master_gain(BusStatus::default()), 1.0);
}

#[test]
fn mute_silences_a_bus_and_the_master() {
    for bus in [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient] {
        assert_eq!(bus_gain(bus, level(80.0, true), 100.0), 0.0, "{bus:?}");
    }
    assert_eq!(master_gain(level(50.0, true)), 0.0);
    assert_eq!(master_gain(level(50.0, false)), 0.5);
}

#[test]
fn full_switch_takes_three_steps() {
    for (from, to) in [(1.0, 0.0), (0.0, 1.0)] {
        let written = steps(from, to);
        assert_eq!(written.len(), 3, "{written:?}");
        for (i, value) in written.iter().enumerate() {
            let expected = from + (to - from) * (i + 1) as f32 / 3.0;
            assert!((value - expected).abs() < 1e-6, "{written:?}");
        }
    }
}

#[test]
fn no_switch_takes_more_than_three_steps() {
    for from in 0..=100 {
        for to in 0..=100 {
            let written = steps(voice_gain(from as f32, false), voice_gain(to as f32, false));
            assert!(written.len() <= 3, "{from} -> {to}: {written:?}");
        }
    }
}

#[test]
fn small_motion_passes_unchanged() {
    for (from, to) in [(0.7, 0.4), (0.1, 0.4), (0.9, 0.899), (0.3, 0.0), (0.5, 0.5)] {
        assert_eq!(limit_step(from, to), to, "{from} -> {to}");
    }
}
