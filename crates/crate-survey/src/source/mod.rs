//! ソースの読み取り（ファイル・字句・条件・宣言）。

mod attrs;
pub mod cond;
pub(crate) mod cursor;
pub mod files;
pub mod items;
pub mod lex;
mod use_tree;
