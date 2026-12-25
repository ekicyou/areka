//! `src/` の直下のファイルと接頭辞を数える。

use std::collections::BTreeMap;

use crate::io::relative_path;
use crate::modules::{Class, ModuleTree};
use crate::report::{PrefixGroup, SrcRootCount};

/// クレート 1 つの `src/` の直下の数。
#[derive(Debug, PartialEq, Eq)]
pub struct CrateSrcRoot {
    pub src_root: SrcRootCount,
    pub prefix_groups: Vec<PrefixGroup>,
}

/// 全クレートの数。`Workspace::packages` と同じ並び。
pub fn count(tree: &ModuleTree<'_>) -> Vec<CrateSrcRoot> {
    let workspace = tree.workspace;
    let mut found: Vec<Vec<(String, Class)>> = vec![Vec::new(); workspace.packages.len()];
    for file in &tree.files {
        let source = file.source;
        let dir = &workspace.packages[source.package].dir;
        let inside = relative_path(dir, &workspace.root.join(&source.path));
        let name = inside.as_deref().and_then(|path| path.strip_prefix("src/"));
        if let Some(stem) = name.and_then(|name| name.strip_suffix(".rs"))
            && !stem.contains('/')
        {
            found[source.package].push((stem.to_owned(), file.class));
        }
    }
    found.iter().map(|files| of_crate(files)).collect()
}

/// 直下のファイルの、拡張子を除いた名前と区分から数える。
fn of_crate(files: &[(String, Class)]) -> CrateSrcRoot {
    let of_class = |class| files.iter().filter(|(_, c)| *c == class).count() as u64;
    let mut shared: BTreeMap<&str, u64> = BTreeMap::new();
    for (stem, _) in files {
        let ends = stem.match_indices('_').map(|(at, _)| at);
        for end in ends.chain([stem.len()]) {
            let prefix = &stem[..end];
            // `_` が先頭や連続に在る名前からは、空の区切りで終わる並びを作らない。
            if !prefix.is_empty() && !prefix.ends_with('_') {
                *shared.entry(prefix).or_default() += 1;
            }
        }
    }
    let groups = shared.into_iter().filter(|&(_, files)| files > 1);
    CrateSrcRoot {
        src_root: SrcRootCount {
            total: files.len() as u64,
            prod: of_class(Class::Prod),
            test: of_class(Class::Test),
        },
        prefix_groups: groups
            .map(|(prefix, files)| PrefixGroup {
                prefix: prefix.to_owned(),
                files,
            })
            .collect(),
    }
}

#[cfg(test)]
#[path = "src_root_tests.rs"]
mod tests;
