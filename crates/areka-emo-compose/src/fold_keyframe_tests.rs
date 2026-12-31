//! 面の表の畳み込みの中で、キーフレームの行をサーフェスへ割り当てることのテスト。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::shell::{Shell, parse_all};

use crate::bind::BindSet;
use crate::draw_plan::PlanItem;
use crate::keyframe::{
    CopiedBraces, ElementKey, KeyframeFault, KeyframeIssue, KeyframeReading, KeyframeSource,
    LengthUnit, ShellKeyframes, SurfaceKeyframes, TargetKeyframes,
};
use crate::log_capture::capture_logs;
use crate::origin::OriginKind;
use crate::pattern::PatternState;
use crate::plan_test_support::{bake_atlas, image_map, plan_of};
use crate::world::EmoWorld;

const PATTERN: &str = "animation10.pattern0,overlay,1,0,0,0";

fn brace(heading: &str, rows: &[&str]) -> String {
    format!("{heading}\n{{\n{}\n}}\n", rows.join("\n"))
}

/// 本番の入口で組む。面 7 はファイル名だけで置かれた絵を持つ。
fn build_recording(text: &str, emit_records: bool) -> (EmoWorld, Vec<KeyframeIssue>, Shell) {
    let text = parse_all(text);
    let source = KeyframeSource {
        text: &text.keyframes,
        shell: &text.shell,
    };
    let reading = KeyframeReading::new(&[source], CopiedBraces::default());
    let images = image_map(&[(7, "s7.png")]);
    let (world, issues) = EmoWorld::build_with_keyframes(
        &text.shell,
        &images,
        Arc::default(),
        Default::default(),
        reading,
        emit_records,
    );
    (world, issues, text.shell)
}

fn build(text: &str) -> (EmoWorld, Vec<KeyframeIssue>) {
    let (world, issues, _) = build_recording(text, true);
    (world, issues)
}

fn keyframes(world: &EmoWorld, id: u32) -> &SurfaceKeyframes {
    let found = world.keyframes().surface(id);
    found.unwrap_or_else(|| panic!("サーフェス {id} に割り当てが無い"))
}

fn applied(target: &TargetKeyframes) -> Vec<&str> {
    let defs = target.applied.iter();
    defs.map(|applied| &*applied.def().name).collect()
}

fn own(world: &EmoWorld, id: u32) -> Vec<&str> {
    applied(keyframes(world, id).own.as_ref().expect("own"))
}

/// サーフェスの animation10 の（名前, 当てる定義）。
fn animation(world: &EmoWorld, id: u32) -> Option<(Option<&str>, Vec<&str>)> {
    let found = world.keyframes().surface(id)?.animations.get(&10)?;
    Some((found.name.as_deref(), applied(&found.target)))
}

#[test]
fn element_keys_match_the_rows_the_drawing_side_counts() {
    const PLAIN: i64 = 500;
    let row = |number: u32, at: i64| {
        format!("element{number},overlay,a.png,{at},0,--transform-origin,{at}px,0px")
    };
    let plain = |number: u32| format!("element{number},overlay,a.png,{PLAIN},0");
    let undrawn = "element1,blend-add-glow,a.png,600,0,--name,影";
    let text = brace("surface0", &[&plain(3), &plain(1)])
        + &brace("surface.append9", &[&row(3, 99)])
        + &brace(
            "surface0,0",
            &[&row(3, 1), &plain(3), &row(1, 2), undrawn, &row(3, 3)],
        )
        + &brace("surface0,1", &[&plain(3), &plain(1)])
        + &brace(
            "surface.append0-1",
            &[&row(1, 4), &row(3, 5), undrawn, &row(1, 6)],
        )
        + &brace("surface.append0,7", &[&plain(1)])
        + &brace("surface0-1", &[&row(0, 7), &plain(3), &row(3, 8)])
        + &brace("surface.append7", &[&row(1, 9), &row(3, 10)]);
    let (mut world, issues) = build(&text);
    assert!(issues.is_empty(), "{issues:?}");
    let atlas = bake_atlas(Path::new("shell/master"), &["a.png", "s7.png"]);
    world.bind_atlas(&atlas, SetId(0));

    for (id, rows) in [(0, 11), (1, 5), (7, 2)] {
        let (binds, pattern) = (BindSet::default(), PatternState::default());
        let plan = plan_of(&world, &atlas, id, &binds, &pattern).expect("計画を組める");
        let mut drawn = BTreeMap::new();
        for (item, origin) in plan.items.iter().zip(&plan.item_origins) {
            let PlanItem::Image { transform, .. } = item else {
                panic!("絵の項だけのはず: {item:?}");
            };
            let at = transform.offset().0;
            if let OriginKind::Element { number, nth } = plan.origins[origin.0 as usize].kind
                && (1..PLAIN).contains(&at)
            {
                drawn.insert(ElementKey { number, nth }, at);
            }
        }
        assert_eq!(drawn.len(), rows, "サーフェス {id}");
        let elements = keyframes(&world, id).elements.iter();
        let read: BTreeMap<_, _> = elements
            .map(|(&key, element)| {
                let [x, _] = element.target.transform_origin.expect("変形の中心");
                assert_eq!(x.unit, LengthUnit::Px);
                (key, x.value as i64)
            })
            .collect();
        assert_eq!(read, drawn, "サーフェス {id}");
    }
    assert_eq!(world.keyframes().surface(9), None);
}

#[test]
fn a_number_without_patterns_does_not_take_the_place_of_a_later_animation() {
    let real = |name: &str, def: &str| {
        let keyframe = format!("animation10.keyframe,{def}");
        [PATTERN, &format!("animation10.name,{name}"), &keyframe].join("\n")
    };
    let only_rows = ["animation10.name,無", "animation10.keyframe,hop"];
    let text = brace("surface0", &only_rows)
        + &brace("surface0-3", &[&real("帽子", "swing")])
        + &brace("surface.append0", &[&real("後", "hop")])
        + &brace("surface1", &[&real("後", "hop")])
        + &brace("surface4", &["element0,overlay,a.png,0,0"])
        + &brace("surface.append4", &only_rows)
        + &brace("surface.append4", &[&real("追記", "hop")])
        + &brace("surface5", &[PATTERN])
        + &brace("surface5", &[&real("後", "hop")]);
    let (world, issues) = build(&text);
    for id in 0..=3 {
        assert_eq!(
            animation(&world, id),
            Some((Some("帽子"), vec!["swing"])),
            "サーフェス {id}"
        );
    }
    assert_eq!(animation(&world, 4), Some((Some("追記"), vec!["hop"])));
    assert_eq!(animation(&world, 5), None);
    for id in 0..=5 {
        let master = world.surface(id).unwrap();
        assert_eq!(master.animations.len(), 1, "サーフェス {id}");
        assert_eq!(master.animations[0].patterns.len(), 1, "サーフェス {id}");
    }
    let found: Vec<_> = issues
        .iter()
        .map(|issue| (issue.row.line, issue.fault.clone()))
        .collect();
    assert_eq!(
        found,
        [
            (4, KeyframeFault::NoPattern),
            (31, KeyframeFault::NoPattern)
        ]
    );
}

#[test]
fn an_animation_the_surface_already_holds_keeps_the_later_rows_out() {
    // interval だけの番号も面の表には載り、後の定義は pattern ごと捨てられる。
    let text = brace("surface0", &["animation10.interval,never"])
        + &brace(
            "surface0",
            &[PATTERN, "animation10.name,後", "animation10.keyframe,hop"],
        );
    let (world, issues) = build(&text);
    let kept = &world.surface(0).unwrap().animations;
    assert_eq!((kept.len(), kept[0].patterns.len()), (1, 0));
    assert_eq!(world.keyframes().surface(0), None);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn own_rows_line_up_across_later_braces_and_appends_with_a_target() {
    let define = |name: &str| {
        brace(
            &format!("keyframe.{name}"),
            &["target,alpha", "time,1s", "frame,0%,0"],
        )
    };
    let text = define("A")
        + &define("B")
        + &brace("surface.append0,9", &["keyframe,B"])
        + &brace("surface0", &["keyframe,hop,A"])
        + &brace("surface0,1", &["keyframe,swing"])
        + &brace("surface.append0,7,9", &["keyframe,B"]);
    let (world, issues) = build(&text);
    assert_eq!(own(&world, 0), ["hop", "A", "swing", "B"]);
    assert_eq!(own(&world, 1), ["swing"]);
    assert_eq!(own(&world, 7), ["B"], "ファイル名だけで在る面にも足す");
    assert_eq!(world.keyframes().surface(9), None);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn a_brace_over_the_row_limit_assigns_nothing() {
    let collisions = (0..1025).map(|at| format!("collision{at},0,0,1,1,R\n"));
    let mut rows: String = collisions.collect();
    rows.push_str("element0,overlay,a.png,0,0,--name,腕\nkeyframe,hop");
    let taker = "element1,overlay,a.png,0,0,--name,腕";
    let text = brace("surface0", &["element0,overlay,a.png,0,0"])
        + &brace("surface0-1023", &[&rows])
        + &brace("surface.append0-1023", &[&rows])
        + &brace("surface0", &[taker, "keyframe,swing"]);
    let (world, issues) = build(&text);
    let ids: Vec<_> = world.keyframes().surfaces().map(|(id, _)| id).collect();
    assert_eq!(ids, [0]);
    assert_eq!(own(&world, 0), ["swing"]);
    let elements = keyframes(&world, 0).elements.iter();
    let names: Vec<_> = elements.map(|(key, e)| (*key, e.name.as_deref())).collect();
    let key = ElementKey { number: 1, nth: 0 };
    assert_eq!(names, [(key, Some("腕"))]);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn quiet_build_returns_the_same_values_and_issues() {
    let row = "element0,overlay,a.png,0,0,--name,腕,--keyframe,hop,無";
    let text = brace("surface0", &[row]) + &brace("surface0", &[row, "keyframe,swing"]);
    let mut built = Vec::new();
    let mut logs = [true, false].map(|emit| {
        capture_logs(|| {
            let (world, issues, _) = build_recording(&text, emit);
            built.push((world.keyframes().clone(), issues));
        })
    });
    assert_eq!(built[0], built[1]);
    assert_eq!(built[0].1.len(), 3, "{:?}", built[0].1);
    assert!(logs[0].contains("element番号の二重定義"), "{}", logs[0]);
    logs[1].retain(|c| !c.is_whitespace());
    assert_eq!(logs[1], "");
}

#[test]
fn keyframe_rows_leave_the_surfaces_and_records_as_they_were() {
    let text = brace("surface0,0", &["element0,overlay,a.png,0,0", PATTERN])
        + &brace(
            "surface.append0,7,9",
            &[
                "element0,overlay,a.png,1,0,--name,腕,--keyframe,hop",
                PATTERN,
                "animation10.keyframe,hop",
                "keyframe,swing",
            ],
        );
    let mut with = None;
    let with_logs = capture_logs(|| with = Some(build_recording(&text, true)));
    let (with, _, shell) = with.unwrap();
    let mut plain = None;
    let plain_logs = capture_logs(|| {
        let images = image_map(&[(7, "s7.png")]);
        plain = Some(EmoWorld::build_with_images(&shell, &images));
    });
    let plain = plain.unwrap();
    assert!(with.keyframes().surface(0).is_some());
    let ids: Vec<_> = with.surface_ids().collect();
    assert_eq!(ids, [0, 7]);
    assert_eq!(ids, plain.surface_ids().collect::<Vec<_>>());
    for id in ids {
        assert_eq!(with.surface(id), plain.surface(id), "サーフェス {id}");
    }
    assert_eq!(with_logs, plain_logs);
}

#[test]
fn worlds_without_assigned_keyframes_share_one_value() {
    let shell = parse_all(&brace("surface0", &["element0,overlay,a.png,0,0"])).shell;
    let images = BTreeMap::new();
    let mut world = EmoWorld::build(&shell);
    let shared = world.keyframes().clone();
    let others = [
        EmoWorld::build_with_images(&shell, &images),
        EmoWorld::build_with_images_quiet(&shell, &images),
    ];
    for other in &others {
        assert!(Arc::ptr_eq(other.keyframes(), &shared));
    }
    assert_eq!(*shared, ShellKeyframes::default());
    assert!(shared.table().get("hop").is_some() && shared.table().get("swing").is_some());
    let (unreferenced, issues) = build(&brace("surface0", &["element0,overlay,a.png,0,0"]));
    assert_eq!(**unreferenced.keyframes(), *shared);
    assert!(issues.is_empty());

    let set = Arc::new(ShellKeyframes::default());
    world.set_keyframes(set.clone());
    assert!(Arc::ptr_eq(world.keyframes(), &set));
}
