//! 確かめの走りの入口（`AREKA_REACTOR_RUNTIME`・`AREKA_REACTOR_TRIAL`）の読み。

use std::ffi::OsStr;

use areka_reactor::{RuntimeCheck, ScreenPoint};
use tracing::{info, warn};

const RUNTIME_ENV: &str = "AREKA_REACTOR_RUNTIME";
const TRIAL_ENV: &str = "AREKA_REACTOR_TRIAL";

/// 最小の消費者が行う手順の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrialScenario {
    Cycle,
    Block,
    Pick,
    Probe,
    Info,
    Readme,
    Settings,
    /// 4 つの文のツールチップを順に置く。
    Tooltip,
    /// 短い文のツールチップを出し入れする。
    TooltipCycle,
}

/// `AREKA_REACTOR_TRIAL` の読み解いた値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TrialSpec {
    pub(crate) scenario: TrialScenario,
    pub(crate) point: ScreenPoint,
}

/// 2 つの環境変数を読み解いた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReactorEnv {
    pub(crate) runtime_check: RuntimeCheck,
    pub(crate) trial: Option<TrialSpec>,
}

/// 環境変数を読む。
pub(crate) fn read() -> ReactorEnv {
    resolve(
        std::env::var_os(RUNTIME_ENV).as_deref(),
        std::env::var_os(TRIAL_ENV).as_deref(),
        areka_session::package::is_msix(),
    )
}

/// 値を読み解く（環境には触れない）。効いた値は `info!`、読めない値は `warn!` を 1 件ずつ残す。
pub(crate) fn resolve(runtime: Option<&OsStr>, trial: Option<&OsStr>, msix: bool) -> ReactorEnv {
    let unrequested = if msix {
        RuntimeCheck::SkipPackaged
    } else {
        RuntimeCheck::Os
    };
    let runtime_check = match text(runtime) {
        Some(Some("absent")) => {
            info!(
                event = "reactor_env",
                name = RUNTIME_ENV,
                value = "absent",
                "[reactor::env::resolve] runtime check pretends absent"
            );
            RuntimeCheck::PretendAbsent
        }
        Some(other) => {
            warn_unreadable(RUNTIME_ENV, other);
            unrequested
        }
        None => unrequested,
    };
    let trial = match text(trial) {
        Some(Some(value)) => match parse_trial(value) {
            Some(spec) => {
                info!(
                    event = "reactor_env",
                    name = TRIAL_ENV,
                    value,
                    "[reactor::env::resolve] trial run requested"
                );
                Some(spec)
            }
            None => {
                warn_unreadable(TRIAL_ENV, Some(value));
                None
            }
        },
        Some(None) => {
            warn_unreadable(TRIAL_ENV, None);
            None
        }
        None => None,
    };
    ReactorEnv {
        runtime_check,
        trial,
    }
}

/// `None`＝指定なし（未設定・空）、`Some(None)`＝UTF-8 でない、`Some(Some(s))`＝前後の空白を落とした値。
fn text(value: Option<&OsStr>) -> Option<Option<&str>> {
    let value = value?;
    match value.to_str() {
        None => Some(None),
        Some(s) if s.trim().is_empty() => None,
        Some(s) => Some(Some(s.trim())),
    }
}

fn warn_unreadable(name: &str, value: Option<&str>) {
    warn!(
        event = "reactor_env",
        name,
        value = value.unwrap_or("<non-utf8>"),
        "[reactor::env::resolve] unreadable value ignored"
    );
}

fn parse_trial(value: &str) -> Option<TrialSpec> {
    let (name, point) = value.split_once(':')?;
    let scenario = match name {
        "cycle" => TrialScenario::Cycle,
        "block" => TrialScenario::Block,
        "pick" => TrialScenario::Pick,
        "probe" => TrialScenario::Probe,
        "info" => TrialScenario::Info,
        "readme" => TrialScenario::Readme,
        "settings" => TrialScenario::Settings,
        "tooltip" => TrialScenario::Tooltip,
        "tooltip-cycle" => TrialScenario::TooltipCycle,
        _ => return None,
    };
    let (x, y) = point.split_once(',')?;
    Some(TrialSpec {
        scenario,
        point: ScreenPoint {
            x: x.trim().parse().ok()?,
            y: y.trim().parse().ok()?,
        },
    })
}

#[cfg(test)]
#[path = "env_tests.rs"]
mod tests;
