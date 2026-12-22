//! `\![move]` の基準の窓の居場所と、その窓の表示の決まり（基準が他のゴーストの席の窓でも引く）。

use areka_emo_compose::ScaleRatio;
use areka_emo_present::NeverShown;
use areka_emo_present::presenter::ShownOsuwariPoint;
use areka_placement::diag::PlacementRoute;
use areka_placement::dpi_sync::{self, HoldSite};
use areka_placement::follow::{Anchored, ShownShellScale, resit_osuwari};
use areka_placement::resolver::Anchor;
use areka_placement::seat::{GhostSeatId, in_seat_map};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use wintf::ecs::{SizeI, WindowPos};

use super::super::move_cue::{MoveBase, OtherGhostBase, resolve_other_ghost_base};
use super::RuntimeWiring;
use super::move_hold::{Settle, ShownRatioSource, settle};

/// 表示しても窓の大きさが実表示寸へ着地していない（窓寸の照合が見送られた）スコープは「まだ」と答える読み口。
///
/// 仮の大きさで当てると、着地の後に縮んだ分だけ隙間が残る。実表示寸を答えない読み口は着地済みとみなす。
pub(super) struct Landed<'a, S: ?Sized> {
    shown: &'a S,
    window_sizes: WindowSizes,
}

/// スコープごとのキャラ窓の大きさの写し。
pub(super) type WindowSizes = Vec<(u32, Option<SizeI>)>;

impl<'a, S: ?Sized> Landed<'a, S> {
    /// 席 `seat` のキャラ窓の今の大きさで包む（窓の無い席は何も着地していない）。
    pub(super) fn of(world: &World, seat: GhostSeatId, shown: &'a S) -> Self {
        Self::snapshot(world, seat, shown, Vec::new())
    }

    fn snapshot(
        world: &World,
        seat: GhostSeatId,
        shown: &'a S,
        mut window_sizes: WindowSizes,
    ) -> Self {
        window_sizes.clear();
        if let Some(windows) = seat_windows(world, seat) {
            window_sizes.extend(windows.scopes().filter_map(|s| {
                let size = world
                    .get::<WindowPos>(windows.char_window(s)?)
                    .and_then(|wp| wp.size);
                Some((s as u32, size))
            }));
        }
        Self {
            shown,
            window_sizes,
        }
    }

    /// 自分の席の着地。[`of`](Self::of) と同じ包みに写しの入れ物 `window_sizes`（中身は捨てる）を使い、
    /// 着地したキャラ窓へ表示層の k を押し込む。
    pub(super) fn reusing(
        world: &mut World,
        seat: GhostSeatId,
        shown: &'a S,
        window_sizes: WindowSizes,
    ) -> Self
    where
        S: ShownRatioSource,
    {
        let landed = Self::snapshot(world, seat, shown, window_sizes);
        landed.push_shell_scale(world, seat);
        landed
    }

    /// 値が変わった窓にだけ `ShownShellScale` を書き、お座りの窓は新しい k で座り直させる。
    fn push_shell_scale(&self, world: &mut World, seat: GhostSeatId)
    where
        S: ShownRatioSource,
    {
        let Some(windows) = seat_windows(world, seat) else {
            return;
        };
        let changed: Vec<(Entity, ScaleRatio)> = windows
            .scopes()
            .filter_map(|s| {
                let window = windows.char_window(s)?;
                // 見送った窓は部品も書かず、差を残して札が外れた後の巡で押し込みと座り直しをやり直す。
                if dpi_sync::defers_window_write(world, window, HoldSite::Resnap) {
                    return None;
                }
                let k = self.shown_ratio(s as u32)?;
                (world.get::<ShownShellScale>(window) != Some(&ShownShellScale(k)))
                    .then_some((window, k))
            })
            .collect();
        for (window, k) in changed {
            let Ok(mut entity) = world.get_entity_mut(window) else {
                continue;
            };
            let osuwari = matches!(
                entity.insert(ShownShellScale(k)).get::<Anchored>(),
                Some(Anchored(Anchor::Osuwari))
            );
            if osuwari {
                resit_osuwari(world, window, false, PlacementRoute::Resnap);
            }
        }
    }

    /// 写しの入れ物を返す（次のフレームの [`reusing`](Self::reusing) へ渡す）。
    pub(super) fn into_window_sizes(self) -> WindowSizes {
        self.window_sizes
    }
}

impl<S: ShownRatioSource + ?Sized> ShownRatioSource for Landed<'_, S> {
    fn shown_ratio(&self, scope: u32) -> Option<ScaleRatio> {
        let ratio = self.shown.shown_ratio(scope)?;
        let Some((w, h)) = self.shown.physical_size(scope) else {
            return Some(ratio);
        };
        let real = i32::try_from(w)
            .ok()
            .zip(i32::try_from(h).ok())
            .map(|(w, h)| SizeI::new(w, h));
        self.window_sizes
            .iter()
            .any(|&(s, size)| s == scope && size.is_some() && size == real)
            .then_some(ratio)
    }
    fn never_shown(&self, scope: u32) -> Option<NeverShown> {
        self.shown.never_shown(scope)
    }
    fn physical_size(&self, scope: u32) -> Option<(u32, u32)> {
        self.shown.physical_size(scope)
    }
    fn osuwari_point(&self, scope: u32) -> Option<ShownOsuwariPoint> {
        self.shown.osuwari_point(scope)
    }
}

/// 他の席の表示の読み口（本番は席の表の結線の表示層・檻は閉包）。
pub trait SeatShownSource {
    /// 席 `seat` の表示の読み口と、その席の面の指令の待ちが決まったか（装着済みでトークが 1 度でも終わった）を `f` へ渡す（結線の無い席は渡さない）。
    fn with_seat_shown(
        &self,
        world: &World,
        seat: GhostSeatId,
        f: &mut dyn FnMut(&dyn ShownRatioSource, bool),
    );
}

/// 本番の読み口: 席の表に入っている結線の表示層（実表示寸への着地まで見る）。
pub struct WiredSeats;

impl SeatShownSource for WiredSeats {
    fn with_seat_shown(
        &self,
        world: &World,
        seat: GhostSeatId,
        f: &mut dyn FnMut(&dyn ShownRatioSource, bool),
    ) {
        if let Some(wiring) = in_seat_map::<RuntimeWiring>(world, seat) {
            // 装着の前は面の指令が線に残ったままなので、トークが終わっていても面はまだ来うる。
            f(
                &Landed::of(world, seat, &wiring.presenter),
                wiring.attached && wiring.talk_ends > 0,
            );
        }
    }
}

impl<F: Fn(GhostSeatId, u32) -> Option<ScaleRatio>> SeatShownSource for F {
    fn with_seat_shown(
        &self,
        _world: &World,
        seat: GhostSeatId,
        f: &mut dyn FnMut(&dyn ShownRatioSource, bool),
    ) {
        f(&|scope| self(seat, scope), true);
    }
}

/// 移動の基準の窓の居場所。
pub(super) enum BaseAt {
    /// 指令の席のスコープ。
    Own(u32),
    /// 他の席の窓と、その表示の決まり。
    Other {
        seat: GhostSeatId,
        scope: u32,
        settle: Settle,
    },
    /// 待つ窓が無い（基準が窓でない・他の席の窓か結線が無い）。
    Unwaited,
}

/// 基準を窓の居場所へ解く。他のゴーストの基準は走っている席の窓へ、当たらなければ指令の席の
/// スコープ 0 へ（当てる側の置き換えと同じ先）、自分の本体側名なら指令の席のそのスコープへ。
pub(super) fn base_at<O: SeatShownSource + ?Sized>(
    world: &World,
    mover: GhostSeatId,
    others: &O,
    base: &MoveBase,
) -> BaseAt {
    let (seat, scope) = match base {
        MoveBase::Scope(scope) => return BaseAt::Own(*scope),
        MoveBase::OtherGhost { sakura_name, scope } => {
            match resolve_other_ghost_base(world, sakura_name, *scope) {
                OtherGhostBase::NotRunning => return BaseAt::Own(0),
                OtherGhostBase::Seat { seat, scope } if seat == mover => {
                    return BaseAt::Own(scope);
                }
                OtherGhostBase::Seat { seat, scope } => (seat, scope),
            }
        }
        _ => return BaseAt::Unwaited,
    };
    if seat_windows(world, seat)
        .and_then(|w| w.char_window(scope as usize))
        .is_none()
    {
        return BaseAt::Unwaited;
    }
    let mut at = BaseAt::Unwaited;
    others.with_seat_shown(world, seat, &mut |shown, talk_ended| {
        at = BaseAt::Other {
            seat,
            scope,
            settle: settle(scope, shown, talk_ended),
        };
    });
    at
}

#[cfg(test)]
#[path = "move_base_wait_tests.rs"]
mod tests;
