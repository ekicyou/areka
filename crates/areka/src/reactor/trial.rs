//! 土台を確かめる最小の消費者（確かめの走りでだけ起きる）。

use std::time::{Duration, Instant};

use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_reactor::{
    Foundation, FoundationState, ItemId, MenuDescription, MenuEntry, MenuItemDescription,
    MenuLabel, Outcome, PartDescription, PendingOutcome, PopupBounds, ScreenPoint, ScreenRect,
    SubmenuDescription, TooltipDescription,
};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use tracing::{info, warn};
use wintf::ecs::Input;
use wintf::ecs::world::TickWaker;

use super::desk::{ReactorDesk, ReactorPumped};
use super::env::{TrialScenario, TrialSpec};

const TRIAL_ITEM: ItemId = ItemId(1);
const TRIAL_LABEL: &str = "areka reactor trial";
const CYCLE_ROUNDS: usize = 20;
/// 短い文・3 行の文・切れ目の無い長い文・作業域の高さを越える文。
const TOOLTIP_TEXTS: usize = 4;
const CYCLE_OPEN_LIMIT: Duration = Duration::from_secs(10);
const CYCLE_CLOSE_AFTER: Duration = Duration::from_millis(200);
const PICK_CLOSE_AFTER: Duration = Duration::from_secs(30);
const BLOCK_FOR: Duration = Duration::from_millis(700);
/// 1 回目の窓が開いた後に 2 回目の頼みを届かせる間（窓が開いたことは筋書きから見えない）。
const INFO_SECOND_AFTER: Duration = CYCLE_OPEN_LIMIT;
const TOOLTIP_STAY: Duration = Duration::from_secs(70);
const TOOLTIP_CYCLE_STAY: Duration = Duration::from_secs(2);
/// 出し入れの間に、押して開いたメニューを閉じるための間。
const TOOLTIP_CYCLE_REST: Duration = Duration::from_secs(2);
/// 1 回目を出す前に、areka の起動が前面を取り終えるのを待つ間。
const TOOLTIP_CYCLE_LEAD: Duration = Duration::from_secs(5);
/// 点の周りの、ツールチップが避ける正方形の半分の辺（物理の画素）。
const TOOLTIP_AVOID: i32 = 16;
const README_TAG: &str = "trial:readme";

/// 筋書きが系に頼む仕事。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Open,
    Close,
    /// 主スレッドを塞ぐ。
    Block(Duration),
    BlockBegin,
    BlockEnd,
}

/// 筋書きを 1 回進めた出力。
#[derive(Debug, Default, PartialEq, Eq)]
struct Step {
    acts: Vec<Act>,
    wake_at: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    /// 開いた知らせを待つ。`give_up_at` を過ぎたら、開かなかったと記録して閉じる。
    Opening {
        give_up_at: Instant,
    },
    /// 開いて答えを待つ。`close_at` を過ぎたら閉じる。
    Open {
        close_at: Instant,
    },
    /// 閉じる仕事を送り、答えを待つ。
    Closing,
    /// 次を開くまで間を空ける。
    Resting {
        until: Instant,
    },
    Done,
}

/// 筋書きの進め方の純粋な状態機械。
#[derive(Debug)]
struct TrialScript {
    scenario: TrialScenario,
    phase: Phase,
    rounds: usize,
    led: bool,
}

impl TrialScript {
    fn new(scenario: TrialScenario) -> Self {
        Self {
            scenario,
            phase: Phase::Idle,
            rounds: 0,
            led: false,
        }
    }

    fn finished(&self) -> bool {
        self.phase == Phase::Done
    }

    fn advance(
        &mut self,
        state: &FoundationState,
        outcome: Option<&Outcome>,
        now: Instant,
    ) -> Step {
        if let Some(outcome) = outcome {
            self.rounds += 1;
            let ends = matches!(outcome, Outcome::Unavailable(_) | Outcome::Stopped);
            self.phase = if ends || self.rounds >= self.rounds_wanted() {
                Phase::Done
            } else if self.scenario == TrialScenario::TooltipCycle {
                Phase::Resting {
                    until: now + TOOLTIP_CYCLE_REST,
                }
            } else {
                Phase::Idle
            };
        }
        if matches!(self.phase, Phase::Resting { until } if now >= until) {
            self.phase = Phase::Idle;
        }
        match self.phase {
            Phase::Resting { until } => Step {
                acts: Vec::new(),
                wake_at: Some(until),
            },
            Phase::Done | Phase::Closing => Step::default(),
            Phase::Idle if *state == FoundationState::Starting => Step::default(),
            Phase::Idle
                if self.scenario == TrialScenario::TooltipCycle
                    && !self.led
                    && *state == FoundationState::Usable =>
            {
                self.led = true;
                let until = now + TOOLTIP_CYCLE_LEAD;
                self.phase = Phase::Resting { until };
                Step {
                    acts: Vec::new(),
                    wake_at: Some(until),
                }
            }
            Phase::Idle => match self.scenario {
                TrialScenario::Block => {
                    self.phase = Phase::Closing;
                    Step {
                        acts: vec![
                            Act::BlockBegin,
                            Act::Open,
                            Act::Block(BLOCK_FOR),
                            Act::Close,
                            Act::Block(BLOCK_FOR),
                            Act::BlockEnd,
                        ],
                        wake_at: None,
                    }
                }
                TrialScenario::Cycle | TrialScenario::Tooltip | TrialScenario::TooltipCycle => {
                    let give_up_at = now + CYCLE_OPEN_LIMIT;
                    self.phase = Phase::Opening { give_up_at };
                    Step {
                        acts: vec![Act::Open],
                        wake_at: Some(give_up_at),
                    }
                }
                TrialScenario::Pick
                | TrialScenario::Probe
                | TrialScenario::Info
                | TrialScenario::Readme
                | TrialScenario::Settings => {
                    let close_at = now + self.close_after();
                    self.phase = Phase::Open { close_at };
                    Step {
                        acts: vec![Act::Open],
                        wake_at: Some(close_at),
                    }
                }
            },
            Phase::Opening { give_up_at } if now >= give_up_at => {
                warn!(
                    event = "reactor_trial_not_opened",
                    round = self.rounds + 1,
                    limit_ms = CYCLE_OPEN_LIMIT.as_millis() as u64,
                    "[reactor::trial] part did not open within the limit, closing it"
                );
                self.phase = Phase::Closing;
                Step {
                    acts: vec![Act::Close],
                    wake_at: None,
                }
            }
            Phase::Opening { give_up_at } => Step {
                acts: Vec::new(),
                wake_at: Some(give_up_at),
            },
            Phase::Open { close_at } if now >= close_at => {
                self.phase = Phase::Closing;
                Step {
                    acts: vec![Act::Close],
                    wake_at: None,
                }
            }
            Phase::Open { close_at } => Step {
                acts: Vec::new(),
                wake_at: Some(close_at),
            },
        }
    }

    /// 部品が開いたことを受け、この回で初めて受けたかを返す。開くのを待つ段でなければ何もしない。
    fn on_opened(&mut self, now: Instant) -> bool {
        let first = matches!(self.phase, Phase::Opening { .. });
        if first {
            self.phase = Phase::Open {
                close_at: now + self.close_after(),
            };
        }
        first
    }

    /// 受け口から 1 組で読んだ「開いたか」と結果を受け、今行う仕事を返す。
    fn poll(
        &mut self,
        state: &FoundationState,
        opened: bool,
        outcome: Option<&Outcome>,
        now: Instant,
    ) -> Step {
        if opened {
            self.on_opened(now);
        }
        self.advance(state, outcome, now)
    }

    fn rounds_wanted(&self) -> usize {
        match self.scenario {
            TrialScenario::Cycle | TrialScenario::TooltipCycle => CYCLE_ROUNDS,
            TrialScenario::Tooltip => TOOLTIP_TEXTS,
            TrialScenario::Block
            | TrialScenario::Pick
            | TrialScenario::Probe
            | TrialScenario::Info
            | TrialScenario::Readme
            | TrialScenario::Settings => 1,
        }
    }

    fn close_after(&self) -> Duration {
        match self.scenario {
            TrialScenario::Pick | TrialScenario::Probe => PICK_CLOSE_AFTER,
            TrialScenario::Tooltip => TOOLTIP_STAY,
            TrialScenario::TooltipCycle => TOOLTIP_CYCLE_STAY,
            TrialScenario::Cycle
            | TrialScenario::Block
            | TrialScenario::Info
            | TrialScenario::Readme
            | TrialScenario::Settings => CYCLE_CLOSE_AFTER,
        }
    }
}

/// 筋書き `info`・`readme`・`settings` が呼ぶ動作の本体。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    VersionInfo,
    /// 最初の席の説明書。
    Readme,
    /// 最初の席の設定の窓（メニューから開くのと同じ道）。
    Settings,
}

/// 筋書き `info`・`readme`・`settings` のどれか。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum InfoKind {
    #[default]
    Info,
    Readme,
    Settings,
}

/// 筋書き `info`・`readme`・`settings` の進め方（メニューの状態機械とは別）。
#[derive(Debug, Default)]
struct InfoScript {
    kind: InfoKind,
    shown: u8,
    second_at: Option<Instant>,
}

impl InfoScript {
    /// 今呼ぶ動作の本体（この順に呼ぶ）。
    fn advance(&mut self, state: &FoundationState, now: Instant) -> &'static [Show] {
        if matches!(
            state,
            FoundationState::Unavailable(_) | FoundationState::Stopped
        ) {
            if self.shown < 2 {
                self.shown = 2;
                if self.kind == InfoKind::Settings {
                    info!(
                        event = "reactor_trial_outcome",
                        outcome = "settings_skipped",
                        state = ?state,
                        "[reactor::trial] foundation not usable, settings window not shown"
                    );
                } else {
                    info!(
                        event = "reactor_trial_outcome",
                        outcome = "info_skipped",
                        state = ?state,
                        "[reactor::trial] foundation not usable, version info not shown"
                    );
                }
            }
            return &[];
        }
        match (self.shown, self.second_at) {
            (0, _) if *state == FoundationState::Usable => {
                self.shown = 1;
                self.second_at = Some(now + INFO_SECOND_AFTER);
                match self.kind {
                    InfoKind::Info => &[Show::VersionInfo],
                    InfoKind::Readme => &[Show::VersionInfo, Show::Readme],
                    InfoKind::Settings => &[Show::Settings],
                }
            }
            (1, Some(at)) if now >= at => {
                self.shown = 2;
                match self.kind {
                    InfoKind::Info => &[Show::VersionInfo],
                    InfoKind::Readme => &[Show::Readme],
                    InfoKind::Settings => &[Show::Settings],
                }
            }
            _ => &[],
        }
    }

    fn finished(&self) -> bool {
        self.shown >= 2
    }

    fn wake_at(&self) -> Option<Instant> {
        if self.shown == 1 {
            self.second_at
        } else {
            None
        }
    }
}

struct InfoRun(InfoScript);

fn run_info(world: &mut World) {
    let Some(mut run) = world.remove_non_send::<InfoRun>() else {
        return;
    };
    let state = world
        .get_non_send_mut::<ReactorDesk>()
        .map(|mut desk| desk.foundation().state());
    let now = Instant::now();
    let shows = state.map_or(&[][..], |state| run.0.advance(&state, now));
    for show in shows {
        match show {
            Show::VersionInfo => crate::menu::info_frame::show_version_info(world),
            Show::Readme => show_first_seat_readme(world),
            Show::Settings => show_first_seat_settings(world),
        }
    }
    if let Some(at) = run.0.wake_at() {
        TickWaker::new().wake_after(at.saturating_duration_since(now));
    }
    if !run.0.finished() {
        world.insert_non_send(run);
    }
}

fn first_seat(world: &World) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.in_boot_order().next())
}

fn show_first_seat_settings(world: &mut World) {
    match first_seat(world) {
        Some(seat) => crate::settings::open_from_menu(world, seat),
        None => warn!(
            event = "reactor_trial_outcome",
            outcome = "settings_skipped",
            "[reactor::trial] no ghost seat, settings window not shown"
        ),
    }
}

fn show_first_seat_readme(world: &mut World) {
    match first_seat(world) {
        Some(seat) => crate::menu::readme_window::show_readme(world, seat, README_TAG),
        None => warn!(
            event = "reactor_trial_outcome",
            outcome = "readme_skipped",
            "[reactor::trial] no ghost seat, readme not shown"
        ),
    }
}

/// 確かめの走りの資源（筋書きと開いている部品の受け口）。
struct TrialRun {
    script: TrialScript,
    point: ScreenPoint,
    pending: Option<PendingOutcome>,
    requested: Instant,
}

/// 確かめの走りが在るときだけ、資源と系（汲む系の後）を足す。
pub(crate) fn install(world: &mut World, trial: Option<TrialSpec>) {
    let Some(spec) = trial else {
        return;
    };
    let info = match spec.scenario {
        TrialScenario::Info => Some(InfoKind::Info),
        TrialScenario::Readme => Some(InfoKind::Readme),
        TrialScenario::Settings => Some(InfoKind::Settings),
        TrialScenario::Cycle
        | TrialScenario::Block
        | TrialScenario::Pick
        | TrialScenario::Probe
        | TrialScenario::Tooltip
        | TrialScenario::TooltipCycle => None,
    };
    if let Some(kind) = info {
        world.insert_non_send(InfoRun(InfoScript {
            kind,
            ..InfoScript::default()
        }));
        world
            .resource_mut::<Schedules>()
            .add_systems(Input, run_info.after(ReactorPumped));
        return;
    }
    world.insert_non_send(TrialRun {
        script: TrialScript::new(spec.scenario),
        point: spec.point,
        pending: None,
        requested: Instant::now(),
    });
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, run.after(ReactorPumped));
}

fn run(world: &mut World) {
    let Some(mut trial) = world.remove_non_send::<TrialRun>() else {
        return;
    };
    if let Some(mut desk) = world.get_non_send_mut::<ReactorDesk>() {
        trial.tick(desk.foundation());
    }
    if !trial.script.finished() {
        world.insert_non_send(trial);
    }
}

impl TrialRun {
    fn tick(&mut self, foundation: &mut Foundation) {
        loop {
            let (opened, outcome) = self
                .pending
                .as_mut()
                .map_or((false, None), |pending| (pending.opened(), pending.take()));
            if let Some(outcome) = &outcome {
                record_outcome(outcome);
                if releases_foreground(outcome) {
                    foundation.release_foreground();
                }
            }
            let now = Instant::now();
            if opened && self.script.on_opened(now) {
                info!(
                    event = "reactor_trial_opened",
                    round = self.script.rounds + 1,
                    request_ms = now.duration_since(self.requested).as_millis() as u64,
                    "[reactor::trial] part opened"
                );
            }
            let step = self
                .script
                .poll(&foundation.state(), opened, outcome.as_ref(), now);
            if let Some(at) = step.wake_at {
                TickWaker::new().wake_after(at.saturating_duration_since(now));
            }
            if step.acts.is_empty() {
                return;
            }
            for act in step.acts {
                self.execute(act, foundation);
            }
            // An open while unusable is answered in place, so read it without waiting for a tick.
        }
    }

    fn execute(&mut self, act: Act, foundation: &mut Foundation) {
        match act {
            Act::Open => {
                record_requested(self.script.rounds + 1);
                self.requested = Instant::now();
                self.pending = Some(foundation.open(
                    self.point,
                    description(self.script.scenario, self.point, self.script.rounds),
                ))
            }
            Act::Close => {
                if let Some(pending) = &self.pending {
                    foundation.close(pending);
                }
            }
            Act::Block(duration) => std::thread::sleep(duration),
            Act::BlockBegin => info!(
                event = "reactor_trial_block_begin",
                block_ms = (BLOCK_FOR * 2).as_millis() as u64,
                "[reactor::trial] main thread block begins"
            ),
            Act::BlockEnd => info!(
                event = "reactor_trial_block_end",
                "[reactor::trial] main thread block ends"
            ),
        }
    }
}

fn label(text: &str, access_key: Option<char>) -> MenuLabel {
    MenuLabel {
        text: text.to_owned(),
        access_key,
    }
}

fn item(id: u32, text: &str, access_key: Option<char>, enabled: bool, checked: bool) -> MenuEntry {
    MenuEntry::Item(MenuItemDescription {
        icon: None,
        id: ItemId(id),
        label: label(text, access_key),
        enabled,
        checked,
    })
}

fn tooltip_text(round: usize) -> String {
    match round {
        0 => "ツールチップ".to_owned(),
        1 => "1 行目\n2 行目の文\n3 行目の少し長い文".to_owned(),
        2 => "abcdefghij".repeat(30),
        _ => (1..=400)
            .map(|n| format!("{n} 行目"))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn description(scenario: TrialScenario, at: ScreenPoint, round: usize) -> PartDescription {
    let text = match scenario {
        TrialScenario::Tooltip => Some(tooltip_text(round)),
        TrialScenario::TooltipCycle => Some(tooltip_text(0)),
        _ => None,
    };
    if let Some(text) = text {
        return PartDescription::Tooltip(TooltipDescription {
            text,
            avoid: ScreenRect {
                left: at.x - TOOLTIP_AVOID,
                top: at.y - TOOLTIP_AVOID,
                right: at.x + TOOLTIP_AVOID,
                bottom: at.y + TOOLTIP_AVOID,
            },
        });
    }
    let entries = if scenario == TrialScenario::Probe {
        vec![
            item(1, "Plain", Some('P'), true, false),
            item(2, "Checked", Some('C'), true, true),
            item(3, "Disabled", None, false, false),
            MenuEntry::Separator,
            MenuEntry::Submenu(SubmenuDescription {
                icon: None,
                label: label("Empty heading", None),
                enabled: false,
                entries: Vec::new(),
            }),
            MenuEntry::Submenu(SubmenuDescription {
                icon: None,
                label: label("Submenu", Some('S')),
                enabled: true,
                entries: vec![
                    item(4, "Child", Some('H'), true, false),
                    MenuEntry::Separator,
                    item(5, "Child checked", None, true, true),
                ],
            }),
        ]
    } else {
        vec![item(TRIAL_ITEM.0, TRIAL_LABEL, None, true, false)]
    };
    PartDescription::Menu(MenuDescription {
        entries,
        bounds: PopupBounds::WorkArea,
    })
}

/// 選んで閉じたメニューの前面は、土台が控えたままなので、結果を読んだ後に戻す。
fn releases_foreground(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::Selected(_))
}

/// 開く頼みの前に残す（測りの道具が、頼みより前の出来事を見分ける）。
fn record_requested(round: usize) {
    info!(
        event = "reactor_trial_requested",
        round, "[reactor::trial] part requested"
    );
}

fn record_outcome(outcome: &Outcome) {
    const EVENT: &str = "reactor_trial_outcome";
    match outcome {
        Outcome::Selected(id) => info!(
            event = EVENT,
            outcome = "selected",
            id = id.0,
            "[reactor::trial] item selected"
        ),
        Outcome::Dismissed => info!(
            event = EVENT,
            outcome = "dismissed",
            "[reactor::trial] closed with nothing selected"
        ),
        Outcome::Failed { detail } => info!(
            event = EVENT,
            outcome = "failed",
            detail = %detail,
            "[reactor::trial] part failed"
        ),
        Outcome::Unavailable(reason) => info!(
            event = EVENT,
            outcome = "unavailable",
            reason = ?reason,
            "[reactor::trial] foundation unavailable"
        ),
        Outcome::Stopped => info!(
            event = EVENT,
            outcome = "stopped",
            "[reactor::trial] foundation stopped"
        ),
    }
}

#[cfg(test)]
#[path = "trial_tests.rs"]
mod tests;
