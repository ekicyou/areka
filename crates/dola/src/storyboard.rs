//! ストーリーボード定義（Storyboard, StoryboardEntry, KeyframeRef, InterruptionPolicy 等）。
use std::fmt;

use serde::de::value::{F64Deserializer, MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::easing::{EasingFunction, EasingName};
use crate::time::{TimeDelta, TimeSpan};
use crate::transition::TransitionRef;

fn default_easing_linear() -> EasingFunction {
    EasingFunction::Named(EasingName::Linear)
}

/// ループオフセット定義（短縮形 / オブジェクト形式）。
///
/// 各ループ周回間にランダムな待機時間を挿入する。
/// - 短縮形: 数値 → `max` として解釈（`min=0`, `easing=linear`）
/// - オブジェクト形式: `{ min, max, easing }` で詳細指定
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum LoopOffset {
    /// 短縮形: 数値（秒） → max として解釈（min=0, easing=linear）
    Scalar(#[serde(with = "crate::time::serde_secs")] TimeSpan),
    /// オブジェクト形式: { min, max, easing }
    Range(LoopOffsetRange),
}

// Not `#[serde(untagged)]`: it folds the inner error (e.g. a CSS easing's byte position) into "did not match any variant".
impl<'de> Deserialize<'de> for LoopOffset {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(LoopOffsetVisitor)
    }
}

struct LoopOffsetVisitor;

impl<'de> Visitor<'de> for LoopOffsetVisitor {
    type Value = LoopOffset;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a loop offset in seconds or a { min, max, easing } table")
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
        crate::time::serde_secs::deserialize(F64Deserializer::<E>::new(v)).map(LoopOffset::Scalar)
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
        self.visit_f64(v as f64)
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
        self.visit_f64(v as f64)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        LoopOffsetRange::deserialize(MapAccessDeserializer::new(map)).map(LoopOffset::Range)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        LoopOffsetRange::deserialize(SeqAccessDeserializer::new(seq)).map(LoopOffset::Range)
    }
}

/// ループオフセット範囲定義
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopOffsetRange {
    /// 最小待機時間（文書では秒、デフォルト 0）
    #[serde(with = "crate::time::serde_secs", default)]
    pub min: TimeSpan,
    /// 最大待機時間（文書では秒、必須）
    #[serde(with = "crate::time::serde_secs")]
    pub max: TimeSpan,
    /// イージング関数（デフォルト: linear）
    #[serde(default = "default_easing_linear")]
    pub easing: EasingFunction,
}

/// 割り込み終了戦略（ストーリーボード競合時の自己申告方針）
///
/// マルチプロセス協調アニメーション環境において、各ストーリーボードは
/// 「自分が中断されたらどう振る舞うか」を宣言的に自己申告する。
/// オーケストレーション側の解決ロジックはこの情報を参照して適切な終了処理を実行する。
/// priority（競争的優先度）は採用せず、協調的な自己申告のみとする。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterruptionPolicy {
    /// 即座に破棄。変数値はその瞬間で凍結（WAM: Abandon 相当）
    Cancel,
    /// 現在のトランジションを最終値へジャンプさせて完了（デフォルト）
    Conclude,
    /// 割り込み開始時点まで再生して切断
    Trim,
    /// 残りを圧縮（高速再生）して完了
    Compress,
    /// 中断不可。このストーリーボードが未完了なら新ストーリーボードの開始を待機
    Never,
}

fn default_time_scale() -> f64 {
    1.0
}

fn default_loop_count() -> i32 {
    1
}

fn default_interruption_policy() -> InterruptionPolicy {
    InterruptionPolicy::Conclude
}

/// ストーリーボード（メタ情報 + エントリ配列）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Storyboard {
    /// 再生速度倍率（デフォルト 1.0）
    #[serde(default = "default_time_scale")]
    pub time_scale: f64,
    /// ループ回数（1 = 1回再生、n≥2 = n回再生、-1 = 無限ループ。0 と -2 以下は validate が `InvalidNumber` で拒む）
    #[serde(default = "default_loop_count")]
    pub loop_count: i32,
    /// 割り込み終了戦略（デフォルト: Conclude）
    #[serde(default = "default_interruption_policy")]
    pub interruption_policy: InterruptionPolicy,
    /// ループオフセット定義（省略可能 — 省略時は遅延なし）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_offset: Option<LoopOffset>,
    /// エントリ配列
    #[serde(default)]
    pub entry: Vec<StoryboardEntry>,
}

/// ストーリーボードエントリ（配置 + KF 定義の統合単位）
///
/// 5配置パターン:
/// - 前エントリ連結: variable + transition（at/between なし）
/// - KF起点: variable + transition + at
/// - KF間: variable + transition + between
/// - 純粋KF: keyframe のみ
/// - トリガー: trigger_storyboard（他SB起動）
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StoryboardEntry {
    /// 対象変数名
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable: Option<String>,
    /// トランジション参照（名前 or インライン）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<TransitionRef>,
    /// 開始キーフレーム指定（文字列/配列/オフセット付きオブジェクト）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<KeyframeRef>,
    /// キーフレーム間配置
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub between: Option<BetweenKeyframes>,
    /// このエントリ終了時点のキーフレーム名（省略時は暗黙的KFが生成される）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyframe: Option<String>,
    /// トリガー対象ストーリーボード名
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_storyboard: Option<String>,
    /// トリガー開始オフセット（文書では秒・負も可。トリガー発火時刻 + offset = 子SBの start_time）
    #[serde(
        with = "crate::time::serde_secs",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub trigger_start_offset: Option<TimeDelta>,
}

/// キーフレーム起点指定（`at` フィールド用）
/// 4つの表現形式をサポート:
///   at = "visible"                                           → Single
///   at = ["visible", "audio_done"]                           → Multiple
///   at = { keyframes = "visible", offset = 0.5 }            → WithOffset (single)
///   at = { keyframes = ["visible", "done"], offset = 0.5 }  → WithOffset (multiple)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeyframeRef {
    /// 単一キーフレーム名（文字列短縮形）
    Single(String),
    /// 複数キーフレーム名（配列形式、全KF完了待機）
    Multiple(Vec<String>),
    /// オフセット付き指定（オブジェクト形式）
    WithOffset {
        /// キーフレーム名指定（文字列または配列）
        keyframes: KeyframeNames,
        /// キーフレーム時刻からの時間オフセット（文書では秒・負も可、デフォルト 0）
        #[serde(with = "crate::time::serde_secs", default)]
        offset: TimeDelta,
    },
}

/// キーフレーム名指定（単一または複数）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeyframeNames {
    /// 単一キーフレーム名
    Single(String),
    /// 複数キーフレーム名（全KF完了待機）
    Multiple(Vec<String>),
}

/// キーフレーム間配置指定
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BetweenKeyframes {
    /// 開始キーフレーム名
    pub from: String,
    /// 終了キーフレーム名
    pub to: String,
}
