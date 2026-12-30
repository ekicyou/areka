//! `doc/keyframe-grammar.md` の例と 7 章の間違いを、字句から割り当てまで通すテスト。

use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::shell::{ElementOptionFault, ShellIssue, ShellText, parse_all};

use super::*;
use crate::plan_test_support::image_map;
use crate::world::EmoWorld;

/// element の行に読まれない欄が無いことを見てから、本番の入口で組む。
fn build(text: &str) -> (Arc<ShellKeyframes>, Vec<KeyframeIssue>) {
    let text = parse_all(text);
    assert_eq!(element_option_issues(&text), [] as [&ShellIssue; 0]);
    build_parsed(&text)
}

fn element_option_issues(text: &ShellText) -> Vec<&ShellIssue> {
    let issues = text.issues.iter();
    issues
        .filter(|issue| matches!(issue, ShellIssue::ElementOption { .. }))
        .collect()
}

fn build_parsed(text: &ShellText) -> (Arc<ShellKeyframes>, Vec<KeyframeIssue>) {
    let source = KeyframeSource {
        text: &text.keyframes,
        shell: &text.shell,
    };
    let reading = KeyframeReading::new(&[source], CopiedBraces::default());
    let (world, issues) = EmoWorld::build_with_keyframes(
        &text.shell,
        &image_map(&[]),
        Arc::default(),
        Default::default(),
        reading,
        false,
    );
    (world.keyframes().clone(), issues)
}

/// 記録が 0 件であることを見てから、割り当てを返す。
fn read_clean(text: &str) -> Arc<ShellKeyframes> {
    let (keyframes, issues) = build(text);
    assert_eq!(issues, [], "{text}");
    keyframes
}

fn brace(heading: &str, rows: &str) -> String {
    format!("{heading}\n{{\n{rows}\n}}\n")
}

/// 中身はどれでもよい定義を足す。
fn defines(names: &[&str]) -> String {
    let rows = "target,alpha\ntime,1s\nframe,0%,0";
    let braces = names.iter();
    braces
        .map(|name| brace(&format!("keyframe.{name}"), rows))
        .collect()
}

fn own(keyframes: &ShellKeyframes) -> &TargetKeyframes {
    let surface = keyframes.surface(0).expect("surface0");
    surface.own.as_ref().expect("サーフェス自身の参照")
}

fn names(target: &TargetKeyframes) -> Vec<&str> {
    let applied = target.applied.iter();
    applied.map(|one| &*one.def().name).collect()
}

/// サーフェス自身に当てた `at` 番目の定義。
fn def(keyframes: &ShellKeyframes, at: usize) -> &KeyframeDef {
    own(keyframes).applied[at].def()
}

fn offsets(def: &KeyframeDef) -> Vec<f64> {
    def.points.iter().map(|point| point.offset).collect()
}

fn px(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Px,
    }
}

fn percent(value: f64) -> Length {
    Length {
        value: value / 100.0,
        unit: LengthUnit::Ratio,
    }
}

const HOP1: &str = "\
keyframe.hop1
{
target,translate-y
composition,add
time,600ms
rate,100%
delay,0
iteration-count,infinite
iteration-delay,2s-6s
fill-mode,none
easing,ease-out
frame,0%,0
frame,50%,-10,ease-in
frame,100%,0
}
";

const BLINK: &str = "\
keyframe.まばたき
{
target,image
option,shared
time,150ms
iteration-count,infinite
iteration-delay,2s-6s
frame,0%,目閉じ.png
frame,100%,default
}
";

const POP: &str = "\
keyframe.pop
{
keyframe,hop1,hop2
}
";

const BUILTINS: &str = "\
keyframe.hop
{
target,translate-y
time,300ms
frame,0%,0,ease-out
frame,50%,-0.3em,ease-in
frame,100%,0
}

keyframe.swing
{
target,rotate
time,300ms
easing,ease-in-out
frame,0%,0deg
frame,12.5%,13deg
frame,37.5%,-9deg
frame,62.5%,6deg
frame,87.5%,-2deg
frame,100%,0deg
}
";

/// 3 章の「変形の中心」の例。台本の行は除く。
const ORIGIN_ELEMENT: &str =
    "element2,overlay,腕.png,50,180,--transform-origin,32,14,--keyframe,振る";
const ORIGIN_ANIMATION: &str = "animation10.keyframe,ゆれ,--transform-origin,12,40";
const ORIGIN_OWN: &str = "keyframe,呼吸,--transform-origin,50%,50%";

const ELEMENT_LINE: &str = "element2,overlay,腕.png,50,180,--name,腕,--transform-origin,32,14,--keyframe,振る,ゆれ,--delay,200ms,--keyframe,呼吸";

const SURFACE: &str = "\
surface0
{
name,素顔
keyframe,呼吸,--delay,200ms
element0,overlay,体.png,0,0
}
";

const ANIMATION_LINES: &str = "\
animation10.name,帽子
animation10.keyframe,ゆれ,--delay,200ms,--transform-origin,12,40";

const PATTERN: &str = "animation10.pattern0,overlay,1,0,0,0";

const ARM: ElementKey = ElementKey { number: 2, nth: 0 };

#[test]
fn the_definition_example_arrives_whole() {
    let read = read_clean(&(HOP1.to_string() + &brace("surface0", "keyframe,hop1")));
    let hop = def(&read, 0);
    assert_eq!(hop.target, KeyframeTarget::Translate(Axes::Y));
    assert_eq!(hop.composition, Composition::Add);
    assert_eq!(Ok(hop.time), read_time("600ms"));
    assert_eq!(Ok(hop.rate), read_rate("100%"));
    assert_eq!(Ok(hop.delay), read_delay("0"));
    assert_eq!(Ok(hop.iteration_count), read_iteration_count("infinite"));
    assert_eq!(Ok(hop.iteration_delay), read_iteration_delay("2s-6s"));
    assert_eq!(Ok(hop.fill_mode), read_fill_mode("none"));
    let points = hop.points.iter();
    let points: Vec<_> = points
        .map(|point| (point.offset, point.value.clone(), point.easing.clone()))
        .collect();
    let at = |offset, value, easing: Option<&str>| {
        let easing = easing.map(|text| read_easing(text).expect("形"));
        (offset, KeyframeValue::Length(px(value)), easing)
    };
    assert_eq!(
        points,
        [
            at(0.0, 0.0, Some("ease-out")),
            at(0.5, -10.0, Some("ease-in")),
            at(1.0, 0.0, None),
        ]
    );
}

#[test]
fn the_pair_example_arrives() {
    let rows = "target,translate\ntime,1s\nframe,50%,10 -20,ease-in";
    let read = read_clean(&(motion(rows) + &brace("surface0", "keyframe,a")));
    let points = def(&read, 0).points.iter();
    let written: Vec<_> = points.filter(|point| point.offset == 0.5).collect();
    let [point] = written[..] else {
        panic!("50% の点は 1 つ: {written:?}");
    };
    let pair = KeyframeValue::LengthPair([px(10.0), px(-20.0)]);
    assert_eq!(point.value, pair);
    assert_eq!(point.easing, read_easing("ease-in").ok());
}

#[test]
fn the_shared_motion_example_arrives() {
    let read = read_clean(&(BLINK.to_string() + &brace("surface0", "keyframe,まばたき")));
    let blink = def(&read, 0);
    assert!(blink.shared);
    assert_eq!(blink.target, KeyframeTarget::Image);
    assert_eq!(Ok(blink.time), read_time("150ms"));
    assert_eq!(Ok(blink.iteration_delay), read_iteration_delay("2s-6s"));
    let values: Vec<_> = blink.points.iter().map(|point| &point.value).collect();
    let closed = KeyframeValue::Image("目閉じ.png".to_string());
    assert_eq!(values, [&closed, &KeyframeValue::Default]);
}

#[test]
fn the_composite_example_applies_its_parts() {
    let text = defines(&["hop1", "hop2"]) + POP + &brace("surface0", "keyframe,pop");
    assert_eq!(names(own(&read_clean(&text))), ["hop1", "hop2"]);
    let text = text.replace("keyframe,hop1", "Keyframe,hop1");
    assert_eq!(names(own(&read_clean(&text))), ["hop1", "hop2"]);
}

#[test]
fn the_builtin_listing_reads_as_the_builtins() {
    let text = BUILTINS.to_string() + &brace("surface0", "keyframe,hop,swing");
    let read = read_clean(&text);
    assert_eq!(names(own(&read)), ["hop", "swing"]);
    let builtin = KeyframeTable::default();
    for (at, name) in ["hop", "swing"].into_iter().enumerate() {
        let written = def(&read, at);
        assert_eq!(written.shell, Some(SetId(0)));
        let as_builtin = KeyframeDef {
            shell: None,
            ..written.clone()
        };
        let body = &builtin.get(name).expect("組み込み").body;
        assert_eq!(*body, KeyframeBody::Motion(Arc::new(as_builtin)), "{name}");
    }
}

#[test]
fn the_transform_origin_example_reaches_each_target() {
    let rows = [ORIGIN_ELEMENT, PATTERN, ORIGIN_ANIMATION, ORIGIN_OWN].join("\n");
    let read = read_clean(&(defines(&["振る", "ゆれ", "呼吸"]) + &brace("surface0", &rows)));
    let surface = read.surface(0).expect("surface0");
    let arm = &surface.elements[&ARM].target;
    assert_eq!(names(arm), ["振る"]);
    assert_eq!(arm.transform_origin, Some([px(32.0), px(14.0)]));
    let animation = &surface.animations[&10].target;
    assert_eq!(names(animation), ["ゆれ"]);
    assert_eq!(animation.transform_origin, Some([px(12.0), px(40.0)]));
    assert_eq!(names(own(&read)), ["呼吸"]);
    let half = percent(50.0);
    assert_eq!(own(&read).transform_origin, Some([half, half]));
}

#[test]
fn the_element_line_example_arrives() {
    let text = defines(&["振る", "ゆれ", "呼吸"]) + &brace("surface0", ELEMENT_LINE);
    let read = read_clean(&text);
    let arm = &read.surface(0).expect("surface0").elements[&ARM];
    assert_eq!(arm.name.as_deref(), Some("腕"));
    assert_eq!(arm.target.transform_origin, Some([px(32.0), px(14.0)]));
    assert_eq!(names(&arm.target), ["振る", "ゆれ", "呼吸"]);
    let applied = arm.target.applied.iter();
    let delays: Vec<_> = applied.map(|one| one.options().delay).collect();
    let late = read_delay("200ms").ok();
    assert_eq!(delays, [late, late, None]);
}

#[test]
fn the_surface_example_arrives() {
    let read = read_clean(&(defines(&["呼吸"]) + SURFACE));
    assert_eq!(names(own(&read)), ["呼吸"]);
    let delay = own(&read).applied[0].options().delay;
    assert_eq!(delay, read_delay("200ms").ok());
}

#[test]
fn the_animation_lines_example_arrives() {
    let rows = [PATTERN, ANIMATION_LINES].join("\n");
    let read = read_clean(&(defines(&["ゆれ"]) + &brace("surface0", &rows)));
    let hat = &read.surface(0).expect("surface0").animations[&10];
    assert_eq!(hat.name.as_deref(), Some("帽子"));
    assert_eq!(names(&hat.target), ["ゆれ"]);
    assert_eq!(hat.target.transform_origin, Some([px(12.0), px(40.0)]));
    let delay = hat.target.applied[0].options().delay;
    assert_eq!(delay, read_delay("200ms").ok());
}

/// 7 章の表の間違い 1 つ。
struct Mistake {
    /// `keyframe.` のブレスと、要れば隣の定義。
    definitions: String,
    /// `surface0` の行。
    reference: &'static str,
    /// 記録が指すはずの行。
    row: &'static str,
    fault: KeyframeFault,
    /// 隣の読める所が使われていること。
    neighbour: fn(&ShellKeyframes),
}

fn motion(rows: &str) -> String {
    brace("keyframe.a", rows)
}

#[test]
fn each_mistake_is_one_record_on_its_row_and_the_rest_is_used() {
    use KeyframeFault as F;
    let unusable = F::Unusable;
    let names_of = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    let ends_only: fn(&ShellKeyframes) = |read| assert_eq!(offsets(def(read, 0)), [0.0, 1.0]);
    let ease_at_the_point: fn(&ShellKeyframes) = |read| {
        let point = &def(read, 0).points[1];
        assert_eq!(point.offset, 0.5);
        assert_eq!(point.value, KeyframeValue::Ratio(0.5));
        assert_eq!(point.easing, read_easing("ease").ok());
    };
    let only_ok: fn(&ShellKeyframes) = |read| assert_eq!(names(own(read)), ["ok"]);
    let only_delay: fn(&ShellKeyframes) = |read| {
        let expected = PlayOptions {
            delay: read_delay("1s").ok(),
            ..PlayOptions::default()
        };
        assert_eq!(*own(read).applied[0].options(), expected);
    };
    let cases = [
        Mistake {
            definitions: motion("target,alpha\ntime,-1s\nframe,0%,0"),
            reference: "keyframe,a",
            row: "time,-1s",
            fault: F::UnreadableLine {
                fallback: Some("0"),
            },
            neighbour: |read| {
                assert_eq!(Ok(def(read, 0).time), read_time("0"));
                assert_eq!(offsets(def(read, 0)), [0.0, 1.0]);
            },
        },
        Mistake {
            definitions: defines(&["a"]),
            reference: "keyframe,a,--time,-1s,--delay,1s",
            row: "keyframe,a,--time,-1s,--delay,1s",
            fault: F::OptionUnreadable(vec!["--time".to_string()]),
            neighbour: only_delay,
        },
        Mistake {
            definitions: motion("target,alpha\ntime,1s,2s\nframe,0%,0"),
            reference: "keyframe,a",
            row: "time,1s,2s",
            fault: F::ExtraFields,
            neighbour: |read| assert_eq!(Ok(def(read, 0).time), read_time("1s")),
        },
        Mistake {
            definitions: defines(&["a"]),
            reference: "keyframe,a,--delay,1s,2s",
            row: "keyframe,a,--delay,1s,2s",
            fault: F::ExtraFields,
            neighbour: only_delay,
        },
        Mistake {
            definitions: defines(&["ok", "also"]),
            reference: "keyframe,ok,,also",
            row: "keyframe,ok,,also",
            fault: F::EmptyNameField,
            neighbour: |read| assert_eq!(names(own(read)), ["ok", "also"]),
        },
        Mistake {
            definitions: motion("target,alpha\ntime,2s\ntime,1s\nframe,0%,0"),
            reference: "keyframe,a",
            row: "time,2s",
            fault: F::RepeatedLine,
            neighbour: |read| assert_eq!(Ok(def(read, 0).time), read_time("1s")),
        },
        Mistake {
            definitions: defines(&["a"]),
            reference: "keyframe,a,--delay,2s,--delay,1s",
            row: "keyframe,a,--delay,2s,--delay,1s",
            fault: F::RepeatedOption(vec!["--delay".to_string()]),
            neighbour: only_delay,
        },
        Mistake {
            definitions: brace("keyframe", "target,alpha\ntime,1s\nframe,0%,0") + &defines(&["ok"]),
            reference: "keyframe,ok",
            row: "keyframe",
            fault: F::HeadingWithoutName,
            neighbour: only_ok,
        },
        Mistake {
            definitions: brace("keyframe.--a", "target,alpha\ntime,1s\nframe,0%,0")
                + &defines(&["ok"]),
            reference: "keyframe,ok",
            row: "keyframe.--a",
            fault: F::NameStartsWithDashes,
            neighbour: only_ok,
        },
        Mistake {
            definitions: brace("Keyframe.a", "target,alpha\ntime,1s\nframe,0%,0")
                + &defines(&["ok"]),
            reference: "keyframe,ok",
            row: "Keyframe.a",
            fault: F::HeadingNotLowercase,
            neighbour: only_ok,
        },
        Mistake {
            definitions: defines(&["ok"]),
            reference: "keyframe,ok\nKeyframe,ok",
            row: "Keyframe,ok",
            fault: F::RowNotLowercase,
            neighbour: only_ok,
        },
        Mistake {
            definitions: motion("target,alpha\ntime,1s") + &defines(&["ok"]),
            reference: "keyframe,ok",
            row: "keyframe.a",
            fault: unusable(UnusableReason::NoPoints),
            neighbour: only_ok,
        },
        Mistake {
            definitions: motion("target,alpha\ntime,1s\nframe,0%,0\nframe,50%,x\nframe,100%,1"),
            reference: "keyframe,a",
            row: "frame,50%,x",
            fault: F::PointUnreadable,
            neighbour: ends_only,
        },
        Mistake {
            definitions: motion("target,alpha\ntime,1s\nframe,0%,0\n50%,0.5\nframe,100%,1"),
            reference: "keyframe,a",
            row: "50%,0.5",
            fault: F::PointWithoutHead,
            neighbour: ends_only,
        },
        Mistake {
            definitions: motion("target,alpha\ntime,1s\nframe,0%,0\nframe,50%,0.5,bounce"),
            reference: "keyframe,a",
            row: "frame,50%,0.5,bounce",
            fault: F::PointEasingUnreadable,
            neighbour: ease_at_the_point,
        },
        Mistake {
            definitions: motion("target,alpha\ntime,1s\neasing,bounce\nframe,50%,0.5"),
            reference: "keyframe,a",
            row: "easing,bounce",
            fault: F::UnreadableLine {
                fallback: Some("ease"),
            },
            neighbour: ease_at_the_point,
        },
        Mistake {
            definitions: motion("target,alpha\ntime,1s\ncolor,red\nframe,0%,0"),
            reference: "keyframe,a",
            row: "color,red",
            fault: F::UnknownLine,
            neighbour: |read| {
                assert_eq!(Ok(def(read, 0).time), read_time("1s"));
                assert_eq!(offsets(def(read, 0)), [0.0, 1.0]);
            },
        },
        Mistake {
            definitions: defines(&["a"]),
            reference: "keyframe,a,--speed,2,--delay,1s",
            row: "keyframe,a,--speed,2,--delay,1s",
            fault: F::UnknownOption(vec!["--speed".to_string()]),
            neighbour: |read| {
                let delay = own(read).applied[0].options().delay;
                assert_eq!(delay, read_delay("1s").ok());
            },
        },
        Mistake {
            definitions: motion("time,1s\nframe,0%,0") + &defines(&["ok"]),
            reference: "keyframe,ok",
            row: "keyframe.a",
            fault: unusable(UnusableReason::NoTarget),
            neighbour: only_ok,
        },
        Mistake {
            definitions: motion("target,size\ntime,1s\nframe,0%,0") + &defines(&["ok"]),
            reference: "keyframe,ok",
            row: "keyframe.a",
            fault: unusable(UnusableReason::UnknownTarget),
            neighbour: only_ok,
        },
        Mistake {
            definitions: motion("target,alpha\noption,shared\ntime,1s\nframe,0%,0"),
            reference: "keyframe,a",
            row: "option,shared",
            fault: F::SharedNotInfinite,
            neighbour: |read| assert!(!def(read, 0).shared),
        },
        Mistake {
            definitions: motion(
                "target,alpha\noption,shared\ntime,1s\niteration-count,infinite\nframe,0%,0",
            ) + &defines(&["ok"]),
            reference: "keyframe,a,ok,--delay,1s",
            row: "keyframe,a,ok,--delay,1s",
            fault: F::SharedPlayOptions(names_of(&["a"])),
            neighbour: |read| {
                let applied = own(read).applied.iter();
                let delays: Vec<_> = applied.map(|one| one.options().delay).collect();
                assert_eq!(delays, [None, read_delay("1s").ok()]);
            },
        },
        Mistake {
            definitions: defines(&["a"]),
            reference: "keyframe,a,--easing,linear,--delay,1s",
            row: "keyframe,a,--easing,linear,--delay,1s",
            fault: F::OptionNotOverridable(vec!["--easing".to_string()]),
            neighbour: |read| {
                let delay = own(read).applied[0].options().delay;
                assert_eq!(delay, read_delay("1s").ok());
            },
        },
        Mistake {
            definitions: motion("target,alpha\ntime,1s\nframe,50%,0")
                + &brace("keyframe.a", "target,rotate\ntime,2s\nframe,0%,90deg"),
            reference: "keyframe,a",
            row: "keyframe.a",
            fault: F::Replaced,
            neighbour: |read| {
                assert_eq!(def(read, 0).target, KeyframeTarget::Rotate);
                assert_eq!(offsets(def(read, 0)), [0.0, 1.0]);
            },
        },
        Mistake {
            definitions: defines(&["ok", "also"]),
            reference: "keyframe,ok,none,also",
            row: "keyframe,ok,none,also",
            fault: F::MissingName(names_of(&["none"])),
            neighbour: |read| assert_eq!(names(own(read)), ["ok", "also"]),
        },
    ];
    for case in cases {
        let text = case.definitions + &brace("surface0", case.reference);
        let (keyframes, issues) = build(&text);
        let line = text.lines().position(|line| line == case.row);
        let found: Vec<_> = issues
            .iter()
            .map(|issue| (issue.row.line, &*issue.row.text, issue.fault.clone()))
            .collect();
        let expected = (line.expect("行が在る") + 1, case.row, case.fault);
        assert_eq!(found, [expected], "{text}");
        (case.neighbour)(&keyframes);
    }
}

#[test]
fn an_unusable_composite_and_its_reference_are_recorded() {
    let text = brace("keyframe.a", "keyframe,none")
        + &defines(&["ok"])
        + &brace("surface0", "keyframe,a,ok");
    let (keyframes, issues) = build(&text);
    let faults: Vec<_> = issues.into_iter().map(|issue| issue.fault).collect();
    let expected = [
        KeyframeFault::Unusable(UnusableReason::NoUsableNames),
        KeyframeFault::MissingName(vec!["none".to_string()]),
        KeyframeFault::UnusableName(vec!["a".to_string()]),
    ];
    assert_eq!(faults, expected);
    assert_eq!(names(own(&keyframes)), ["ok"]);
}

/// element の行の知らないオプションは、シェルの読み手が記録する。
#[test]
fn an_unknown_option_on_an_element_line_is_recorded_by_the_parser() {
    let row = "element2,overlay,腕.png,50,180,--speed,2,--name,腕,--keyframe,振る";
    let text = parse_all(&(defines(&["振る"]) + &brace("surface0", row)));
    let unknown = ShellIssue::ElementOption {
        heading: "surface0".to_string(),
        element: 2,
        text: "--speed,2".to_string(),
        fault: ElementOptionFault::NotDrawn,
    };
    assert_eq!(element_option_issues(&text), [&unknown]);
    let (keyframes, issues) = build_parsed(&text);
    assert_eq!(issues, []);
    let arm = &keyframes.surface(0).expect("surface0").elements[&ARM];
    assert_eq!(arm.name.as_deref(), Some("腕"));
    assert_eq!(names(&arm.target), ["振る"]);
}
