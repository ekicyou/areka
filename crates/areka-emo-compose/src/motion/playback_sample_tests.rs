//! 時刻まで進めた動きの、値・当て具合・次に変わる時刻のテスト。

use dola::TimeDelta;

use super::tests::{NOW, applied};
use super::*;

fn at(ms: i64) -> TimePoint {
    NOW + TimeDelta::from_millis_saturating(ms)
}

fn started(rows: &str, options: &str) -> Playback {
    Playback::start(&applied(rows, options), 7, NOW).expect(rows)
}

fn sample_at(playback: &mut Playback, ms: i64) -> Option<Sampled> {
    playback.tick(at(ms));
    playback.sample()
}

fn shown(first: [f64; 4], second: [f64; 4]) -> Option<Sampled> {
    Some(Sampled {
        rows: [first, second],
        weight: 1.0,
    })
}

type Rows = [[f64; 4]; 2];

const ZERO: [f64; 4] = [0.0; 4];

#[test]
fn nothing_is_shown_before_the_first_tick() {
    let mut playback = started("target,rotate\ntime,1s\nframe,0%,10deg", "");
    assert_eq!(playback.sample(), None);
    assert_eq!(
        sample_at(&mut playback, 0),
        shown([10.0, 0.0, 0.0, 0.0], ZERO)
    );
}

#[test]
fn values_of_every_shape_are_laid_out_in_rows() {
    for (name, value, first, second) in [
        (
            "translate",
            "3 -0.5em",
            [3.0, 0.0, 0.0, 0.0],
            [0.0, -0.5, 0.0, 0.0],
        ),
        ("translate-x", "50%", [0.0, 0.0, 0.5, 0.0], ZERO),
        ("translate-y", "2em", [0.0, 2.0, 0.0, 0.0], ZERO),
        ("scaling", "150% -50%", [1.5, -0.5, 0.0, 0.0], ZERO),
        ("scaling-y", "50%", [0.5, 0.0, 0.0, 0.0], ZERO),
        ("skew", "10deg 20deg", [10.0, 20.0, 0.0, 0.0], ZERO),
        ("alpha", "25%", [0.25, 0.0, 0.0, 0.0], ZERO),
        (
            "clipping",
            "1 25% 3px 100%",
            [1.0, 0.0, 3.0, 0.0],
            [0.0, 0.25, 0.0, 1.0],
        ),
    ] {
        let mut playback = started(&format!("target,{name}\ntime,1s\nframe,0%,{value}"), "");
        assert_eq!(sample_at(&mut playback, 0), shown(first, second), "{name}");
    }
}

#[test]
fn a_default_point_changes_the_weight_and_keeps_the_value() {
    let mut playback = started(
        "target,translate\ncomposition,replace\ntime,1s\neasing,linear\nframe,100%,8 2em",
        "",
    );
    let weighted = |weight| {
        Some(Sampled {
            rows: [[8.0, 0.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0]],
            weight,
        })
    };
    assert_eq!(sample_at(&mut playback, 0), None);
    assert_eq!(sample_at(&mut playback, 250), weighted(0.25));
    assert_eq!(sample_at(&mut playback, 750), weighted(0.75));
}

/// 1 回 400 ms を 2 回、間は 500 ms。値は 0%・途中の 50%・100%。
const LAPS: [(&str, [Rows; 3]); 2] = [
    (
        "target,rotate\ntime,400ms\niteration-count,2\niteration-delay,500ms\n\
         easing,linear\nframe,0%,10deg\nframe,100%,50deg",
        [
            [[10.0, 0.0, 0.0, 0.0], ZERO],
            [[30.0, 0.0, 0.0, 0.0], ZERO],
            [[50.0, 0.0, 0.0, 0.0], ZERO],
        ],
    ),
    (
        "target,clipping\ntime,400ms\niteration-count,2\niteration-delay,500ms\n\
         easing,linear\nframe,0%,10 0% 20 50%\nframe,100%,50 50% 40 100%",
        [
            [[10.0, 0.0, 20.0, 0.0], [0.0, 0.0, 0.0, 0.5]],
            [[30.0, 0.0, 30.0, 0.0], [0.0, 0.25, 0.0, 0.75]],
            [[50.0, 0.0, 40.0, 0.0], [0.0, 0.5, 0.0, 1.0]],
        ],
    ),
];

#[test]
fn each_fill_mode_shows_the_values_of_the_grammar_while_not_moving() {
    for (rows, values) in LAPS {
        let [from, middle, to] = values.map(|[first, second]| shown(first, second));
        for (fill_mode, delayed, between, ended) in [
            ("none", None, None, None),
            ("forwards", None, to, to),
            ("backwards", from, None, None),
            ("both", from, to, to),
        ] {
            let mut playback = started(rows, &format!(",--delay,300ms,--fill-mode,{fill_mode}"));
            for (ms, expected) in [
                (0, delayed),
                (299, delayed),
                (300, from),
                (500, middle),
                (700, between),
                (1199, between),
                (1200, from),
                (1400, middle),
                (1600, ended),
                (9000, ended),
            ] {
                assert_eq!(
                    sample_at(&mut playback, ms),
                    expected,
                    "{fill_mode}, {ms} ms: {rows}"
                );
            }
        }
    }
}

#[test]
fn a_negative_delay_starts_on_the_way() {
    for (rows, values) in LAPS {
        let [from, middle, to] = values.map(|[first, second]| shown(first, second));
        for (fill_mode, resting) in [
            ("none", None),
            ("forwards", to),
            ("backwards", None),
            ("both", to),
        ] {
            for (delay, expected) in [
                ("-200ms", [(0, middle), (200, resting), (700, from)]),
                ("-500ms", [(0, resting), (400, from), (600, middle)]),
                ("-5s", [(0, resting), (400, resting), (600, resting)]),
            ] {
                let mut playback =
                    started(rows, &format!(",--delay,{delay},--fill-mode,{fill_mode}"));
                for (ms, expected) in expected {
                    assert_eq!(
                        sample_at(&mut playback, ms),
                        expected,
                        "{fill_mode}, {delay}, {ms} ms: {rows}"
                    );
                }
            }
        }
    }
}

/// 0%→50% で当て具合が、50%→100% で値が変わり、間は無作為の動き。
const RANDOM_WAITS: [&str; 2] = [
    "target,translate\ntime,400ms\niteration-count,infinite\niteration-delay,100-900ms\n\
     frame,50%,10 20\nframe,100%,50 60",
    "target,clipping\ntime,400ms\niteration-count,infinite\niteration-delay,100-900ms\n\
     frame,50%,10 20% 30 40%\nframe,100%,50 60% 70 80%",
];

#[test]
fn sparse_ticks_show_the_same_values_as_ticking_every_frame() {
    const FRAME: i64 = 16;
    for rows in RANDOM_WAITS {
        let mut every = started(rows, "");
        let dense: Vec<_> = (0..2000)
            .map(|frame| (sample_at(&mut every, frame * FRAME), every.next_change()))
            .collect();
        assert!(dense.iter().any(|(sample, _)| sample.is_some()), "{rows}");
        for step in [7, 61, 500] {
            let mut sparse = started(rows, "");
            for frame in (0..2000).step_by(step) {
                assert_eq!(
                    (
                        sample_at(&mut sparse, frame as i64 * FRAME),
                        sparse.next_change()
                    ),
                    dense[frame],
                    "every {step} frames, frame {frame}: {rows}"
                );
            }
        }
    }
}

#[test]
fn random_waits_line_up_on_both_tracks_at_every_frame() {
    for rows in RANDOM_WAITS {
        let mut playback = started(rows, "");
        let mut wakes = Vec::new();
        for frame in 0..2000 {
            playback.tick(at(frame * 16));
            let weights: Vec<_> = playback
                .tracks
                .iter()
                .map(|track| match track.value(VARIABLE) {
                    Some(EvaluatedValue::Keyframe(KeyframeSample::Applied { weight, .. })) => {
                        Some(*weight)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(weights.len(), 2, "{rows}");
            assert_eq!(weights[0], weights[1], "frame {frame}: {rows}");
            let next = playback.next_change();
            assert_eq!(next, playback.tracks[0].next_change(), "frame {frame}");
            assert_eq!(next, playback.tracks[1].next_change(), "frame {frame}");
            if let NextChange::At(wake) = next
                && wakes.last() != Some(&wake)
            {
                wakes.push(wake);
            }
        }
        // 1 回の 400 ms を引くと、選ばれた間の長さになる。
        let waits: Vec<_> = wakes
            .windows(2)
            .map(|pair| pair[1] - pair[0] - TimeDelta::from_millis_saturating(400))
            .collect();
        assert!(waits.len() > 20, "{rows}: {waits:?}");
        assert!(waits.iter().any(|wait| *wait != waits[0]), "{waits:?}");
        let ms = TimeDelta::from_millis_saturating;
        assert!(
            waits.iter().all(|wait| (ms(100)..=ms(900)).contains(wait)),
            "{waits:?}"
        );
    }
}

#[test]
fn the_next_change_is_the_earlier_of_the_two_tracks() {
    use NextChange::{At, EveryFrame};
    for (name, value, first, second) in [
        ("translate", "0 100", At(at(1000)), At(at(250))),
        ("translate", "100 0", At(at(250)), At(at(1000))),
        ("clipping", "0 100% 0 0", At(at(1000)), At(at(250))),
        ("clipping", "0 0 100 0", At(at(250)), At(at(1000))),
    ] {
        let rows = |shape| {
            let zero = if name == "translate" {
                "0 0"
            } else {
                "0 0 0 0"
            };
            format!("target,{name}\ntime,1s\nframe,0%,{zero},{shape}\nframe,100%,{value}")
        };
        let mut playback = started(&rows("steps(4)"), "");
        let before = sample_at(&mut playback, 100);
        let tracks: Vec<_> = playback.tracks.iter().map(|t| t.next_change()).collect();
        assert_eq!(tracks, [first, second], "{name}, {value}");
        assert_eq!(playback.next_change(), At(at(250)), "{name}, {value}");
        assert_eq!(sample_at(&mut playback, 249), before, "{name}, {value}");
        assert_ne!(sample_at(&mut playback, 250), before, "{name}, {value}");

        let mut playback = started(&rows("linear"), "");
        playback.tick(at(100));
        assert_eq!(playback.next_change(), EveryFrame, "{name}, {value}");
    }
}

#[test]
fn waits_and_held_stretches_sleep_until_they_end() {
    use NextChange::{At, EveryFrame, Never};
    let mut playback = started(
        "target,translate\ntime,1s\ndelay,300ms\niteration-count,2\niteration-delay,500ms\n\
         frame,25%,5 6\nframe,75%,5 6",
        "",
    );
    for (ms, expected) in [
        (0, At(at(300))),
        (400, EveryFrame),
        (600, At(at(1050))),
        (1100, EveryFrame),
        (1400, At(at(1800))),
        (1900, EveryFrame),
        (2800, Never),
    ] {
        playback.tick(at(ms));
        assert_eq!(playback.next_change(), expected, "{ms} ms");
    }
}
