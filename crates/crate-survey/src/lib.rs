//! クレートの構成を数える開発の道具のライブラリ本体。

pub mod ascii;
pub mod count;
pub mod diff;
pub mod error;
pub mod io;
pub mod modules;
mod names;
pub mod report;
pub mod resolve;
pub mod source;
pub mod summary;
pub mod workspace;

#[cfg(test)]
#[path = "lib_test_support.rs"]
pub(crate) mod lib_test_support;

#[cfg(test)]
#[path = "lib_support_tests.rs"]
mod support_tests;
