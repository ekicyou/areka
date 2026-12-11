//! トランジション定義（TransitionDef, TransitionRef, TransitionValue）。
use std::fmt;

use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::easing::EasingFunction;
use crate::time::TimeSpan;
use crate::value::DynamicValue;

/// トランジションの開始値・終了値を表す型
/// serde 動作: #[serde(untagged)] により Scalar(f64) を先に試行。
/// 数値は Scalar、オブジェクト構造は Dynamic にマッピング。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TransitionValue {
    /// スカラー値（f64/i64 変数向け）
    Scalar(f64),
    /// オブジェクト値（Object 型変数向け、補間なし）
    Dynamic(DynamicValue),
}

/// トランジション定義
///
/// 不変条件:
/// - to と relative_to は排他（同時指定不可。V11）
/// - f64/i64 型変数: from/to は TransitionValue::Scalar のみ（V13）。relative_to 使用可
/// - Object 型変数: to（TransitionValue::Dynamic）のみ。from/relative_to/easing は不可（V10）
/// - 総時間 = delay + duration（duration 省略時は即時 = delay 後即座に切り替え）
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TransitionDef {
    /// 開始値（省略時は配置時点の変数の現在値）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<TransitionValue>,
    /// 終了値（relative_to と排他）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<TransitionValue>,
    /// 相対終了値（開始値からのオフセット。f64 のみ。to と排他）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_to: Option<f64>,
    /// イージング種別（f64/i64 のみ。Object には適用不可）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<EasingFunction>,
    /// トランジション前待機時間（文書では秒、デフォルト 0）
    #[serde(with = "crate::time::serde_secs", default)]
    pub delay: TimeSpan,
    /// 遷移持続時間（文書では秒、省略時は即時遷移）
    #[serde(
        with = "crate::time::serde_secs",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub duration: Option<TimeSpan>,
}

/// トランジション参照（ハイブリッド: 名前文字列 or インライン定義）
/// serde 動作: 文字列→Named、オブジェクト→Inline
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum TransitionRef {
    /// 名前付きテンプレートへの参照
    Named(String),
    /// インライントランジション定義
    Inline(TransitionDef),
}

// Not `#[serde(untagged)]`: it folds the inner error (e.g. a CSS easing's byte position) into "did not match any variant".
impl<'de> Deserialize<'de> for TransitionRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(TransitionRefVisitor)
    }
}

struct TransitionRefVisitor;

impl<'de> Visitor<'de> for TransitionRefVisitor {
    type Value = TransitionRef;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a transition name or an inline transition")
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(TransitionRef::Named(v.to_owned()))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        TransitionDef::deserialize(MapAccessDeserializer::new(map)).map(TransitionRef::Inline)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        TransitionDef::deserialize(SeqAccessDeserializer::new(seq)).map(TransitionRef::Inline)
    }
}
