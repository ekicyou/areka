//! 標準の位置を解く拡大率と大きさを、窓の状態と同じ時点にそろえる控えと、その読み口。
//!
//! 窓の `DPI` はメッセージの処理が先に書き、窓の大きさと追従の値は拡大率の相が後から書く。
//! その間に `DPI` をそのまま読むと、違う時点の値を混ぜて標準の位置を解くことになる。

use areka_emo_present::presenter::NativeExtent;
use bevy_ecs::prelude::{Component, Entity};
use bevy_ecs::world::World;
use tracing::debug;
use wintf::ecs::{DPI, SizeI, WindowPos};

use super::dpi_sync::DpiSyncHold;
use super::reset_pos::DefaultPlacementBasis;
use super::seat_windows::seat_state;
use super::source::DEFAULT_AUTHOR_DPI;
use super::spawn::{BalloonWindowMarker, GhostWindowMarker, GhostWindows};

/// 窓の大きさと追従の値に反映し終えた拡大率（ゴーストの窓ごと）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledDpi(DPI);

/// 拡大率の相で決まったが、まだ窓に届いていない大きさ（ゴーストの窓ごと）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LateExtent {
    size: SizeI,
}

/// 標準の位置を解く拡大率。反映ずみの拡大率の控えが無ければ窓の `DPI`。
pub(crate) fn layout_dpi(world: &World, window: Entity) -> Option<DPI> {
    world
        .get::<SettledDpi>(window)
        .map(|settled| settled.0)
        .or_else(|| world.get::<DPI>(window).copied())
}

/// 窓が出す面の絵の元の大きさと、その絵の作者の DPI。
///
/// 作者の DPI が違うバルーンの絵は、見た目の大きさが同じでも元の大きさが違うので、組で比べる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Face {
    pub(crate) native: NativeExtent,
    pub(crate) author_dpi: u16,
}

/// 標準の位置を解く大きさが映している面（ゴーストの窓ごと）。
///
/// 面の絵が替わってから新しい大きさが窓に着くまでは、窓の元の大きさ（`NativeExtent`）と違う。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct LandedFace(Face);

/// 整合待ちの札のある窓に、待たなければ大きさが着いていた面（ゴーストの窓ごと）。
///
/// 札の間は大きさの突合が窓を見送るので、[`LandedFace`] は動かない。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct HeldFace(Face);

/// 預けた操作を当てる間だけ、窓の大きさの代わりに標準を解かせる大きさ。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct AssumedExtent(SizeI);

/// 標準の位置を解く大きさ。後から届く大きさの控えが無ければ窓の今の大きさ。
pub fn layout_size(world: &World, window: Entity) -> Option<SizeI> {
    world
        .get::<AssumedExtent>(window)
        .map(|assumed| assumed.0)
        .or_else(|| world.get::<LateExtent>(window).map(|late| late.size))
        .or_else(|| window_size(world, window))
}

/// `solve` の間だけ、`sized` の窓の大きさを、組にした大きさとして標準の位置を解かせる。
///
/// `None` と、今の大きさと同じ組は、窓の大きさのまま解く。
pub(crate) fn solve_with_sizes(
    world: &mut World,
    sized: [Option<(SizeI, Entity)>; 2],
    solve: impl FnOnce(&mut World),
) {
    let assumed = sized.map(|sized| {
        let (size, window) = sized.filter(|(size, w)| layout_size(world, *w) != Some(*size))?;
        world.entity_mut(window).insert(AssumedExtent(size));
        Some(window)
    });
    solve(world);
    for window in assumed.into_iter().flatten() {
        if let Ok(mut window) = world.get_entity_mut(window) {
            window.remove::<AssumedExtent>();
        }
    }
}

/// 窓の今の `DPI` を反映ずみの拡大率として控える。
pub fn note_settled_dpi(world: &mut World, window: Entity) {
    let Some(dpi) = world.get::<DPI>(window).copied() else {
        debug!(
            event = "settled_dpi_unnoted",
            entity = ?window,
            "窓に DPI が無いので反映ずみの拡大率を控えない"
        );
        return;
    };
    world.entity_mut(window).insert(SettledDpi(dpi));
}

/// 窓が今出している面。
///
/// 作者の DPI は、バルーンの窓だけ席の材料から引く（面どうしを比べるのはバルーンだけ）。バルーンの
/// 切り替えは、新しい絵が出たフレームのうちに材料の作者の DPI を入れ替えるので、控えるときには揃っている
/// （置き換えの表示が失敗したときや、新しいバルーンに面の無いスコープを除く）。
fn shown_face(world: &World, window: Entity) -> Option<Face> {
    let native = *world.get::<NativeExtent>(window)?;
    let author_dpi = world
        .get::<BalloonWindowMarker>(window)
        .and(world.get::<GhostWindowMarker>(window))
        .and_then(|marker| seat_state::<DefaultPlacementBasis>(world, marker.seat))
        .map_or(DEFAULT_AUTHOR_DPI, |basis| basis.balloon.author_dpi);
    Some(Face { native, author_dpi })
}

/// [`layout_size`] が映している面。控えの無い窓は、窓が今出している面。
pub(crate) fn landed_face(world: &World, window: Entity) -> Option<Face> {
    world
        .get::<LandedFace>(window)
        .map(|landed| landed.0)
        .or_else(|| shown_face(world, window))
}

/// 待たなければ窓の大きさが今映している面。札で見送った面が無ければ [`landed_face`]。
pub(crate) fn face_without_hold(world: &World, window: Entity) -> Option<Face> {
    world
        .get::<HeldFace>(window)
        .map(|held| held.0)
        .or_else(|| landed_face(world, window))
}

/// 札のある窓を大きさの突合が見送るときに呼び、待たなければ大きさが着いていた窓の今の面を控える。
///
/// 絵が替わると表示はその場で窓の元の大きさを書き、大きさは同じフレームの突合で着く。
pub fn note_held_face(world: &mut World, window: Entity) {
    let held = shown_face(world, window).map(HeldFace);
    if world.get::<HeldFace>(window).copied() == held {
        return;
    }
    let Ok(mut entity) = world.get_entity_mut(window) else {
        return;
    };
    match held {
        Some(held) => {
            entity.insert(held);
        }
        None => {
            entity.remove::<HeldFace>();
        }
    }
}

/// これから届く大きさ `drawn` が窓の今の大きさと違えば控え、同じか `None` なら控えを外す。
///
/// 窓の大きさを今の面で書いた後か、今の面の大きさが着いた後に呼ぶ。標準を解く大きさが映す面も、
/// ここで窓の今の面にし、札で見送った面の控えを外す。
pub fn note_late_extent(world: &mut World, window: Entity, drawn: Option<SizeI>) {
    let late = drawn.filter(|size| window_size(world, window) != Some(*size));
    let landed = shown_face(world, window);
    let Ok(mut entity) = world.get_entity_mut(window) else {
        debug!(
            event = "late_extent_unnoted",
            entity = ?window,
            "窓が無いので後から届く大きさを控えない"
        );
        return;
    };
    entity.remove::<HeldFace>();
    match late {
        Some(size) => {
            entity.insert(LateExtent { size });
        }
        None => {
            entity.remove::<LateExtent>();
        }
    }
    match landed {
        Some(face) => {
            entity.insert(LandedFace(face));
        }
        None => {
            entity.remove::<LandedFace>();
        }
    }
}

/// スコープのどちらかの窓に整合待ちの札があるか、`DPI` が反映ずみの拡大率と違えば真。
///
/// 札も反映ずみの拡大率も無い窓は、拡大率の相をまだ通っていないだけなので待っていないとする。
pub fn scope_waits(world: &World, windows: &GhostWindows, scope: usize) -> bool {
    [windows.char_window(scope), windows.balloon_window(scope)]
        .into_iter()
        .flatten()
        .any(|window| {
            world.get::<DpiSyncHold>(window).is_some()
                || world
                    .get::<SettledDpi>(window)
                    .zip(world.get::<DPI>(window))
                    .is_some_and(|(settled, dpi)| settled.0 != *dpi)
        })
}

fn window_size(world: &World, window: Entity) -> Option<SizeI> {
    world.get::<WindowPos>(window)?.size
}

#[cfg(test)]
#[path = "layout_basis_tests.rs"]
mod tests;
