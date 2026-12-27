use areka_placement::test_support::with_com_initialized;
use bevy_ecs::prelude::*;
use wintf::ecs::window::StayOnTop;
use wintf::ecs::{
    AlwaysClickThrough, Arrangement, BitmapSource, BitmapSourceGraphics, BitmapSourceResource,
    BoxStyle, DpiSuggestedRectPolicy, HitTest, LayoutScale, Offset, Point, ShowWithoutActivation,
    Size, SizeI, Visual, WicCore, Window, WindowPos, WindowStyle,
};

use super::ThumbnailWindow;
use crate::bindings::{WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP};

fn frame(wic: &WicCore) -> BitmapSourceResource {
    BitmapSourceResource::from_pbgra(wic, 1, 1, 4, &[0; 4]).expect("1 画素の絵")
}

#[test]
fn spawns_a_window_and_a_picture_child_in_physical_px() {
    with_com_initialized(|| {
        let wic = WicCore::new().unwrap();
        let first = frame(&wic);
        let mut world = World::new();
        let position = Point { x: -30, y: 41 };
        let size = SizeI::new(151, 99);
        let shown = ThumbnailWindow::spawn(&mut world, position, size, &first);

        let window = world.entity(shown.window);
        assert_eq!(window.get::<Window>().unwrap().title, "");
        let style = window.get::<WindowStyle>().unwrap();
        assert_eq!(style.style.0, WS_POPUP);
        assert_eq!(
            style.ex_style.0,
            (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as u32
        );
        let pos = window.get::<WindowPos>().unwrap();
        assert_eq!((pos.position, pos.size), (Some(position), Some(size)));
        assert!(window.contains::<StayOnTop>());
        assert!(window.contains::<ShowWithoutActivation>());
        assert!(window.contains::<AlwaysClickThrough>());
        assert!(!window.contains::<BoxStyle>());
        assert_eq!(window.get::<HitTest>(), Some(&HitTest::none()));
        assert_eq!(
            window.get::<DpiSuggestedRectPolicy>(),
            Some(&DpiSuggestedRectPolicy::ExternalAuthority)
        );

        let picture = world.entity(shown.picture);
        assert_eq!(
            picture.get::<ChildOf>().map(ChildOf::parent),
            Some(shown.window)
        );
        assert_eq!(
            picture.get::<Arrangement>(),
            Some(&Arrangement {
                offset: Offset { x: 0.0, y: 0.0 },
                scale: LayoutScale { x: 1.0, y: 1.0 },
                size: Size {
                    width: 151.0,
                    height: 99.0
                },
            })
        );
        assert!(picture.contains::<Visual>());
        assert!(picture.contains::<BitmapSourceGraphics>());
        assert_eq!(
            picture.get::<BitmapSourceResource>().unwrap().source(),
            first.source()
        );
        assert_eq!(picture.get::<HitTest>(), Some(&HitTest::none()));
        assert!(!picture.contains::<BitmapSource>());
    });
}

#[test]
fn set_frame_swaps_the_picture_and_despawn_leaves_no_entity() {
    with_com_initialized(|| {
        let wic = WicCore::new().unwrap();
        let (first, second) = (frame(&wic), frame(&wic));
        let mut world = World::new();
        let shown =
            ThumbnailWindow::spawn(&mut world, Point { x: 0, y: 0 }, SizeI::new(1, 1), &first);

        shown.set_frame(&mut world, &second);
        let picture = world.get::<BitmapSourceResource>(shown.picture).unwrap();
        assert_eq!(picture.source(), second.source());
        assert_ne!(picture.source(), first.source());

        let (window, picture) = (shown.window, shown.picture);
        shown.despawn(&mut world);
        assert!(world.get_entity(window).is_err());
        assert!(world.get_entity(picture).is_err());
    });
}
