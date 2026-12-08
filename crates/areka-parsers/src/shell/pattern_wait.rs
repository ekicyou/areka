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
    /// ミリ秒へ換算し、`u32` を越えたら上限に留める（留めたら `true`）。
    fn to_millis(self, value: u32) -> (u32, bool) {
        match self {
            WaitScale::Millis => (value, false),
            WaitScale::TenMillis => match value.checked_mul(10) {
                Some(ms) => (ms, false),
                None => (u32::MAX, true),
            },
        }
    }
}

/// 欄 `idx` の待ちをミリ秒で読む。欄が無い・空・数でないときは記録なしの 0。
///
/// `最小-最大`（両側が数）は小さい方を待ちにして `WaitRange` を積む（換算は両端それぞれ）。
/// 換算で上限に留めたら、行につき 1 件 `WaitClamped` を積む。
pub(super) fn read_wait(
    fields: &[String],
    idx: usize,
    scale: WaitScale,
    reading: &mut Reading,
) -> PatternWait {
    let text = fields.get(idx).map_or("", |s| s.trim());
    let (wait, clamped) = if let Some((low, high)) = text.split_once('-')
        && let (Ok(low), Ok(high)) = (low.trim().parse::<u32>(), high.trim().parse::<u32>())
    {
        reading.wait_range(text);
        let (low, low_clamped) = scale.to_millis(low);
        let (high, high_clamped) = scale.to_millis(high);
        (low.min(high), low_clamped || high_clamped)
    } else {
        text.parse::<u32>()
            .map_or((0, false), |value| scale.to_millis(value))
    };
    if clamped {
        reading.named(
            |heading, text| ShellIssue::WaitClamped { heading, text },
            &fields.join(","),
        );
    }
    PatternWait::fixed(wait)
}
