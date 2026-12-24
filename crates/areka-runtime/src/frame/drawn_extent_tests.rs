//! 今の倍率で描く大きさの照会が、どの報告源からも、後で届く大きさと同じ答えで返ることの檻。

use areka_emo_atlas::AtlasTable;
use areka_emo_compose::EmoWorld;
use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::{DisplayZoom, EmoPresenter, TagScale};
use bevy_ecs::world::World;
use wintf::ecs::DPI;

use super::super::display_scaling::{VisibleOrHidden, ZoomSource};
use super::super::display_scaling_test_support::FakeZoomPresenter;
use super::super::test_support::{FakeReports, FrameHarness};
use super::super::timed_look::LookSink;
use super::super::transition_test_support::settle_at;
use super::super::{balloon_target, shell_target};
use super::ScaleReportSource;

fn percent(x: f64, y: f64) -> TagScale {
    TagScale::from_percent(x, y).expect("有限")
}

#[test]
fn fake_presenter_answers_the_size_delivered_later() {
    for (dpi, zoom, tag) in [
        (144, 100, percent(100.0, 100.0)),
        (120, 150, percent(50.0, 200.0)),
        (192, 100, percent(300.0, 100.0)),
    ] {
        for target in [shell_target(0), balloon_target(0)] {
            for visible in [true, false] {
                let at = format!("dpi={dpi} zoom={zoom} {tag:?} {target:?} visible={visible}");
                let mut harness = FrameHarness::new();
                settle_at(&mut harness, &mut FakeReports::default(), 96);
                let mut fake = FakeZoomPresenter::of(&harness);
                fake.target_mut(target).visible = visible;
                let window = fake.target(target).window;
                harness
                    .world
                    .entity_mut(window)
                    .insert(DPI::from_dpi(dpi, dpi));
                fake.set_zoom(target, DisplayZoom::new(zoom).expect("25〜400"));
                fake.set_tag_scale(target, tag);

                let answer = fake.drawn_extent(&harness.world, target);
                let wrapped = VisibleOrHidden(&mut fake).drawn_extent(&harness.world, target);

                assert_eq!(fake.tag_scale_capped(target), None, "{at}: 記録を変えない");
                assert!(fake.hidden_resizes.is_empty(), "{at}");
                let delivered =
                    VisibleOrHidden(&mut fake).refresh_scale_report(&mut harness.world, target);
                assert!(delivered.is_some(), "{at}");
                assert_eq!(answer, delivered, "{at}");
                assert_eq!(wrapped, delivered, "{at}");
            }
        }
    }
}

#[test]
fn presenter_answers_through_the_report_source_before_any_show() {
    let mut world = World::new();
    let window = world
        .spawn((DPI::from_dpi(144, 144), NativeExtent { w: 27, h: 13 }))
        .id();
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(
        shell_target(0),
        window,
        EmoWorld::build(&areka_parsers::shell::parse("")),
        AtlasTable::new(Vec::new(), Vec::new(), Vec::new()),
        96,
    );

    assert_eq!(
        ScaleReportSource::drawn_extent(&presenter, &world, shell_target(0)),
        Some((41, 20))
    );
}
