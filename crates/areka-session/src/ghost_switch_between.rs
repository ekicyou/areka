//! 切替の「降ろした」と「起こす」の間の待ち。

use areka_ghost::same_folder_name;
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_interface::marks::BootHold;
use areka_kanade::BootOrigin;
use areka_placement::seat::GhostSeatId;
use areka_runtime::layer_notice_drain::drain_before_frame;
use areka_runtime::shell_carry::ShellCarry;
use bevy_ecs::world::World;

use super::{boot_into, fatal, set_stage, switch_to_default};
use crate::boot_resolve::DEFAULT_GHOST_FOLDER;
use areka_interface::seat_current::GhostDecision;
use areka_interface::switch_in_flight::WelcomeAttempt;
use areka_runtime::app_exit::WindowsClosed;

/// 降ろして全窓を閉じた後に、起こすのを待たせている切替の材料。
pub(super) struct BetweenHold(pub(super) BootPlan);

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

/// 待たせた切替を続けて起こす。待ちが無ければ warn を 1 件残して何もしない。
pub fn resume_between(world: &mut World) {
    let Some(BetweenHold(plan)) = world.remove_non_send::<BetweenHold>() else {
        tracing::warn!(
            event = "ghost_switch_no_hold",
            "待たせた切替が無いのに続きを起こす指示が来た——何もしない"
        );
        return;
    };
    boot_target(world, plan);
}

/// 印が待たせる切替なら、材料を預けて `SwitchBootHeld` を送って戻る。そうでなければその場で起こす。
pub(super) fn boot_or_hold(world: &mut World, plan: BootPlan) {
    if !is_held(world, &plan) {
        boot_target(world, plan);
        return;
    }
    let seat = plan.seat;
    world.insert_non_send(BetweenHold(plan));
    tell(world, LayerNotice::SwitchBootHeld { seat });
    // 後で取り出すと、同じ刻みのほかの席の知らせや入力の処理が、受け手の答えより先に走る。
    drain_before_frame(world);
}

/// 印 [`BootHold`] が、この席のこの切替先への切替を待たせるか（席の決まっていない印は、どの席でも待たせる）。
fn is_held(world: &World, plan: &BootPlan) -> bool {
    let Some(mark) = world
        .get_resource::<BootHold>()
        .and_then(|hold| hold.0.as_ref())
    else {
        return false;
    };
    let held = same_folder_name(&plan.folder, &mark.folder)
        && mark.seat.is_none_or(|seat| seat == plan.seat);
    if !held {
        tracing::debug!(
            target: "areka::install::desk::overwrite",
            event = "install_overwrite_skipped",
            folder = %mark.folder,
            "[install] 預かった宛先への切替ではない（または起動の文脈が無い）ので、展開しません"
        );
    }
    held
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
