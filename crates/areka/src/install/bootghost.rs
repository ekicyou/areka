//! 起動の前に入れたパッケージの `bootghost` で、起こすゴーストを選ぶかの判断。

use areka_nar::is_valid_one_level_name;

use super::ends::{ArchiveEnd, Completion};
use super::startup::BootTarget;

/// `bootghost` を使うかの答え（`Choose` 以外は起動のゴーストを指さない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BootGhost {
    /// 目録の綴りのフォルダ名。
    Choose {
        folder: String,
    },
    Skip(BootGhostSkip),
    /// `bootghost` のあるパッケージが 1 つも入っていない（記録を出さない）。
    NotGiven,
}

/// `bootghost` を使わない理由（記録 `startup_bootghost_skipped` の `reason`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BootGhostSkip {
    BootTargetGiven(BootTarget),
    InvalidName,
    NotFound,
}

/// `bootghost` を使うか（`ends` は扱った順の全部の書庫の終わり方）。
pub(crate) fn decide_boot_ghost(
    boot_target: Option<BootTarget>,
    ends: &[&ArchiveEnd],
    find: impl FnOnce(&str) -> Option<String>,
) -> BootGhost {
    let given = ends.iter().rev().find_map(|end| match end {
        ArchiveEnd::Package(package) if package.completion() != Completion::None => {
            package.bootghost.as_deref()
        }
        _ => None,
    });
    let Some(value) = given else {
        return BootGhost::NotGiven;
    };
    let answer = match boot_target {
        Some(target) => Err(BootGhostSkip::BootTargetGiven(target)),
        None if !is_valid_one_level_name(value) => Err(BootGhostSkip::InvalidName),
        None => find(value).ok_or(BootGhostSkip::NotFound),
    };
    match answer {
        Ok(folder) => {
            tracing::info!(
                event = "startup_bootghost_chosen",
                folder = %folder,
                value,
                "[install] bootghost のゴーストを起動のゴーストに選びました"
            );
            BootGhost::Choose { folder }
        }
        Err(skip) => {
            record_skipped(skip, value);
            BootGhost::Skip(skip)
        }
    }
}

fn record_skipped(skip: BootGhostSkip, value: &str) {
    let (reason, target) = match skip {
        BootGhostSkip::BootTargetGiven(target) => ("boot_target_given", Some(target.word())),
        BootGhostSkip::InvalidName => ("invalid_name", None),
        BootGhostSkip::NotFound => ("not_found", None),
    };
    // tracing の水準は呼び出しごとに固定なので 2 つに分ける。
    if target.is_some() {
        tracing::info!(
            event = "startup_bootghost_skipped",
            value,
            reason,
            target,
            "[install] bootghost を使いません"
        );
    } else {
        tracing::warn!(
            event = "startup_bootghost_skipped",
            value,
            reason,
            "[install] bootghost を使えないので、いつもの選び方で起動します"
        );
    }
}

#[cfg(test)]
#[path = "bootghost_tests.rs"]
mod tests;
