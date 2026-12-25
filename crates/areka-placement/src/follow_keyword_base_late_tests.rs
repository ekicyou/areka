//! 後から届く大きさの控えがある窓での、キーワード基本位置の出し直しの決定論テスト。

use super::*;
use crate::layout_basis::{note_late_extent, note_settled_dpi};
use crate::script_balloon::{ScriptAlign, ScriptBalloonPlacement};

const ADJUST: PointPx = PointPx { x: 3, y: -5 };
const LATE_BALLOON: SizePx = SizePx { w: 600, h: 336 };
const DPI_96: DPI = DPI {
    dpi_x: 96,
    dpi_y: 96,
};

fn note(world: &mut World, window: Entity, size: SizePx) {
    note_late_extent(world, window, Some(SizeI::new(size.w, size.h)));
}

/// 位置を拡大率 96 で解いてあり、素材の印が `late` の席。
fn seat(mode: BalloonXMode, late: bool) -> (World, Entity, Entity) {
    let (mut world, c, b) = world_with(placement_measured_at(Some((mode, ADJUST)), false));
    world.entity_mut(c).insert(DPI_96);
    let offset = offset_of(&world, c);
    world
        .get_mut::<BalloonFollow>(c)
        .expect("追従")
        .reestablish(offset, DPI_96, DisplayZoom::FULL);
    world.get_mut::<BalloonKeywordBase>(c).expect("素材").late = late;
    (world, c, b)
}

fn put_script_value(world: &mut World, char_window: Entity) {
    world
        .entity_mut(char_window)
        .insert(ScriptBalloonPlacement {
            scope: 0,
            offset: None,
            align: Some(ScriptAlign::Center),
        });
}

#[test]
fn the_balloon_size_to_come_is_read_only_with_a_script_value_or_the_mark() {
    for mode in [BalloonXMode::CenterTop, BalloonXMode::CenterBottom] {
        for (late, script, size) in [
            (false, false, balloon()),
            (true, false, LATE_BALLOON),
            (false, true, LATE_BALLOON),
            (true, true, LATE_BALLOON),
        ] {
            let (mut world, c, b) = seat(mode, late);
            if script {
                put_script_value(&mut world, c);
            }
            note(&mut world, b, LATE_BALLOON);

            assert!(resize_window_to(
                &mut world,
                c,
                displayed_char(),
                PlacementRoute::ReportedSizeReconcile
            ));

            assert_eq!(
                offset_of(&world, c),
                expected_offset(mode, displayed_char(), size, ADJUST),
                "{mode:?} late={late} script={script}"
            );
        }
    }
}

#[test]
fn a_character_landing_at_the_solved_size_keeps_the_offset_and_the_material() {
    for route in [
        PlacementRoute::ReportedSizeReconcile,
        PlacementRoute::Resnap,
    ] {
        for (late, kept) in [(true, true), (false, false)] {
            let (mut world, c, _) = seat(BalloonXMode::CenterTop, late);
            let before = offset_of(&world, c);
            note(&mut world, c, displayed_char());

            assert!(resize_window_to(&mut world, c, displayed_char(), route));

            let case = format!("{route:?} late={late}");
            assert_eq!(offset_of(&world, c) == before, kept, "{case}");
            assert_eq!(world.get::<BalloonKeywordBase>(c).is_some(), kept, "{case}");
        }
    }
}

#[test]
fn a_character_landing_at_another_size_is_solved_again() {
    let (mut world, c, _) = seat(BalloonXMode::CenterTop, true);
    note(&mut world, c, SizePx { w: 500, h: 700 });

    resize_window_to(
        &mut world,
        c,
        displayed_char(),
        PlacementRoute::ReportedSizeReconcile,
    );

    assert_eq!(
        offset_of(&world, c),
        expected_offset(BalloonXMode::CenterTop, displayed_char(), balloon(), ADJUST)
    );
    assert!(world.get::<BalloonKeywordBase>(c).is_none());
}

/// 窓の `DPI` だけが先に変わった間は、次の拡大率の相が比を掛けられるよう、反映ずみの拡大率を基準にする。
#[test]
fn the_new_base_carries_the_settled_scale_while_the_window_dpi_is_ahead() {
    let (mut world, c, _) = seat(BalloonXMode::CenterTop, false);
    note_settled_dpi(&mut world, c);
    world.entity_mut(c).insert(DPI::from_dpi(144, 144));

    resize_window_to(
        &mut world,
        c,
        displayed_char(),
        PlacementRoute::ReportedSizeReconcile,
    );

    let base = world.get::<BalloonFollow>(c).expect("追従").base();
    assert_eq!(base.dpi, Some(DPI_96));
}
