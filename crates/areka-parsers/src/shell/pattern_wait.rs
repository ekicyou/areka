//! pattern定義のウェイトの欄の読み — 単位を引数にした新旧で 1 つの読み手。

use super::decode::Reading;
use super::model::{PatternWait, ShellIssue};

/// ウェイトの欄の単位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WaitScale {
    /// 新しい書式: ミリ秒（換算しない）。
    Millis,
    /// 旧書式: 10 ミリ秒単位（10 倍する）。
    TenMillis,
}

impl WaitScale {
    /// ミリ秒へ換算する。新しい書式で `u32` に入らない数は読めない（`None`）。
    /// 旧書式で 10 倍が `u32` を越えたら上限に留める（留めたら `true`）。
    fn to_millis(self, value: u64) -> Option<(u32, bool)> {
        match self {
            WaitScale::Millis => u32::try_from(value).ok().map(|ms| (ms, false)),
            WaitScale::TenMillis => Some(
                u32::try_from(value.saturating_mul(10)).map_or((u32::MAX, true), |ms| (ms, false)),
            ),
        }
    }
}

/// 欄 `idx` の待ちをミリ秒で読む。欄が無い・空のときは記録なしの 0。
///
/// `最小-最大`（両側が数）は範囲の待ちにする（換算は両端それぞれ・並べ直しは `PatternWait::range`）。
/// 数でも範囲でもない欄（片側が数でない範囲・`u32` に入らない数を含む）は 0 にして `WaitUnreadable` を積む。
/// 換算で上限に留めたら、行につき 1 件 `WaitClamped` を積む。
pub(super) fn read_wait(
    fields: &[String],
    idx: usize,
    scale: WaitScale,
    reading: &mut Reading,
) -> PatternWait {
    let text = fields.get(idx).map_or("", |s| s.trim());
    if text.is_empty() {
        return PatternWait::fixed(0);
    }
    let ends = match text.split_once('-') {
        Some((low, high)) => low
            .trim()
            .parse::<u64>()
            .ok()
            .zip(high.trim().parse::<u64>().ok()),
        None => text.parse::<u64>().ok().map(|v| (v, v)),
    };
    let millis = ends.and_then(|(low, high)| Some((scale.to_millis(low)?, scale.to_millis(high)?)));
    let Some(((low, low_clamped), (high, high_clamped))) = millis else {
        reading.named(
            |heading, text| ShellIssue::WaitUnreadable { heading, text },
            text,
        );
        return PatternWait::fixed(0);
    };
    if low_clamped || high_clamped {
        reading.named(
            |heading, text| ShellIssue::WaitClamped { heading, text },
            &fields.join(","),
        );
    }
    PatternWait::range(low, high)
}
