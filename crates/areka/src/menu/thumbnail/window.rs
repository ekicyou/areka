//! サムネイルの窓と絵の子の実体を作る・コマを差し替える・消す。

use bevy_ecs::prelude::*;
use tracing::warn;
use wintf::ecs::window::StayOnTop;
use wintf::ecs::{
    AlwaysClickThrough, Arrangement, BitmapSourceGraphics, BitmapSourceResource,
    DpiSuggestedRectPolicy, HitTest, LayoutScale, Offset, Point, ShowWithoutActivation, Size,
    SizeI, Visual, Window, WindowPos, WindowStyle,
};
use wintf::{WindowExStyleFlags, WindowStyleFlags};

use crate::bindings::{WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP};

/// 出しているサムネイルの窓と、その絵を持つ子。
pub(super) struct ThumbnailWindow {
    pub(super) window: Entity,
    pub(super) picture: Entity,
}

impl ThumbnailWindow {
    /// 物理 px の位置と大きさで窓を作る。
    pub(super) fn spawn(
        world: &mut World,
        position: Point,
        size: SizeI,
        frame: &BitmapSourceResource,
    ) -> Self {
        // `BoxStyle` を付けない: 付けると窓の `Arrangement` に画面の拡大率が入り、物理 px の絵がもう一度拡大される。
        let window = world
            .spawn((
                Window {
                    title: String::new(),
                    parent: None,
                },
                WindowStyle {
                    style: WindowStyleFlags(WS_POPUP),
                    ex_style: WindowExStyleFlags((WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as u32),
                },
                WindowPos {
                    position: Some(position),
                    size: Some(size),
                    ..Default::default()
                },
                StayOnTop,
                ShowWithoutActivation,
                AlwaysClickThrough,
                HitTest::none(),
                DpiSuggestedRectPolicy::ExternalAuthority,
            ))
            .id();
        // `BitmapSource` は付けない: パスから 1 枚を読む別の仕事が走る。
        let picture = world
            .spawn((
                Arrangement {
                    offset: Offset { x: 0.0, y: 0.0 },
                    scale: LayoutScale::default(),
                    size: Size {
                        width: size.width as f32,
                        height: size.height as f32,
                    },
                },
                Visual::default(),
                BitmapSourceGraphics::new(),
                BitmapSourceResource::new(frame.source().clone()),
                HitTest::none(),
                ChildOf(window),
            ))
            .id();
        Self { window, picture }
    }

    /// 絵の資源だけを替える（画素は写さない）。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "動く絵を出すまで本番から呼ばない")
    )]
    pub(super) fn set_frame(&self, world: &mut World, frame: &BitmapSourceResource) {
        let Some(mut current) = world.get_mut::<BitmapSourceResource>(self.picture) else {
            warn!(
                event = "menu_thumbnail_picture_missing",
                entity = ?self.picture,
                "[thumbnail] 絵の実体が無いのでコマを替えられない"
            );
            return;
        };
        *current = BitmapSourceResource::new(frame.source().clone());
    }

    /// 大きさはそのままで、窓を物理 px の位置へ動かす。
    pub(super) fn move_to(&self, world: &mut World, position: Point) {
        let Some(mut pos) = world.get_mut::<WindowPos>(self.window) else {
            warn!(
                event = "menu_thumbnail_window_missing",
                entity = ?self.window,
                "[thumbnail] 窓の実体が無いので動かせない"
            );
            return;
        };
        pos.position = Some(position);
    }

    /// 窓の実体ごと消す（子も一緒に消える）。
    pub(super) fn despawn(self, world: &mut World) {
        world.despawn(self.window);
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
