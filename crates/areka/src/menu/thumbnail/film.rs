//! 経過時間から出すコマと次に替わる時刻（純粋な関数）。

use std::time::Duration;

use areka_emo_atlas::LoopCount;

/// 動く絵 1 つのコマの進め方。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "動く絵のコマを進めるまで本番から呼ばない")
)]
pub(super) struct Film {
    /// 各コマの終わりの時刻（1 周の始まりからのミリ秒の積み上げ）。最後の値が 1 周の合計。
    ends: Vec<u64>,
    loop_count: LoopCount,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "動く絵のコマを進めるまで本番から呼ばない")
)]
impl Film {
    /// コマが 1 枚か、待ち時間の合計が 0 なら `None`。
    pub(super) fn new(delays_ms: &[u32], loop_count: LoopCount) -> Option<Film> {
        let ends: Vec<u64> = delays_ms
            .iter()
            .scan(0, |end, &delay| {
                *end += u64::from(delay);
                Some(*end)
            })
            .collect();
        (ends.len() > 1 && ends.last() != Some(&0)).then_some(Film { ends, loop_count })
    }

    /// 経過時間で出すコマと、次に替わるまでの、始まりからの時間（止まった後は `None`）。
    pub(super) fn frame_at(&self, elapsed: Duration) -> (usize, Option<Duration>) {
        let total = u128::from(self.ends[self.ends.len() - 1]);
        let elapsed = elapsed.as_millis();
        if let LoopCount::Finite(laps) = self.loop_count
            && elapsed >= total * u128::from(laps.get())
        {
            return (self.ends.len() - 1, None);
        }
        let into_lap = elapsed % total;
        // 待ち時間 0 のコマは終わりの時刻が手前のコマと同じなので、ここで飛ぶ。
        let frame = self
            .ends
            .partition_point(|&end| u128::from(end) <= into_lap);
        let next = elapsed - into_lap + u128::from(self.ends[frame]);
        // `Duration` に収まらないほど先の時刻は、来ないものとして扱う。
        let next = u64::try_from(next / 1000)
            .ok()
            .map(|secs| Duration::new(secs, (next % 1000) as u32 * 1_000_000));
        (frame, next)
    }
}

#[cfg(test)]
#[path = "film_tests.rs"]
mod tests;
