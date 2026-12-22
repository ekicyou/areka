//! お座りの相手の読み直しと、ほかの窓の見張りの持ち主。
//!
//! 部品 [`OsuwariSeat`] の `target` と `last_sat` を決めるのはこのモジュールだけで（始め直しは前の値を写す）、相手の番号か矩形が
//! 変わったら `clip` も始めの値に戻す。

use bevy_ecs::prelude::*;
use tracing::{error, info, warn};
use wintf::ecs::WindowHandle;
use wintf::ecs::window::{LookRequest, OtherWindows, WatchError, WatchPlan, WindowId, WindowView};
use wintf::ecs::world::TickWaker;

use super::super::osuwari_args::OsuwariTarget;
use super::super::seat::{GhostSeatIndex, seat_ghost_name};
use super::super::seat_windows::seat_windows;
use super::osuwari_seat::sticky_parent;
use super::{
    ClipState, OsuwariSeat, SeatLinks, SeatScope, SeatTarget, TargetPick, TargetReason, needs_exe,
    pick_target,
};

/// 相手の読み直しの結果。
#[derive(Debug, Default)]
pub struct Retargeted {
    /// 相手か相手の矩形が変わった窓。
    pub windows: Vec<Entity>,
    /// 事実を読み直したフレームか。
    pub noticed: bool,
    /// 重なりの変化の知らせがあったフレームか。
    pub reordered: bool,
}

/// 見張りの状態（World に 1 つ）。
#[derive(Resource, Default)]
struct OsuwariWatch {
    /// 前に見た、相手を探すお座りの窓。
    searching: Vec<Entity>,
    /// 口が受けた計画。
    plan: WatchPlan,
    /// 知らせが無くても、次の刻みで読み直す。`searching` を空にして代えると、次の刻みまでに
    /// 探す窓が無くなったとき「変わっていない」と見えて、見張りが残る。
    stale: bool,
    /// 口が無いことを記録したか。
    unavailable_noted: bool,
    /// 登録に失敗したか。立っている間は、知らせや `stale` があっても、探す窓が変わるまで登録をやり直さない。
    failed: bool,
    /// お座りを始めたときの登録の失敗で相手を失い、まだ座り直していない窓。次の刻みで返す。
    unseated: Vec<Entity>,
}

/// 席の相の前に 1 回呼ぶ。知らせがあったか相手を探すお座りが変わったフレームだけ、相手を選び直して見張りをそろえる。
pub fn refresh_osuwari_targets(world: &mut World) -> Retargeted {
    // 読んでいる間に届いた知らせを次の刻みへ残すため、読む前に倒す。
    let notices = world
        .get_non_send::<OtherWindows>()
        .map(|port| port.take_notice())
        .unwrap_or_default();
    let mut out = Retargeted {
        reordered: notices.order,
        ..Retargeted::default()
    };
    if let Some(mut watch) = world.get_resource_mut::<OsuwariWatch>()
        && !watch.unseated.is_empty()
    {
        out.windows = std::mem::take(&mut watch.unseated);
        out.windows
            .retain(|&window| world.get::<OsuwariSeat>(window).is_some());
    }
    if is_settled(world, notices.facts) {
        return out;
    }
    let mut watch = std::mem::take(&mut *world.get_resource_or_init::<OsuwariWatch>());
    watch.stale = false;
    watch.failed = false;
    watch.searching = searchers(world).map(|s| s.window).collect();
    clear_child_targets(world);
    if watch.searching.is_empty() {
        release_watch(world, &mut watch);
    } else {
        out.noticed = world.contains_non_send::<OtherWindows>();
        if !out.noticed {
            note_unavailable(&mut watch);
        }
        for (who, window, pick) in choose_and_watch(world, &mut watch) {
            if set_target(world, who, window, pick.target, pick.reason)
                && !out.windows.contains(&window)
            {
                out.windows.push(window);
            }
        }
    }
    world.insert_resource(watch);
    out
}

/// 始めたばかりの 1 つの窓の相手を、その場で決める。
///
/// 知らせの印は倒さず、見張りは足すだけにする。全体の計画は次の刻みが作り直す。
pub(super) fn acquire_osuwari_target(world: &mut World, window: Entity) {
    let Some(who) = characters(world)
        .find(|c| c.window == window)
        .map(|c| c.who)
    else {
        return;
    };
    let Some((target, last)) = world
        .get::<OsuwariSeat>(window)
        .map(|seat| (seat.spec.target.clone(), seat.last_sat))
    else {
        return;
    };
    if target == OsuwariTarget::Fix {
        set_target(world, who, window, None, format_args!("Fix"));
        return;
    }
    let mut watch = std::mem::take(&mut *world.get_resource_or_init::<OsuwariWatch>());
    if !world.contains_non_send::<OtherWindows>() {
        note_unavailable(&mut watch);
        world.insert_resource(watch);
        return;
    }
    let mut pick = pick_target(&target, last, &look(world), who, &links(world));
    set_last(world, window, pick.last);
    let mut plan = watch.plan.clone();
    plan.foreground = true;
    plan.any_window |= needs_any_window(&target);
    plan.windows.append(&mut pick.watch);
    plan.windows.sort_unstable();
    plan.windows.dedup();
    match align_watch(world, &plan) {
        Ok(_) => {
            watch.plan = plan;
            watch.failed = false;
            watch.stale = true;
            TickWaker::new().wake();
        }
        Err(error) => {
            fail_watch(world, &mut watch, error);
            pick.target = None;
            pick.reason = TargetReason::WatchFailed;
            let all: Vec<_> = searchers(world).map(|s| (s.who, s.window)).collect();
            watch.searching = all.iter().map(|&(_, window)| window).collect();
            clear_child_targets(world);
            for (who, other) in all.into_iter().filter(|&(_, other)| other != window) {
                if set_target(world, who, other, None, TargetReason::WatchFailed)
                    && !watch.unseated.contains(&other)
                {
                    watch.unseated.push(other);
                }
            }
            if !watch.unseated.is_empty() {
                TickWaker::new().wake();
            }
        }
    }
    set_target(world, who, window, pick.target, pick.reason);
    world.insert_resource(watch);
}

fn note_unavailable(watch: &mut OsuwariWatch) {
    if !std::mem::replace(&mut watch.unavailable_noted, true) {
        warn!(
            event = "osuwari_watch_unavailable",
            "ほかの窓を読む口が無いので、相手の窓は無しとして基準の矩形に座る"
        );
    }
}

/// 探す窓が前と同じで、読み直すきっかけも無いか（座っていない間も毎フレーム通るので、確保も OS の呼び出しもしない）。
fn is_settled(world: &World, facts_noticed: bool) -> bool {
    let watch = world.get_resource::<OsuwariWatch>();
    let failed = watch.is_some_and(|w| w.failed);
    if !failed && (facts_noticed || watch.is_some_and(|w| w.stale)) {
        return false;
    }
    let before = watch.map_or(&[][..], |w| &w.searching);
    let mut count = 0;
    searchers(world).all(|s| {
        count += 1;
        before.contains(&s.window)
    }) && count == before.len()
}

/// 相手を選んで見張りをそろえる。登録を足したら、読みと登録の間の変化を拾うため 1 回だけ選び直す。
/// 登録に失敗したら全員を相手なしにする（`last` は、やり直しで戻れるように残す）。
fn choose_and_watch(
    world: &mut World,
    watch: &mut OsuwariWatch,
) -> Vec<(SeatScope, Entity, TargetPick)> {
    let mut picks = Vec::new();
    for again in [false, true] {
        picks = choose(world);
        // 選び直しの前に前面が座れない窓へ替わっても、いま選べた窓へ戻れるようにする。
        for (_, window, pick) in &picks {
            set_last(world, *window, pick.last);
        }
        let plan = plan_of(world, &picks);
        match align_watch(world, &plan) {
            Ok(added) => {
                let changed = plan != watch.plan;
                watch.plan = plan;
                if again && changed {
                    watch.stale = true;
                    TickWaker::new().wake();
                }
                if !added {
                    break;
                }
            }
            Err(error) => {
                fail_watch(world, watch, error);
                for (_, _, pick) in &mut picks {
                    pick.target = None;
                    pick.reason = TargetReason::WatchFailed;
                }
                break;
            }
        }
    }
    picks
}

/// ゴーストの窓を今の OS の事実で席の順・スコープの順に見て、相手を選ぶ。先に選んだ相手は後の選びに効く。
fn choose(world: &World) -> Vec<(SeatScope, Entity, TargetPick)> {
    let view = look(world);
    let mut links = links(world);
    searchers(world)
        .map(|s| {
            let pick = pick_target(&s.seat.spec.target, s.seat.last_sat, &view, s.who, &links);
            links.sit(s.who, pick.target.map(|t| t.id));
            (s.who, s.window, pick)
        })
        .collect()
}

/// 探す窓の全員に要る事実を読む。
fn look(world: &World) -> WindowView {
    let Some(port) = world.get_non_send::<OtherWindows>() else {
        return WindowView {
            own_process: std::process::id(),
            foreground: None,
            windows: Vec::new(),
        };
    };
    let mut titles = false;
    let mut ids = Vec::new();
    for s in searchers(world) {
        ids.extend(s.seat.last_sat);
        match s.seat.spec.target {
            OsuwariTarget::Title(_) => titles = true,
            OsuwariTarget::Handle(number) => {
                ids.extend(isize::try_from(number).map(WindowId));
            }
            OsuwariTarget::Active | OsuwariTarget::Fix => {}
        }
    }
    ids.sort_unstable();
    ids.dedup();
    let read = |ids: &[WindowId], titles| {
        port.look(LookRequest {
            ids,
            titles,
            needs_exe,
        })
    };
    if !titles {
        return read(&ids, false);
    }
    // 題名は、見えるトップレベルの窓だけと比べる。番号で名指された子の窓は、別に題名なしで読んで足す。
    let mut view = read(&[], true);
    ids.retain(|id| view.windows.iter().all(|facts| facts.id != *id));
    if !ids.is_empty() {
        let named = read(&ids, false).windows;
        view.windows
            .extend(named.into_iter().filter(|facts| ids.contains(&facts.id)));
    }
    view
}

fn plan_of(world: &World, picks: &[(SeatScope, Entity, TargetPick)]) -> WatchPlan {
    let mut windows: Vec<_> = picks
        .iter()
        .flat_map(|(_, _, pick)| pick.watch.iter().copied())
        .collect();
    windows.sort_unstable();
    windows.dedup();
    WatchPlan {
        foreground: true,
        any_window: searchers(world).any(|s| needs_any_window(&s.seat.spec.target)),
        windows,
    }
}

/// 窓の一覧の変化の知らせが要る相手の形か。
fn needs_any_window(target: &OsuwariTarget) -> bool {
    match target {
        OsuwariTarget::Title(_) | OsuwariTarget::Handle(_) => true,
        OsuwariTarget::Active | OsuwariTarget::Fix => false,
    }
}

fn align_watch(world: &mut World, plan: &WatchPlan) -> Result<bool, WatchError> {
    match world.get_non_send_mut::<OtherWindows>() {
        Some(mut port) => port.watch(plan),
        None => Ok(false),
    }
}

/// 登録の失敗を記録し、見張りを全部解く（失敗した口には、前の登録が残っている）。
fn fail_watch(world: &mut World, watch: &mut OsuwariWatch, error: WatchError) {
    log_watch_failed(error);
    watch.failed = true;
    release_watch(world, watch);
}

/// 見張りを全部解く。
fn release_watch(world: &mut World, watch: &mut OsuwariWatch) {
    watch.plan = WatchPlan::default();
    if let Err(error) = align_watch(world, &watch.plan) {
        log_watch_failed(error);
    }
}

fn log_watch_failed(error: WatchError) {
    error!(
        event = "osuwari_watch_failed",
        event_min = format!("0x{:X}", error.event_min),
        code = format!("0x{:08X}", error.code),
        "ほかの窓の知らせを登録できない"
    );
}

/// 組の子になった窓の相手を消す（古い相手が残ると、前後の順と、自分に戻る相手の判定が読む）。
fn clear_child_targets(world: &mut World) {
    let children: Vec<_> = characters(world)
        .filter(|c| {
            c.parent.is_some()
                && world
                    .get::<OsuwariSeat>(c.window)
                    .is_some_and(|s| s.target.is_some())
        })
        .map(|c| (c.who, c.window))
        .collect();
    for (who, window) in children {
        set_target(world, who, window, None, format_args!("StickyChild"));
    }
}

fn set_last(world: &mut World, window: Entity, last: Option<WindowId>) {
    if world
        .get::<OsuwariSeat>(window)
        .is_some_and(|s| s.last_sat != last)
        && let Some(mut seat) = world.get_mut::<OsuwariSeat>(window)
    {
        seat.last_sat = last;
    }
}

/// 相手が前と違うときだけ書き換えて真を返す。番号が変わったら 1 行残す（題名は書かない）。
fn set_target(
    world: &mut World,
    who: SeatScope,
    window: Entity,
    target: Option<SeatTarget>,
    reason: impl std::fmt::Debug,
) -> bool {
    let Some(before) = world.get::<OsuwariSeat>(window).map(|s| s.target) else {
        return false;
    };
    if before == target {
        return false;
    }
    if let Some(mut seat) = world.get_mut::<OsuwariSeat>(window) {
        seat.target = target;
        seat.clip = ClipState::Clear;
    }
    let id = target.map(|t| t.id);
    if id != before.map(|t| t.id) {
        info!(
            event = "osuwari_target_changed",
            seat = %who.seat,
            ghost = seat_ghost_name(world, who.seat),
            scope = who.scope,
            hwnd = id.map_or_else(|| "-".to_owned(), |id| format!("0x{:X}", id.0)),
            reason = ?reason,
            frame = ?target.map(|t| t.frame),
            "お座りの相手の窓が変わった"
        );
    }
    true
}

/// ゴーストのキャラクターの窓 1 つ。
struct Character {
    who: SeatScope,
    window: Entity,
    balloon: Option<Entity>,
    /// 窓の組の子なら、組の親。
    parent: Option<SeatScope>,
}

/// 全部の席のキャラクターの窓（席の順・スコープの順）。
fn characters(world: &World) -> impl Iterator<Item = Character> + '_ {
    world
        .get_resource::<GhostSeatIndex>()
        .into_iter()
        .flat_map(|index| index.in_boot_order())
        .filter_map(|seat| Some((seat, seat_windows(world, seat)?)))
        .flat_map(move |(seat, windows)| {
            windows.scopes().filter_map(move |scope| {
                // スコープの番号は窓の上限の内なので u32 に収まる。
                let who = SeatScope {
                    seat,
                    scope: scope as u32,
                };
                Some(Character {
                    who,
                    window: windows.char_window(scope)?,
                    balloon: windows.balloon_window(scope),
                    parent: sticky_parent(world, seat, who.scope)
                        .map(|scope| SeatScope { seat, scope }),
                })
            })
        })
}

/// 相手を探すお座りの窓 1 つ。
struct Searcher<'w> {
    who: SeatScope,
    window: Entity,
    seat: &'w OsuwariSeat,
}

/// 相手を探すお座りの窓（`fix` と組の子を除く・席の順・スコープの順）。
fn searchers(world: &World) -> impl Iterator<Item = Searcher<'_>> {
    characters(world)
        .filter(|c| c.parent.is_none())
        .filter_map(|c| {
            let seat = world.get::<OsuwariSeat>(c.window)?;
            (seat.spec.target != OsuwariTarget::Fix).then_some(Searcher {
                who: c.who,
                window: c.window,
                seat,
            })
        })
}

/// 窓の持ち主と、今の部品の相手。
fn links(world: &World) -> SeatLinks {
    let mut links = SeatLinks::default();
    for c in characters(world) {
        for window in [Some(c.window), c.balloon].into_iter().flatten() {
            if let Some(handle) = world.get::<WindowHandle>(window) {
                links.own(WindowId(handle.as_raw() as isize), c.who);
            }
        }
        match c.parent {
            Some(parent) => links.follow(c.who, parent),
            None => links.sit(
                c.who,
                world
                    .get::<OsuwariSeat>(c.window)
                    .and_then(|s| s.target)
                    .map(|t| t.id),
            ),
        }
    }
    links
}
