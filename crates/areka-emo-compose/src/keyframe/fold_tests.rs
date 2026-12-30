//! element とアニメーションの割り当てのテスト（面の表の走査は、同じ順でここが行う）。

use super::*;

use std::collections::HashSet;

use areka_parsers::shell::{DefRef, Shell, ShellText, parse_all};

use super::super::applied::{CopiedBraces, CopiedFrom, KeyframeSource};
use super::super::values::{Length, LengthUnit};
use crate::fold::expand_targets;
use crate::world::EmoWorld;

const OWN: SetId = SetId(0);
const LENDER: SetId = SetId(1);

fn key(number: u32, nth: u32) -> ElementKey {
    ElementKey { number, nth }
}

fn brace(heading: &str, rows: &[&str]) -> String {
    format!("{heading}\n{{\n{}\n}}\n", rows.join("\n"))
}

/// 相手のブレスを後ろに足し、読む順は相手を先にしたシェルと、その元の位置の表。
fn weave(own: &Shell, lender: &Shell) -> (Shell, CopiedBraces) {
    let mut woven = own.clone();
    let (surfaces, appends) = (own.surfaces.len(), own.appends.len());
    woven.surfaces.extend(lender.surfaces.iter().cloned());
    woven.appends.extend(lender.appends.iter().cloned());
    let copy = |start: usize, count: usize| {
        let from = |at| CopiedFrom { shell: LENDER, at };
        (0..count).map(|at| (start + at, from(at))).collect()
    };
    let copied = CopiedBraces {
        surfaces: copy(surfaces, lender.surfaces.len()),
        appends: copy(appends, lender.appends.len()),
    };
    let lent = lender.definitions.iter().map(|def| match *def {
        DefRef::Surface(at) => DefRef::Surface(surfaces + at),
        DefRef::Append(at) => DefRef::Append(appends + at),
        other => other,
    });
    woven.definitions = lent.chain(own.definitions.iter().copied()).collect();
    (woven, copied)
}

struct Assigned {
    surfaces: BTreeMap<u32, SurfaceKeyframes>,
    merged: BTreeMap<(SetId, usize, MergedKind), MergedIssue>,
}

impl Assigned {
    /// サーフェスの element の（鍵, 固有名）。
    fn names(&self, id: u32) -> Vec<(ElementKey, Option<&str>)> {
        let elements = self.surfaces[&id].elements.iter();
        elements.map(|(&k, e)| (k, e.name.as_deref())).collect()
    }

    fn element(&self, id: u32, number: u32, nth: u32) -> &TargetKeyframes {
        &self.surfaces[&id].elements[&key(number, nth)].target
    }

    fn named(&self, id: u32, name: &str) -> Vec<NamedTarget> {
        self.surfaces[&id].named(name).collect()
    }

    /// 固有名を採られた行の（書いたシェル, 行の番号, 名前, サーフェス）。
    fn taken(&self) -> Vec<(SetId, usize, String, Vec<u32>)> {
        let merged = self.merged.iter();
        merged
            .map(|(&(shell, line, kind), issue)| {
                assert_eq!((kind, issue.row.line), (MergedKind::NameTaken, line));
                let surfaces = issue.surfaces.iter().copied().collect();
                (shell, line, issue.names.join("|"), surfaces)
            })
            .collect()
    }
}

fn assign_lent(own: &str, lender: &str) -> Assigned {
    let [own, lender]: [ShellText; 2] = [parse_all(own), parse_all(lender)];
    let (shell, copied) = weave(&own.shell, &lender.shell);
    let sources = [&own, &lender].map(|text| KeyframeSource {
        text: &text.keyframes,
        shell: &text.shell,
    });
    let reading = KeyframeReading::new(&sources, copied);
    let mut fold = KeyframeFold::new(&reading);
    let mut animations: HashMap<u32, HashSet<u32>> = HashMap::new();
    for def in &shell.definitions {
        let (block, targets, elements, written) = match *def {
            DefRef::Surface(at) => {
                let brace = &shell.surfaces[at];
                let block = BlockRef::Surface(at);
                (block, &brace.targets, &brace.elements, &brace.animations)
            }
            DefRef::Append(at) => {
                let brace = &shell.appends[at];
                let block = BlockRef::Append(at);
                (block, &brace.targets, &brace.elements, &brace.animations)
            }
            _ => continue,
        };
        fold.begin(block, elements);
        for id in expand_targets(targets) {
            if matches!(block, BlockRef::Append(_)) && !animations.contains_key(&id) {
                continue;
            }
            let known = animations.entry(id).or_default();
            fold.apply(id, |animation| !known.contains(&animation));
            known.extend(written.iter().map(|animation| animation.id));
        }
    }
    let KeyframeFold {
        surfaces, merged, ..
    } = fold;
    let surfaces = surfaces.into_iter();
    Assigned {
        surfaces: surfaces.map(|(id, state)| (id, state.keyframes)).collect(),
        merged,
    }
}

fn assign(text: &str) -> Assigned {
    assign_lent(text, "")
}

/// 当てる定義の名前。
fn applied(target: &TargetKeyframes) -> Vec<&str> {
    let defs = target.applied.iter();
    defs.map(|applied| &*applied.def().name).collect()
}

fn origin(px: f64) -> Option<[Length; 2]> {
    let unit = LengthUnit::Px;
    Some([Length { value: px, unit }, Length { value: px, unit }])
}

#[test]
fn the_row_read_first_takes_the_name_and_the_loser_keeps_the_rest() {
    let first = "element2,overlay,a.png,0,0,--name,腕,--keyframe,hop";
    let later = "element1,overlay,b.png,0,0,--name,腕,--keyframe,swing,--transform-origin,3px,3px";
    let one = brace("surface0", &[first, later]);
    let split = brace("surface0", &[first]) + &brace("surface0", &[later]);
    let appended = brace("surface0", &[first]) + &brace("surface.append0", &[later]);
    for (text, line) in [(one, 4), (split, 7), (appended, 7)] {
        let found = assign(&text);
        assert_eq!(
            found.names(0),
            [(key(1, 0), None), (key(2, 0), Some("腕"))],
            "{text}"
        );
        assert_eq!(found.taken(), [(OWN, line, "腕".into(), vec![0])]);
        assert_eq!(found.named(0, "腕"), [NamedTarget::Element(key(2, 0))]);
        assert_eq!(applied(found.element(0, 2, 0)), ["hop"]);
        assert_eq!(applied(found.element(0, 1, 0)), ["swing"]);
        assert_eq!(found.element(0, 1, 0).transform_origin, origin(3.0));
    }
}

#[test]
fn a_key_is_the_position_the_row_has_in_the_folded_surface() {
    // 変形の中心の値が、絵の名前の数と同じ。
    let row = |number: u32, at: u32| {
        format!("element{number},overlay,{at}.png,0,0,--transform-origin,{at}px,{at}px")
    };
    let [r1, r2, r3, r4, r5, r6, r7, r8] = [
        (3, 1),
        (1, 2),
        (3, 3),
        (1, 4),
        (3, 5),
        (1, 6),
        (0, 7),
        (3, 8),
    ]
    .map(|(n, at)| row(n, at));
    let plain = "element3,overlay,plain.png,0,0";
    let undrawn = "element1,blend-add-glow,undrawn.png,0,0,--name,影";
    let text = brace("surface0,0", &[&r1, plain, &r2, undrawn, &r3])
        + &brace("surface.append9", &[&r8])
        + &brace("surface0,1", &[plain])
        + &brace("surface.append0-1", &[&r4, &r5, undrawn, &r6])
        + &brace("surface1", &[&r7, plain, &r8]);
    let found = assign(&text);
    let world = EmoWorld::build(&parse_all(&text).shell);
    for (id, rows) in [(0, 9), (1, 5)] {
        let mut counts: HashMap<u32, u32> = HashMap::new();
        let mut expected = BTreeMap::new();
        for element in &world.surface(id).unwrap().elements {
            let count = counts.entry(element.layer).or_default();
            if let Ok(at) = element
                .path
                .as_str()
                .trim_end_matches(".png")
                .parse::<u32>()
            {
                expected.insert(key(element.layer, *count), at);
            }
            *count += 1;
        }
        assert_eq!(expected.len(), rows);
        let elements = found.surfaces[&id].elements.iter();
        let read: BTreeMap<_, _> = elements
            .map(|(&key, element)| {
                let [x, _] = element.target.transform_origin.unwrap();
                (key, x.value as u32)
            })
            .collect();
        assert_eq!(read, expected, "サーフェス {id}");
    }
    assert!(!found.surfaces.contains_key(&9));
}

#[test]
fn a_row_is_in_the_table_when_it_has_a_name_an_origin_or_a_reference() {
    let found = assign(&brace(
        "surface0",
        &[
            "element0,overlay,a.png,0,0",
            "element1,overlay,a.png,0,0,--name,腕",
            "element2,overlay,a.png,0,0,--transform-origin,2px,2px",
            "element3,overlay,a.png,0,0,--keyframe,hop",
            "element4,overlay,a.png,0,0,--keyframe,無",
        ],
    ));
    assert_eq!(
        found.names(0),
        [
            (key(1, 0), Some("腕")),
            (key(2, 0), None),
            (key(3, 0), None)
        ]
    );
    assert_eq!(*found.element(0, 1, 0), TargetKeyframes::default());
    assert_eq!(found.element(0, 2, 0).transform_origin, origin(2.0));
    assert!(found.merged.is_empty());
}

#[test]
fn names_clash_only_within_a_surface_and_only_when_spelled_the_same() {
    let named =
        |number: u32, name: &str| format!("element{number},overlay,a.png,0,0,--name,{name}");
    let found = assign(
        &(brace("surface0", &[&named(0, "arm"), &named(1, "Arm")])
            + &brace("surface1", &[&named(0, "arm")])),
    );
    assert_eq!(
        found.names(0),
        [(key(0, 0), Some("arm")), (key(1, 0), Some("Arm"))]
    );
    assert_eq!(found.names(1), [(key(0, 0), Some("arm"))]);
    assert_eq!(found.named(0, "Arm"), [NamedTarget::Element(key(1, 0))]);
    assert_eq!(found.named(0, "ARM"), []);
    assert!(found.merged.is_empty());
}

#[test]
fn a_number_listed_twice_does_not_clash_with_itself() {
    let both = "element1,overlay,a.png,0,0,--name,腕,--keyframe,hop";
    let name_only = "element2,overlay,a.png,0,0,--name,足";
    let found = assign(&brace("surface0,0", &[both, name_only]));
    assert_eq!(
        found.names(0),
        [
            (key(1, 0), Some("腕")),
            (key(1, 1), None),
            (key(2, 0), Some("足")),
        ]
    );
    assert_eq!(applied(found.element(0, 1, 1)), ["hop"]);
    assert!(found.merged.is_empty());
}

#[test]
fn a_row_that_loses_in_many_surfaces_is_found_once_with_all_of_them() {
    let row = "element0,overlay,a.png,0,0,--name,腕";
    let found = assign(
        &(brace("surface0-99", &[row])
            + &brace(
                "surface98,5-99,98",
                &[row, "element1,overlay,a.png,0,0,--name,足"],
            )),
    );
    assert_eq!(found.taken(), [(OWN, 7, "腕".into(), (5..=99).collect())]);
}

#[test]
fn an_animation_number_that_already_exists_drops_the_later_name_and_references() {
    const PATTERN: &str = "animation10.pattern0,overlay,1,0,0,0";
    let named = |name: &str, def: &str| {
        let rows = [
            PATTERN.to_string(),
            format!("animation10.name,{name}"),
            format!("animation10.keyframe,{def}"),
        ];
        rows.join("\n")
    };
    let animation = |found: &Assigned, id: u32| {
        let animation = found.surfaces[&id].animations.get(&10)?;
        let applied = applied(&animation.target).join("|");
        Some((animation.name.as_deref().map(str::to_string), applied))
    };
    let is = |name: &str, def: &str| Some((Some(name.to_string()), def.to_string()));
    let found = assign(
        &(brace("surface0,0", &[&named("前", "hop")])
            + &brace("surface1", &[PATTERN])
            + &brace(
                "surface2",
                &["animation10.name,無", "animation10.keyframe,hop"],
            )
            + &brace("surface.append0-3", &[&named("後", "swing")])),
    );
    assert_eq!(animation(&found, 0), is("前", "hop"));
    assert_eq!(found.named(0, "後"), []);
    assert_eq!(animation(&found, 1), None);
    assert_eq!(animation(&found, 2), is("後", "swing"));
    assert!(found.merged.is_empty());
}

#[test]
fn a_name_leads_to_the_element_or_else_to_every_animation_by_number() {
    let animation = |number: u32, name: &str| {
        format!("animation{number}.pattern0,overlay,1,0,0,0\nanimation{number}.name,{name}")
    };
    let found = assign(
        &(brace(
            "surface0",
            &[
                &animation(30, "帽子"),
                &animation(4, "帽子"),
                &animation(7, "腕"),
            ],
        ) + &brace(
            "surface.append0",
            &[
                &animation(12, "帽子"),
                "element5,overlay,a.png,0,0,--name,腕",
            ],
        )),
    );
    assert_eq!(
        found.named(0, "帽子"),
        [4, 12, 30].map(NamedTarget::Animation)
    );
    assert_eq!(found.named(0, "腕"), [NamedTarget::Element(key(5, 0))]);
    let kept = &found.surfaces[&0].animations[&7];
    assert_eq!(kept.name.as_deref(), Some("腕"));
}

#[test]
fn a_reference_the_holder_cannot_take_is_passed_through() {
    let found = assign(
        &("keyframe.絵\n{\ntarget,image\ntime,1s\nframe,0%,1\n}\n".to_string()
            + &brace(
                "surface0",
                &[
                    "animation1.pattern0,overlay,1,0,0,0",
                    "animation1.keyframe,絵,hop",
                ],
            )),
    );
    let animation = &found.surfaces[&0].animations[&1];
    assert_eq!(applied(&animation.target), ["絵", "hop"]);
    assert!(found.merged.is_empty());
}

#[test]
fn a_lender_takes_the_name_before_the_own_row_even_on_the_same_line_number() {
    let lent = "element5,overlay,a.png,0,0,--name,腕,--keyframe,hop";
    let own = "element1,overlay,b.png,0,0,--name,腕,--keyframe,swing";
    let next = "element5,overlay,b.png,0,0,--transform-origin,1px,1px";
    let found = assign_lent(
        &brace("surface0", &[own, next]),
        &(brace("surface0", &[lent]) + &brace("surface.append0", &[lent])),
    );
    assert_eq!(
        found.names(0),
        [
            (key(1, 0), None),
            (key(5, 0), Some("腕")),
            (key(5, 1), None),
            (key(5, 2), None),
        ]
    );
    assert_eq!(applied(found.element(0, 1, 0)), ["swing"]);
    assert_eq!(found.element(0, 5, 2).transform_origin, origin(1.0));
    assert_eq!(
        found.taken(),
        [
            (OWN, 3, "腕".into(), vec![0]),
            (LENDER, 7, "腕".into(), vec![0]),
        ]
    );
}
