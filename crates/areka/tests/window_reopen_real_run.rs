//! 窓の開閉をくり返し、1 回あたりの private とハンドルの増えを出す走り。
//!
//! 有効にするのは環境変数 `AREKA_WINDOW_REOPEN`（開閉の回数）。未設定なら、どの走りも何もせずに終わる。
//! 回数が [`JUDGE_ROUNDS`] より少ない走りは当たりを付けるだけで、増えの有無は決めない。

use std::fmt;
use std::fs::File;
use std::io;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use temp_path_kit::TempPath;

const ROUNDS_ENV: &str = "AREKA_WINDOW_REOPEN";
/// 増えの有無を決めてよい最小の回数。
const JUDGE_ROUNDS: usize = 100;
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
struct Sample {
    private_mb: f64,
    handles: u32,
}

/// 1 回あたりの傾き。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slopes {
    private_mb: f64,
    handles: f64,
}

/// private の段。`from` 回目の後に上がり始め、`to` 回目で上がりきった。
#[derive(Clone, Debug, PartialEq)]
struct Step {
    from: usize,
    to: usize,
    mb: f64,
}

/// 待つだけの分を引く前の当てはめ。
struct Fit {
    steps: Vec<Step>,
    private_mb: Result<f64, String>,
    handles: Option<f64>,
}

#[derive(Debug, PartialEq)]
enum Verdict {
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
struct Judged {
    growth_mb: Option<f64>,
    growth_handles: Option<f64>,
    verdict: Verdict,
}

/// 走りの回数。`None` なら走りは何もせずに返る。
#[expect(dead_code, reason = "窓を開閉する走りの入口が呼ぶ")]
fn gate() -> Option<usize> {
    let rounds = rounds_from(std::env::var(ROUNDS_ENV).ok().as_deref());
    if rounds.is_none() {
        eprintln!("skip: {ROUNDS_ENV} is not set");
    }
    rounds
}

fn rounds_from(value: Option<&str>) -> Option<usize> {
    let value = value.map(str::trim).filter(|v| !v.is_empty())?;
    match value.parse() {
        Ok(rounds) if rounds > 0 => Some(rounds),
        _ => panic!("{ROUNDS_ENV} must be a round count: {value}"),
    }
}

fn first_fitted_round(rounds: usize) -> usize {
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

fn fit(samples: &[Sample]) -> Fit {
    let private: Vec<f64> = samples.iter().map(|s| s.private_mb).collect();
    let steps = find_steps(&private);
    let fitted = first_fitted_round(samples.len())..=samples.len();
    let inside: Vec<&Step> = steps.iter().filter(|s| fitted.contains(&s.from)).collect();

    let private_mb = if inside.len() > 1 {
        let list: Vec<String> = inside
            .iter()
            .map(|s| format!("{}->{} {:+.1} MB", s.from, s.to, s.mb))
            .collect();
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
fn judge(fit: &Fit, rounds: usize, idle: Result<Slopes, String>) -> Judged {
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
fn build_stamp(exe: &Path) -> io::Result<u128> {
    let modified = exe.metadata()?.modified()?;
    Ok(modified
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos())
}

/// 待つだけの結果を「private の傾き・ハンドルの傾き・回数・実行ファイルの更新時刻」の 1 行で残す。
fn write_idle(path: &Path, slopes: Slopes, rounds: usize, exe: &Path) -> io::Result<()> {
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
fn read_idle(path: &Path, rounds: usize, exe: &Path) -> Result<Slopes, String> {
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

/// 1 回目から `rounds` 回目までの列を作る。ハンドルは 1 回に 56 個増える。
fn samples(rounds: usize, private_mb: impl Fn(usize) -> f64) -> Vec<Sample> {
    (1..=rounds)
        .map(|round| Sample {
            private_mb: private_mb(round),
            handles: 1_000 + 56 * round as u32,
        })
        .collect()
}

/// 1 回に 2 MB 増え、20 回ごとに `drop_mb` 戻る列の値。
fn sawtooth(round: usize, drop_mb: f64) -> f64 {
    100.0 + 2.0 * round as f64 - drop_mb * (round / 20) as f64
}

fn after(round: usize, at: usize, mb: f64) -> f64 {
    if round >= at { mb } else { 0.0 }
}

fn idle(private_mb: f64) -> Result<Slopes, String> {
    Ok(Slopes {
        private_mb,
        handles: 1.0,
    })
}

/// 当てはめと判定を続けて行う。
fn judged(run: &[Sample], idle: Result<Slopes, String>) -> (Fit, Judged) {
    let fit = fit(run);
    let judged = judge(&fit, run.len(), idle);
    (fit, judged)
}

#[track_caller]
fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} は {expected} ± {tolerance} の外"
    );
}

#[test]
fn straight_growth_is_net_of_idle() {
    // 20 回目までの落ち着かない値は傾きに入らない。
    let run = samples(100, |r| {
        if r <= 20 {
            300.0 - r as f64
        } else {
            100.0 + 1.1 * r as f64
        }
    });
    let (fit, judged) = judged(&run, idle(0.1));
    assert_eq!(fit.steps, []);
    assert_near(fit.private_mb.unwrap(), 1.1, 1e-9);
    assert_near(judged.growth_mb.unwrap(), 1.0, 1e-9);
    assert_near(judged.growth_handles.unwrap(), 55.0, 1e-9);
    assert_eq!(judged.verdict, Verdict::Grows);
}

#[test]
fn growth_needs_more_than_the_limit() {
    let run = samples(100, |r| 100.0 + 0.5 * r as f64);
    assert_eq!(judged(&run, idle(0.25)).1.verdict, Verdict::Grows);
    assert_eq!(judged(&run, idle(0.3125)).1.verdict, Verdict::Flat);
}

#[test]
fn one_step_splits_only_the_intercept() {
    let run = samples(100, |r| 100.0 + 0.1 * r as f64 + after(r, 61, 27.0));
    let (fit, judged) = judged(&run, idle(0.0));
    assert_eq!(fit.steps.len(), 1);
    assert_eq!((fit.steps[0].from, fit.steps[0].to), (60, 61));
    assert_near(fit.steps[0].mb, 27.0, 1e-9);
    assert_near(judged.growth_mb.unwrap(), 0.1, 1e-9);
    assert_eq!(judged.verdict, Verdict::Flat);
}

#[test]
fn rounds_inside_a_gradual_step_are_left_out() {
    let run = samples(100, |r| {
        100.0 + after(r, 61, 9.0) + after(r, 62, 9.0) + after(r, 63, 9.0)
    });
    let (fit, judged) = judged(&run, idle(0.0));
    assert_eq!(fit.steps.len(), 1);
    assert_eq!((fit.steps[0].from, fit.steps[0].to), (60, 63));
    assert_near(judged.growth_mb.unwrap(), 0.0, 1e-9);
}

#[test]
fn two_steps_are_undecided_and_named() {
    let run = samples(100, |r| 100.0 + after(r, 41, 26.0) + after(r, 81, 28.0));
    let (_, judged) = judged(&run, idle(0.0));
    assert_eq!(judged.growth_mb, None);
    assert_near(judged.growth_handles.unwrap(), 55.0, 1e-9);
    assert_eq!(
        judged.verdict.to_string(),
        "undecided: 2 steps in the fitted rounds (40->41 +26.0 MB, 80->81 +28.0 MB); run it again"
    );
}

#[test]
fn a_step_before_the_fitted_rounds_does_not_count() {
    for early in [2, 20, 21] {
        let run = samples(100, |r| {
            100.0 + 0.5 * r as f64 + after(r, early, 27.0) + after(r, 61, 27.0)
        });
        let (fit, judged) = judged(&run, idle(0.0));
        assert_eq!(fit.steps.len(), 2, "{early}");
        assert_near(judged.growth_mb.unwrap(), 0.5, 1e-9);
    }
}

#[test]
fn sawtooth_drops_are_not_steps() {
    for drop_mb in [10.0, 15.0, 20.0] {
        let (fit, judged) = judged(&samples(100, |r| sawtooth(r, drop_mb)), idle(0.0));
        assert_eq!(fit.steps, [], "{drop_mb}");
        assert_near(judged.growth_mb.unwrap(), 2.0 - drop_mb / 20.0, 0.1);
        assert_eq!(judged.verdict, Verdict::Grows);
    }
}

#[test]
fn a_step_is_found_anywhere_on_a_noisy_sawtooth() {
    // 戻る回とちょうど重なる段は、差し引きが小さく見分けられないので除く。
    for at in (22..=100).filter(|at| at % 20 != 0) {
        let run = samples(100, |r| {
            let jitter = (r * 37 % 11) as f64 / 5.0 - 1.0;
            sawtooth(r, 20.0) + jitter + after(r, at, 26.0)
        });
        let (fit, judged) = judged(&run, idle(0.0));
        assert_eq!(fit.steps.len(), 1, "{at}: {:?}", fit.steps);
        assert_eq!((fit.steps[0].from, fit.steps[0].to), (at - 1, at));
        assert_near(judged.growth_mb.unwrap(), 1.0, 0.3);
    }
}

#[test]
fn a_rise_that_comes_back_is_not_a_step() {
    for kept in 1..=5 {
        let run = samples(100, |r| {
            100.0
                + 2.0 * r as f64
                + if (61..61 + kept).contains(&r) {
                    27.0
                } else {
                    0.0
                }
        });
        assert_eq!(fit(&run).steps, [], "{kept}");
    }
}

#[test]
fn a_rise_near_the_end_counts_as_a_step() {
    for at in 95..=100 {
        let run = samples(100, |r| 100.0 + after(r, at, 27.0));
        let (fit, judged) = judged(&run, idle(0.0));
        assert_eq!(fit.steps.len(), 1, "{at}");
        assert_near(judged.growth_mb.unwrap(), 0.0, 1e-9);
    }
}

#[test]
fn a_fast_leak_is_growth_and_not_steps() {
    let (fit, judged) = judged(&samples(100, |r| 100.0 + 8.0 * r as f64), idle(0.0));
    assert_eq!(fit.steps, []);
    assert_eq!(judged.verdict, Verdict::Grows);
}

#[test]
fn a_short_run_fits_from_the_sixth_round_and_is_rough_only() {
    for rounds in [20, 30, 99] {
        let run = samples(rounds, |r| if r <= 5 { 90.0 } else { 100.0 + r as f64 });
        let (_, judged) = judged(&run, idle(0.0));
        assert_near(judged.growth_mb.unwrap(), 1.0, 1e-9);
        assert_near(judged.growth_handles.unwrap(), 55.0, 1e-9);
        assert_eq!(judged.verdict, Verdict::RoughOnly);
    }
}

#[test]
fn too_few_rounds_are_undecided() {
    for rounds in [0, 3, 6] {
        let (_, judged) = judged(&samples(rounds, |_| 100.0), idle(0.0));
        assert_eq!(
            judged.verdict,
            Verdict::Undecided("too few rounds to fit a line".into())
        );
    }
}

#[test]
fn no_verdict_without_a_matching_idle_result() {
    let root = TempPath::under_target("window-reopen-idle");
    let (exe, saved) = (
        root.child("child.exe"),
        root.child("out/areka_idle.idle.txt"),
    );
    std::fs::write(&exe, "").unwrap();
    let run = samples(100, |r| 100.0 + r as f64);
    let reason = |rounds| {
        let (fit, judged) = judged(&run, read_idle(&saved, rounds, &exe));
        assert_eq!(judged.growth_mb, None);
        assert_near(fit.private_mb.unwrap(), 1.0, 1e-9);
        match judged.verdict {
            Verdict::Undecided(reason) => reason,
            other => panic!("判定が出た: {other:?}"),
        }
    };

    assert!(reason(100).starts_with("no idle result"));

    let slopes = Slopes {
        private_mb: 0.1 + 0.2,
        handles: -1.5,
    };
    write_idle(&saved, slopes, 100, &exe).unwrap();
    assert_eq!(read_idle(&saved, 100, &exe), Ok(slopes));
    assert_eq!(
        judged(&run, read_idle(&saved, 100, &exe)).1.verdict,
        Verdict::Grows
    );

    assert!(reason(20).starts_with("idle rounds differ"));

    let later = std::fs::metadata(&exe).unwrap().modified().unwrap() + Duration::from_secs(1);
    File::options()
        .write(true)
        .open(&exe)
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert!(reason(100).starts_with("idle was measured with another build"));

    for broken in ["", "NaN 0 100 0", "0 0 100", "0 0 100 0 0"] {
        std::fs::write(&saved, broken).unwrap();
        assert!(
            reason(100).starts_with("unreadable idle result"),
            "{broken}"
        );
    }
}

#[test]
fn runs_do_nothing_unless_a_round_count_is_given() {
    assert_eq!(rounds_from(None), None);
    assert_eq!(rounds_from(Some(" ")), None);
    assert_eq!(rounds_from(Some("100")), Some(100));
}

#[test]
#[should_panic(expected = "AREKA_WINDOW_REOPEN")]
fn a_bad_round_count_is_not_taken_as_unset() {
    rounds_from(Some("many"));
}
