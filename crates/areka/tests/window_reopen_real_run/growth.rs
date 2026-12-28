//! 測った数の列から 1 回あたりの増えを出し、判定を出してよいかを決める。

use std::fmt;
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// 増えの有無を決めてよい最小の回数。
pub const JUDGE_ROUNDS: usize = 100;
/// 1 回あたりの増えがこれを超えれば「増えが在る」とする。
const GROWTH_LIMIT_MB: f64 = 0.2;
const STEP_MB: f64 = 15.0;
/// 段が上がりきるまでの回数の上限。
const STEP_WIDTH: usize = 3;
/// 段の後に、戻らないことを見る回数。
const STEP_HOLD: usize = 5;
/// 元の高さとの差がこれを下回れば「戻った」と見る。26 MB の段の直後に 20 MB 戻っても段を見落とさない値。
const RETURNED_MB: f64 = 3.0;

/// 閉じて落ち着いた後に読んだ 1 回分の数。
pub struct Sample {
    pub private_mb: f64,
    pub handles: u32,
}

/// 1 回あたりの傾き。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slopes {
    pub private_mb: f64,
    pub handles: f64,
}

/// private の段。`from` 回目の後に上がり始め、`to` 回目で上がりきった。
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub from: usize,
    pub to: usize,
    pub mb: f64,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}->{} {:+.1} MB", self.from, self.to, self.mb)
    }
}

/// 待つだけの分を引く前の当てはめ。
pub struct Fit {
    pub steps: Vec<Step>,
    pub private_mb: Result<f64, String>,
    pub handles: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Grows,
    Flat,
    RoughOnly,
    Undecided(String),
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Grows => f.write_str("growth: yes"),
            Self::Flat => f.write_str("growth: no"),
            Self::RoughOnly => f.write_str("rough only"),
            Self::Undecided(reason) => write!(f, "undecided: {reason}"),
        }
    }
}

/// 待つだけの分を引いた増えと判定。
pub struct Judged {
    pub growth_mb: Option<f64>,
    pub growth_handles: Option<f64>,
    pub verdict: Verdict,
}

pub fn first_fitted_round(rounds: usize) -> usize {
    if rounds >= JUDGE_ROUNDS { 21 } else { 6 }
}

/// 段を見つける。
///
/// ふだんの増え（続く 5 回の増えの中央値）を先に引くので、速い増えも、増えては戻る列の戻りも段にならない。
/// 終わりの近くで後の回が [`STEP_HOLD`] に足りない所は、戻ったと分からない限り段とする
/// （段でなかったとしても、終わりの数回が傾きに効かなくなるだけで済む）。
fn find_steps(private_mb: &[f64]) -> Vec<Step> {
    let mut rises: Vec<f64> = private_mb
        .windows(1 + STEP_HOLD)
        .map(|w| (w[STEP_HOLD] - w[0]) / STEP_HOLD as f64)
        .collect();
    rises.sort_by(f64::total_cmp);
    let usual = rises.get(rises.len() / 2).copied().unwrap_or(0.0);
    let level: Vec<f64> = private_mb
        .iter()
        .enumerate()
        .map(|(i, mb)| mb - usual * i as f64)
        .collect();

    let mut found: Vec<Step> = Vec::new();
    for from in 0..level.len() {
        for to in (from + 1..=from + STEP_WIDTH).take_while(|to| *to < level.len()) {
            let mb = level[to] - level[from];
            let came_back = level[to + 1..]
                .iter()
                .take(STEP_HOLD)
                .any(|later| later - level[from] < RETURNED_MB);
            if mb >= STEP_MB && !came_back {
                found.push(Step {
                    from: from + 1,
                    to: to + 1,
                    mb,
                });
            }
        }
    }

    // 同じ段を囲む組から、高く上がるものを選ぶ。幅 1 回を 1 MB と数え、同じ高さなら狭いほうを採る。
    let score = |step: &Step| step.mb - (step.to - step.from) as f64;
    let mut steps = Vec::new();
    while let Some(end) = found.first().map(|first| first.to) {
        let best = found
            .iter()
            .filter(|step| step.from < end)
            .max_by(|a, b| score(a).total_cmp(&score(b)))
            .cloned()
            .expect("最初の組が必ず残る");
        found.retain(|step| step.from >= best.to);
        steps.push(best);
    }
    steps
}

/// 組ごとに切片を分け、傾きを 1 つにした最小二乗の当てはめ。
fn common_slope(groups: &[Vec<(f64, f64)>]) -> Option<f64> {
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for group in groups {
        let count = group.len() as f64;
        let mean_x = group.iter().map(|p| p.0).sum::<f64>() / count;
        let mean_y = group.iter().map(|p| p.1).sum::<f64>() / count;
        for (x, y) in group {
            sxy += (x - mean_x) * (y - mean_y);
            sxx += (x - mean_x).powi(2);
        }
    }
    (sxx > 0.0).then_some(sxy / sxx)
}

pub fn fit(samples: &[Sample]) -> Fit {
    let private: Vec<f64> = samples.iter().map(|s| s.private_mb).collect();
    let steps = find_steps(&private);
    let fitted = first_fitted_round(samples.len())..=samples.len();
    let inside: Vec<&Step> = steps.iter().filter(|s| fitted.contains(&s.from)).collect();

    let private_mb = if inside.len() > 1 {
        let list: Vec<String> = inside.iter().map(|s| s.to_string()).collect();
        Err(format!(
            "{} steps in the fitted rounds ({}); run it again",
            inside.len(),
            list.join(", ")
        ))
    } else {
        let (before, after) = fitted
            .clone()
            .filter(|round| !steps.iter().any(|s| s.from < *round && *round < s.to))
            .map(|round| (round as f64, private[round - 1]))
            .partition(|(round, _)| inside.iter().all(|s| *round <= s.from as f64));
        common_slope(&[before, after]).ok_or_else(|| "too few rounds to fit a line".into())
    };
    let handles = common_slope(&[fitted
        .map(|round| (round as f64, f64::from(samples[round - 1].handles)))
        .collect()]);
    Fit {
        steps,
        private_mb,
        handles,
    }
}

/// 待つだけの分を引いて、増えの有無を決める。決めてよい条件がそろわなければ理由を返す。
pub fn judge(fit: &Fit, rounds: usize, idle: Result<Slopes, String>) -> Judged {
    let idle_slopes = idle.as_ref().ok();
    let growth_handles = fit.handles.zip(idle_slopes).map(|(h, i)| h - i.handles);
    let (growth_mb, verdict) = match (&fit.private_mb, &idle) {
        (Err(reason), _) | (_, Err(reason)) => (None, Verdict::Undecided(reason.clone())),
        (Ok(slope), Ok(idle)) => {
            let growth = slope - idle.private_mb;
            let verdict = if rounds < JUDGE_ROUNDS {
                Verdict::RoughOnly
            } else if growth > GROWTH_LIMIT_MB {
                Verdict::Grows
            } else {
                Verdict::Flat
            };
            (Some(growth), verdict)
        }
    };
    Judged {
        growth_mb,
        growth_handles,
        verdict,
    }
}

/// 実行ファイルの更新時刻（1970 年からのナノ秒）。
pub fn build_stamp(exe: &Path) -> io::Result<u128> {
    let modified = exe.metadata()?.modified()?;
    Ok(modified
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos())
}

/// 待つだけの結果を「private の傾き・ハンドルの傾き・回数・実行ファイルの更新時刻」の 1 行で残す。
pub fn write_idle(path: &Path, slopes: Slopes, rounds: usize, exe: &Path) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let stamp = build_stamp(exe)?;
    let Slopes {
        private_mb,
        handles,
    } = slopes;
    std::fs::write(path, format!("{private_mb} {handles} {rounds} {stamp}\n"))
}

/// 待つだけの結果を読む。同じ回数・同じ実行ファイルのものでなければ理由を返す。
pub fn read_idle(path: &Path, rounds: usize, exe: &Path) -> Result<Slopes, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("no idle result at {} ({:?})", path.display(), e.kind()))?;
    let (slopes, idle_rounds, idle_stamp) =
        parse_idle(&text).ok_or_else(|| format!("unreadable idle result at {}", path.display()))?;
    let stamp = build_stamp(exe)
        .map_err(|e| format!("no build time for {} ({:?})", exe.display(), e.kind()))?;
    if idle_rounds != rounds {
        return Err(format!(
            "idle rounds differ (idle {idle_rounds}, this run {rounds})"
        ));
    }
    if idle_stamp != stamp {
        return Err(format!(
            "idle was measured with another build of {}",
            exe.display()
        ));
    }
    Ok(slopes)
}

fn parse_idle(text: &str) -> Option<(Slopes, usize, u128)> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    let [private_mb, handles, rounds, stamp] = fields[..] else {
        return None;
    };
    let slope = |field: &str| field.parse().ok().filter(|v: &f64| v.is_finite());
    let slopes = Slopes {
        private_mb: slope(private_mb)?,
        handles: slope(handles)?,
    };
    Some((slopes, rounds.parse().ok()?, stamp.parse().ok()?))
}

#[cfg(test)]
#[path = "growth_tests.rs"]
mod tests;
