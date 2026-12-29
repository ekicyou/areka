//! 増えの計算と判定の可否の試験（子を起こさない・常時のテストで走る）。

use std::fs::File;
use std::time::Duration;

use temp_path_kit::TempPath;

use super::*;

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
fn a_rise_below_the_step_height_is_not_a_step() {
    let run = samples(100, |r| 100.0 + after(r, 61, 12.0));
    assert_eq!(fit(&run).steps, []);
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
