//! 切替の「降ろした」と「起こす」の間の待ち。

use areka_ghost::same_folder_name;
use areka_kanade::BootOrigin;
use areka_placement::seat::GhostSeatId;
use areka_runtime::shell_carry::ShellCarry;
use bevy_ecs::world::World;

use super::{boot_into, fatal, set_stage, switch_to_default};
use crate::boot_resolve::DEFAULT_GHOST_FOLDER;
use areka_interface::seat_current::GhostDecision;
use areka_interface::switch_in_flight::WelcomeAttempt;
use areka_runtime::app_exit::WindowsClosed;

/// 降ろして全窓を閉じた後に起こすのを待たせる印。材料は上書きの口から戻った `switch_to` が預ける。
pub(super) struct BetweenHold(pub(super) Option<BootPlan>);

/// 起こす後半の材料。
pub(super) struct BootPlan {
    pub(super) seat: GhostSeatId,
    pub(super) closed: Option<WindowsClosed>,
    pub(super) ghost: GhostDecision,
    /// 同じゴーストの読み直しで引き継ぐシェル（[`crate::reload::shell_to_reload`]）。
    pub(super) shell: Option<String>,
    pub(super) origin: BootOrigin,
    pub(super) carry: Option<ShellCarry>,
    /// 起こせたら席に置く起き終わりの控え（切替で来たときだけ）。
    pub(super) arrival: Option<crate::seat_arrival::ArrivalPending>,
    pub(super) name: String,
    pub(super) folder: String,
}

/// 本体の上書きの口の中から呼ぶ: 起こすのを答えが来るまで待たせる。
pub fn hold_between(world: &mut World) {
    world.insert_non_send(BetweenHold(None));
}

/// 待たせた切替を続けて起こす。待ちが無ければ warn を 1 件残して何もしない。
pub fn resume_between(world: &mut World) {
    let Some(plan) = world
        .remove_non_send::<BetweenHold>()
        .and_then(|hold| hold.0)
    else {
        tracing::warn!(
            event = "ghost_switch_no_hold",
            "待たせた切替が無いのに続きを起こす指示が来た——何もしない"
        );
        return;
    };
    boot_target(world, plan);
}

/// 材料の無い古い印だけを消す。ほかの席の切替が預けた材料は `resume_between` まで残す。
pub(super) fn clear_stale_hold(world: &mut World) {
    if world
        .get_non_send::<BetweenHold>()
        .is_some_and(|hold| hold.0.is_none())
    {
        world.remove_non_send::<BetweenHold>();
    }
}

/// 材料の無い印が立っていれば材料を預けて戻り、無ければ（ほかの席の材料だけなら）その場で起こす。
pub(super) fn boot_or_hold(world: &mut World, plan: BootPlan) {
    match world.get_non_send_mut::<BetweenHold>() {
        Some(mut hold) if hold.0.is_none() => hold.0 = Some(plan),
        _ => boot_target(world, plan),
    }
}

/// 起こす後半: 起こせたらシェルの状態を渡して段を「迎え入れ（切替先）」に。起こせなければ、
/// 切替先が既定なら致命、そうでなければ既定へ戻す。
fn boot_target(world: &mut World, plan: BootPlan) {
    let seat = plan.seat;
    if crate::seat_closing::boot_withheld_for_close(world, seat) {
        tracing::info!(
            event = "ghost_switch_boot_withheld_for_close",
            seat = %seat,
            ghost = %plan.name,
            "席が降りたかアプリが終わる最中なので切替先を起こさない"
        );
        return;
    }
    if boot_into(
        world,
        seat,
        plan.closed,
        plan.ghost,
        plan.shell,
        plan.origin,
    ) {
        crate::seat_arrival::on_seat_booted(world, seat, plan.arrival);
        areka_runtime::shell_carry::hand_over(world, Some(seat), plan.carry);
        set_stage(world, seat, WelcomeAttempt::Target);
    } else if same_folder_name(&plan.folder, DEFAULT_GHOST_FOLDER) {
        fatal(
            world,
            seat,
            format!("切替先の既定ゴースト {} を起こせなかった", plan.name),
        );
    } else {
        switch_to_default(world, seat, &plan.name);
    }
}
