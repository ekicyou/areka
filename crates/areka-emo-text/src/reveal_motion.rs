//! 字の動き（姿の関数）。

use dola::time::TimeSpan;

/// 動きの種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionKind {
    Hop,
    Swing,
    #[cfg(test)]
    Probe,
}

/// 動きの種類とその長さ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    pub kind: MotionKind,
    pub length: TimeSpan,
}

/// ある瞬間の字の姿。ずれは字の大きさに対する割合（右と下が正）、傾きは度（時計回りが正）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) struct Pose {
    pub dx: f32,
    pub dy: f32,
    pub tilt: f32,
}

/// 経過から姿を返す。始まる前と終わった後（長さ 0 を含む）は、種類によらず 0 の姿。
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) fn pose(motion: Motion, elapsed: TimeSpan) -> Pose {
    let (e, l) = (elapsed.as_ticks(), motion.length.as_ticks());
    if e <= 0 || e >= l {
        return Pose::default();
    }
    let p = (e as f64 / l as f64) as f32;
    let arch = 4.0 * p * (1.0 - p);
    let wave = (4.0 * std::f32::consts::PI * p).sin();
    match motion.kind {
        MotionKind::Hop => Pose {
            dy: -0.3 * arch,
            ..Pose::default()
        },
        MotionKind::Swing => Pose {
            tilt: 15.0 * (1.0 - p) * wave,
            ..Pose::default()
        },
        #[cfg(test)]
        MotionKind::Probe => Pose {
            dx: 0.2 * wave,
            dy: -0.8 * arch,
            tilt: 30.0 * wave,
        },
    }
}

#[cfg(test)]
#[path = "reveal_motion_tests.rs"]
mod tests;
