//! ログのファイルの日付と残す日数の判断と、古いログのファイルを消すこと。

use std::path::Path;
use std::{fs, io};

use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistScope, try_load_scope};

use super::LOGS_DIR;
use crate::boot_resolve::app_roots;

/// 暦の 1 日。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Day {
    pub(super) year: u16,
    pub(super) month: u16,
    pub(super) day: u16,
}

/// 何も覚えていないときに残す日数。
pub const DEFAULT_KEEP_DAYS: u64 = 7;
/// 残す日数の上の限り。
pub const MAX_KEEP_DAYS: u64 = 9_999_999_999;

/// 残す日数の文字を、1〜`MAX_KEEP_DAYS` の余分な字の無い整数だけ受ける。
pub fn parse_keep_days(text: &str) -> Option<u64> {
    text.parse::<u64>()
        .ok()
        .filter(|n| (1..=MAX_KEEP_DAYS).contains(n) && n.to_string() == text)
}

/// その日のログのファイルの名前。
pub(crate) fn file_name(day: Day) -> String {
    format!("areka-{:04}-{:02}-{:02}.log", day.year, day.month, day.day)
}

/// ログのファイルの名前にある日付。形が違うか実在しない日付なら `None`。
pub(crate) fn day_of_file_name(name: &str) -> Option<Day> {
    let date = name.strip_prefix("areka-")?.strip_suffix(".log")?;
    let &[y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] = date.as_bytes() else {
        return None;
    };
    let number = |digits: &[u8]| {
        digits.iter().try_fold(0u16, |n, b| {
            b.is_ascii_digit().then(|| n * 10 + u16::from(b - b'0'))
        })
    };
    let (year, month, day) = (
        number(&[y1, y2, y3, y4])?,
        number(&[m1, m2])?,
        number(&[d1, d2])?,
    );
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (1..=last)
        .contains(&day)
        .then_some(Day { year, month, day })
}

/// 今日を 1 日目と数えて `keep_days` 日より前の日付か。
pub(crate) fn is_expired(file: Day, today: Day, keep_days: u64) -> bool {
    u64::try_from(day_number(today) - day_number(file)).is_ok_and(|age| age >= keep_days)
}

/// 日の通し番号。年を 3 月始まりにして、うるう日を年の最後に置く。
fn day_number(d: Day) -> i64 {
    let year = i64::from(d.year) - i64::from(d.month <= 2);
    let month = (i64::from(d.month) + 9) % 12;
    year * 365 + year.div_euclid(4) - year.div_euclid(100)
        + year.div_euclid(400)
        + (month * 153 + 2) / 5
        + i64::from(d.day)
}

/// 記憶にある残す日数。値が無いか壊れていれば 7、記憶を読めなければ `None`。
pub fn read_keep_days(app_profile_dir: &Path) -> Option<u64> {
    let entries = try_load_scope(
        PersistScope::App,
        &app_roots(app_profile_dir),
        &fs_backend(),
    )?;
    let remembered = entries
        .into_iter()
        .find_map(|(key, value)| (key == PersistKey::LogKeepDays).then_some(value));
    let Some(text) = remembered else {
        return Some(DEFAULT_KEEP_DAYS);
    };
    let days = parse_keep_days(&text);
    if days.is_none() {
        tracing::warn!(
            event = "log_keep_days_invalid",
            value = text.as_str(),
            "[log_file] 覚えた残す日数が 1〜9999999999 の整数でないので、7 日とします"
        );
    }
    Some(days.unwrap_or(DEFAULT_KEEP_DAYS))
}

/// 消す機会 1 回分。期限の切れたログのファイルを消す。
pub(crate) fn prune(app_profile_dir: &Path, today: Day) {
    prune_with(app_profile_dir, today, |path| fs::remove_file(path));
}

fn prune_with(app_profile_dir: &Path, today: Day, remove: impl Fn(&Path) -> io::Result<()>) {
    let Some(keep_days) = read_keep_days(app_profile_dir) else {
        tracing::warn!(
            event = "log_keep_days_unread",
            profile = %app_profile_dir.display(),
            "[log_file] 記憶を読めず残す日数が分からないので、今回は古いログのファイルを消しません"
        );
        return;
    };
    let folder = app_profile_dir.join(LOGS_DIR);
    let mut pruned = 0usize;
    let mut failures = Vec::new();
    match fs::read_dir(&folder) {
        Ok(entries) => {
            for entry in entries {
                match entry.and_then(|entry| remove_if_expired(&entry, today, keep_days, &remove)) {
                    Ok(removed) => pruned += usize::from(removed),
                    Err(e) => failures.push(e.to_string()),
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Err(e) => failures.push(e.to_string()),
    }
    if pruned > 0 {
        tracing::info!(
            event = "log_files_pruned",
            count = pruned,
            keep_days,
            "[log_file] 古いログのファイルを消しました"
        );
    }
    if let Some(reason) = failures.first() {
        tracing::warn!(
            event = "log_files_prune_failed",
            count = failures.len(),
            folder = %folder.display(),
            reason = reason.as_str(),
            "[log_file] 消せない古いログのファイルか、読めない項目がありました（次の機会にもう一度試みます）"
        );
    }
}

/// 期限の切れたログのファイルなら消す。`true` はここで消したこと。先に消えていれば `false`。
fn remove_if_expired(
    entry: &fs::DirEntry,
    today: Day,
    keep_days: u64,
    remove: impl Fn(&Path) -> io::Result<()>,
) -> io::Result<bool> {
    let name = entry.file_name();
    let expired = name
        .to_str()
        .and_then(day_of_file_name)
        .is_some_and(|day| is_expired(day, today, keep_days));
    if !expired || !entry.file_type()?.is_file() {
        return Ok(false);
    }
    match remove(&entry.path()) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(io::Error::new(e.kind(), format!("{}: {e}", name.display()))),
    }
}

#[cfg(test)]
#[path = "retention_tests.rs"]
mod tests;
