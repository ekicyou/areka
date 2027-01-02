//! 見た目が変わらない時刻を飛ばす台帳の、値を渡す時刻と起きる時刻のテスト。

use dola::TimePoint;
use dola::runtime::NextChange::{self, At, EveryFrame, Never};

use super::*;
use crate::motion::test_support::Scene;
use crate::origin::PathStep;
use crate::pattern::PatternState;

/// 画面の更新の間隔（およそ 120 Hz）。4 つに割り切れる。
const REFRESH: i64 = 83_332;
const QUARTER: i64 = REFRESH / 4;
/// 1 秒の更新の回数。
const SECOND: i64 = 120;

#[path = "ledger_clock_tests.rs"]
mod clock;

const PICTURES: &[(&str, (u32, u32))] = &[("body.png", (20, 30)), ("arm.png", (4, 6))];

/// 絵 1 枚に、定義 `rows` の動き `m` を当てたシェル。
fn moving(rows: &str) -> String {
    format!(
        "keyframe.m\n{{\n{rows}\n}}\n\
         surface0\n{{\nelement0,overlay,body.png,0,0,--keyframe,m\n}}\n"
    )
}

/// `secs` 秒で `far` px まで行って戻る動きを、終わらずに繰り返す。
fn swing(secs: u32, far: f64, easing: &str) -> String {
    moving(&format!(
        "target,translate-x\ntime,{secs}s\neasing,{easing}\niteration-count,infinite\n\
         frame,0%,0\nframe,50%,{far}\nframe,100%,0"
    ))
}

/// 飛ばす台帳と、同じ種で値が変わるたびに答える台帳を、同じ時刻で比べる席。
struct Screen {
    scene: Scene,
    plan: DrawPlan,
    skipping: ShellMotions,
    every: ShellMotions,
    serial: u64,
    /// 飛ばす台帳が最後に頼んだ、次に起きる時。
    next: NextChange,
    /// 飛ばす台帳が最後に渡した値。
    drawn: Looks,
    /// その時刻の本当の値。
    truth: Looks,
    /// 起きた回数と、値を渡した更新の番号。
    wakes: usize,
    draws: Vec<i64>,
}

fn at(ticks: i64) -> TimePoint {
    TimePoint::from_ticks(1_000_000_000 + ticks)
}

impl Screen {
    fn new(text: &str) -> Self {
        Self::with(text, PICTURES, Widths::DEFAULT)
    }

    fn with(text: &str, pictures: &[(&str, (u32, u32))], widths: Widths) -> Self {
        let scene = Scene::new(text, pictures);
        assert_eq!(scene.issues, []);
        let plan = scene.plan(0, &[], &PatternState::default());
        Self {
            scene,
            plan,
            skipping: ShellMotions::new(7).skipping(widths),
            every: ShellMotions::new(7),
            serial: 1,
            next: EveryFrame,
            drawn: Looks::new(),
            truth: Looks::new(),
            wakes: 0,
            draws: Vec::new(),
        }
    }

    fn input(&self, ticks: i64) -> MotionInput<'_> {
        MotionInput {
            scope: 0,
            world: &self.scene.world,
            atlas: &self.scene.atlas,
            plan: Some(&self.plan),
            surface: Some(0),
            shown_serial: self.serial,
            presence: Presence::Seen,
            reappeared: false,
            em: 20.0,
            now: at(ticks),
        }
    }

    /// 本当の値を `ticks` の時刻へ進める。
    fn learn(&mut self, ticks: i64) {
        let mut every = std::mem::replace(&mut self.every, ShellMotions::new(0));
        if let Some(looks) = every.advance(self.input(ticks), &mut Vec::new()).looks {
            self.truth.clone_from(looks);
        }
        self.every = every;
    }

    /// 更新 `frame` を、起こされていれば回す。値を渡したかを返す。渡した値は、その時刻の本当の値である。
    fn refresh(&mut self, frame: i64) -> bool {
        self.refresh_at(frame * REFRESH, frame)
    }

    /// 時刻 `ticks` に来た更新 `frame` を、起こされていれば回す。
    fn refresh_at(&mut self, ticks: i64, frame: i64) -> bool {
        self.learn(ticks);
        let woken = match self.next {
            EveryFrame => true,
            At(due) => due <= at(ticks),
            Never => false,
        };
        if !woken {
            return false;
        }
        self.wakes += 1;
        let mut skipping = std::mem::replace(&mut self.skipping, ShellMotions::new(0));
        let output = skipping.advance(self.input(ticks), &mut Vec::new());
        self.next = output.next;
        let handed = output.looks.cloned();
        self.skipping = skipping;
        let Some(looks) = handed else {
            return false;
        };
        assert_eq!(looks, self.truth, "更新 {frame} で渡した値");
        self.drawn = looks;
        self.draws.push(frame);
        true
    }

    /// 更新 `frames` を順に回し、値を渡した回数を返す。
    fn run(&mut self, frames: std::ops::Range<i64>) -> usize {
        frames.filter(|&frame| self.refresh(frame)).count()
    }

    /// 更新 `frame` を回し、次の更新までを 4 つに刻んで、本当の値と最後に渡した値の離れ方を `gap` で測る。
    /// 離れ方が、`width` に、その更新の間に本当の値が動いた分を足した値を越えないことを確かめる。
    fn watch(&mut self, frame: i64, width: f64, gap: impl Fn(&Looks, &Looks) -> f64) {
        self.refresh(frame);
        let base = self.truth.clone();
        for quarter in 1..=4 {
            self.learn(frame * REFRESH + quarter * QUARTER);
            let (apart, within) = (gap(&self.truth, &self.drawn), gap(&self.truth, &base));
            assert!(
                apart <= width + within + 1e-4,
                "更新 {frame} の {quarter}/4 で {apart} 離れた（その間に動いた分は {within}）"
            );
        }
    }
}

const BODY: PathStep = PathStep::Element { number: 0, nth: 0 };

fn body(looks: &Looks) -> Look {
    let path = PicturePath {
        root: 0,
        steps: vec![BODY],
    };
    looks.get(&path).copied().unwrap_or_default()
}

fn shift(a: &Looks, b: &Looks) -> f64 {
    f64::from((body(a).translate.0 - body(b).translate.0).abs())
}

#[test]
fn a_slow_motion_is_handed_over_far_less_often_than_the_screen_refreshes() {
    // 4 秒で 4 px 進んで戻る。1 秒に 2 px なので、1/4 px ごとなら 1 秒に 8 回。
    let mut screen = Screen::new(&swing(4, 4.0, "linear"));
    let draws = screen.run(0..4 * SECOND);
    assert!((30..=36).contains(&draws), "{draws} 回");
}

#[test]
fn a_fast_motion_is_handed_over_at_every_refresh() {
    // 1 秒に 100 px 進む。
    let mut screen = Screen::new(&swing(4, 200.0, "linear"));
    assert_eq!(screen.run(0..SECOND), SECOND as usize);
    assert_eq!(screen.wakes, SECOND as usize);
}

#[test]
fn nothing_wakes_the_ledger_between_two_values_it_hands_over() {
    let mut screen = Screen::new(&swing(8, 16.0, "linear"));
    // 初めの 2 回で、更新の間隔を測る。
    screen.run(0..2);
    let (wakes, draws) = (screen.wakes, screen.draws.len());
    // 折り返しの前まで。
    screen.run(2..3 * SECOND);
    let (wakes, draws) = (screen.wakes - wakes, screen.draws.len() - draws);
    assert_eq!(wakes, draws);
    assert!(draws > 40, "{draws} 回");
}

#[test]
fn the_value_never_strays_from_the_last_one_handed_over_by_more_than_the_width() {
    for easing in [
        "linear",
        "ease-in",
        "ease-in-out",
        "cubic-bezier(0.3, -0.6, 0.7, 1.6)",
        "cubic-bezier(0, 1.2, 1, -0.2)",
        "steps(7)",
        "step-end",
        "linear(0, 0.9 10%, 0.1 20%, 1)",
    ] {
        for (secs, far) in [(2, 3.0), (4, 40.0), (12, 2.0)] {
            let mut screen = Screen::new(&swing(secs, far, easing));
            for frame in 0..i64::from(secs) * SECOND * 2 {
                screen.watch(frame, Widths::DEFAULT.corner, shift);
            }
            let refreshes = screen.wakes as i64;
            assert!(
                refreshes < i64::from(secs) * SECOND * 2 || far > 30.0,
                "{easing} {secs} 秒 {far} px"
            );
        }
    }
}

#[test]
fn opacity_and_clip_edges_are_held_within_their_widths_too() {
    let fade = moving(
        "target,alpha\ntime,6s\neasing,ease-in-out\niteration-count,infinite\n\
         frame,0%,100%\nframe,50%,70%\nframe,100%,100%",
    );
    let opacity = |a: &Looks, b: &Looks| f64::from((body(a).opacity - body(b).opacity).abs());
    let mut screen = Screen::new(&fade);
    for frame in 0..12 * SECOND {
        screen.watch(frame, Widths::DEFAULT.opacity, opacity);
    }
    // 30% を 3 秒で変えるので、1/255 ごとなら 1 秒に 25 回ほど。
    assert!(
        (250..=400).contains(&screen.draws.len()),
        "{:?}",
        screen.draws.len()
    );

    let trim = moving(
        "target,clipping\ntime,8s\neasing,linear\niteration-count,infinite\n\
         frame,0%,0 0 0 0\nframe,50%,0 6 0 0\nframe,100%,0 0 0 0",
    );
    let top = |looks: &Looks| body(looks).crop.map_or(0.0, |crop| f64::from(crop.top));
    let mut screen = Screen::new(&trim);
    for frame in 0..8 * SECOND {
        screen.watch(frame, Widths::DEFAULT.corner, |a, b| {
            (top(a) - top(b)).abs()
        });
    }
    // 6 px を 4 秒で切るので、1/4 px ごとなら 1 秒に 6 回。
    assert!(
        (44..=56).contains(&screen.draws.len()),
        "{:?}",
        screen.draws.len()
    );
}

/// 3 秒待ち、1 秒で 1 px から 1.1 px へ進み、2 秒空けて 3 回繰り返して止まる。止まると何も変えない姿に戻る。
const PAUSING: &str = "target,translate-x\ntime,1s\neasing,linear\ndelay,3s\niteration-count,3\n\
                       iteration-delay,2s\nframe,0%,1\nframe,100%,1.1";

#[test]
fn a_start_a_jump_a_repeat_and_an_end_are_handed_over_at_the_first_refresh_after_them() {
    let mut screen = Screen::new(&moving(PAUSING));
    screen.run(0..12 * SECOND);
    // 待ちの終わり・周回の終わり（2 回）・次の周回の始まり（2 回）・最後の終わり。どれも幅より小さい。
    let marks = [3.0, 4.0, 6.0, 7.0, 9.0, 10.0]
        .map(|secs: f64| (secs * 10_000_000.0 / REFRESH as f64).ceil() as i64);
    assert_eq!(screen.draws, [&[0][..], &marks].concat());
    assert_eq!(screen.next, Never);
    assert_eq!(body(&screen.drawn), Look::default(), "何も変えない姿に戻る");

    let hop = moving(
        "target,translate-x\ntime,2s\neasing,step-end\niteration-count,infinite\n\
         frame,0%,0\nframe,50%,0.1\nframe,100%,0.1",
    );
    let mut screen = Screen::new(&hop);
    screen.run(0..4 * SECOND + 2);
    let marks = [0.0, 1.0, 2.0, 3.0, 4.0]
        .map(|secs: f64| (secs * 10_000_000.0 / REFRESH as f64).ceil() as i64);
    assert_eq!(screen.draws, marks);
}

#[test]
fn the_last_value_of_a_motion_is_handed_over_while_another_keeps_moving() {
    // 絵は 1 秒で 0.1 px だけ進んで止まり、サーフェスは 100 秒で 0.1 px 進む。どちらも幅より小さい。
    let text = "\
        keyframe.短い\n{\ntarget,translate-x\ntime,1s\neasing,linear\nfill-mode,forwards\n\
        frame,0%,0\nframe,100%,0.1\n}\n\
        keyframe.長い\n{\ntarget,translate-y\ntime,100s\neasing,linear\n\
        frame,0%,0\nframe,100%,0.1\n}\n\
        surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,短い\nkeyframe,長い\n}\n";
    let mut screen = Screen::new(text);
    screen.run(0..3 * SECOND);
    let end = (10_000_000.0 / REFRESH as f64).ceil() as i64;
    assert!(screen.draws.contains(&end), "{:?}", screen.draws);
    assert_eq!(body(&screen.drawn).translate.0, 0.1);
}

#[test]
fn a_changed_picture_takes_the_value_of_that_time_even_within_the_width() {
    let mut screen = Screen::new(&swing(8, 16.0, "linear"));
    screen.run(0..40);
    let resting = (41..60)
        .find(|&frame| !screen.refresh(frame))
        .expect("休む");
    for redraw in 0..3 {
        let frame = resting + 1 + redraw;
        match redraw {
            // 表情・着せ替え・コマが替わった。
            0 => screen.serial += 1,
            // 絵の 1 画素の大きさが替わった。
            1 => screen.skipping.on_screen(0, 1.5, false),
            // 値を渡さないのに描き直された。
            _ => screen.skipping.on_screen(0, 1.5, true),
        }
        screen.next = EveryFrame;
        assert!(screen.refresh(frame), "{redraw}");
        assert_eq!(screen.draws.last(), Some(&frame));
    }
}

#[test]
fn a_larger_picture_on_the_screen_is_handed_over_more_often() {
    let draws = |scale: f64| {
        let mut screen = Screen::new(&swing(8, 16.0, "linear"));
        screen.refresh(0);
        screen.skipping.on_screen(0, scale, false);
        screen.run(1..4 * SECOND)
    };
    let (half, whole, double) = (draws(0.5), draws(1.0), draws(2.0));
    // 1 秒に 4 px 進む。物理画素の 1/4 を越えた最初の更新で渡すので、等倍では更新 8 回ごと、2 倍では 4 回ごと、
    // 半分では 16 回ごとになる。
    assert_eq!((half, whole, double), (30, 59, 120));
}

#[test]
fn the_width_of_zero_answers_as_the_ledger_that_never_skips() {
    for text in [
        swing(8, 16.0, "ease-in-out"),
        swing(2, 0.01, "steps(3)"),
        moving(PAUSING),
    ] {
        let mut screen = Screen::with(&text, PICTURES, Widths::EVERY_CHANGE);
        let mut plain = ShellMotions::new(7);
        for frame in 0..8 * SECOND {
            let input = screen.input(frame * REFRESH);
            let expected = plain.advance(input, &mut Vec::new());
            let expected = (expected.looks.cloned(), expected.next);
            let mut skipping = std::mem::replace(&mut screen.skipping, ShellMotions::new(0));
            let output = skipping.advance(screen.input(frame * REFRESH), &mut Vec::new());
            assert_eq!((output.looks.cloned(), output.next), expected, "{frame}");
            screen.skipping = skipping;
        }
    }
}

#[test]
fn a_random_pause_is_the_same_for_the_value_now_and_the_value_ahead() {
    let text = moving(
        "target,translate-x\ntime,500ms\neasing,ease-in-out\niteration-count,infinite\n\
         iteration-delay,100ms-900ms\nframe,0%,0\nframe,50%,3\nframe,100%,0",
    );
    let mut screen = Screen::new(&text);
    for frame in 0..20 * SECOND {
        screen.watch(frame, Widths::DEFAULT.corner, shift);
    }
    assert!(screen.wakes < 12 * SECOND as usize, "{} 回", screen.wakes);
}

#[test]
fn a_picture_moved_by_itself_and_by_its_parent_counts_both_movements() {
    // サーフェスも中の絵も、10 秒で 1 px ずつ同じ向きへ進む。絵は画面の上で 2 px 進む。
    let text = "\
        keyframe.進む\n{\ntarget,translate-x\ntime,10s\neasing,linear\nframe,0%,0\nframe,100%,1\n}\n\
        surface0\n{\nelement0,overlay,body.png,0,0,--keyframe,進む\nkeyframe,進む\n}\n";
    let whole = |looks: &Looks| {
        let root = PicturePath {
            root: 0,
            steps: Vec::new(),
        };
        let root = looks.get(&root).copied().unwrap_or_default();
        f64::from(root.translate.0 + body(looks).translate.0)
    };
    let mut screen = Screen::new(text);
    for frame in 0..10 * SECOND {
        screen.watch(frame, Widths::DEFAULT.corner, |a, b| {
            (whole(a) - whole(b)).abs()
        });
    }
    // 1 秒に 0.2 px なので、1/4 px ごとなら 10 秒で 8 回。片方だけを見ると 4 回で足りてしまう。
    assert_eq!(screen.draws.len(), 1 + 7);
}

#[test]
fn two_scopes_rest_without_disturbing_each_other() {
    let (slow, fast) = (swing(8, 16.0, "linear"), swing(4, 200.0, "linear"));
    let alone = {
        let mut screen = Screen::new(&slow);
        screen.run(0..3 * SECOND)
    };
    let mut screen = Screen::new(&slow);
    let other = Scene::new(&fast, PICTURES);
    let plan = other.plan(0, &[], &PatternState::default());
    let mut handed = 0;
    for frame in 0..3 * SECOND {
        screen.refresh(frame);
        let input = MotionInput {
            scope: 1,
            world: &other.world,
            atlas: &other.atlas,
            plan: Some(&plan),
            ..screen.input(frame * REFRESH)
        };
        let output = screen.skipping.advance(input, &mut Vec::new());
        handed += usize::from(output.looks.is_some());
        assert_eq!(output.next, EveryFrame);
    }
    assert_eq!(handed, 3 * SECOND as usize);
    assert_eq!(screen.draws.len(), alone);
}

#[test]
fn looking_ahead_is_bounded_and_waits_for_the_refresh_interval() {
    // 100 秒で 1 px。幅を越えるのは 25 秒ごとなので、先を見られるだけ見て起きる。
    let mut screen = Screen::new(&swing(200, 1.0, "linear"));
    assert!(screen.refresh(0));
    assert_eq!(screen.next, EveryFrame, "更新の間隔をまだ知らない");
    assert!(!screen.refresh(1));
    // 最後に値を確かめた時刻のすぐ後。確かめる時刻は、更新の見込みの時刻より少し後ろに置く。
    let checked = (1 + PROBES as i64) * REFRESH + REFRESH / LATE;
    assert_eq!(screen.next, At(at(checked + 1)));
    screen.run(2..5 * SECOND);
    assert_eq!(screen.draws, [0]);
    assert_eq!(screen.wakes, 2 + (5 * SECOND as usize - 2) / (PROBES + 1));
}
