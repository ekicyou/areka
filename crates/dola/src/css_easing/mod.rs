//! CSS の形（キーワード・cubic-bezier・steps・linear()）の型と評価の式。

mod parse;

pub use parse::{CssParseError, CssParseErrorKind};

/// CSS の形 1 つ。
#[derive(Debug, Clone, PartialEq)]
pub struct CssEasing {
    shape: CssShape,
}

#[derive(Debug, Clone, PartialEq)]
enum CssShape {
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
    CubicBezier { x1: f64, y1: f64, x2: f64, y2: f64 },
    Steps { count: u32, position: StepPosition },
    LinearPoints(Vec<LinearStop>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StepPosition {
    JumpStart,
    JumpEnd,
    JumpNone,
    JumpBoth,
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LinearStop {
    output: f64,
    input_percent: f64,
}

impl CssEasing {
    /// 進み具合（0〜1 に整える）を CSS の定義どおりに写す。
    pub fn evaluate(&self, progress: f64) -> f64 {
        let p = if progress.is_nan() {
            0.0
        } else {
            progress.clamp(0.0, 1.0)
        };
        match &self.shape {
            CssShape::Linear => p,
            CssShape::Ease => cubic_bezier(0.25, 0.1, 0.25, 1.0, p),
            CssShape::EaseIn => cubic_bezier(0.42, 0.0, 1.0, 1.0, p),
            CssShape::EaseOut => cubic_bezier(0.0, 0.0, 0.58, 1.0, p),
            CssShape::EaseInOut => cubic_bezier(0.42, 0.0, 0.58, 1.0, p),
            &CssShape::CubicBezier { x1, y1, x2, y2 } => cubic_bezier(x1, y1, x2, y2, p),
            &CssShape::Steps { count, position } => steps(count, position, p),
            CssShape::LinearPoints(stops) => linear_points(stops, p),
        }
    }
}

impl std::str::FromStr for CssEasing {
    type Err = CssParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse::parse(text)
    }
}

impl std::fmt::Display for CssEasing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.shape {
            CssShape::Linear => f.write_str("linear"),
            CssShape::Ease => f.write_str("ease"),
            CssShape::EaseIn => f.write_str("ease-in"),
            CssShape::EaseOut => f.write_str("ease-out"),
            CssShape::EaseInOut => f.write_str("ease-in-out"),
            CssShape::CubicBezier { x1, y1, x2, y2 } => {
                write!(f, "cubic-bezier({x1}, {y1}, {x2}, {y2})")
            }
            CssShape::Steps { count, position } => match position {
                StepPosition::JumpEnd | StepPosition::End => write!(f, "steps({count})"),
                StepPosition::JumpStart => write!(f, "steps({count}, jump-start)"),
                StepPosition::JumpNone => write!(f, "steps({count}, jump-none)"),
                StepPosition::JumpBoth => write!(f, "steps({count}, jump-both)"),
                StepPosition::Start => write!(f, "steps({count}, start)"),
            },
            CssShape::LinearPoints(stops) => {
                f.write_str("linear(")?;
                for (i, stop) in stops.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{} {}%", stop.output, stop.input_percent)?;
                }
                f.write_str(")")
            }
        }
    }
}

fn bezier_coord(c1: f64, c2: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * t * c1 + 3.0 * u * t * t * c2 + t * t * t
}

fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, p: f64) -> f64 {
    if p == 0.0 || p == 1.0 {
        return p;
    }
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..64 {
        let mid = (lo + hi) / 2.0;
        if bezier_coord(x1, x2, mid) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bezier_coord(y1, y2, (lo + hi) / 2.0)
}

// The "before flag" of the CSS algorithm is always unset: dola has no before phase.
fn steps(count: u32, position: StepPosition, p: f64) -> f64 {
    let count = f64::from(count);
    let mut step = (p * count).floor();
    if matches!(
        position,
        StepPosition::JumpStart | StepPosition::Start | StepPosition::JumpBoth
    ) {
        step += 1.0;
    }
    let jumps = match position {
        StepPosition::JumpStart
        | StepPosition::Start
        | StepPosition::JumpEnd
        | StepPosition::End => count,
        StepPosition::JumpNone => count - 1.0,
        StepPosition::JumpBoth => count + 1.0,
    };
    step.min(jumps) / jumps
}

fn linear_points(stops: &[LinearStop], p: f64) -> f64 {
    let percent = p * 100.0;
    let last = stops.len() - 1;
    let a = stops
        .iter()
        .rposition(|stop| stop.input_percent <= percent)
        .unwrap_or(0)
        .min(last - 1);
    let (a, b) = (stops[a], stops[a + 1]);
    if a.input_percent == b.input_percent {
        return b.output;
    }
    let span = b.input_percent - a.input_percent;
    let direct = a.output + (b.output - a.output) * (percent - a.input_percent) / span;
    if span.is_finite() && direct.is_finite() {
        return direct;
    }
    // Numbers near ±f64::MAX overflow the direct form; halves cannot, and the result saturates.
    let t = if span.is_finite() {
        (percent - a.input_percent) / span
    } else {
        (percent / 2.0 - a.input_percent / 2.0) / (b.input_percent / 2.0 - a.input_percent / 2.0)
    };
    let half = a.output / 2.0 + (b.output / 2.0 - a.output / 2.0) * t;
    (half * 2.0).clamp(f64::MIN, f64::MAX)
}

#[cfg(test)]
mod tests;
