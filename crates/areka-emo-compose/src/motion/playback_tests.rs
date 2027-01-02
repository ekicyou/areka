use dola::runtime::{
    EvaluatedValue, FillMode, IterationCount, IterationDelay, KeyframeSample, SampleValue,
};
use dola::{TimeDelta, TimeScale, TimeSpan};

use super::*;
use crate::keyframe::{Axes, ElementKey};
use crate::motion::test_support::Scene;

pub(super) const NOW: TimePoint = TimePoint::from_ticks(50_000_000);

/// 定義 1 つを当てた element の参照。`options` は element の行の続き。
pub(super) fn applied(rows: &str, options: &str) -> AppliedKeyframe {
    let text = format!(
        "keyframe.動き\n{{\n{rows}\n}}\n\
         surface0\n{{\nelement0,overlay,body.png,0,0,--keyframe,動き{options}\n}}\n"
    );
    let scene = Scene::new(&text, &[("body.png", (20, 30))]);
    assert_eq!(scene.issues, [], "{text}");
    let surface = scene.world.keyframes().surface(0).expect("surface0");
    let element = &surface.elements[&ElementKey { number: 0, nth: 0 }];
    element.target.applied[0].clone()
}

fn values(request: &KeyframeRequest) -> Vec<PointValue> {
    request.points.iter().map(|p| p.value.clone()).collect()
}

#[test]
fn every_target_starts_and_shows_its_first_point_unconverted() {
    use KeyframeTarget as T;
    use SampleValue::{Pair, Quad, Scalar};
    for (name, value, target, expected) in [
        (
            "translate",
            "3 -0.5em",
            T::Translate(Axes::Both),
            vec![Quad([3.0, 0.0, 0.0, 0.0]), Quad([0.0, -0.5, 0.0, 0.0])],
        ),
        (
            "translate-x",
            "50%",
            T::Translate(Axes::X),
            vec![Quad([0.0, 0.0, 0.5, 0.0])],
        ),
        (
            "translate-y",
            "2em",
            T::Translate(Axes::Y),
            vec![Quad([0.0, 2.0, 0.0, 0.0])],
        ),
        (
            "scaling",
            "150% -50%",
            T::Scaling(Axes::Both),
            vec![Pair([1.5, -0.5])],
        ),
        ("scaling-x", "150%", T::Scaling(Axes::X), vec![Scalar(1.5)]),
        ("scaling-y", "50%", T::Scaling(Axes::Y), vec![Scalar(0.5)]),
        ("alpha", "25%", T::Alpha, vec![Scalar(0.25)]),
        ("rotate", "-30deg", T::Rotate, vec![Scalar(-30.0)]),
        (
            "skew",
            "10deg 20deg",
            T::Skew(Axes::Both),
            vec![Pair([10.0, 20.0])],
        ),
        ("skew-x", "10deg", T::Skew(Axes::X), vec![Scalar(10.0)]),
        ("skew-y", "20deg", T::Skew(Axes::Y), vec![Scalar(20.0)]),
        (
            "clipping",
            "1 25% 3px 100%",
            T::Clipping,
            vec![Quad([1.0, 0.0, 3.0, 0.0]), Quad([0.0, 0.25, 0.0, 1.0])],
        ),
    ] {
        let rows = format!("target,{name}\ntime,1s\nframe,0%,{value}");
        let applied = applied(&rows, "");
        let mut playback = Playback::start(&applied, 1, NOW).expect(name);
        assert_eq!(playback.target, target);
        assert_eq!(playback.composition, applied.def().composition, "{name}");
        let shown: Vec<_> = playback
            .tracks
            .iter_mut()
            .map(|track| {
                track.tick(NOW);
                track.value(VARIABLE).cloned()
            })
            .collect();
        let expected: Vec<_> = expected
            .into_iter()
            .map(|value| KeyframeSample::Applied { value, weight: 1.0 })
            .map(|sample| Some(EvaluatedValue::Keyframe(sample)))
            .collect();
        assert_eq!(shown, expected, "{name}");
    }
}

#[test]
fn an_image_motion_is_not_yet_usable() {
    let applied = applied("target,image\ntime,1s\nframe,0%,body.png", "");
    assert_eq!(
        Playback::start(&applied, 1, NOW).err(),
        Some(MotionFault::NotYetUsable(KeyframeTarget::Image))
    );
}

#[test]
fn points_keep_their_offsets_shapes_and_defaults_on_both_tracks() {
    let applied = applied(
        "target,translate\ntime,1s\neasing,linear\nframe,25%,1 2,ease-in\nframe,50%,default",
        "",
    );
    let requests = requests(&applied, NOW).unwrap();
    let default = PointValue::Default;
    let q = |px| PointValue::Quad([px, 0.0, 0.0, 0.0]);
    let expected = [q(1.0), q(2.0)];
    assert_eq!(requests.len(), 2);
    for (request, shown) in requests.iter().zip(expected) {
        assert_eq!(
            values(request),
            [default.clone(), shown, default.clone(), default.clone()]
        );
        let shape = |text: &str| Some(EasingFunction::Css(text.parse().unwrap()));
        let points = request.points.iter();
        let shapes: Vec<_> = points.map(|p| (p.offset, p.easing.clone())).collect();
        assert_eq!(
            shapes,
            [
                (0.0, shape("linear")),
                (0.25, shape("ease-in")),
                (0.5, shape("linear")),
                (1.0, None),
            ]
        );
        assert_eq!((&request.range, request.start_time), (&None, NOW));
    }
}

#[test]
fn each_play_option_replaces_only_its_own_value() {
    const ROWS: &str = "\
target,alpha
time,1s
rate,200%
delay,300ms
iteration-count,4
iteration-delay,500ms
fill-mode,forwards
frame,0%,0%";
    let ms = TimeSpan::from_millis;
    let request = |options| requests(&applied(ROWS, options), NOW).unwrap().remove(0);
    let defined = request("");
    assert_eq!(
        defined,
        KeyframeRequest {
            time_scale: TimeScale::new(2.0).unwrap(),
            delay: TimeDelta::from(ms(300)),
            iterations: IterationCount::Finite(4.try_into().unwrap()),
            iteration_delay: IterationDelay::Fixed(ms(500)),
            fill_mode: FillMode::Forwards,
            ..KeyframeRequest::new(VARIABLE, defined.points.clone(), ms(1000), NOW)
        }
    );
    let with = |change: fn(&mut KeyframeRequest)| {
        let mut request = defined.clone();
        change(&mut request);
        request
    };
    for (options, expected) in [
        (
            ",--time,2s",
            with(|r| r.duration = TimeSpan::from_millis(2000)),
        ),
        (
            ",--rate,50%",
            with(|r| r.time_scale = TimeScale::new(0.5).unwrap()),
        ),
        (
            ",--delay,-1s",
            with(|r| r.delay = TimeDelta::from_millis_saturating(-1000)),
        ),
        (
            ",--iteration-count,infinite",
            with(|r| r.iterations = IterationCount::Infinite),
        ),
        (
            ",--iteration-delay,700ms",
            with(|r| r.iteration_delay = IterationDelay::Fixed(TimeSpan::from_millis(700))),
        ),
        (",--fill-mode,none", with(|r| r.fill_mode = FillMode::None)),
    ] {
        assert_eq!(request(options), expected, "{options}");
    }
}

#[test]
fn two_tracks_draw_the_same_random_waits_from_the_given_seed() {
    let ms = |ms| NOW + TimeSpan::from_millis(ms);
    let wakes = |track: &mut DolaRuntime| -> Vec<NextChange> {
        let times = (0..400).map(|step| ms(step * 50));
        times
            .map(|now| {
                track.tick(now);
                track.next_change()
            })
            .collect()
    };
    for (name, value) in [("translate", "1 2"), ("clipping", "1 2 3 4")] {
        let applied = applied(
            &format!(
                "target,{name}\ntime,200ms\niteration-count,infinite\n\
                 iteration-delay,100-900ms\nframe,0%,{value}"
            ),
            "",
        );
        let start = |seed| {
            let mut playback = Playback::start(&applied, seed, NOW).unwrap();
            let [first, second] = playback.tracks.as_mut_slice() else {
                panic!("{name}");
            };
            (wakes(first), wakes(second))
        };
        let (first, second) = start(7);
        assert_eq!(first, second, "{name}");
        assert_ne!(first, start(8).0, "{name}");
    }
}

#[test]
fn an_endless_lap_shorter_than_100_ms_is_refused_with_its_length() {
    let fault = |time, options| {
        let rows = format!("target,scaling\ntime,{time}\niteration-count,infinite\nframe,50%,2");
        Playback::start(&applied(&rows, options), 1, NOW).err()
    };
    let too_short = |ms| {
        Some(MotionFault::TooShortLap {
            lap: TimeSpan::from_millis(ms),
        })
    };
    assert_eq!(fault("100ms", ""), None);
    assert_eq!(fault("99ms", ""), too_short(99));
    assert_eq!(fault("150ms", ",--rate,200%"), too_short(75));
    assert_eq!(fault("99ms", ",--time,1s"), None);
    assert_eq!(fault("99ms", ",--iteration-count,1"), None);
}

#[test]
fn another_refusal_gives_its_reason_in_words() {
    let applied = applied("target,translate\ntime,1s\ndelay,1s\nframe,50%,1", "");
    assert_eq!(
        Playback::start(&applied, 1, TimePoint::MAX).err(),
        Some(MotionFault::Rejected(
            "始まりか 1 回の時間が扱える範囲を越える".into()
        ))
    );
}
