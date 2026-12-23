use super::*;

#[test]
fn time_to_frame_rounds_half_away_from_zero() {
    // 500 Hz では 1 フレームが 20_000 ticks。
    for (time, frame) in [
        (0, 0),
        (9_999, 0),
        (10_000, 1),
        (10_001, 1),
        (30_000, 2),
        (-9_999, 0),
        (-10_000, -1),
        (-30_000, -2),
    ] {
        assert_eq!(time_to_frame(time, 500), frame, "time {time}");
    }
    assert_eq!(time_to_frame(10_000_000, 44_100), 44_100);
}

#[test]
fn conversions_stop_at_the_i64_edges() {
    assert_eq!(time_to_frame(i64::MAX, u32::MAX), i64::MAX);
    assert_eq!(time_to_frame(i64::MIN, u32::MAX), i64::MIN);
}

#[test]
fn out_of_range_values_stop_at_the_edges() {
    for range in [VOLUME, RATE, BALANCE] {
        let (low, high) = (*range.start(), *range.end());
        for (value, expected) in [
            (low - 0.5, low),
            (low, low),
            (high, high),
            (high + 0.5, high),
            (f32::NEG_INFINITY, low),
            (f32::INFINITY, high),
        ] {
            assert_eq!(clamp_value(value, range.clone()), Ok(expected), "{value}");
        }
        assert_eq!(clamp_value(f32::NAN, range), Err(Error::InvalidValue));
    }
    assert_eq!(
        (VOLUME, RATE, BALANCE),
        (0.0..=100.0, 1.0..=400.0, -100.0..=100.0)
    );
}

#[test]
fn new_request_and_ducking_have_the_default_values() {
    let request = PlayRequest::new("a.wav", Bus::Bgm);
    assert_eq!(
        (request.volume, request.rate, request.balance),
        (100.0, 100.0, 0.0)
    );
    assert_eq!(request.start, Position::Frame(0));
    assert_eq!(request.looping, Looping::Off);
    assert!(!request.paused);
    assert_eq!(request.fade_in, None);
    assert_eq!(
        Ducking::default(),
        Ducking {
            depth: 40.0,
            attack: 2_000_000,
            release: 6_000_000
        }
    );
}
