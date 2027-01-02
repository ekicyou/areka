//! 道筋から引く参照・見分け・変形の中心のテスト。

use super::PlaceStep::{Animation, Element, Part};
use super::*;
use crate::motion::test_support::Scene;
use crate::pattern::PatternState;
use crate::plan_test_support::frame;

const PICTURES: &[(&str, (u32, u32))] = &[("body.png", (40, 20)), ("arm.png", (4, 6))];

fn named(name: &str) -> PlaceStep {
    PlaceStep::Named(name.into())
}

fn key(number: u32, nth: u32) -> ElementKey {
    ElementKey { number, nth }
}

fn element(number: u32) -> PlaceStep {
    Element(key(number, 0))
}

type Row = (u32, Slot, TargetKind, Vec<PlaceStep>, String);

/// 計画が描く対象のうち、参照の在る物の全部。最後の欄は当てた定義の名前。
fn applied(scene: &Scene, surface: u32, binds: &[u32], pattern: &PatternState) -> Vec<Row> {
    let plan = scene.plan(surface, binds, pattern);
    let row = |path| {
        let found = applied_at(scene.world.keyframes(), &path)?;
        let defs = found.keyframes.applied.iter();
        let names: Vec<_> = defs.map(|one| &*one.def().name).collect();
        let Place(place) = found.place;
        Some((
            found.surface,
            found.slot,
            found.kind,
            place,
            names.join(","),
        ))
    };
    plan.pictures().filter_map(row).collect()
}

fn still(scene: &Scene, surface: u32) -> Vec<Row> {
    applied(scene, surface, &[], &PatternState::default())
}

fn places(rows: Vec<Row>) -> Vec<Vec<PlaceStep>> {
    rows.into_iter().map(|(.., place, _)| place).collect()
}

#[test]
fn every_picture_finds_the_keyframes_of_the_surface_it_is_written_in() {
    let scene = Scene::new(
        "\
surface0
{
keyframe,hop
element0,overlay,body.png,0,0
element1,overlay,arm.png,0,0,--name,腕,--keyframe,swing
element1,overlay,arm.png,5,0,--keyframe,swing,hop
element1,overlay,arm.png,9,0,--keyframe,hop
element2,overlay,200,0,0,--keyframe,hop
animation10.interval,bind
animation10.pattern0,overlay,200,0,0,0
animation10.name,飾り
animation10.keyframe,hop
animation11.interval,bind
animation11.pattern0,overlay,200,0,0,0
animation11.keyframe,swing
}
surface200
{
keyframe,swing
element0,overlay,arm.png,0,0,--keyframe,hop
element1,overlay,arm.png,0,0,--name,髪,--keyframe,swing
}
",
        PICTURES,
    );
    assert_eq!(scene.issues, []);

    let own = |place, name: &str| {
        let kind = TargetKind::PlacedSurface;
        (200, Slot::Own, kind, place, name.to_string())
    };
    let one = |surface, number, nth, place, name: &str| {
        let slot = Slot::Element(key(number, nth));
        (surface, slot, TargetKind::Element, place, name.to_string())
    };
    let group = |id, place, name: &str| {
        let slot = Slot::Animation(id);
        (0, slot, TargetKind::Animation, place, name.to_string())
    };
    let shown = (0, Slot::Own, TargetKind::ShownSurface, vec![], "hop".into());
    assert_eq!(
        applied(&scene, 0, &[10, 11], &PatternState::default()),
        [
            shown,
            one(0, 1, 0, vec![named("腕")], "swing"),
            one(0, 1, 1, vec![Element(key(1, 1))], "swing,hop"),
            one(0, 1, 2, vec![Element(key(1, 2))], "hop"),
            one(0, 2, 0, vec![element(2)], "hop"),
            group(10, vec![named("飾り")], "hop"),
            group(11, vec![Animation(11)], "swing"),
            own(vec![element(2), Part], "swing"),
            one(200, 0, 0, vec![element(2), Part, element(0)], "hop"),
            one(200, 1, 0, vec![named("髪")], "swing"),
            own(vec![named("飾り"), Part], "swing"),
            one(200, 0, 0, vec![named("飾り"), Part, element(0)], "hop"),
            one(200, 1, 0, vec![named("髪")], "swing"),
            own(vec![Animation(11), Part], "swing"),
            one(200, 0, 0, vec![Animation(11), Part, element(0)], "hop"),
            one(200, 1, 0, vec![named("髪")], "swing"),
        ]
    );

    let kind = TargetKind::ShownSurface;
    assert_eq!(
        still(&scene, 200),
        [
            (200, Slot::Own, kind, vec![], "swing".into()),
            one(200, 0, 0, vec![element(0)], "hop"),
            one(200, 1, 0, vec![named("髪")], "swing"),
        ]
    );
}

#[test]
fn pictures_without_a_reference_find_nothing() {
    let scene = Scene::new(
        "\
surface0
{
element0,overlay,body.png,0,0,--name,体
element1,overlay,arm.png,0,0,--transform-origin,1,2
element2,overlay,200,0,0
}
surface200
{
element0,overlay,arm.png,0,0
}
",
        PICTURES,
    );
    assert_eq!(scene.issues, []);
    assert_eq!(still(&scene, 0), []);
    assert_eq!(still(&scene, 200), []);
}

#[test]
fn frames_that_place_different_surfaces_keep_the_place() {
    let scene = Scene::new(
        "\
surface0
{
element0,overlay,body.png,0,0
animation3.interval,random,2
animation3.pattern0,overlay,200,0,0,0
animation3.pattern1,overlay,201,0,0,0
}
surface200
{
element0,overlay,arm.png,0,0,--keyframe,swing
}
surface201
{
keyframe,hop
element0,overlay,body.png,0,0,--keyframe,swing
}
",
        PICTURES,
    );
    let at = |part| {
        let mut pattern = PatternState::default();
        pattern.set(3, frame(part, 0, 0));
        applied(&scene, 0, &[], &pattern)
    };
    let picture = |surface| {
        let place = vec![Animation(3), Part, element(0)];
        let slot = Slot::Element(key(0, 0));
        (surface, slot, TargetKind::Element, place, "swing".into())
    };
    let part = (
        201,
        Slot::Own,
        TargetKind::PlacedSurface,
        vec![Animation(3), Part],
        "hop".into(),
    );
    assert_eq!(at(200), [picture(200)]);
    assert_eq!(at(201), [part, picture(201)]);
}

#[test]
fn named_picture_in_a_part_is_the_same_wherever_the_part_is_placed() {
    let scene = Scene::new(
        "\
surface0
{
element2,overlay,200,0,0
}
surface1
{
element3,overlay,200,0,0
}
surface2
{
element4,overlay,200,0,0,--name,頭
}
surface200
{
element0,overlay,arm.png,0,0,--name,髪,--keyframe,swing
element1,overlay,arm.png,0,0,--keyframe,swing
}
",
        PICTURES,
    );
    let hair = || vec![named("髪")];
    let ear = |head| vec![head, Part, element(1)];
    assert_eq!(places(still(&scene, 0)), [hair(), ear(element(2))]);
    assert_eq!(places(still(&scene, 1)), [hair(), ear(element(3))]);
    assert_eq!(places(still(&scene, 2)), [hair(), ear(named("頭"))]);
}

#[test]
fn element_and_animation_of_one_name_share_the_place() {
    let scene = Scene::new(
        "\
surface0
{
element0,overlay,arm.png,0,0,--name,帽子,--keyframe,swing
}
surface1
{
element0,overlay,body.png,0,0
animation10.interval,bind
animation10.pattern0,overlay,0,0,0,0
animation10.name,帽子
animation10.keyframe,swing
}
",
        PICTURES,
    );
    let hat = || vec![named("帽子")];
    assert_eq!(places(still(&scene, 0)), [hat()]);
    let worn = applied(&scene, 1, &[10], &PatternState::default());
    assert_eq!(places(worn), [hat(), hat()]);
}

#[test]
fn default_center_is_the_middle_for_pictures_and_the_feet_for_surfaces() {
    let center = |kind| center_of(kind, None, (31, 20));
    assert_eq!(center(TargetKind::Element), (15.5, 10.0));
    assert_eq!(center(TargetKind::Animation), (15.5, 10.0));
    assert_eq!(center(TargetKind::PlacedSurface), (15.5, 20.0));
    assert_eq!(center(TargetKind::ShownSurface), (15.5, 20.0));
}

#[test]
fn written_center_is_read_in_pixels_or_in_parts_of_the_size() {
    for (written, expected) in [
        ("12,-4", (12.0, -4.0)),
        ("3px,1.5px", (3.0, 1.5)),
        ("25%,75%", (10.0, 15.0)),
        ("12,50%", (12.0, 10.0)),
    ] {
        let scene = Scene::new(
            &format!(
                "surface0\n{{\nkeyframe,hop,--transform-origin,{written}\n\
                 element0,overlay,body.png,0,0,--transform-origin,{written},--keyframe,hop\n}}\n"
            ),
            PICTURES,
        );
        assert_eq!(scene.issues, []);
        let plan = scene.plan(0, &[], &PatternState::default());
        let facts = plan.picture_facts(&scene.atlas);
        let centers = facts.iter().map(|facts| {
            let found = applied_at(scene.world.keyframes(), &facts.path).expect("参照が在る");
            let origin = found.keyframes.transform_origin.as_ref();
            center_of(found.kind, origin, facts.size)
        });
        assert_eq!(centers.collect::<Vec<_>>(), [expected; 2], "{written}");
    }
}
