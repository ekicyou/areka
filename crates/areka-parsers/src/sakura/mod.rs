//! sakura — さくらスクリプトパーサ。
//!
//! 公開面の集約。中身は次のとおり:
//! - `model`  : 命令モデル型（下流 engine 共有 I/O 契約）
//! - `lexer`  : 構文層（手書き線形スキャナ）
//! - `decode` : 意味層（構文トークン → Instruction）
//! - `parse`  : 公開 facade（`parse` と、位置と印つきの `parse_noted`）
//! - `text_ends` : 本文の綴りの、字ごとの終わり（`lexer` と `decode` の読みを使う）
//!
//! 依存方向は `model ← lexer ← decode ← parse`。本 `mod.rs` は
//! `parse` / `Instruction` / 値型と、字句解析と同じ規則で環境変数を置き換える
//! `substitute_system_vars` を公開面へ `pub use` で集約する。

mod model;

mod char_code;

#[cfg(test)]
mod char_code_tests;

mod lexer;

#[cfg(test)]
mod lexer_tests;

mod decode;

#[cfg(test)]
mod decode_tests;

#[cfg(test)]
mod decode_jump_tests;

#[cfg(test)]
mod decode_anchor_tests;

#[cfg(test)]
mod decode_raise_tests;

#[cfg(test)]
mod decode_char_code_tests;

#[cfg(test)]
mod decode_reserved_tests;

mod parse;

#[cfg(test)]
mod parse_tests;

mod text_ends;

#[cfg(test)]
mod text_ends_tests;

#[cfg(test)]
mod validation_tests;

pub use lexer::{property_var_name, property_var_names, substitute_system_vars};
pub use model::{
    Anchor, CharCodeDrop, Choice, Instruction, JUMP_TAG_CARRIER, MARKER_COMMAND, NewLineRatio,
    RAISE_TAG_CARRIER, Read, ReadNote, SurfaceArg, is_reserved_command_name,
};
pub use parse::{parse, parse_noted};
pub use text_ends::text_char_ends;
