//! 窓からの値の検査と、共有の書きの列へ積む書きの仕事（表示倍率のバーの畳みを含む）。

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use areka_emo_atlas::{AnimationLimits, LimitKind, LimitSource, LimitsReport};
use areka_emo_present::DisplayZoom;
use areka_ghost::OutsideWriteTicket;
use areka_ghost::sylphya_wiring::ghost_asker_id;
use areka_placement::display_scaling::seat_display_scaling;
use areka_placement::seat::GhostSeatId;
use areka_reactor::{EditSerial, IntegerEntry, MAX_INTEGER_ENTRY, SettingId, SettingValue};
use areka_runtime::scaling_write::{ScalingChange, seat_scaling_sender, write_scaling};
use areka_session::ghost_session::GhostSeats;
use areka_sylphya::{Kvs, WriteOutcome};
use bevy_ecs::world::World;
use tracing::{error, info, warn};

use super::limits_memory::{self, KINDS, setting_id};
use super::model::{BALLOON_SYNC, KEEP_DAYS, RAISE_ON_TALK, ZOOM};
use super::{
    Answer, SettingsChangeSender, SettingsDesk, SettingsWritten, desk_mut, log_keep, raise_on_talk,
    refresh,
};
use crate::write_queue::{self, Job};

/// 窓からの値を書かない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rejected {
    OutOfRange,
    NotInteger,
    EnvSet(&'static str),
    /// 項目と値の種類が合わない・出している席が無い（窓が送らない組）。
    Unexpected,
}

/// 書く値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Write {
    Scaling(ScalingChange),
    Limit(LimitKind, u64),
    KeepDays(u64),
    RaiseOnTalk(bool),
}

/// 表示倍率の検査（MCP の `parse_zoom` と同じ `DisplayZoom::new` の範囲）。
pub(crate) fn check_zoom(value: u32) -> Result<DisplayZoom, Rejected> {
    u16::try_from(value)
        .ok()
        .and_then(DisplayZoom::new)
        .ok_or(Rejected::OutOfRange)
}

/// 上限と残す日数の検査（1 以上で `MAX_INTEGER_ENTRY` 以下の整数だけ）。
pub(crate) fn check_limit(entry: IntegerEntry) -> Result<u64, Rejected> {
    match entry {
        IntegerEntry::Value(n) if (1..=MAX_INTEGER_ENTRY).contains(&n) => Ok(n),
        IntegerEntry::Value(_) => Err(Rejected::OutOfRange),
        IntegerEntry::NotInteger => Err(Rejected::NotInteger),
    }
}

fn plan(item: SettingId, value: &SettingValue, limits: &LimitsReport) -> Result<Write, Rejected> {
    if let Some(kind) = KINDS.into_iter().find(|kind| setting_id(*kind) == item) {
        let SettingValue::Integer(entry) = value else {
            return Err(Rejected::Unexpected);
        };
        let source = match kind {
            LimitKind::Frames => limits.frames.source,
            LimitKind::Pixels => limits.pixels.source,
            LimitKind::TotalPixels => limits.total_pixels.source,
        };
        if let LimitSource::Env(name) = source {
            return Err(Rejected::EnvSet(name));
        }
        return check_limit(*entry).map(|n| Write::Limit(kind, n));
    }
    match (item, value) {
        (ZOOM, SettingValue::Slider(v)) => {
            check_zoom(*v).map(|zoom| Write::Scaling(ScalingChange::Shell(zoom)))
        }
        (BALLOON_SYNC, SettingValue::Toggle(on)) => {
            Ok(Write::Scaling(ScalingChange::BalloonSync(*on)))
        }
        (RAISE_ON_TALK, SettingValue::Toggle(on)) => Ok(Write::RaiseOnTalk(*on)),
        (KEEP_DAYS, SettingValue::Integer(entry)) => check_limit(*entry).map(Write::KeepDays),
        _ => Err(Rejected::Unexpected),
    }
}

/// 席の記憶の口。持っている間は、そのゴーストを降ろす側が記憶を閉じるのを上限つきで待つ。
pub(crate) struct SeatKvs {
    kvs: Kvs,
    _pending: OutsideWriteTicket,
}

impl std::ops::Deref for SeatKvs {
    type Target = Kvs;

    fn deref(&self) -> &Kvs {
        &self.kvs
    }
}

/// 席の実行系の、そのゴースト自身の問い手の記憶（MCP の `set_property` と同じ取り方）。
pub(crate) fn seat_kvs(world: &World, seat: GhostSeatId) -> Option<SeatKvs> {
    let runtime = world.get_non_send::<GhostSeats>()?.get(seat)?.runtime()?;
    Some(SeatKvs {
        kvs: runtime
            .sylphya_reader()
            .kvs(ghost_asker_id(&runtime.mount().shiori.dir)),
        _pending: runtime.outside_write_ticket(),
    })
}

/// 窓で値が変わった知らせ。検査して書きの仕事を積み、書かないときはその番号を受けて窓を覚えた値へ戻す。
pub(crate) fn on_changed(
    world: &mut World,
    item: SettingId,
    value: SettingValue,
    serial: EditSerial,
) {
    let shown = world
        .get_non_send::<SettingsDesk>()
        .and_then(|desk| desk.shown);
    let planned = shown
        .ok_or(Rejected::Unexpected)
        .and_then(|seat| Ok((seat, plan(item, &value, &AnimationLimits::report())?)));
    let (seat, write) = match planned {
        Ok(planned) => planned,
        Err(why) => {
            warn!(
                event = "setting_rejected",
                item = item.0,
                value = ?value,
                reason = ?why,
                "[settings] 受け付けられない値なので書かず、窓を覚えた値へ戻します"
            );
            return acknowledge(world, item, serial);
        }
    };
    let done = desk_mut(world).written_tx.clone();
    let job = match write {
        Write::Scaling(change) => scaling_job(world, seat, item, value, serial, change, done),
        Write::Limit(kind, n) => limits_memory::write_job(world, seat, kind, n, Some(serial), done),
        Write::KeepDays(days) => log_keep::write_job(world, seat, days, Some(serial), done),
        Write::RaiseOnTalk(on) => raise_on_talk::write_job(world, seat, on, serial, done),
    };
    // 積めないときの error! は書きの列が残す。
    if !job.is_some_and(|job| write_queue::push(world, job).is_ok()) {
        acknowledge(world, item, serial);
    }
}

fn scaling_job(
    world: &mut World,
    seat: GhostSeatId,
    item: SettingId,
    value: SettingValue,
    serial: EditSerial,
    change: ScalingChange,
    done: SettingsChangeSender,
) -> Option<Job> {
    let Some(kvs) = seat_kvs(world, seat) else {
        warn!(
            event = "setting_write_unavailable",
            item = item.0,
            seat = seat.get(),
            "[settings] 出しているゴーストの記憶が無いので、表示倍率を書きません"
        );
        return None;
    };
    let sender = seat_scaling_sender(world, seat);
    let scaling = seat_display_scaling(world, seat);
    let before = match change {
        ScalingChange::Shell(_) => SettingValue::Slider(scaling.shell.percent().into()),
        ScalingChange::BalloonSync(_) => SettingValue::Toggle(scaling.balloon_sync),
    };
    let write = move || {
        let answer = Answer::new(
            done,
            SettingsWritten {
                seat,
                item,
                serial: Some(serial),
                before: Some(before),
                value,
                outcome: None,
            },
        );
        answer.send(write_scaling(&kvs, &sender, change));
    };
    Some(match change {
        ScalingChange::Shell(_) => {
            let latest = Arc::clone(desk_mut(world).latest_zoom.entry(seat).or_default());
            collapsed(&latest, serial, write)
        }
        ScalingChange::BalloonSync(_) => Box::new(write),
    })
}

/// バーの書きを、後から同じ席へ積んだ書きが在れば走るときに書かずに抜ける仕事にする。
fn collapsed(
    latest: &Arc<AtomicU64>,
    serial: EditSerial,
    write: impl FnOnce() + Send + 'static,
) -> Job {
    latest.fetch_max(serial.0, Ordering::Release);
    let latest = Arc::clone(latest);
    Box::new(move || {
        if latest.load(Ordering::Acquire) <= serial.0 {
            write();
        }
    })
}

/// その番号を受けたことにして、開いていれば窓を覚えた値へ戻す。
fn acknowledge(world: &mut World, item: SettingId, serial: EditSerial) {
    desk_mut(world).ack(item, serial);
    settle_if_answered(world, item);
    refresh(world);
}

/// 窓の外（MCP）で書けた表示倍率を窓口へ返す知らせ（番号と前の値なし）。
pub(crate) fn written_outside(seat: GhostSeatId, change: ScalingChange) -> SettingsWritten {
    let (item, value) = match change {
        ScalingChange::Shell(zoom) => (ZOOM, SettingValue::Slider(zoom.percent().into())),
        ScalingChange::BalloonSync(on) => (BALLOON_SYNC, SettingValue::Toggle(on)),
    };
    SettingsWritten {
        seat,
        item,
        serial: None,
        before: None,
        value,
        outcome: Some(WriteOutcome::Written),
    }
}

/// 席の表示倍率のバーの書けたを畳んだもの（区切りで 1 行の記録にする）。
pub(super) struct ZoomAdjustment {
    seat: GhostSeatId,
    before: SettingValue,
    last: SettingValue,
}

/// バーを動かし終えた知らせ（畳む途中の値が無ければ何もしない）。
pub(crate) fn on_settled(world: &mut World, item: SettingId) {
    if item == ZOOM {
        desk_mut(world).zoom_settling = true;
        settle_if_answered(world, ZOOM);
    }
}

/// 動かし終えた後で、出している席の最後に積んだバーの書きが答え済みなら 1 行にする。
fn settle_if_answered(world: &mut World, item: SettingId) {
    let Some(desk) = world.get_non_send::<SettingsDesk>() else {
        return;
    };
    // 動かし終えたの知らせは、最後のバーの書けたより先に届くことがある。
    let answered = || {
        let latest = desk
            .shown
            .and_then(|seat| desk.latest_zoom.get(&seat))
            .map_or(0, |latest| latest.load(Ordering::Acquire));
        desk.acked.get(&ZOOM).map_or(0, |acked| acked.0) >= latest
    };
    if item == ZOOM && desk.zoom_settling && answered() {
        flush_zoom(world);
    }
}

/// 畳んだ表示倍率の書けたを 1 行の記録にする。
pub(super) fn flush_zoom(world: &mut World) {
    let Some(adjustment) = world
        .get_non_send_mut::<SettingsDesk>()
        .and_then(|mut desk| {
            desk.zoom_settling = false;
            desk.zoom_adjustment.take()
        })
    else {
        return;
    };
    log_changed(
        world,
        ZOOM,
        adjustment.seat,
        &adjustment.before,
        &adjustment.last,
    );
}

fn log_changed(
    world: &World,
    item: SettingId,
    seat: GhostSeatId,
    before: &SettingValue,
    after: &SettingValue,
) {
    info!(
        event = "setting_changed",
        item = item.0,
        ghost = super::ghost_name(world, seat),
        seat = seat.get(),
        before = ?before,
        after = ?after,
        "[settings] 設定の窓で変えた値を覚えました"
    );
}

/// 書きの仕事の答えを記録し、窓からの書きなら受けた番号を進める（窓の外からの書きは送り直すだけ）。
pub(super) fn on_written(world: &mut World, written: SettingsWritten) {
    let SettingsWritten {
        seat,
        item,
        serial,
        before,
        value,
        outcome,
    } = written;
    let (Some(serial), Some(before)) = (serial, before) else {
        return;
    };
    match outcome {
        Some(WriteOutcome::Written) if item == ZOOM => fold_zoom(world, seat, before, value),
        Some(WriteOutcome::Written) => {
            flush_zoom(world);
            log_changed(world, item, seat, &before, &value);
        }
        Some(WriteOutcome::Withheld) => warn!(
            event = "setting_withheld",
            item = item.0,
            ghost = super::ghost_name(world, seat),
            seat = seat.get(),
            value = ?value,
            "[settings] 読み取りだけで起動しているので、設定の窓の値を書きませんでした"
        ),
        // 記憶の書き込みの失敗の決まり（sylphya の致命の道）に任せ、ここでは記録だけ。
        Some(failed) => error!(
            event = "setting_write_failed",
            item = item.0,
            ghost = super::ghost_name(world, seat),
            seat = seat.get(),
            value = ?value,
            outcome = ?failed,
            "[settings] 設定の窓の値を書けませんでした"
        ),
        None => error!(
            event = "setting_write_lost",
            item = item.0,
            ghost = super::ghost_name(world, seat),
            seat = seat.get(),
            value = ?value,
            "[settings] 設定の窓の値の書きの仕事が答えずに消えました"
        ),
    }
    desk_mut(world).ack(item, serial);
    settle_if_answered(world, item);
}

fn fold_zoom(world: &mut World, seat: GhostSeatId, before: SettingValue, last: SettingValue) {
    let other_seat = world
        .get_non_send::<SettingsDesk>()
        .and_then(|desk| desk.zoom_adjustment.as_ref())
        .is_some_and(|adjustment| adjustment.seat != seat);
    if other_seat {
        flush_zoom(world);
    }
    let mut desk = desk_mut(world);
    match &mut desk.zoom_adjustment {
        Some(adjustment) => adjustment.last = last,
        None => desk.zoom_adjustment = Some(ZoomAdjustment { seat, before, last }),
    }
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
