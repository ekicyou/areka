//! 画面の更新が揺れる・抜ける・間隔が変わる時計での、値を渡す時刻のテスト。

use super::*;

/// 1 秒のティック。
const SEC: f64 = 10_000_000.0;

/// 更新の時刻の作り方。
#[derive(Clone, Copy)]
struct Clock {
    /// 1 秒の更新の回数。
    hz: f64,
    /// 更新の時刻が前後に揺れる幅。間隔に対する割合。
    jitter: f64,
    /// 更新が抜ける割合。
    dropped: f64,
    /// 更新 1 回ごとに、間隔が伸びる割合。
    drift: f64,
    /// 初めの 4 回だけの、1 秒の更新の回数。台帳はこの間隔を覚える。
    learned: f64,
}

impl Clock {
    const fn steady(hz: f64) -> Self {
        Self {
            hz,
            jitter: 0.0,
            dropped: 0.0,
            drift: 0.0,
            learned: hz,
        }
    }

    /// `secs` 秒の間の更新の時刻。種が同じなら同じ列になる。
    fn refreshes(&self, seed: u64, secs: f64) -> Vec<i64> {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1_u64 << 53) as f64
        };
        let (mut ideal, mut times) = (0.0, vec![0]);
        let mut interval = SEC / self.learned;
        for count in 0.. {
            if count == 4 {
                interval = SEC / self.hz;
            }
            ideal += interval;
            if ideal > secs * SEC {
                break;
            }
            interval *= 1.0 + self.drift;
            let (shake, lost) = (random() * 2.0 - 1.0, random() < self.dropped);
            if !lost {
                times.push((ideal + shake * self.jitter * interval) as i64);
            }
        }
        times
    }
}

/// 揺れ・抜け・間隔の伸び・覚えた間隔との違いと、60・144・240 Hz の画面。
fn clocks() -> Vec<(&'static str, Clock)> {
    let steady = Clock::steady(120.0);
    vec![
        (
            "2% 揺れる",
            Clock {
                jitter: 0.02,
                ..steady
            },
        ),
        (
            "30% 揺れる",
            Clock {
                jitter: 0.3,
                ..steady
            },
        ),
        (
            "抜ける",
            Clock {
                jitter: 0.02,
                dropped: 0.15,
                ..steady
            },
        ),
        (
            "間隔が伸びる",
            Clock {
                jitter: 0.01,
                drift: 0.000_5,
                ..steady
            },
        ),
        (
            "覚えたより遅い",
            Clock {
                hz: 60.0,
                jitter: 0.01,
                ..steady
            },
        ),
        (
            "覚えたより速い",
            Clock {
                hz: 240.0,
                jitter: 0.01,
                ..steady
            },
        ),
        ("60 Hz", Clock::steady(60.0)),
        ("144 Hz", Clock::steady(144.0)),
        ("240 Hz", Clock::steady(240.0)),
    ]
}

/// 絵の左上が、画面の上で離れている距離。サーフェスと絵の位置の動きを足して数える。
fn apart(a: &Looks, b: &Looks) -> f64 {
    let place = |looks: &Looks| {
        let root = PicturePath {
            root: 0,
            steps: Vec::new(),
        };
        let (root, body) = (looks.get(&root).copied().unwrap_or_default(), body(looks));
        (
            f64::from(root.translate.0 + body.translate.0),
            f64::from(root.translate.1 + body.translate.1),
        )
    };
    let (a, b) = (place(a), place(b));
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Screen {
    /// 更新 `times` を順に回し、守れなかった決まりを返す。渡した値がその時刻の値であることは、回すたびに確かめる。
    /// - `marks`（秒）の時刻か、その後の最初の更新で、その更新の時刻の値が画面に出ている。
    /// - 最後に渡した値からの離れ方が、幅に、最後の更新から本当の値が動いた分を足した値を越えない。
    fn follow(&mut self, times: &[i64], marks: &[f64]) -> Vec<String> {
        let (mut faults, mut before) = (Vec::new(), i64::MIN);
        for (n, &ticks) in times.iter().enumerate() {
            self.refresh_at(ticks, n as i64);
            let passed = marks.iter().map(|secs| (secs * SEC).round() as i64);
            let passed = passed.filter(|&mark| before < mark && mark <= ticks);
            if self.drawn != self.truth {
                faults.extend(passed.map(|mark| format!("{mark} の値が更新 {ticks} で出ていない")));
            }
            before = ticks;
            let Some(&next) = times.get(n + 1) else {
                break;
            };
            let base = self.truth.clone();
            for quarter in 1..=4 {
                self.learn(ticks + (next - ticks) * quarter / 4);
                let (gap, within) = (apart(&self.truth, &self.drawn), apart(&self.truth, &base));
                if gap > Widths::DEFAULT.corner + within + 1e-4 {
                    faults.push(format!(
                        "更新 {ticks} の {quarter}/4 で {gap} 離れた（その間に動いた分は {within}）"
                    ));
                }
            }
        }
        faults
    }
}

/// `text` のシェルを、どの時計でも `secs` 秒回す。`marks` は、値が跳ぶ・動きが始まる・終わる時刻（秒）。
fn follow_on_every_clock(text: &str, secs: f64, marks: &[f64]) {
    let mut faults = Vec::new();
    for (name, clock) in clocks() {
        for seed in 1..=3 {
            let mut screen = Screen::new(text);
            let found = screen.follow(&clock.refreshes(seed, secs), marks);
            faults.extend(
                found
                    .into_iter()
                    .map(|fault| format!("{name} {seed}: {fault}")),
            );
        }
    }
    assert!(
        faults.is_empty(),
        "{} 件\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// 0.1 秒おきの時刻。
fn tenths(marks: impl IntoIterator<Item = u32>) -> Vec<f64> {
    marks
        .into_iter()
        .map(|mark| f64::from(mark) / 10.0)
        .collect()
}

/// 100 秒で 2 px 進み続ける、サーフェス自身の動き。
const SLOW: &str = "keyframe.遅い\n{\ntarget,translate-y\ntime,100s\neasing,linear\n\
                    iteration-count,infinite\nframe,0%,0\nframe,100%,2\n}\n";

/// `SLOW` で動くサーフェスの絵 1 枚に、定義 `rows` の動きを当てたシェル。
fn beside_slow(rows: &str) -> String {
    format!(
        "{SLOW}keyframe.m\n{{\n{rows}\n}}\n\
         surface0\n{{\nelement0,overlay,body.png,0,0,--keyframe,m\nkeyframe,遅い\n}}\n"
    )
}

#[test]
fn the_end_of_a_motion_is_on_the_screen_at_the_first_refresh_of_any_clock() {
    // 0.7 秒で 1.4 px 進んで止まり、何も変えない姿に戻る。
    let text = moving("target,translate-x\ntime,700ms\neasing,linear\nframe,0%,0\nframe,100%,1.4");
    follow_on_every_clock(&text, 1.0, &[0.7]);
}

#[test]
fn a_jump_inside_a_lap_and_back_to_its_head_is_on_the_screen_at_the_first_refresh_of_any_clock() {
    // 1 秒で 4 px。半分の所で 2.4 px 跳び、周回の頭で 0 へ戻る。
    let text = moving(
        "target,translate-x\ntime,1s\neasing,linear(0, 0.2 50%, 0.8 50%, 1)\n\
         iteration-count,infinite\nframe,0%,0\nframe,100%,4",
    );
    follow_on_every_clock(&text, 4.0, &tenths((5..=40).step_by(5)));
}

#[test]
fn a_waiting_motion_starts_and_ends_at_the_first_refresh_of_any_clock_beside_a_slow_one() {
    // 0.3 秒待ち、0.2 秒で 1 px から 1.1 px へ進み、0.3 秒空けて 8 回繰り返す。
    let text = beside_slow(
        "target,translate-x\ntime,200ms\neasing,linear\ndelay,300ms\niteration-count,8\n\
         iteration-delay,300ms\nframe,0%,1\nframe,100%,1.1",
    );
    let marks = (0..8).flat_map(|lap| [3 + 5 * lap, 5 + 5 * lap]);
    follow_on_every_clock(&text, 4.2, &tenths(marks));
}

#[test]
fn a_step_narrower_than_the_width_is_on_the_screen_at_the_first_refresh_of_any_clock() {
    // 0.2 秒ごとに 0.1 px ずつ跳び、0.8 秒で頭へ戻る。
    let text = beside_slow(
        "target,translate-x\ntime,800ms\neasing,steps(4)\niteration-count,infinite\n\
         frame,0%,0\nframe,100%,0.4",
    );
    follow_on_every_clock(&text, 4.0, &tenths((2..=40).step_by(2)));
}

#[test]
fn a_slow_swing_stays_within_the_width_of_the_last_value_on_any_clock() {
    // 3 秒で 6 px 行って戻る。折り返しの近くでは遅く、間では速い。
    follow_on_every_clock(&swing(3, 6.0, "ease-in-out"), 3.0, &[]);
}

/// 幅 382・高さ 547 のサーフェス自身が、4 秒で 4% 伸び縮みする。描く回数を測る検体の呼吸と同じ動き。
const BREATH: &str = "\
    keyframe.breath\n{\ntarget,scaling-y\ntime,4s\niteration-count,infinite\neasing,ease-in-out\n\
    frame,0%,0.98\nframe,25%,1\nframe,75%,0.96\nframe,100%,0.98\n}\n\
    surface0\n{\nkeyframe,breath\nelement0,overlay,body.png,0,0\n}\n";

/// 離れる時刻は、値を確かめた 2 つの時刻の間としか分からない。その間に来た更新は、まだ離れていなくても起こす。
/// 起こす回数がどれだけ増えるかを、更新が決まった間隔で来る時計と、揺れる時計で押さえる。
#[test]
fn a_breathing_picture_wakes_the_ledger_little_more_often_than_it_is_handed_over() {
    let steady = Clock::steady(120.0);
    let shaking = Clock {
        jitter: 0.02,
        ..steady
    };
    for (name, clock) in [("決まった間隔", steady), ("2% 揺れる", shaking)] {
        let mut screen = Screen::with(BREATH, &[("body.png", (382, 547))], Widths::DEFAULT);
        let times = clock.refreshes(1, 8.0);
        for (n, &ticks) in times.iter().enumerate() {
            screen.refresh_at(ticks, n as i64);
        }
        let (wakes, draws) = (screen.wakes, screen.draws.len());
        assert!(draws * 3 < times.len(), "{name}: {draws} 回描いた");
        assert!(
            wakes * 8 <= draws * 9,
            "{name}: {wakes} 回起きて {draws} 回描いた"
        );
    }
}
