//! 縮小図の要求（`WM_DWMSENDICONICTHUMBNAIL`）の受け手

#![allow(non_snake_case)]

use std::cell::RefCell;
use std::rc::Rc;

use crate::bindings::{HWND, LPARAM, LRESULT, WPARAM};
use bevy_ecs::prelude::Entity;
use tracing::warn;

use crate::ecs::window::OnIconicThumbnail;
use crate::ecs::world::EcsWorld;

/// 縮小図の上限（幅, 高さ）。lParam の HIWORD が幅・LOWORD が高さ。
pub(crate) fn iconic_thumbnail_limit(lparam: LPARAM) -> (u32, u32) {
    let packed = lparam as u32;
    (packed >> 16, packed & 0xFFFF)
}

/// WM_DWMSENDICONICTHUMBNAIL: 窓に差された [`OnIconicThumbnail`] の関数を上限つきで 1 回呼ぶ
///
/// 部品を持つ窓では `Some(0)`。entity も部品も無い窓は既定の手続きへ（`None`）。
/// World が借用中なら `warn!` を残して `None`。
pub(super) fn WM_DWMSENDICONICTHUMBNAIL(
    world: &Rc<RefCell<EcsWorld>>,
    entity: Entity,
    _hwnd: HWND,
    _wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    let Ok(mut w) = world.try_borrow_mut() else {
        warn!(
            event = "iconic_thumbnail_world_busy",
            entity = ?entity,
            "[WM_DWMSENDICONICTHUMBNAIL] World が借用中で縮小図の受け手を呼べない → 既定の絵のまま"
        );
        return None;
    };
    let cb = w.world().get::<OnIconicThumbnail>(entity).copied()?;
    let (max_width, max_height) = iconic_thumbnail_limit(lparam);
    (cb.0)(w.world_mut(), entity, max_width, max_height);
    Some(0)
}

#[cfg(test)]
#[path = "iconic_thumbnail_tests.rs"]
mod iconic_thumbnail_tests;
