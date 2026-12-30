//! 主スレッドの側の土台の窓口（起こす・汲む・止める）。

use std::time::{Duration, Instant};

use areka_input::input_slot::InputSlot;
use areka_kanade::WaitBudget;
use areka_reactor::{
    Foundation, FoundationConfig, FoundationState, NotifyIconSource, PictureSource, RuntimeCheck,
    StopReport, TraySource,
};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules, SystemSet};
use bevy_ecs::world::World;
use tracing::{debug, error, info};
use wintf::ecs::Input;
use wintf::ecs::world::TickWaker;

use super::{icon_image, tooltip};

pub(crate) const START_LIMIT: Duration = Duration::from_secs(10);
/// 通常の終了の道の待ちの上限（OS のセッションの終了の道は渡された予算の残り）。
pub(crate) const STOP_LIMIT: Duration = Duration::from_secs(3);

const TRAY_ICO: &[u8] = include_bytes!("../../icon/tray.ico");
/// `icon/README.md` の資源の番号の表の、通知領域用のアイコンの組。
const TRAY_ICON_GROUP: u16 = 2;

/// 汲む系の組。土台の結果を読む系はこの組の後に並べる。
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ReactorPumped;

/// 土台の取っ手を持つ World の `NonSend` の資源（プロセスに 1 つ・席にもゴーストにも結ばない）。
pub(crate) struct ReactorDesk {
    foundation: Foundation,
    start_deadline: Instant,
}

impl ReactorDesk {
    pub(crate) fn foundation(&mut self) -> &mut Foundation {
        &mut self.foundation
    }

    /// 予算の残りまで止める答えを待ち、答えを記録する。
    pub(crate) fn stop(&mut self, budget: WaitBudget) {
        let remaining = budget.limit.saturating_sub(budget.started.elapsed());
        record_stop(self.foundation.stop(remaining));
    }
}

/// 土台を起こして資源に置く。起動の上限の時刻で刻みが回るよう起床を預ける。
pub(crate) fn install(world: &mut World, runtime_check: RuntimeCheck) {
    let foundation = Foundation::start(config(runtime_check));
    let start_deadline = Instant::now() + START_LIMIT;
    world.insert_non_send(ReactorDesk {
        foundation,
        start_deadline,
    });
    TickWaker::new().wake_after(START_LIMIT);
}

/// 汲む系を `Input` 段へ足す。
pub(crate) fn register(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        pump.in_set(ReactorPumped)
            .in_set(InputSlot::BeforeChoiceDrain)
            .after(crate::settings::collect_written),
    );
}

/// 届いた知らせを帳簿に通す（資源が無ければ何もしない）。
pub(crate) fn pump(world: &mut World) {
    let Some(mut desk) = world.get_non_send_mut::<ReactorDesk>() else {
        return;
    };
    let now = Instant::now();
    desk.foundation.pump(now);
    // TickWaker keeps only the earliest wake and drops it once fired, so re-arm while starting.
    if desk.foundation.state() == FoundationState::Starting {
        TickWaker::new().wake_after(desk.start_deadline.saturating_duration_since(now));
    }
    tooltip::mark_availability(world);
}

/// 資源が在れば止める。終了コードにも起動中の印にも触れない。
pub(crate) fn stop(world: &mut World, budget: WaitBudget) {
    if let Some(mut desk) = world.get_non_send_mut::<ReactorDesk>() {
        desk.stop(budget);
        tooltip::report_stopped(world);
    }
}

fn record_stop(report: StopReport) {
    match report {
        StopReport::Stopped { waited } => info!(
            event = "reactor_stop",
            waited_ms = waited.as_millis() as u64,
            "[reactor::desk::stop] reactor thread stopped"
        ),
        StopReport::TimedOut { waited, limit } => error!(
            event = "reactor_stop_timeout",
            waited_ms = waited.as_millis() as u64,
            limit_ms = limit.as_millis() as u64,
            "[reactor::desk::stop] reactor thread did not stop within the limit"
        ),
        StopReport::NothingToStop => debug!(
            event = "reactor_stop",
            "[reactor::desk::stop] no reactor thread to stop"
        ),
    }
}

fn config(runtime_check: RuntimeCheck) -> FoundationConfig {
    FoundationConfig {
        notify_icon: NotifyIconSource {
            ico_bytes: TRAY_ICO,
            ico_path: std::env::temp_dir()
                .join("areka")
                .join(format!("notify-icon-{}.ico", std::process::id())),
            tooltip: "areka".to_owned(),
        },
        tray: TraySource {
            standard_icon: TRAY_ICON_GROUP,
            decode: icon_image::decode,
        },
        menu_pictures: PictureSource {
            resolve: |dir, written| icon_image::resolve(dir, written).map_err(Into::into),
            decode: icon_image::decode,
        },
        runtime_check,
        start_limit: START_LIMIT,
    }
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
