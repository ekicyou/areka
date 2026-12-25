//! 見本のワークスペースからモジュールの木を作る、テストの部品。

use super::{ModuleTree, build};
use crate::error::SurveyError;
use crate::lib_test_support::{Fixture, manifest};
use crate::source::files::{Sources, read};
use crate::workspace::{Workspace, load};

/// 読み込んだ見本。木はここから借りる。
pub(crate) struct Loaded {
    workspace: Workspace,
    sources: Sources,
}

impl Loaded {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let fixture = Fixture::new(files);
        let workspace = load(fixture.root()).unwrap();
        let sources = read(&workspace).unwrap();
        Self { workspace, sources }
    }

    /// クレート `a` 1 つの見本。パスは `a` のフォルダから書く。
    pub fn single(files: &[(&str, &str)]) -> Self {
        let manifest = manifest("a", "");
        let paths: Vec<String> = files.iter().map(|(p, _)| format!("crates/a/{p}")).collect();
        let mut all = vec![("crates/a/Cargo.toml", manifest.as_str())];
        all.extend(paths.iter().zip(files).map(|(p, (_, text))| (&**p, *text)));
        Self::new(&all)
    }

    pub fn build(&self) -> Result<ModuleTree<'_>, SurveyError> {
        build(&self.workspace, &self.sources)
    }
}
