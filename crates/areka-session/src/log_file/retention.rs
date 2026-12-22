//! ログのファイルの日付と残す日数の判断。

/// 暦の 1 日。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Day {
    year: u16,
    month: u16,
    day: u16,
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

#[cfg(test)]
#[path = "retention_tests.rs"]
mod tests;
