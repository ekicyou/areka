//! decode の単体テストの親（`decode(lex(..))` を主題ごとの兄弟ファイルで確かめる）。
//!
//! 本ファイルは共通の import と子の宣言だけを持ち、子は `use super::{…}` でその import を引く。振り分けと寛容スキップは `skeleton_tests`、
//! element・collision・animation・append・alias の値化はそれぞれの子が確かめる。
//! 期待値はリテラル直書き。

use super::decode::{alias_owner, decode};
use super::lexer::lex;
use super::model::{
    AliasKey, AliasOwner, Animation, AppendTarget, Collision, CollisionBounds, CollisionName,
    CollisionShape, DefRef, DrawMethod, Element, ElementOptions, ElementPath, Interval, Pattern,
    Shell, SortOrder, Surface, SurfaceAlias,
};

#[cfg(test)]
#[path = "decode_tests_alias_tests.rs"]
mod alias_tests;
#[cfg(test)]
#[path = "decode_tests_animation_tests.rs"]
mod animation_tests;
#[cfg(test)]
#[path = "decode_tests_append_tests.rs"]
mod append_tests;
#[cfg(test)]
#[path = "decode_tests_element_collision_tests.rs"]
mod element_collision_tests;
#[cfg(test)]
#[path = "decode_tests_lenient_input_tests.rs"]
mod lenient_input_tests;
#[cfg(test)]
#[path = "decode_tests_method_matrix_tests.rs"]
mod method_matrix_tests;
#[cfg(test)]
#[path = "decode_tests_pattern_method_tests.rs"]
mod pattern_method_tests;
#[cfg(test)]
#[path = "decode_tests_skeleton_tests.rs"]
mod skeleton_tests;
#[cfg(test)]
#[path = "decode_tests_transcription_gap_tests.rs"]
mod transcription_gap_tests;
