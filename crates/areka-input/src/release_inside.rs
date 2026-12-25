//! 放した点が窓の中かの判定。

use bevy_ecs::prelude::*;
use wintf::ecs::window::WindowInsets;
use wintf::ecs::{PointF, WindowPos, hit_test_in_window};

use super::char_scope;

/// 放した点（立つ座標）が窓の中か。立つ矩形の外では、余白の内側の見えている絵か箱の上だけを中とする。
pub(crate) fn released_inside(world: &World, window: Entity, x: i64, y: i64) -> bool {
    let Some(size) = world.get::<WindowPos>(window).and_then(|pos| pos.size) else {
        tracing::trace!(
            target: "areka_input::click",
            event = "mouse_release_no_size",
            scope = char_scope(world, window),
            "窓の大きさが無い: 中とみなす"
        );
        return true;
    };
    let (width, height) = (i64::from(size.width), i64::from(size.height));
    if (0..width).contains(&x) && (0..height).contains(&y) {
        return true;
    }
    let Some(&WindowInsets(insets)) = world.get::<WindowInsets>(window) else {
        return false;
    };
    let visible = (-i64::from(insets.left)..width + i64::from(insets.right)).contains(&x)
        && (-i64::from(insets.top)..height + i64::from(insets.bottom)).contains(&y);
    visible && hit_test_in_window(world, window, PointF::new(x as f32, y as f32)).is_some()
}

#[cfg(test)]
#[path = "release_inside_tests.rs"]
mod tests;
