//! 席の止まりの判定（終了の指示の受け付け）。

use areka_input::MouseWiring;
use areka_kanade::{CloseReason, KanadeStopCause, KanadeStopped, ShioriFault, ShioriFaultKind};
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, in_seat_map, in_seat_map_mut, seat_ghost_name,
};
use bevy_ecs::prelude::*;

use crate::app_exit::{ExitOrigin, FirstExit, quit_app};
use crate::boot_resolve::{DEFAULT_GHOST_FOLDER, running_folder};
use crate::ghost_session::{ghost_seats, seat_current, seat_running};
use crate::other_ghost_notice::{arrived_refs, send_to_recipients};
use crate::seat_arrival::seat_face;
use crate::seat_reaper::SeatReaper;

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

/// 席の止まり方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopHow {
    /// 送った終了の指示の握手で止まった。
    Handshake,
    /// 台本の `\-` で自ら止まった。
    ScriptEnd,
    Fault,
    Forced,
    /// 握手をせずに閉じた（kanade と結線していない席・「すべて終了」の時に隠れていた席）。
    Unwired,
    /// 既定へ戻せなかった。
    Lost,
}

impl StopHow {
    fn clean(self) -> bool {
        matches!(self, Self::Handshake | Self::ScriptEnd | Self::Unwired)
    }
}

/// 降ろす席の終わり方（周りへの知らせと名簿の書き方を決める）。
enum SeatEnd {
    /// 閉じた（閉じるきっかけの台本を添える）。
    Closed(Option<String>),
    /// 呼ばれて起動の台詞を終えていない（周りへ知らせず名簿から外す）。
    CallBooting,
}

/// 止まりかけの席と、すべて終了・アプリの終わりの最中（UI スレッドの Resource）。
#[derive(Resource, Default, Debug)]
pub struct SeatClosing {
    closing: Vec<ClosingSeat>,
    all: Option<AllClose>,
    app_ending: bool,
    /// 背景で降ろし中の、名簿に載る席とそのフォルダ（後始末が失敗したら印へ戻す）。
    reaping: Vec<(GhostSeatId, String)>,
}

impl SeatClosing {
    fn contains(&self, seat: GhostSeatId) -> bool {
        self.closing.iter().any(|e| e.seat == seat)
    }
}

/// メニューの「終了」・窓への Alt+F4 の受け付け。
pub fn request_close(world: &mut World, seat: GhostSeatId, scope: u32) {
    let index = world
        .get_resource::<GhostSeatIndex>()
        .filter(|_| world.contains_resource::<SeatClosing>());
    let Some(index) = index else {
        tracing::debug!(
            event = "close_judge_unavailable",
            seat = %seat,
            scope,
            "[seat_closing] 席の表か止まりの判定が据わっていない: 1 体の終了の指示をそのまま送る"
        );
        send(world, seat, CloseReason::User { scope });
        return;
    };
    let others_open = index
        .in_boot_order()
        .any(|other| other != seat && !is_closing(world, other));
    if let Some(why) = refusal(world, seat) {
        tracing::info!(
            event = "close_request_duplicate",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            scope,
            why,
            "[seat_closing] 重なった終了の指示を捨てる"
        );
        return;
    }
    let reason = if others_open {
        CloseReason::User { scope }
    } else {
        CloseReason::UserAll { scope }
    };
    if in_seat_map::<MouseWiring>(world, seat).is_some() {
        crate::ghost_swap::mark_closing(world, seat);
    }
    let gone = helper_exit::helper_exited(world, seat);
    if send(world, seat, reason) {
        accept(world, seat, reason, scope, gone);
    }
}

/// メニューの「すべて終了」の受け付け。止まりかけでない席へ起きた順に同じスコープで送る。
///
/// 交代モードで隠れている席は、握手をせず、窓を出さないまま降ろす。
pub fn request_close_all(world: &mut World, seat: GhostSeatId, scope: u32) {
    if let Some(why) = refusal_all(world) {
        let first = world
            .get_resource::<SeatClosing>()
            .and_then(|c| c.all.as_ref());
        tracing::info!(
            event = "close_all_duplicate",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            scope,
            why,
            first_seat = ?first.map(|a| a.seat),
            first_scope = ?first.map(|a| a.scope),
            "[seat_closing] 重なった「すべて終了」を捨てる"
        );
        return;
    }
    world.get_resource_or_init::<SeatClosing>().all = Some(AllClose { seat, scope });
    crate::ghost_swap::suspend(world, "close_all");
    let open: Vec<GhostSeatId> = match world.get_resource::<GhostSeatIndex>() {
        Some(index) => index
            .in_boot_order()
            .filter(|&s| !is_closing(world, s))
            .collect(),
        None => vec![seat],
    };
    if open.is_empty() {
        tracing::info!(
            event = "close_all_duplicate",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            scope,
            why = "no_open_seat",
            "[seat_closing] 送り先の無い「すべて終了」を捨てる"
        );
        return;
    }
    let reason = CloseReason::UserAll { scope };
    for target in open {
        if crate::ghost_swap::is_hidden(world, target) {
            close_hidden(world, target, scope);
        } else if between_ghosts(world, target)
            || in_seat_map::<MouseWiring>(world, target).is_none()
        {
            close_unwired(world, target, scope, CloseScope::All);
        } else {
            let gone = helper_exit::helper_exited(world, target);
            if send(world, target, reason) {
                accept(world, target, reason, scope, gone);
            }
        }
    }
}

/// 席が止まりかけか。
pub fn is_closing(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<SeatClosing>()
        .is_some_and(|c| c.contains(seat))
}

/// 席が終わりに入ったか（1 体の終了・全体の終了・アプリの終わり）。
pub(crate) fn seat_leaving(world: &World, seat: GhostSeatId) -> bool {
    is_closing(world, seat) || app_ending(world)
}

/// 切替の続きが、閉じた後の席を起こさないか（アプリの終わりの最中・席を降ろした後なら真）。
pub(crate) fn boot_withheld_for_close(world: &World, seat: GhostSeatId) -> bool {
    app_ending(world)
        || world
            .get_resource::<GhostSeatIndex>()
            .is_some_and(|index| index.entity(seat).is_none())
}

/// アプリの終わりの最中を立てる（OS のセッションの終了を捌く前に呼ぶ）。
pub fn begin_app_ending(world: &mut World) {
    world.get_resource_or_init::<SeatClosing>().app_ending = true;
    crate::ghost_swap::suspend(world, "app_ending");
}

/// 席の kanade の止まり（予約の無い止まり・切り替えを続けない止まり）を「その席を降ろす」と「アプリを終える」に振り分ける。
pub fn on_seat_stopped(world: &mut World, seat: GhostSeatId, stopped: KanadeStopped) {
    let fault = match &stopped.cause {
        KanadeStopCause::Fault(fault) => Some(fault.reason.clone()),
        _ => None,
    };
    if app_ending(world) {
        if !has_other_seat(world, seat) {
            crate::ghost_quit::quit_without_reservation(world, seat, stopped);
            return;
        }
        if fault.is_some() {
            crate::seat_roster::update(world, |roster, dir| roster.fall(dir, seat));
        }
        tracing::debug!(
            event = "seat_stop_left_for_exit",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            cause = ?stopped.cause,
            "[seat_closing] アプリの終わりの最中に止まった席は全体の後始末に任せる"
        );
        return;
    }
    let scope = release(world, seat);
    let how = match (&stopped.cause, scope) {
        (KanadeStopCause::Fault(_), _) => StopHow::Fault,
        (KanadeStopCause::Forced, _) => StopHow::Forced,
        (_, Some(_)) => StopHow::Handshake,
        (_, None) => StopHow::ScriptEnd,
    };
    let called = crate::seat_arrival::take_stopped_call(world, seat, how);
    if !has_other_seat(world, seat) {
        if called || (how == StopHow::Handshake && scope == Some(CloseScope::One)) {
            crate::seat_roster::update(world, |roster, dir| roster.remove_clean(dir, seat));
        }
        crate::ghost_quit::quit_without_reservation(world, seat, stopped);
        return;
    }
    if called {
        take_down_seat(
            world,
            seat,
            how,
            CloseScope::One,
            CloseReason::System,
            SeatEnd::CallBooting,
        );
        return;
    }
    if let Some(reason) = fault
        && scope.is_none()
        && !default_elsewhere(world, seat)
    {
        let fallen = seat_ghost_name(world, seat).to_owned();
        tracing::warn!(
            event = "seat_fault_fall_back",
            seat = %seat,
            ghost = %fallen,
            reason = %reason,
            "[seat_closing] SHIORI が失敗した席を既定のゴーストへ戻す"
        );
        crate::seat_roster::update(world, |roster, dir| roster.fall(dir, seat));
        crate::ghost_switch::fall_back_seat(world, seat, &fallen);
        return;
    }
    take_down_seat(
        world,
        seat,
        how,
        scope.unwrap_or(CloseScope::One),
        CloseReason::System,
        SeatEnd::Closed(stopped.closing_script),
    );
}

/// 既定へ戻せなかった席: ほかに席が在ればその席だけを降ろし、無ければアプリを終える。
pub fn on_seat_lost(world: &mut World, seat: GhostSeatId, reason: String) {
    release(world, seat);
    let called = crate::seat_arrival::take_stopped_call(world, seat, StopHow::Lost);
    if has_other_seat(world, seat) {
        let end = if called {
            SeatEnd::CallBooting
        } else {
            SeatEnd::Closed(None)
        };
        take_down_seat(
            world,
            seat,
            StopHow::Lost,
            CloseScope::One,
            CloseReason::System,
            end,
        );
        return;
    }
    if called {
        crate::seat_roster::update(world, |roster, dir| roster.remove_clean(dir, seat));
    }
    tracing::error!(
        event = "seat_lost_last",
        seat = %seat,
        ghost = %seat_ghost_name(world, seat),
        reason = %reason,
        "[seat_closing] 最後の席を既定へ戻せなかったのでアプリを終える"
    );
    quit_app(
        world,
        ExitOrigin::GhostFallbackFailed(ShioriFault {
            kind: ShioriFaultKind::Internal,
            reason,
        }),
    );
}

/// kanade と結線していない席の窓への Alt+F4: ほかに席が在ればその席だけを降ろし、無ければアプリを終える。
pub fn on_unwired_close(world: &mut World, seat: GhostSeatId, scope: u32) {
    if app_ending(world) {
        tracing::info!(
            event = "close_request_duplicate",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            scope,
            why = "app_ending",
            "[seat_closing] アプリの終わりの最中の閉じる指示を捨てる"
        );
        return;
    }
    close_unwired(world, seat, scope, CloseScope::One);
}

/// 背景で降ろし終えた席を汲み、後始末が失敗した席を起動中の印へ戻す（毎フレーム）。
pub(crate) fn drain_reaped(world: &mut World) {
    let Some(finished) = world
        .get_non_send_mut::<SeatReaper>()
        .map(|mut reaper| reaper.take_finished())
    else {
        return;
    };
    for done in finished {
        let folder = world.get_resource_mut::<SeatClosing>().and_then(|mut c| {
            let at = c.reaping.iter().position(|(s, _)| *s == done.seat)?;
            Some(c.reaping.remove(at).1)
        });
        if let (false, Some(folder)) = (done.ok, folder) {
            crate::seat_roster::update(world, |roster, dir| {
                roster.fall_after_down(dir, done.seat, &folder)
            });
        }
    }
}

/// アプリの終わりに、背景で降ろし中の席を `budget` の残りまで待ち、後始末に失敗した席と打ち切った席を
/// 名簿の落ちた項目として起動中の印へ戻す。名簿を書けなかった失敗を返す（記録済み）。
pub fn wait_reaping(
    world: &mut World,
    budget: areka_kanade::WaitBudget,
) -> Option<areka_sylphya::PersistFailure> {
    let mut reaper = world.remove_non_send::<SeatReaper>()?;
    let listed = world
        .get_resource_mut::<SeatClosing>()
        .map(|mut c| std::mem::take(&mut c.reaping))
        .unwrap_or_default();
    let waited = reaper.wait(budget);
    let unclean = waited
        .finished
        .iter()
        .filter(|done| !done.ok)
        .map(|done| done.seat)
        .chain(waited.cut.iter().map(|cut| cut.seat));
    let mut failed = None;
    for seat in unclean {
        let Some((_, folder)) = listed.iter().find(|(s, _)| *s == seat) else {
            continue;
        };
        if let Err(failure) = crate::seat_roster::try_update(world, |roster, dir| {
            roster.fall_after_down(dir, seat, folder)
        }) {
            failed.get_or_insert(failure);
        }
    }
    failed
}

/// 「すべて終了」で隠れている席を降ろす: 終了のイベントは知らせるだけで、返事の台本は再生しない。
fn close_hidden(world: &mut World, seat: GhostSeatId, scope: u32) {
    let others = has_other_seat(world, seat);
    tracing::info!(
        event = "close_hidden",
        seat = %seat,
        ghost = %seat_ghost_name(world, seat),
        scope,
        others,
        "[seat_closing] 隠れている席を別れの台詞なしで閉じる"
    );
    let end = if crate::seat_arrival::take_stopped_call(world, seat, StopHow::Unwired) {
        SeatEnd::CallBooting
    } else {
        SeatEnd::Closed(None)
    };
    take_down_seat(
        world,
        seat,
        StopHow::Unwired,
        CloseScope::All,
        CloseReason::UserAll { scope },
        end,
    );
    if !others {
        quit_app(world, ExitOrigin::OsClose);
    }
}

fn close_unwired(world: &mut World, seat: GhostSeatId, scope: u32, close: CloseScope) {
    let others = has_other_seat(world, seat);
    tracing::info!(
        event = "close_unwired",
        seat = %seat,
        ghost = %seat_ghost_name(world, seat),
        scope,
        all = close == CloseScope::All,
        others,
        "[seat_closing] kanade と結線していない席を閉じる"
    );
    if others {
        take_down_seat(
            world,
            seat,
            StopHow::Unwired,
            close,
            CloseReason::User { scope },
            SeatEnd::Closed(None),
        );
    } else {
        quit_app(world, ExitOrigin::OsClose);
    }
}

/// その席だけを降ろす: 1 体の終了なら周りへ知らせ、名簿を止まり方で書き、窓を閉じて席を忘れ、残りの後始末を背景へ渡す。
fn take_down_seat(
    world: &mut World,
    seat: GhostSeatId,
    how: StopHow,
    close: CloseScope,
    reason: CloseReason,
    end: SeatEnd,
) {
    if let SeatEnd::Closed(script) = &end
        && close == CloseScope::One
        && !app_ending(world)
    {
        let script = match how {
            StopHow::Handshake | StopHow::ScriptEnd | StopHow::Forced => script.as_deref(),
            StopHow::Fault | StopHow::Lost | StopHow::Unwired => None,
        };
        let refs = arrived_refs(&seat_face(world, seat), script);
        send_to_recipients(world, &[seat], "OnOtherGhostClosed", refs);
    }
    let ghost = seat_ghost_name(world, seat).to_owned();
    let folder = seat_current(world, seat).map(|c| running_folder(&c.ghost));
    let listed = ghost_seats::writes_app_scope(world, Some(seat));
    let called = matches!(end, SeatEnd::CallBooting);
    crate::seat_roster::update(world, |roster, dir| match (how, close) {
        _ if called => roster.remove_clean(dir, seat),
        (StopHow::Handshake | StopHow::Unwired, CloseScope::All) => roster.end_in_all(dir, seat),
        (StopHow::Handshake | StopHow::Unwired | StopHow::ScriptEnd, _) => {
            roster.remove_clean(dir, seat)
        }
        (StopHow::Fault | StopHow::Forced | StopHow::Lost, _) => roster.fall(dir, seat),
    });
    let session = ghost_seats::unseat(world, seat);
    if how.clean() {
        tracing::info!(event = "seat_unseated", seat = %seat, ghost = %ghost, how = ?how, folder = ?folder, clean = true, session = session.is_some(), "[seat_closing] その席だけを降ろした");
    } else {
        tracing::warn!(event = "seat_unseated", seat = %seat, ghost = %ghost, how = ?how, folder = ?folder, clean = false, session = session.is_some(), "[seat_closing] きれいに止まらなかった席を降ろした");
    }
    let Some(session) = session else {
        return;
    };
    if !world.contains_non_send::<SeatReaper>() {
        world.insert_non_send(SeatReaper::default());
    }
    world
        .non_send_mut::<SeatReaper>()
        .reap(seat, ghost, session.detach_for_reap(), reason);
    if let (true, Some(folder)) = (listed, folder) {
        world
            .get_resource_or_init::<SeatClosing>()
            .reaping
            .push((seat, folder));
    }
}

fn between_ghosts(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_non_send::<crate::ghost_session::GhostSeats>()
        .is_some_and(|seats| seats.get(seat).is_none())
        && crate::ghost_switch::switch_in_flight(world, seat).is_some()
}

fn release(world: &mut World, seat: GhostSeatId) -> Option<CloseScope> {
    let mut closing = world.get_resource_mut::<SeatClosing>()?;
    let at = closing.closing.iter().position(|e| e.seat == seat)?;
    Some(closing.closing.remove(at).scope)
}

pub(crate) fn has_other_seat(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<GhostSeatIndex>()
        .is_some_and(|index| index.in_boot_order().any(|other| other != seat))
}

/// 既定のゴーストがほかの席で動いているか。
pub(crate) fn default_elsewhere(world: &World, seat: GhostSeatId) -> bool {
    seat_running(world, DEFAULT_GHOST_FOLDER, Some(seat)).is_some()
}

pub(crate) fn forget_closing_seat(world: &mut World, seat: GhostSeatId) {
    if let Some(mut closing) = world.get_resource_mut::<SeatClosing>() {
        closing.closing.retain(|e| e.seat != seat);
    }
}

fn app_ending(world: &World) -> bool {
    world.contains_resource::<FirstExit>()
        || world
            .get_resource::<SeatClosing>()
            .is_some_and(|c| c.app_ending)
}

/// 全員の終了（「すべて終了」・アプリの終わり）の最中なら、その名前。
pub(crate) fn refusal_all(world: &World) -> Option<&'static str> {
    if app_ending(world) {
        Some("app_ending")
    } else if world
        .get_resource::<SeatClosing>()
        .is_some_and(|c| c.all.is_some())
    {
        Some("close_all")
    } else {
        None
    }
}

fn refusal(world: &World, seat: GhostSeatId) -> Option<&'static str> {
    if is_closing(world, seat) {
        Some("closing")
    } else {
        refusal_all(world)
    }
}

fn send(world: &mut World, seat: GhostSeatId, reason: CloseReason) -> bool {
    let Some(wiring) = in_seat_map_mut::<MouseWiring>(world, seat) else {
        tracing::warn!(
            event = "close_no_mouse_wiring",
            seat = %seat,
            ghost = %seat_ghost_name(world, seat),
            reason = ?reason,
            "[seat_closing] MouseWiring が無い: 終了の指示を送らず止まりかけに数えない"
        );
        return false;
    };
    wiring.send_close_request(reason);
    true
}

fn accept(
    world: &mut World,
    seat: GhostSeatId,
    reason: CloseReason,
    scope: u32,
    helper_gone_at_accept: bool,
) {
    let how = if reason.is_all() {
        CloseScope::All
    } else {
        CloseScope::One
    };
    world
        .get_resource_or_init::<SeatClosing>()
        .closing
        .push(ClosingSeat {
            seat,
            scope: how,
            helper_gone_at_accept,
        });
    tracing::info!(
        event = "close_request_accepted",
        seat = %seat,
        ghost = %seat_ghost_name(world, seat),
        scope,
        all = reason.is_all(),
        helper_gone_at_accept,
        "[seat_closing] 終了の指示を送り止まりかけに数えた"
    );
}

#[path = "seat_closing_helper_exit.rs"]
pub(crate) mod helper_exit;

#[cfg(test)]
#[path = "seat_closing_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "seat_closing_stop_tests.rs"]
pub(crate) mod stop_tests;

#[cfg(test)]
#[path = "seat_closing_switch_tests.rs"]
mod switch_tests;

#[cfg(test)]
#[path = "seat_closing_app_end_tests.rs"]
mod app_end_tests;

#[cfg(test)]
#[path = "seat_closing_whole_end_tests.rs"]
mod whole_end_tests;

#[cfg(test)]
#[path = "seat_closing_notice_tests.rs"]
mod notice_tests;

#[cfg(test)]
#[path = "seat_closing_taskbar_tests.rs"]
mod taskbar_tests;

#[cfg(test)]
#[path = "seat_running_race_tests.rs"]
mod race_tests;

#[cfg(test)]
#[path = "ghost_call_flow_tests.rs"]
mod call_flow_tests;
