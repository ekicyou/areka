//! クレートの構成を数える開発の道具のライブラリ本体。

pub mod ascii;
pub mod cli;
pub mod count;
pub mod diff;
pub mod error;
pub mod gate;
pub mod io;
pub mod limits;
pub mod modules;
mod names;
pub mod report;
pub mod resolve;
pub mod source;
pub mod summary;
pub mod workspace;

use error::SurveyError;
use modules::NameIndex;
use report::Report;
use resolve::Resolver;
use workspace::Workspace;

/// 読み込んだワークスペースを測り、数えた結果と、ソースに在る名前の集まりを返す。
pub fn measure(workspace: &Workspace) -> Result<(Report, NameIndex), SurveyError> {
    let sources = source::files::read(workspace)?;
    let tree = modules::build(workspace, &sources)?;
    let report = count::count(&tree, &Resolver::new(&tree))?;
    Ok((report, tree.name_index()))
}

#[cfg(test)]
#[path = "lib_test_support.rs"]
pub(crate) mod lib_test_support;

#[cfg(test)]
#[path = "lib_support_tests.rs"]
mod support_tests;

#[cfg(test)]
#[path = "lib_tangle_test_support.rs"]
mod tangle_test_support;

#[cfg(test)]
#[path = "lib_measure_tests.rs"]
mod measure_tests;
