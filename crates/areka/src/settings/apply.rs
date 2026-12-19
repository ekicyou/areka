//! 窓からの値の検査と、共有の書きの列へ積む書きの仕事（表示倍率のバーの畳みを含む）。

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use areka_emo_atlas::{AnimationLimits, LimitKind, LimitSource, LimitsReport};
use areka_emo_present::DisplayZoom;
use areka_ghost::sylphya_wiring::ghost_asker_id;
use areka_placement::seat::GhostSeatId;
use areka_reactor::{EditSerial, IntegerEntry, MAX_EXACT_INTEGER, SettingId, SettingValue};
use areka_runtime::scaling_write::{ScalingChange, seat_scaling_sender, write_scaling};
use areka_session::ghost_session::GhostSeats;
use areka_sylphya::Kvs;
use bevy_ecs::world::World;
use tracing::warn;

use super::limits_memory::{self, KINDS, setting_id};
use super::model::{BALLOON_SYNC, ZOOM};
use super::{SettingsChangeSender, SettingsDesk, SettingsWritten, desk_mut, refresh};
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
}

/// 表示倍率の検査（MCP の `parse_zoom` と同じ `DisplayZoom::new` の範囲）。
pub(crate) fn check_zoom(value: u32) -> Result<DisplayZoom, Rejected> {
    u16::try_from(value)
        .ok()
        .and_then(DisplayZoom::new)
        .ok_or(Rejected::OutOfRange)
}

/// 上限の検査（1 以上で正確に扱える整数だけ）。
pub(crate) fn check_limit(entry: IntegerEntry) -> Result<u64, Rejected> {
    match entry {
        IntegerEntry::Value(n) if (1..=MAX_EXACT_INTEGER).contains(&n) => Ok(n),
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
        _ => Err(Rejected::Unexpected),
    }
}

/// 席の実行系の、そのゴースト自身の問い手の記憶（MCP の `set_property` と同じ取り方）。
pub(crate) fn seat_kvs(world: &World, seat: GhostSeatId) -> Option<Kvs> {
    let runtime = world.get_non_send::<GhostSeats>()?.get(seat)?.runtime()?;
    Some(
        runtime
            .sylphya_reader()
            .kvs(ghost_asker_id(&runtime.mount().shiori.dir)),
    )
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
    let write = move || {
        let outcome = write_scaling(&kvs, &sender, change);
        let _ = done.send(SettingsWritten {
            seat,
            item,
            serial: Some(serial),
            value,
            outcome,
        });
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
    let mut desk = desk_mut(world);
    let acked = desk.acked.entry(item).or_insert(serial);
    *acked = (*acked).max(serial);
    refresh(world);
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
