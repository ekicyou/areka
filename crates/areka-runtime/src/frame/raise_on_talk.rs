//! 話し始めたゴーストの窓の全部を、1 本の台本につき 1 回だけ手前へ出す相。

use areka_emo_present::TargetId;
use areka_emo_text::actor::TalkOpenings;
use areka_placement::follow::full_screen_over;
use areka_placement::raise_on_talk::seat_raise_on_talk;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::{info, warn};
use wintf::ecs::WindowHidden;
use wintf::ecs::window::{BandOp, WindowBesidePlan};

use super::window_state::{live_targets, push_band_op};
use super::{RuntimeWiring, balloon_target, resolve_frame_now, shell_target};
use crate::session_hooks::SessionHooks;
use crate::target_map::window_scope;

/// 話し始めを 1 本 1 回にする状態（`RuntimeWiring` が持つ）。
#[derive(Debug, Default)]
pub(super) struct RaiseOnTalkState {
    seen: TalkOpenings,
    /// 話し始めを待つ台本の、始まったときの設定の値。
    armed: Option<bool>,
}

/// 手前に出さない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkipReason {
    SettingOff,
    MenuOpen,
    FullScreen,
}

impl SkipReason {
    fn text(self) -> &'static str {
        match self {
            SkipReason::SettingOff => "setting_off",
            SkipReason::MenuOpen => "menu_open",
            SkipReason::FullScreen => "full_screen",
        }
    }
}

impl RaiseOnTalkState {
    /// 台本の始まりを当てる。見えているバルーンへの追記は話し始めに数えない。
    fn note(&mut self, now: TalkOpenings, open_before: bool, setting_on: bool) {
        if now.heads != self.seen.heads {
            self.armed = Some(setting_on);
        } else if now.appends != self.seen.appends {
            self.armed = (!open_before).then_some(setting_on);
        }
        self.seen = now;
    }
}

/// 手前に出すかを決める。`full_screen` は Win32 を読むので、先に決まれば呼ばない。
fn decide(
    setting_on: bool,
    menu_open: bool,
    full_screen: impl FnOnce() -> bool,
) -> Result<(), SkipReason> {
    if !setting_on {
        Err(SkipReason::SettingOff)
    } else if menu_open {
        Err(SkipReason::MenuOpen)
    } else if full_screen() {
        Err(SkipReason::FullScreen)
    } else {
        Ok(())
    }
}

/// 相が画面と文字の層から読んだ値。
pub(super) struct TalkObservation {
    pub(super) openings: TalkOpenings,
    /// 前のフレームの終わりにバルーンが見えていたか。
    pub(super) open_before: bool,
    pub(super) glyph_visible: bool,
    /// 全画面の判定に渡す、見えている窓。
    pub(super) visible_windows: Vec<Entity>,
}

/// 観測から先の段。状態を進め、出すか決め、帯の指令と記録を残す。
pub(super) fn raise_observed(
    state: &mut RaiseOnTalkState,
    seat: GhostSeatId,
    world: &mut World,
    menu_open: bool,
    observed: &TalkObservation,
) {
    if observed.openings != state.seen {
        let setting_on = seat_raise_on_talk(world, seat).is_on();
        state.note(observed.openings, observed.open_before, setting_on);
    }
    if !observed.glyph_visible {
        return;
    }
    let Some(setting_on) = state.armed.take() else {
        return;
    };
    let ghost = seat_ghost_name(world, seat);
    let decision = decide(setting_on, menu_open, || {
        full_screen_over(world, &observed.visible_windows).unwrap_or_else(|reason| {
            warn!(
                event = "raise_on_talk_full_screen_unknown",
                seat = %seat,
                ghost,
                ?reason,
                "全画面のアプリを使っているかを調べられないので、無いものとして手前に出す"
            );
            false
        })
    });
    if let Err(reason) = decision {
        info!(
            event = "raise_on_talk_skipped",
            seat = %seat,
            ghost,
            reason = reason.text(),
            "話し始めたが、手前に出さない"
        );
        return;
    }
    let targets = seat_windows(world, seat)
        .map(|windows| live_targets(world, seat, windows))
        .unwrap_or_default();
    info!(
        event = "raise_on_talk",
        seat = %seat,
        ghost,
        windows = targets.len(),
        "話し始めたので、ゴーストの窓を手前に出す"
    );
    push_band_op(world, BandOp::Raise, &targets);
    if let Some(mut plan) = world.get_resource_mut::<WindowBesidePlan>() {
        plan.request_check(seat.chain_key());
    }
}

/// 話し始めなら手前に出す。文字の提示の後、状態の報告の前に呼ぶ。
///
/// 窓の一式がまだ無い席では、席に設定の値も無いので、台本の始まりを数えずに次のフレームへ回す。
pub(super) fn run_raise_on_talk_phase(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
) {
    // 借りられないことは、同じフレームの状態の報告が記録する。
    let Ok(runtime) = wiring.runtime.try_borrow() else {
        return;
    };
    let state = &mut wiring.raise_on_talk;
    let openings = runtime.talk_openings();
    if openings == state.seen && state.armed.is_none() {
        return;
    }
    let (Some(frame_now), Some(windows)) =
        (resolve_frame_now(None, world), seat_windows(world, seat))
    else {
        return;
    };

    let presenter = &wiring.presenter;
    let ledger = &mut wiring.balloon_status;
    let open_before = ledger.any_showing();
    let unhidden =
        |window: Option<Entity>| window.filter(|&w| world.get::<WindowHidden>(w).is_none());
    let shown = |target: TargetId, window: Option<Entity>| {
        unhidden(window).filter(|_| presenter.target_visible(target) == Some(true))
    };
    let glyph_visible = wiring.balloon_models.keys().any(|&scope| {
        let actor = ledger.actor(scope);
        let picture = presenter.current_surface_id(shell_target(scope));
        let in_balloon = shown(
            balloon_target(scope),
            windows.balloon_window(scope as usize),
        )
        .is_some()
            && runtime.balloon_shown_glyphs(actor, picture, frame_now) > 0;
        in_balloon
            || !runtime.shown_boxes(actor).is_empty()
                && unhidden(windows.char_window(scope as usize)).is_some()
    });
    // 表情だけの台本の後は次の台本まで字を待ち続けるので、待つフレームでは集めない（確保しない）。
    let visible_windows = if glyph_visible {
        windows
            .scopes()
            .filter_map(|at| Some((at, window_scope(at)?)))
            .flat_map(|(at, scope)| {
                [
                    shown(shell_target(scope), windows.char_window(at)),
                    shown(balloon_target(scope), windows.balloon_window(at)),
                ]
            })
            .flatten()
            .collect()
    } else {
        Vec::new()
    };
    let observed = TalkObservation {
        openings,
        open_before,
        glyph_visible,
        visible_windows,
    };
    let menu_open = (SessionHooks::of(world).menu_open)();
    raise_observed(state, seat, world, menu_open, &observed);
}

#[cfg(test)]
#[path = "raise_on_talk_tests.rs"]
mod tests;
