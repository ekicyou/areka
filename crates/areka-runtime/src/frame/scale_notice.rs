//! 倍率の変わりの相。
//!
//! 表示層が表示成立点で積んだ [`ScaleChange`] を取り出し、スコープの倍率の表を書き、変わった窓ごとに
//! `OnShellScaling`／`OnBalloonScaling` を送る。判断は純粋な計画 [`plan_scale_notices`] にだけ置き、
//! 書き込みと送出の殻は計画をそのまま実行する。

use std::collections::{BTreeMap, HashSet};
use std::sync::mpsc::Sender;

use areka_emo_present::{AppliedScale, DisplayZoom, ScaleChange, TargetId};
use areka_interface::seat_ghost::seat_kanade;
use areka_interface::swap_board::withholds_events;
use areka_kanade::{KanadeMsg, ShioriMethod};
use areka_placement::display_scaling::seat_display_scaling;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;
use tracing::{debug, info, warn};

use super::RuntimeWiring;
use super::display_scaling::note_capped;
use crate::scope_scale::{percent_text, scaling_text};
use crate::target_map::{TargetWindow, target_scope};

/// テストだけが入れる送り先（本番は入れない＝置き場のゴーストの kanade へ送る）。
#[derive(Resource, Clone)]
pub struct ScaleEventSeam(pub Sender<KanadeMsg>);

/// 倍率の変わりの相（毎フレームの並びの最後）。記録が無いフレームはすぐ戻る。
///
/// 表を全部書いてから、イベントを計画の順に汎用の入口（`RaiseEvent`・GET）で送る。応答の台本の
/// `\![get,property]` が変わった後の値を読むためである。送れないときも表は書いたまま。
pub(super) fn run_scale_notice_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &World) {
    let changes = wiring.presenter.take_scale_changes();
    if changes.is_empty() {
        return;
    }
    note_scale_caps(&mut wiring.capped, seat, world, &changes);
    let plan = plan_scale_notices(&changes);
    for &(scope, window, value) in &plan.writes {
        wiring.scope_scale.set(scope, window, value);
        debug!(
            event = "scope_scale_table_updated",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            window = ?window,
            scaling = %scaling_text(value.ratio, value.tag),
            dpi = ?value.dpi_x,
            "スコープの倍率の表を書いた"
        );
    }
    if plan.events.is_empty() {
        return;
    }
    raise_scale_events(world, seat, plan.events);
}

/// 記録の窓について、合計の上限で下げ始めたかを記録する（起動のときから下げている窓もここで拾う）。
pub(super) fn note_scale_caps(
    capped: &mut HashSet<TargetId>,
    seat: GhostSeatId,
    world: &World,
    changes: &[ScaleChange],
) {
    let scaling = seat_display_scaling(world, seat);
    let shown: Vec<(TargetId, DisplayZoom, u32)> = changes
        .iter()
        .filter_map(|change| {
            let dpi = u32::from(change.after.dpi_x?);
            let (scope, window) = target_scope(change.target);
            let zooms = scaling.zooms(scope);
            let zoom = match window {
                TargetWindow::Shell => zooms.shell,
                TargetWindow::Balloon => zooms.balloon,
            };
            Some((change.target, zoom, dpi))
        })
        .collect();
    note_capped(capped, seat, world, &shown);
}

fn raise_scale_events(world: &World, seat: GhostSeatId, events: Vec<ScaleEvent>) {
    if withholds_events(world, seat) {
        for event in &events {
            info!(
                event = "ghost_swap_event_withheld",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                name = event.id,
                "[ghost_swap] 席へのイベントを止めているので倍率の変わりのイベントを送らない（表は書いた）"
            );
        }
        return;
    }
    let kanade = match world.get_resource::<ScaleEventSeam>() {
        Some(seam) => Some(seam.0.clone()),
        None => seat_kanade(world, seat).cloned(),
    };
    for event in events {
        let (id, scope) = (event.id, event.scope);
        let (after, before) = (event.references[0].clone(), event.references[1].clone());
        let msg = KanadeMsg::RaiseEvent {
            id: id.to_string(),
            references: event.references,
            method: ShioriMethod::Get,
            reply: None,
        };
        if kanade.as_ref().is_some_and(|tx| tx.send(msg).is_ok()) {
            info!(
                event = "scale_event_raised",
                seat = %seat,
                id,
                scope,
                before = %before,
                after = %after,
                "倍率の変わりのイベントを送った"
            );
        } else {
            warn!(
                event = "scale_event_not_sent",
                seat = %seat,
                id, scope, "kanade が居ないので倍率の変わりのイベントを送れない（表は書いた）"
            );
        }
    }
}

/// 送る 1 件のイベント（名前・スコープ・Reference0〜4）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ScaleEvent {
    /// `"OnShellScaling"` か `"OnBalloonScaling"`。
    pub id: &'static str,
    pub scope: u32,
    /// 後・前・後・前・スコープ番号の 5 つ（横と縦は同じ数）。
    pub references: Vec<String>,
}

/// 1 フレームの計画（表への書き込みと送るイベント・どちらも `TargetId` の昇順）。
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ScaleNoticePlan {
    pub writes: Vec<(u32, TargetWindow, AppliedScale)>,
    pub events: Vec<ScaleEvent>,
}

/// 記録の列から計画を作る（純粋）。
///
/// target ごとに最初の `before`・最後の `after` へ畳み、`TargetId` の昇順（スコープの若い順・同じ
/// スコープはシェル → バルーン）に並べる。書き込みは target ごとに 1 つ、イベントは `before` があり
/// 前後の百分率の文字が違うときだけ 1 つ（初めて決まった・DPI だけ違う・元に戻ったは送らない）。
pub(super) fn plan_scale_notices(changes: &[ScaleChange]) -> ScaleNoticePlan {
    let mut folded: BTreeMap<u32, (Option<AppliedScale>, AppliedScale)> = BTreeMap::new();
    for change in changes {
        folded
            .entry(change.target.0)
            .and_modify(|(_, after)| *after = change.after)
            .or_insert((change.before, change.after));
    }
    let mut plan = ScaleNoticePlan::default();
    for (target, (before, after)) in folded {
        let (scope, window) = target_scope(areka_emo_present::TargetId(target));
        plan.writes.push((scope, window, after));
        let Some(before) = before else { continue };
        let (before, after) = (percent_text(before.ratio), percent_text(after.ratio));
        if before == after {
            continue;
        }
        let id = match window {
            TargetWindow::Shell => "OnShellScaling",
            TargetWindow::Balloon => "OnBalloonScaling",
        };
        plan.events.push(ScaleEvent {
            id,
            scope,
            references: vec![
                after.clone(),
                before.clone(),
                after,
                before,
                scope.to_string(),
            ],
        });
    }
    plan
}

#[cfg(test)]
#[path = "scale_notice_tests.rs"]
mod tests;
