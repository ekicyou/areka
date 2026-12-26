use log_capture_kit::capture;
use tracing::Level;

use super::*;

/// 検査して、警告の行数も返す。
fn warned<T>(check: impl FnOnce() -> T) -> (T, usize) {
    let (result, logs) = capture(check);
    for log in &logs {
        assert_eq!(log.level, Level::WARN);
    }
    (result, logs.len())
}

const INF: f32 = f32::INFINITY;
const NAN: f32 = f32::NAN;

#[test]
fn defaults_apply_nothing_and_pass_the_check() {
    let none = Effects::default();
    assert_eq!(none.placement, None);
    assert_eq!(none.equalizer, Vec::<f32>::new());
    assert_eq!(none.preamp, 0.0);
    assert_eq!(none.muffle, None);
    assert!(!none.metered);
    assert_eq!(
        warned(|| check_effects(none.clone())),
        (Ok(none.clone()), 0)
    );
    assert_eq!(warned(|| check_reverb(None)), (Ok(None), 0));
}

#[test]
fn placement_is_moved_to_the_edges() {
    for (side, distance, expected, lines) in [
        (-100.0, 0.0, (-100.0, 0.0), 0),
        (100.0, f32::MAX, (100.0, f32::MAX), 0),
        (-100.5, -0.5, (-100.0, 0.0), 2),
        (100.5, INF, (100.0, f32::MAX), 2),
        (-INF, -INF, (-100.0, 0.0), 2),
    ] {
        let used = warned(|| check_placement(Some(Placement { side, distance })));
        let (side, distance) = expected;
        assert_eq!(used, (Ok(Some(Placement { side, distance })), lines));
    }
    assert_eq!(check_placement(None), Ok(None));
    for (side, distance) in [(NAN, 1.0), (0.0, NAN)] {
        let placement = Some(Placement { side, distance });
        assert_eq!(check_placement(placement), Err(Error::InvalidValue));
    }
}

#[test]
fn equalizer_takes_only_the_known_band_counts() {
    for count in 0..=40 {
        let expected = if [0, 5, 10, 15, 31].contains(&count) {
            Ok(vec![1.0; count])
        } else {
            Err(Error::InvalidEffect)
        };
        assert_eq!(check_equalizer(vec![1.0; count]), expected, "{count}");
    }
}

#[test]
fn equalizer_gains_are_moved_to_the_edges_with_one_warning() {
    assert_eq!(
        warned(|| check_equalizer(vec![-24.0, 24.0, 0.0, 1.0, -1.0])),
        (Ok(vec![-24.0, 24.0, 0.0, 1.0, -1.0]), 0)
    );
    assert_eq!(
        warned(|| check_equalizer(vec![-24.5, 24.5, -INF, INF, 0.0])),
        (Ok(vec![-24.0, 24.0, -24.0, 24.0, 0.0]), 1)
    );
    for index in 0..5 {
        let mut gains = vec![0.0; 5];
        gains[index] = NAN;
        assert_eq!(check_equalizer(gains), Err(Error::InvalidValue), "{index}");
    }
}

#[test]
fn preamp_is_moved_to_the_edges() {
    for (value, expected, lines) in [
        (-24.0, -24.0, 0),
        (24.0, 24.0, 0),
        (-24.5, -24.0, 1),
        (INF, 24.0, 1),
    ] {
        assert_eq!(warned(|| check_preamp(value)), (Ok(expected), lines));
    }
    assert_eq!(check_preamp(NAN), Err(Error::InvalidValue));
}

#[test]
fn muffle_frequencies_are_moved_to_the_edges() {
    let low_pass = |cutoff| Some(Muffle::LowPass { cutoff });
    let band_pass = |low, high| Some(Muffle::BandPass { low, high });
    for (value, expected, lines) in [
        (low_pass(20.0), low_pass(20.0), 0),
        (low_pass(20_000.0), low_pass(20_000.0), 0),
        (low_pass(19.5), low_pass(20.0), 1),
        (low_pass(INF), low_pass(20_000.0), 1),
        (band_pass(20.0, 20_000.0), band_pass(20.0, 20_000.0), 0),
        (band_pass(0.0, 30_000.0), band_pass(20.0, 20_000.0), 2),
        (band_pass(300.0, 300.5), band_pass(300.0, 300.5), 0),
        (None, None, 0),
    ] {
        assert_eq!(warned(|| check_muffle(value)), (Ok(expected), lines));
    }
    for muffle in [
        low_pass(NAN),
        band_pass(NAN, 3_400.0),
        band_pass(300.0, NAN),
    ] {
        assert_eq!(check_muffle(muffle), Err(Error::InvalidValue));
    }
    // 端に収めた後で、下の端が上の端以上になるものも断る。
    for muffle in [
        band_pass(300.0, 300.0),
        band_pass(3_400.0, 300.0),
        band_pass(30_000.0, 40_000.0),
        band_pass(1.0, 20.0),
    ] {
        assert_eq!(
            check_muffle(muffle),
            Err(Error::InvalidEffect),
            "{muffle:?}"
        );
    }
}

#[test]
fn reverb_mix_is_moved_to_the_edges() {
    let reverb = |mix| {
        Some(Reverb {
            preset: ReverbPreset::Cave,
            mix,
        })
    };
    for (value, expected, lines) in [
        (0.0, 0.0, 0),
        (100.0, 100.0, 0),
        (-0.5, 0.0, 1),
        (INF, 100.0, 1),
    ] {
        let used = warned(|| check_reverb(reverb(value)));
        assert_eq!(used, (Ok(reverb(expected)), lines));
    }
    assert_eq!(check_reverb(reverb(NAN)), Err(Error::InvalidValue));
    assert_eq!(
        (ReverbPreset::Generic as u8, ReverbPreset::Plate as u8),
        (0, 28)
    );
}

#[test]
fn effects_are_checked_field_by_field() {
    let out = Effects {
        placement: Some(Placement {
            side: 101.0,
            distance: 1.0,
        }),
        equalizer: vec![25.0; 5],
        preamp: -25.0,
        muffle: Some(Muffle::LowPass { cutoff: 10.0 }),
        metered: true,
    };
    let used = Effects {
        placement: Some(Placement {
            side: 100.0,
            distance: 1.0,
        }),
        equalizer: vec![24.0; 5],
        preamp: -24.0,
        muffle: Some(Muffle::LowPass { cutoff: 20.0 }),
        metered: true,
    };
    assert_eq!(warned(|| check_effects(out)), (Ok(used), 4));

    let bad = |change: fn(&mut Effects)| {
        let mut effects = Effects::default();
        change(&mut effects);
        check_effects(effects)
    };
    assert_eq!(
        bad(|e| e.placement = Some(Placement {
            side: NAN,
            distance: 1.0
        })),
        Err(Error::InvalidValue)
    );
    assert_eq!(bad(|e| e.equalizer = vec![0.0]), Err(Error::InvalidEffect));
    assert_eq!(bad(|e| e.preamp = NAN), Err(Error::InvalidValue));
    assert_eq!(
        bad(|e| e.muffle = Some(Muffle::BandPass {
            low: 30.0,
            high: 30.0
        })),
        Err(Error::InvalidEffect)
    );
}
