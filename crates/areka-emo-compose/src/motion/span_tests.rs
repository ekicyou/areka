//! 動きの値の範囲を、数と、実際に動かした値で確かめるテスト。

use dola::TimeDelta;

use super::*;
use crate::keyframe::ElementKey;
use crate::motion::test_support::Scene;

#[path = "span_enclose_tests.rs"]
mod enclose;

/// 100×80 の画像を `--clipping,10,20,50,60` で切った element。
const ELEMENT: Basis = Basis {
    em: 20.0,
    size: (40.0, 40.0),
    source: (100.0, 80.0),
    shown: [10.0, 20.0, 50.0, 60.0],
};

const PLAIN: [Basis; 2] = [ELEMENT; 2];

/// 答えが割合 25% で -0.5、75% で 1.5 まで行き過ぎる形。
const OVERSHOOT: &str = "linear(0, -0.5 25%, 1.5 75%, 1)";

/// サーフェス 0 の element が、`motions` の定義を順に当てる。
fn scene(motions: &[&str]) -> Scene {
    scene_of(&[motions.iter().map(ToString::to_string).collect()])
}

/// サーフェス 0 の element が 1 つずつ、`elements` の定義の並びを順に当てる。
fn scene_of(elements: &[Vec<String>]) -> Scene {
    let (mut braces, mut surface) = (String::new(), String::new());
    for (number, motions) in elements.iter().enumerate() {
        surface += &format!("element{number},overlay,a.png,0,0,--keyframe");
        for (nth, rows) in motions.iter().enumerate() {
            braces += &format!("keyframe.動き{number}の{nth}\n{{\n{rows}\n}}\n");
            surface += &format!(",動き{number}の{nth}");
        }
        surface += "\n";
    }
    let text = format!("{braces}surface0\n{{\n{surface}}}\n");
    let scene = Scene::new(&text, &[("a.png", (40, 40))]);
    assert_eq!(scene.issues, [], "{text}");
    scene
}

fn applied(scene: &Scene) -> &TargetKeyframes {
    applied_to(scene, 0)
}

fn applied_to(scene: &Scene, number: u32) -> &TargetKeyframes {
    let surface = scene.world.keyframes().surface(0).expect("surface0");
    &surface.elements[&ElementKey { number, nth: 0 }].target
}

fn span_of(motions: &[&str], bases: &[Basis; 2]) -> Span {
    let scene = scene(motions);
    let mut spans = Spans::default();
    let span = spans.get(TargetKind::Element, applied(&scene), bases);
    span.clone()
}

#[track_caller]
fn assert_near<const N: usize>(got: [f64; N], expected: [f64; N]) {
    let near = got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-4);
    assert!(near, "got: {got:?}\nwant: {expected:?}");
}

/// 横の位置の範囲。
#[track_caller]
fn assert_x(motions: &[&str], expected: [f64; 2]) {
    let Span { least, most } = span_of(motions, &PLAIN);
    assert_near([least.translate[0], most.translate[0]], expected);
    let y = [least.translate[1], most.translate[1]];
    assert_eq!(y, [0.0; 2], "縦は動かない");
}

#[test]
fn an_overshooting_easing_widens_the_range_beyond_the_points() {
    let motion = |easing: &str| {
        format!("target,rotate\ntime,1s\neasing,{easing}\nframe,0%,-1deg\nframe,100%,3deg")
    };
    for (easing, expected) in [
        ("ease-in-out", [-1.0, 3.0]),
        (OVERSHOOT, [-3.0, 5.0]),
        ("cubic-bezier(0.5,-1,0.5,2)", [-1.828_427, 3.828_427]),
    ] {
        let Span { least, most } = span_of(&[&motion(easing)], &PLAIN);
        assert_near([least.rotate, most.rotate], expected);
    }
}

#[test]
fn each_part_uses_its_own_easing() {
    let motion = format!(
        "target,rotate\ntime,1s\neasing,linear\n\
         frame,0%,0deg\nframe,50%,100deg,{OVERSHOOT}\nframe,100%,120deg"
    );
    let Span { least, most } = span_of(&[&motion], &PLAIN);
    assert_near([least.rotate, most.rotate], [0.0, 130.0]);
}

#[test]
fn a_part_without_an_endpoint_fades_past_the_unapplied_value() {
    let head = format!("target,translate-x\ntime,1s\neasing,{OVERSHOOT}");
    assert_x(&[&format!("{head}\nframe,100%,20")], [-10.0, 30.0]);
    assert_x(&[&format!("{head}\nframe,0%,20")], [-10.0, 30.0]);
}

#[test]
fn a_motion_keeps_the_unapplied_value_for_the_time_it_waits() {
    let waiting = "target,translate-x\ntime,1s\ndelay,5s\nframe,0%,20\nframe,100%,30";
    assert_x(&[waiting], [0.0, 30.0]);
    let shrunk = "target,scaling-y\ntime,1s\ndelay,5s\nframe,0%,20%\nframe,100%,50%";
    let Span { least, most } = span_of(&[shrunk], &PLAIN);
    assert_near([least.scale[1], most.scale[1]], [0.2, 1.0]);
    assert_eq!([least.scale[0], most.scale[0]], [1.0; 2]);
}

#[test]
fn added_motions_sum_or_multiply_their_ranges() {
    let x = |values: [i32; 2]| {
        let [a, b] = values;
        format!("target,translate-x\ntime,1s\neasing,linear\nframe,0%,{a}\nframe,100%,{b}")
    };
    assert_x(&[&x([-4, 10]), &x([2, 3])], [-4.0, 13.0]);

    let scaling = |to: &str| {
        format!("target,scaling-x\ntime,1s\neasing,linear\nframe,0%,100%\nframe,100%,{to}")
    };
    let Span { least, most } = span_of(&[&scaling("-200%"), &scaling("300%")], &PLAIN);
    assert_near([least.scale[0], most.scale[0]], [-6.0, 3.0]);
}

#[test]
fn a_replacing_motion_joins_the_range_before_it() {
    let head = "target,translate-x\ntime,1s\neasing,linear";
    let add = format!("{head}\nframe,0%,0\nframe,100%,10");
    let replace = format!("{head}\ncomposition,replace\nframe,0%,-5\nframe,100%,4");
    let after = format!("{head}\nframe,0%,3\nframe,100%,3");
    assert_x(&[&add, &replace], [-5.0, 10.0]);
    assert_x(&[&add, &replace, &after], [-5.0, 13.0]);

    let past = format!(
        "target,translate-x\ntime,1s\neasing,{OVERSHOOT}\ncomposition,replace\nframe,100%,20"
    );
    assert_x(&[&add, &past], [-10.0, 30.0]);
}

#[test]
fn a_ratio_is_converted_with_both_the_smallest_and_the_largest_size() {
    let small = Basis {
        size: (40.0, 100.0),
        ..ELEMENT
    };
    let large = Basis {
        size: (200.0, 300.0),
        ..ELEMENT
    };
    let motion = "target,translate\ntime,1s\neasing,linear\nframe,0%,50% -1em\nframe,100%,10 -10%";
    let Span { least, most } = span_of(&[motion], &[small, large]);
    assert_near(least.translate, [0.0, -30.0]);
    assert_near(most.translate, [100.0, 0.0]);
}

#[test]
fn the_range_of_clipping_starts_from_the_static_rectangle() {
    let motion =
        "target,clipping\ntime,1s\neasing,linear\nframe,0%,0 30 40 40\nframe,100%,20 25% 100% 45";
    let Span { least, most } = span_of(&[motion], &PLAIN);
    assert!(least.clipped && most.clipped);
    assert_near(least.clipping, [0.0, 20.0, 40.0, 40.0]);
    assert_near(most.clipping, [20.0, 30.0, 100.0, 60.0]);

    let still = "target,translate-x\ntime,1s\nframe,0%,1";
    assert!(!span_of(&[still], &PLAIN).most.clipped);
}

#[test]
fn a_motion_that_cannot_start_is_not_counted() {
    let turn = "target,rotate\ntime,1s\nframe,50%,30deg";
    let short = "target,translate-x\ntime,50ms\niteration-count,infinite\nframe,50%,30";
    let grow = "target,scaling-x\ntime,1s\nframe,50%,200%";
    let scene = scene(&[turn, short, grow]);
    let mut spans = Spans::default();
    let mut most = |kind| spans.get(kind, applied(&scene), &PLAIN).most.clone();
    let shown = most(TargetKind::ShownSurface);
    assert_eq!((shown.rotate, shown.translate), (0.0, [0.0; 2]));
    assert_near(shown.scale, [2.0, 1.0]);
    let element = most(TargetKind::Element);
    assert_eq!((element.rotate, element.translate), (30.0, [0.0; 2]));
}

#[test]
fn one_reference_shared_by_many_surfaces_is_measured_once() {
    let scene = Scene::new(
        "\
keyframe.呼吸
{
target,scaling-y
time,3s
iteration-count,infinite
frame,50%,102%
}
surface0-99
{
element0,overlay,a.png,0,0
keyframe,呼吸
}
",
        &[("a.png", (40, 40))],
    );
    assert_eq!(scene.issues, []);
    let own = |surface| {
        let surface = scene.world.keyframes().surface(surface).expect("在る");
        &**surface.own.as_ref().expect("サーフェス自身の動き")
    };
    let mut spans = Spans::default();
    let first = spans.get(TargetKind::ShownSurface, own(0), &PLAIN);
    assert_near(first.most.scale, [1.0, 1.02]);

    // 覚えた答えに印を付け、求め直さずにそれが返ることを見る。
    let known = spans.known.values_mut().next().expect("1 件");
    known.most.rotate = 777.0;
    let elsewhere = Basis {
        source: (1.0, 2.0),
        shown: [3.0; 4],
        ..ELEMENT
    };
    for surface in 0..100 {
        let again = spans.get(TargetKind::ShownSurface, own(surface), &[elsewhere; 2]);
        assert_eq!(again.most.rotate, 777.0, "surface{surface}");
    }

    let placed = spans.get(TargetKind::PlacedSurface, own(1), &PLAIN);
    assert_eq!(placed.most.rotate, 0.0, "相手の種類が違う");
    let larger = Basis {
        size: (41.0, 40.0),
        ..ELEMENT
    };
    let sized = spans.get(TargetKind::ShownSurface, own(1), &[ELEMENT, larger]);
    assert_eq!(sized.most.rotate, 0.0, "大きさが違う");
}

#[test]
fn clipping_is_measured_again_for_another_static_rectangle() {
    let scene = scene(&["target,clipping\ntime,1s\nframe,0%,20 30 40 40"]);
    let mut spans = Spans::default();
    let keyframes = applied(&scene);
    let mut left = |basis: Basis| {
        let span = spans.get(TargetKind::Element, keyframes, &[basis; 2]);
        span.least.clipping[0]
    };
    assert_eq!(left(ELEMENT), 10.0);
    let wider = Basis {
        shown: [-5.0, 0.0, 100.0, 80.0],
        ..ELEMENT
    };
    assert_eq!(left(wider), -5.0);
}

#[test]
fn one_easing_is_read_once_for_all_motions() {
    let motion = |target| {
        format!("target,{target}\ntime,1s\neasing,ease-in\nframe,0%,0deg\nframe,100%,10deg")
    };
    let scene = scene(&[&motion("rotate"), &motion("skew-x")]);
    let mut spans = Spans::default();
    // 読み直せば 0〜1 になる形に、印を付けておく。
    spans.easings.insert("ease-in".into(), [0.0, 2.0]);
    let span = spans.get(TargetKind::Element, applied(&scene), &PLAIN);
    assert_near([span.most.rotate, span.most.skew[0]], [20.0; 2]);
    assert_eq!(spans.easings.len(), 1);
}

/// 再現できる無作為の数。
struct Dice(u64);

impl Dice {
    /// 0 以上 1 未満。
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn between(&mut self, least: f64, most: f64) -> f64 {
        least + (most - least) * self.unit()
    }

    fn pick<'t>(&mut self, words: &[&'t str]) -> &'t str {
        words[(self.unit() * words.len() as f64) as usize]
    }

    fn length(&mut self) -> String {
        let (most, unit) = [(40.0, "px"), (2.0, "em"), (80.0, "%")][(self.unit() * 3.0) as usize];
        format!("{:.3}{unit}", self.between(-most, most))
    }

    fn motion(&mut self) -> String {
        const EASINGS: [&str; 7] = [
            "linear",
            "ease-in-out",
            "steps(3, jump-start)",
            "steps(4, jump-both)",
            "cubic-bezier(0.3,-1.8,0.6,2.4)",
            "cubic-bezier(0.1,3,0.9,-2)",
            OVERSHOOT,
        ];
        let target = self.pick(&[
            "translate",
            "translate-x",
            "translate-y",
            "scaling",
            "scaling-x",
            "scaling-y",
            "rotate",
            "skew",
            "skew-y",
            "clipping",
        ]);
        let mut rows = format!("target,{target}\ntime,1s");
        if target != "clipping" {
            rows += self.pick(&["", "\ncomposition,add", "\ncomposition,replace"]);
        }
        rows += self.pick(&["", "\ndelay,300ms", "\ndelay,-200ms"]);
        rows += self.pick(&["", "\nfill-mode,both", "\niteration-count,2"]);
        let offsets = [&[0, 100][..], &[40], &[0, 30, 60, 100], &[0, 50], &[100]]
            [(self.unit() * 5.0) as usize];
        for offset in offsets {
            let value = match target {
                "translate" => format!("{} {}", self.length(), self.length()),
                "translate-x" | "translate-y" => self.length(),
                "scaling" | "scaling-x" | "scaling-y" => {
                    format!("{:.2}%", self.between(0.0, 250.0))
                }
                "clipping" => {
                    let mut edge = || format!("{:.2}%", self.between(0.0, 100.0));
                    format!("{} {} {} 30px", edge(), edge(), edge())
                }
                _ => format!("{:.2}deg", self.between(-60.0, 60.0)),
            };
            let value = match self.unit() {
                dice if dice < 0.1 => "default".to_string(),
                _ => value,
            };
            rows += &format!("\nframe,{offset}%,{value}");
            if *offset < 100 {
                rows += &format!(",{}", self.pick(&EASINGS));
            }
        }
        rows
    }
}

/// 時刻を動きごとに勝手に選び、当て具合も途中で弱めて、本物の再生と重ね方の答えを確かめる。
#[test]
fn random_motions_never_leave_the_range() {
    const START: TimePoint = TimePoint::from_ticks(50_000_000);
    let small = Basis {
        size: (40.0, 60.0),
        source: (40.0, 60.0),
        shown: [0.0, 0.0, 40.0, 60.0],
        ..ELEMENT
    };
    let large = Basis {
        size: (300.0, 90.0),
        source: (300.0, 90.0),
        shown: [0.0, 0.0, 300.0, 90.0],
        ..ELEMENT
    };
    let mut dice = Dice(0x5EED_CAFE_F00D_1234);
    let mut moved = 0;
    let elements: Vec<Vec<_>> = (0..150)
        .map(|_| {
            let count = 1 + (dice.unit() * 4.0) as usize;
            (0..count).map(|_| dice.motion()).collect()
        })
        .collect();
    let scene = scene_of(&elements);
    let mut spans = Spans::default();
    for (number, motions) in (0..).zip(&elements) {
        let keyframes = applied_to(&scene, number);
        let mut span = spans
            .get(TargetKind::Animation, keyframes, &[small, large])
            .clone();
        for _ in 0..40 {
            let at = dice.unit();
            let between = |(a, b): (f64, f64)| a + (b - a) * at;
            let size = (between((40.0, 300.0)), between((60.0, 90.0)));
            let basis = Basis {
                size,
                source: size,
                shown: [0.0, 0.0, size.0, size.1],
                ..ELEMENT
            };
            let mut layers = Layers::new(&basis);
            for applied in &keyframes.applied {
                let mut playback = Playback::start(applied, 7, START).expect("始められる");
                let after = dice.between(0.0, 2_500.0) as i64;
                playback.tick(START + TimeDelta::from_millis_saturating(after));
                let Some(mut value) = playback.sample() else {
                    continue;
                };
                if dice.unit() < 0.3 {
                    value.weight *= dice.unit();
                }
                let def = applied.def();
                layers.put(&def.target, def.composition, &value, &basis);
                moved += 1;
            }
            if !span.most.clipped {
                layers.clipping = span.least.clipping;
            }
            let ranges = span.least.values().zip(span.most.values());
            for (value, (least, most)) in layers.values().zip(ranges) {
                let slack = 1e-4 * (1.0 + *most - *least);
                assert!(
                    (*least - slack..=*most + slack).contains(value),
                    "{number}: {value} が {least}〜{most} の外: {motions:#?}"
                );
            }
        }
    }
    assert!(moved > 5_000, "値を当てた回数が少ない: {moved}");
}
