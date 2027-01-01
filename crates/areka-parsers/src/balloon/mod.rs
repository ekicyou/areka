//! balloon — バルーン記述（descript.txt 等の KV）→ 型付きバルーンモデルへの写像。
//!
//! 公開面集約層。内訳:
//! - `face_pair`: バルーンを出す側の型
//! - `model` : バルーンモデル型（`BalloonModel`＋幾何・フォント sub-struct・I/O 契約の正本）
//! - `marker`: 矢印の鍵（`ArrowKeys`）・印の絵の名前の読みと、読めなかった鍵（`KeyIssue`）
//! - `parse` : 公開 facade（2 層マージ＋KV→型写像＋符号保持＋整数パース）
//!
//! 依存方向は `marker ← model ← parse`。本 `mod.rs` は `marker`・`model` の型と
//! `parse`/`parse_str` facade を公開面へ `pub use` で集約する（`sakura/mod.rs`・`kv/mod.rs` 流儀）。

mod face_pair;
mod marker;
mod model;
mod parse;

#[cfg(test)]
mod marker_tests;

#[cfg(test)]
mod anchor_tests;

#[cfg(test)]
mod model_tests;

#[cfg(test)]
mod parse_tests;

#[cfg(test)]
mod text_reveal_tests;

#[cfg(test)]
mod typesetting_tests;

#[cfg(test)]
mod validation_tests;

pub use face_pair::BalloonDirection;
pub use marker::{ArrowKeys, KeyIssue, MarkerCoord, MarkerPoint};
pub use model::{
    BalloonAnchor, BalloonCursor, BalloonModel, CursorColor, DisableFont, Font, FontColor,
    FontDecorationRaw, FontShadowRaw, Origin, ValidRect, WindowPosition, WindowPositionRaw,
    WordWrapPoint,
};
pub use parse::{parse, parse_str};
