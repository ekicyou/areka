//! 通知領域にアイコンを 1 つ出し、右クリックの知らせで、遅らせてメニューを開くか前面を戻す筋書き（確かめの走りでだけ起きる）。

use std::time::Instant;

use areka_reactor::{Foundation, IconId, Notice, PendingOutcome, ScreenPoint, TrayIcon};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use tracing::info;
use wintf::ecs::Input;
use wintf::ecs::world::TickWaker;

use super::desk::{ReactorDesk, ReactorPumped, pump};
use super::env::{TrayTrialSpec, TrialScenario};
use super::trial::{description, record_outcome};

const TRAY_ICON: IconId = IconId(1);
const TRAY_TIP: &str = "areka reactor tray trial";
const TRAY_LABEL: &str = "tray-trial";

/// 遅らせた時刻に行う仕事。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Open,
    Release,
}

/// 右クリックの知らせから仕事を決める純粋な状態機械。
#[derive(Debug)]
struct TrayScript {
    spec: TrayTrialSpec,
    due: Option<(Instant, ScreenPoint)>,
    menu_open: bool,
}

impl TrayScript {
    fn new(spec: TrayTrialSpec) -> Self {
        Self {
            spec,
            due: None,
            menu_open: false,
        }
    }

    /// 右クリックを受ける。遅らせている間と開いている間は受けない。受けたら真。
    fn on_menu(&mut self, at: ScreenPoint, now: Instant) -> bool {
        if self.due.is_some() || self.menu_open {
            return false;
        }
        self.due = Some((now + self.spec.delay, at));
        true
    }

    /// 遅らせた時刻を過ぎていれば仕事とその点を返す。
    fn poll(&mut self, now: Instant) -> Option<(Act, ScreenPoint)> {
        let (_, at) = self.due.filter(|(due, _)| now >= *due)?;
        self.due = None;
        self.menu_open = self.spec.open;
        Some((
            if self.spec.open {
                Act::Open
            } else {
                Act::Release
            },
            at,
        ))
    }

    fn wake_at(&self) -> Option<Instant> {
        self.due.map(|(due, _)| due)
    }

    fn closed(&mut self) {
        self.menu_open = false;
    }
}

/// 筋書きの資源（状態機械と開いているメニューの受け口）。
struct TrayRun {
    script: TrayScript,
    pending: Option<PendingOutcome>,
}

/// 指定が在るときだけ、アイコンを頼み、知らせを最初に取り出す系を汲む系の組の中に足す。
pub(crate) fn install(world: &mut World, tray: Option<TrayTrialSpec>) {
    let Some(spec) = tray else {
        return;
    };
    if let Some(mut desk) = world.get_non_send_mut::<ReactorDesk>() {
        desk.foundation().set_icon(
            TRAY_ICON,
            TrayIcon {
                tip: TRAY_TIP.to_owned(),
                label: TRAY_LABEL.to_owned(),
                image: None,
            },
        );
    }
    world.insert_non_send(TrayRun {
        script: TrayScript::new(spec),
        pending: None,
    });
    // Running inside the pumped set puts this ahead of every reader ordered after that set.
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, run.in_set(ReactorPumped).after(pump));
}

fn run(world: &mut World) {
    let Some(mut tray) = world.remove_non_send::<TrayRun>() else {
        return;
    };
    if let Some(mut desk) = world.get_non_send_mut::<ReactorDesk>() {
        tray.tick(desk.foundation(), Instant::now());
    }
    world.insert_non_send(tray);
}

impl TrayRun {
    fn tick(&mut self, foundation: &mut Foundation, now: Instant) {
        for notice in foundation.take_notices() {
            let accepted = match notice {
                Notice::IconMenu { at, .. } => self.script.on_menu(at, now),
                _ => false,
            };
            record_notice(&notice, accepted);
        }
        if let Some((act, at)) = self.script.poll(now) {
            record_due(act, at);
            match act {
                Act::Open => {
                    self.pending = Some(foundation.open(at, description(TrialScenario::Cycle)))
                }
                Act::Release => foundation.release_foreground(),
            }
        }
        if let Some(outcome) = self.pending.as_mut().and_then(PendingOutcome::take) {
            record_outcome(&outcome);
            self.pending = None;
            self.script.closed();
        }
        if let Some(due) = self.script.wake_at() {
            TickWaker::new().wake_after(due.saturating_duration_since(now));
        }
    }
}

const NOTICE_EVENT: &str = "reactor_trial_notice";

/// 取り出した知らせを 1 件ずつ残す（`accepted` は右クリックのときだけ載せる）。
fn record_notice(notice: &Notice, accepted: bool) {
    match notice {
        Notice::IconMenu { id, at } => info!(
            event = NOTICE_EVENT,
            kind = "menu",
            id = id.0,
            x = at.x,
            y = at.y,
            accepted,
            "[reactor::trial_tray] icon menu notice"
        ),
        Notice::IconActivated { id } => info!(
            event = NOTICE_EVENT,
            kind = "activate",
            id = id.0,
            "[reactor::trial_tray] icon activated notice"
        ),
        Notice::CloseRequested { window } => info!(
            event = NOTICE_EVENT,
            kind = "close",
            window = ?window,
            "[reactor::trial_tray] close requested notice"
        ),
    }
}

fn record_due(act: Act, at: ScreenPoint) {
    info!(
        event = "reactor_trial_tray_due",
        action = match act {
            Act::Open => "open",
            Act::Release => "release",
        },
        x = at.x,
        y = at.y,
        "[reactor::trial_tray] delayed answer to the icon menu"
    );
}

#[cfg(test)]
#[path = "trial_tray_tests.rs"]
mod tests;
