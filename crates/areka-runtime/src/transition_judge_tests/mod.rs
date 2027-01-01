//! 遷移の観測ログの判定器と、そのテスト・実機のログの確認の置き場。
//!
//! `lib.rs` が `#[cfg(test)]` の下で宣言するので、本番のビルドには入らない。

pub(crate) mod transition_judge;
mod transition_judge_offset;
