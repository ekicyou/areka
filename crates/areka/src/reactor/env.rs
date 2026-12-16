//! 確かめの走りの入口（`AREKA_REACTOR_RUNTIME`・`AREKA_REACTOR_TRIAL`）の読み。

use std::ffi::OsStr;
use std::time::Duration;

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
}

/// `AREKA_REACTOR_TRIAL` の読み解いた値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TrialSpec {
    pub(crate) scenario: TrialScenario,
    pub(crate) point: ScreenPoint,
}

/// 通知領域のアイコンの筋書きの指定（`tray:<遅らせるミリ秒>,<open|release>`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TrayTrialSpec {
    pub(crate) delay: Duration,
    /// 偽なら開かずに前面を戻す。
    pub(crate) open: bool,
}

/// 2 つの環境変数を読み解いた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReactorEnv {
    pub(crate) runtime_check: RuntimeCheck,
    pub(crate) trial: Option<TrialSpec>,
    pub(crate) tray: Option<TrayTrialSpec>,
}

/// 環境変数を読む。
pub(crate) fn read() -> ReactorEnv {
    resolve(
        std::env::var_os(RUNTIME_ENV).as_deref(),
        std::env::var_os(TRIAL_ENV).as_deref(),
    )
}

/// 値を読み解く（環境には触れない）。効いた値は `info!`、読めない値は `warn!` を 1 件ずつ残す。
pub(crate) fn resolve(runtime: Option<&OsStr>, trial: Option<&OsStr>) -> ReactorEnv {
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
            RuntimeCheck::Os
        }
        None => RuntimeCheck::Os,
    };
    let (trial, tray) = match text(trial) {
        Some(Some(value)) => {
            let (trial, tray) = (parse_trial(value), parse_tray(value));
            if trial.is_some() || tray.is_some() {
                info!(
                    event = "reactor_env",
                    name = TRIAL_ENV,
                    value,
                    "[reactor::env::resolve] trial run requested"
                );
            } else {
                warn_unreadable(TRIAL_ENV, Some(value));
            }
            (trial, tray)
        }
        Some(None) => {
            warn_unreadable(TRIAL_ENV, None);
            (None, None)
        }
        None => (None, None),
    };
    ReactorEnv {
        runtime_check,
        trial,
        tray,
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

fn parse_tray(value: &str) -> Option<TrayTrialSpec> {
    let (delay, then) = value.strip_prefix("tray:")?.split_once(',')?;
    let open = match then.trim() {
        "open" => true,
        "release" => false,
        _ => return None,
    };
    Some(TrayTrialSpec {
        delay: Duration::from_millis(delay.trim().parse().ok()?),
        open,
    })
}

#[cfg(test)]
#[path = "env_tests.rs"]
mod tests;
