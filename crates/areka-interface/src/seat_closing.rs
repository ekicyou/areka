//! 止まりかけの席と、すべて終了・アプリの終わりの最中の印。

use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::{Resource, World};

use crate::exit::FirstExit;

/// 止まりかけの席へ送った指示が 1 体（`User`）か全体（`UserAll`）か。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseScope {
    One,
    All,
}

#[derive(Debug)]
struct ClosingSeat {
    seat: GhostSeatId,
    scope: CloseScope,
    helper_gone_at_accept: bool,
}

#[derive(Debug)]
struct AllClose {
    seat: GhostSeatId,
    scope: u32,
}

/// 止まりかけの席と、すべて終了・アプリの終わりの最中（UI スレッドの Resource）。
#[derive(Resource, Default, Debug)]
pub struct SeatClosing {
    closing: Vec<ClosingSeat>,
    all: Option<AllClose>,
    app_ending: bool,
    /// 背景で降ろし中の、名簿に載る席とそのフォルダ（後始末が失敗したら印へ戻す）。
    reaping: Vec<(GhostSeatId, String)>,
    reaping_cut: bool,
}

impl SeatClosing {
    /// 席が止まりかけか。
    pub fn contains(&self, seat: GhostSeatId) -> bool {
        self.closing.iter().any(|e| e.seat == seat)
    }

    /// 席を止まりかけに数える（`helper_gone_at_accept` は指示を送る前に手伝いの死を観測していたか）。
    pub fn accept(&mut self, seat: GhostSeatId, scope: CloseScope, helper_gone_at_accept: bool) {
        self.closing.push(ClosingSeat {
            seat,
            scope,
            helper_gone_at_accept,
        });
    }

    /// 止まりかけの席の、受け付けの時点で手伝いの死を観測していたか（止まりかけでなければ `None`）。
    pub fn helper_gone_at_accept(&self, seat: GhostSeatId) -> Option<bool> {
        self.closing
            .iter()
            .find(|e| e.seat == seat)
            .map(|e| e.helper_gone_at_accept)
    }

    /// 席を止まりかけから外し、送った指示の範囲を返す（止まりかけでなければ `None`）。
    pub fn release(&mut self, seat: GhostSeatId) -> Option<CloseScope> {
        let at = self.closing.iter().position(|e| e.seat == seat)?;
        Some(self.closing.remove(at).scope)
    }

    /// 降ろした席の止まりかけを残らず忘れる。
    pub fn forget(&mut self, seat: GhostSeatId) {
        self.closing.retain(|e| e.seat != seat);
    }

    /// 「すべて終了」の最中を立てる（指示を受けた席とスコープ）。
    pub fn begin_close_all(&mut self, seat: GhostSeatId, scope: u32) {
        self.all = Some(AllClose { seat, scope });
    }

    /// 「すべて終了」の最中なら、指示を受けた席とスコープ。
    pub fn close_all(&self) -> Option<(GhostSeatId, u32)> {
        self.all.as_ref().map(|a| (a.seat, a.scope))
    }

    /// アプリの終わりの最中を立てる。
    pub fn begin_app_ending(&mut self) {
        self.app_ending = true;
    }

    /// アプリの終わりの最中か。
    pub fn app_ending(&self) -> bool {
        self.app_ending
    }

    /// 名簿に載る席を、そのフォルダと一緒に背景で降ろし中に数える。
    pub fn begin_reaping(&mut self, seat: GhostSeatId, folder: String) {
        self.reaping.push((seat, folder));
    }

    /// 背景で降ろし終えた席を降ろし中から外し、フォルダを返す（数えていなければ `None`）。
    pub fn take_reaped(&mut self, seat: GhostSeatId) -> Option<String> {
        let at = self.reaping.iter().position(|(s, _)| *s == seat)?;
        Some(self.reaping.remove(at).1)
    }

    /// 背景で降ろし中の席とフォルダを全部取り出す。
    pub fn take_all_reaping(&mut self) -> Vec<(GhostSeatId, String)> {
        std::mem::take(&mut self.reaping)
    }

    /// 降ろし中の席の待ちを打ち切ったことを覚える。
    pub fn note_reaping_cut(&mut self) {
        self.reaping_cut = true;
    }

    /// 降ろし中の席の待ちを打ち切ったことがあるか。
    pub fn reaping_cut(&self) -> bool {
        self.reaping_cut
    }
}

/// アプリの終わりの最中か（終了がもう指示されているときも真）。
pub fn app_ending(world: &World) -> bool {
    world.contains_resource::<FirstExit>()
        || world
            .get_resource::<SeatClosing>()
            .is_some_and(SeatClosing::app_ending)
}

/// 席が終わりに入ったか（1 体の終了・全体の終了・アプリの終わり）。
pub fn seat_leaving(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<SeatClosing>()
        .is_some_and(|c| c.contains(seat))
        || app_ending(world)
}

#[cfg(test)]
#[path = "seat_closing_tests.rs"]
mod tests;
