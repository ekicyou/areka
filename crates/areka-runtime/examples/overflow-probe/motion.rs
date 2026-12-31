//! 終わらない動き。時刻から正弦で決めた値を、画面の更新ごとか決めた間隔で当て続ける。

use std::f64::consts::TAU;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use bevy_ecs::prelude::*;

use areka_emo_compose::{Look, Looks, PathStep, PicturePath};
use areka_emo_present::{EmoPresenter, TargetId};
use wintf::ecs::world::TickWaker;

use super::allocs::DRAWS;

/// 1 往復の長さ。
const PERIOD: Duration = Duration::from_secs(4);

/// 当てた回数を記録する間隔。
const REPORT: Duration = Duration::from_secs(1);

/// 動かす相手。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Subject {
    Surface,
    Element(u32),
    Animation(u32),
}

impl Subject {
    pub(super) fn parse(s: &str) -> Option<Self> {
        if s == "surface" {
            Some(Subject::Surface)
        } else if let Some(n) = s.strip_prefix("element") {
            n.parse().ok().map(Subject::Element)
        } else {
            let n = s.strip_prefix("animation")?;
            n.parse().ok().map(Subject::Animation)
        }
    }

    /// 描いている対象のうち、根に最も近い相手。
    fn find(self, pictures: impl Iterator<Item = PicturePath>) -> Option<PicturePath> {
        pictures
            .filter(|path| match (self, path.steps.last()) {
                (Subject::Surface, None) => true,
                (Subject::Element(n), Some(PathStep::Element { number, .. })) => n == *number,
                (Subject::Animation(n), Some(PathStep::Animation(id))) => n == *id,
                _ => false,
            })
            .min_by_key(|path| path.steps.len())
    }
}

/// 動かしている相手と、当てる間隔。
pub(super) struct Motion {
    /// 空なら動かしていない。
    looks: Looks,
    started: Instant,
    /// `None` なら画面の更新ごと。
    interval: Option<Duration>,
    /// 次に当てる時刻（`started` から）。
    due: Duration,
    draws: u32,
    reported: Duration,
}

impl Motion {
    pub(super) fn new() -> Self {
        Motion {
            looks: Looks::new(),
            started: Instant::now(),
            interval: None,
            due: Duration::ZERO,
            draws: 0,
            reported: Duration::ZERO,
        }
    }

    /// 前の動きをやめて `subjects` を動かし始める。描いていない相手が在れば、それを返す。
    pub(super) fn start(
        &mut self,
        presenter: &EmoPresenter,
        target: TargetId,
        subjects: &[Subject],
    ) -> Result<(), Subject> {
        let mut looks = Looks::new();
        for &subject in subjects {
            let plan = presenter.shown_plan(target);
            let path = plan.and_then(|p| subject.find(p.pictures()));
            looks.insert(path.ok_or(subject)?, Look::default());
        }
        tracing::info!(paths = ?looks.keys(), "overflow-probe: loop start");
        *self = Motion {
            looks,
            interval: self.interval,
            ..Motion::new()
        };
        Ok(())
    }

    pub(super) fn stop(&mut self) {
        self.looks.clear();
    }

    pub(super) fn set_fps(&mut self, fps: u32) {
        self.interval = Some(Duration::from_secs(1) / fps);
        self.due = Duration::ZERO;
    }

    /// 当てる時刻なら今の値を当て、次の時刻に起こす。
    pub(super) fn run(
        &mut self,
        presenter: &mut EmoPresenter,
        world: &mut World,
        target: TargetId,
    ) {
        if self.looks.is_empty() {
            return;
        }
        let now = self.started.elapsed();
        if self.advance(now) {
            if let Err(e) = presenter.set_target_looks(world, target, &self.looks) {
                tracing::error!("overflow-probe: 動きの値を当てられない — 動きを止める: {e}");
                self.stop();
                return;
            }
            self.draws += 1;
            DRAWS.fetch_add(1, Ordering::Relaxed);
        }
        let since = now.saturating_sub(self.reported);
        if since >= REPORT {
            tracing::info!(draws = self.draws, ?since, "overflow-probe: loop");
            self.draws = 0;
            self.reported = now;
        }
        // 預かる時刻は全体で 1 つなので、毎回預け直す。
        match self.interval {
            Some(_) => TickWaker::new().wake_after(self.due.saturating_sub(now)),
            None => TickWaker::new().wake(),
        }
    }

    /// 当てる時刻に着いていれば、値と次の時刻を進めて `true`。
    fn advance(&mut self, now: Duration) -> bool {
        if now < self.due {
            return false;
        }
        for (path, look) in &mut self.looks {
            *look = wave(path, now);
        }
        if let Some(interval) = self.interval {
            // 始まりから数えた区切りに乗せると、画面の更新とずれていても毎秒の回数が減らない。
            let passed = now.as_nanos() / interval.as_nanos();
            self.due = interval * (passed as u32 + 1);
        }
        true
    }
}

/// 時刻 `now` の値。サーフェスは縦に縮んで戻り、element は上下に、まとまりは左右に揺れる。
fn wave(path: &PicturePath, now: Duration) -> Look {
    let turn = now.as_secs_f64() % PERIOD.as_secs_f64() / PERIOD.as_secs_f64();
    let s = (turn * TAU).sin() as f32;
    let plain = Look::default();
    match path.steps.last() {
        None | Some(PathStep::Surface { .. }) => Look {
            scale: (1.0, 0.98 + 0.02 * s),
            ..plain
        },
        Some(PathStep::Element { .. }) => Look {
            translate: (0.0, 4.0 * s),
            ..plain
        },
        Some(PathStep::Animation(_)) => Look {
            rotate: 3.0 * s,
            ..plain
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(steps: &[PathStep]) -> PicturePath {
        PicturePath {
            root: 7,
            steps: steps.to_vec(),
        }
    }

    const PART: PathStep = PathStep::Surface { id: 30, nth: 0 };
    const ELEMENT: PathStep = PathStep::Element { number: 0, nth: 0 };
    const GROUP: PathStep = PathStep::Animation(30);

    fn moving(steps: &[PathStep]) -> Motion {
        let mut motion = Motion::new();
        motion.looks.insert(path(steps), Look::default());
        motion
    }

    /// 60 Hz の画面で 2 秒の間に当てる回数。
    fn draws(motion: &mut Motion) -> usize {
        (0..120)
            .filter(|n| motion.advance(Duration::from_secs(1) * *n / 60))
            .count()
    }

    #[test]
    fn a_subject_is_the_drawn_picture_nearest_to_the_root() {
        let inner = path(&[GROUP, PART, ELEMENT]);
        let drawn = [
            path(&[]),
            path(&[GROUP]),
            path(&[GROUP, PART]),
            inner.clone(),
        ];
        let find = |s: Subject| s.find(drawn.iter().cloned());
        assert_eq!(find(Subject::Surface), Some(path(&[])));
        assert_eq!(find(Subject::Animation(30)), Some(path(&[GROUP])));
        assert_eq!(find(Subject::Element(0)), Some(inner.clone()));
        assert_eq!(find(Subject::Element(1)), None);
        assert_eq!(find(Subject::Animation(1)), None);
        let both = [inner, path(&[ELEMENT])];
        let nearest = Subject::Element(0).find(both.into_iter());
        assert_eq!(nearest, Some(path(&[ELEMENT])));
    }

    #[test]
    fn values_follow_the_time_and_come_back_after_a_period() {
        for steps in [&[][..], &[ELEMENT], &[GROUP]] {
            let at = |t: Duration| wave(&path(steps), t);
            let (up, down) = (at(PERIOD / 4), at(PERIOD * 3 / 4));
            assert_ne!(up, down, "{steps:?}");
            assert_ne!(at(Duration::ZERO), up, "{steps:?}");
            assert_eq!(at(PERIOD * 100 + PERIOD / 4), up, "{steps:?}");
        }
    }

    #[test]
    fn a_breathing_surface_stays_inside_its_outline() {
        for n in 0..100 {
            let look = wave(&path(&[]), PERIOD * n / 100);
            assert!((0.9..=1.0).contains(&look.scale.1), "{look:?}");
        }
    }

    #[test]
    fn every_subject_moves_on_every_update_without_an_interval() {
        let mut motion = moving(&[]);
        motion.looks.insert(path(&[GROUP]), Look::default());
        assert_eq!(draws(&mut motion), 120);
        let now = Duration::from_secs(1);
        assert!(motion.advance(now));
        for (path, look) in &motion.looks {
            assert_eq!(*look, wave(path, now));
        }
    }

    #[test]
    fn an_interval_thins_the_updates() {
        let mut motion = moving(&[]);
        motion.set_fps(30);
        // 時刻の丸めで 1 回ずれることがある。
        assert!((59..=61).contains(&draws(&mut motion)));
    }

    #[test]
    fn a_late_update_does_not_make_up_for_the_missed_ones() {
        let mut motion = moving(&[]);
        motion.set_fps(10);
        let at = |ms| Duration::from_millis(ms);
        let applied = [0, 50, 100, 750, 760, 799, 800].map(|ms| motion.advance(at(ms)));
        assert_eq!(applied, [true, false, true, true, false, false, true]);
    }
}
