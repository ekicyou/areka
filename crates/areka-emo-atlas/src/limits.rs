//! 動く絵の 3 つの上限の解き方（環境変数 → 覚えた値 → 既定）と判定。
//!
//! 環境変数はプロセスで 1 回だけ読み、覚えた値は [`AnimationLimits::set_remembered`] で
//! 差し替える。[`AnimationLimits::current`] は呼ぶたびに項目ごとに解く。

use std::env::VarError;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::decode::AnimationInfo;
use crate::pack::PackConfig;

/// 動く絵 1 つのコマの枚数の上限。
pub(crate) const MAX_FRAMES_ENV: &str = "AREKA_ANIMATED_IMAGE_MAX_FRAMES";
/// 動く絵 1 つの全コマの画素の量（枚数 × 幅 × 高さ）の上限。
pub(crate) const MAX_PIXELS_ENV: &str = "AREKA_ANIMATED_IMAGE_MAX_PIXELS";
/// `bake` 1 回の、動く絵の全コマの画素の量の合計の上限。
pub(crate) const MAX_TOTAL_PIXELS_ENV: &str = "AREKA_ANIMATED_IMAGE_MAX_TOTAL_PIXELS";

const ENV_NAMES: [&str; 3] = [MAX_FRAMES_ENV, MAX_PIXELS_ENV, MAX_TOTAL_PIXELS_ENV];

/// 動く絵の 3 つの上限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationLimits {
    /// 既定 1,024 枚。
    pub max_frames: u64,
    /// 既定 67,108,864 画素（1 画素 4 バイトで 256 MiB）。
    pub max_pixels: u64,
    /// 既定 268,435,456 画素（同 1 GiB）。
    pub max_total_pixels: u64,
}

impl Default for AnimationLimits {
    fn default() -> Self {
        Self {
            max_frames: 1_024,
            max_pixels: 67_108_864,
            max_total_pixels: 268_435_456,
        }
    }
}

/// 上限の項目。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LimitKind {
    Frames,
    Pixels,
    TotalPixels,
}

/// 上限の値の出どころ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitSource {
    /// 環境変数（その名前）で決まっている。
    Env(&'static str),
    Remembered,
    Default,
}

/// 上限の 1 項目の値と出どころ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitItem {
    pub value: u64,
    pub source: LimitSource,
}

/// 上限の 3 項目の値と出どころ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitsReport {
    pub frames: LimitItem,
    pub pixels: LimitItem,
    pub total_pixels: LimitItem,
}

impl LimitsReport {
    fn limits(&self) -> AnimationLimits {
        AnimationLimits {
            max_frames: self.frames.value,
            max_pixels: self.pixels.value,
            max_total_pixels: self.total_pixels.value,
        }
    }
}

/// 読めなかった環境変数 1 件（`warn!` に書く中身）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LimitWarning {
    /// 環境変数の名前。
    pub name: &'static str,
    /// 与えられた値（UTF-8 でないときは、置き換え文字つきの写し）。
    pub given: String,
}

/// 環境変数の値と覚えた値を持つ状態（本番はプロセスに 1 つ）。
pub(crate) struct LimitsState {
    env: [Option<u64>; 3],
    /// 0 は覚えていない。
    remembered: [AtomicU64; 3],
}

impl LimitsState {
    pub(crate) fn new(env: [Option<u64>; 3]) -> Self {
        Self {
            env,
            remembered: Default::default(),
        }
    }

    pub(crate) fn set_remembered(&self, kind: LimitKind, value: Option<u64>) {
        self.remembered[kind as usize].store(value.unwrap_or(0), Ordering::Relaxed);
    }

    pub(crate) fn report(&self) -> LimitsReport {
        let d = AnimationLimits::default();
        let item = |kind: LimitKind, default| {
            let i = kind as usize;
            let remembered = Some(self.remembered[i].load(Ordering::Relaxed)).filter(|&n| n > 0);
            resolve(ENV_NAMES[i], self.env[i], remembered, default)
        };
        LimitsReport {
            frames: item(LimitKind::Frames, d.max_frames),
            pixels: item(LimitKind::Pixels, d.max_pixels),
            total_pixels: item(LimitKind::TotalPixels, d.max_total_pixels),
        }
    }

    pub(crate) fn current(&self) -> AnimationLimits {
        self.report().limits()
    }
}

fn state() -> &'static LimitsState {
    static STATE: OnceLock<LimitsState> = OnceLock::new();
    STATE.get_or_init(|| LimitsState::new(read_env_values(std::env::var)))
}

impl AnimationLimits {
    /// 今の上限（読み込みのたびに呼ぶ）。
    pub fn current() -> Self {
        state().current()
    }

    /// 上限の項目ごとの値と出どころ。
    pub fn report() -> LimitsReport {
        state().report()
    }

    /// 覚えた上限の値を差し替える（`None` は覚えていない）。
    pub fn set_remembered(kind: LimitKind, value: Option<u64>) {
        state().set_remembered(kind, value);
    }

    /// 今の上限（[`AnimationLimits::current`] と同じ）。
    pub fn from_env() -> Self {
        Self::current()
    }
}

/// 上限の値の文字を読む（1 以上の整数だけ・前後の空白は除く）。
pub fn parse_limit(text: &str) -> Option<u64> {
    text.trim().parse::<u64>().ok().filter(|&n| n > 0)
}

/// 1 項目を「環境変数 → 覚えた値 → 既定」の順で解く。
pub(crate) fn resolve(
    env_name: &'static str,
    env: Option<u64>,
    remembered: Option<u64>,
    default: u64,
) -> LimitItem {
    match (env, remembered) {
        (Some(value), _) => LimitItem {
            value,
            source: LimitSource::Env(env_name),
        },
        (None, Some(value)) => LimitItem {
            value,
            source: LimitSource::Remembered,
        },
        (None, None) => LimitItem {
            value: default,
            source: LimitSource::Default,
        },
    }
}

/// 環境変数 1 つを読む。未設定なら無し（記録なし）、1 以上の整数でなければ無しと `LimitWarning`。
pub(crate) fn read_env_value(
    name: &'static str,
    raw: Result<String, VarError>,
) -> (Option<u64>, Option<LimitWarning>) {
    let given = match raw {
        Err(VarError::NotPresent) => return (None, None),
        Err(VarError::NotUnicode(os)) => os.to_string_lossy().into_owned(),
        Ok(s) => match parse_limit(&s) {
            Some(n) => return (Some(n), None),
            None => s,
        },
    };
    (None, Some(LimitWarning { name, given }))
}

/// 3 つの環境変数を `lookup` で引く純粋な口（`warn!` に触らない）。
pub(crate) fn env_values_from_lookup(
    lookup: impl Fn(&'static str) -> Result<String, VarError>,
) -> ([Option<u64>; 3], Vec<LimitWarning>) {
    let mut warnings = Vec::new();
    let values = ENV_NAMES.map(|name| {
        let (value, warning) = read_env_value(name, lookup(name));
        warnings.extend(warning);
        value
    });
    (values, warnings)
}

/// 3 つの環境変数を読み、読めない値を `warn!` で出す。
pub(crate) fn read_env_values(
    lookup: impl Fn(&'static str) -> Result<String, VarError>,
) -> [Option<u64>; 3] {
    let (values, warnings) = env_values_from_lookup(lookup);
    for w in warnings {
        tracing::warn!(
            target: "areka_emo_atlas",
            env = w.name,
            value = %w.given,
            "[emo-atlas] 動く絵の上限として読めない値なので、この環境変数は無いものとして扱う（1 以上の整数）"
        );
    }
    values
}

/// 超えた上限（ページの一辺は利用者が変える上限ではないが、同じに縮める）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exceeded {
    Frames,
    Pixels,
    TotalPixels,
    PageSide,
}

/// 絵 1 つを判定する。収まれば、この絵が使う画素の量を返す。
/// `used` はこの `bake` で既に載せた動く絵の合計。順は 枚数 → 画素 → ページの一辺 → 合計で、
/// 掛け算・足し算のあふれは上限超えとして扱う。
pub(crate) fn judge(
    info: AnimationInfo,
    limits: AnimationLimits,
    used: u64,
    cfg: PackConfig,
) -> Result<u64, Exceeded> {
    let frames = u64::from(info.frame_count);
    if frames > limits.max_frames {
        return Err(Exceeded::Frames);
    }
    let pixels = frames
        .checked_mul(u64::from(info.width))
        .and_then(|p| p.checked_mul(u64::from(info.height)))
        .filter(|&p| p <= limits.max_pixels)
        .ok_or(Exceeded::Pixels)?;
    let pad = 2 * u64::from(cfg.padding);
    let page = u64::from(cfg.page_size);
    if u64::from(info.width) + pad > page || u64::from(info.height) + pad > page {
        return Err(Exceeded::PageSide);
    }
    match used.checked_add(pixels) {
        Some(total) if total <= limits.max_total_pixels => Ok(pixels),
        _ => Err(Exceeded::TotalPixels),
    }
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
