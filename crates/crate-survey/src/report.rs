//! 細部のファイル（版 1）の型と並び順。

use serde::{Deserialize, Serialize};

use crate::modules::Class;
use crate::resolve::Definition;
use crate::workspace::{DepKind, FeatureLink};

/// 細部のファイルの版。形か数の定義を変えたら上げる。
pub const FORMAT_VERSION: u32 = 1;

/// 細部のファイルの全体。欄の順が出力の順。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub format_version: u32,
    pub totals: Totals,
    pub crates: Vec<CrateRow>,
    pub dependencies: Vec<DependencyRow>,
    pub reexports: Vec<ReexportRow>,
    pub items: Vec<ItemRow>,
    pub undecided: Vec<UndecidedRow>,
    pub hook_bundles: Vec<HookBundleRow>,
    pub test_trees: Vec<TestTreeRow>,
    pub unlinked_files: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<Diff>,
}

/// 要約の 15 個の数。欄の順が要約の順。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub crates: u64,
    pub dep_levels: u64,
    pub internal_deps: u64,
    pub redundant_deps: u64,
    pub reexports_prod: u64,
    pub reexports_test: u64,
    pub reexported_items: u64,
    pub non_owner_route_items: u64,
    pub undecided_uses: u64,
    pub hook_bundles: u64,
    pub hooks: u64,
    pub test_trees: u64,
    pub test_tree_lines: u64,
    pub src_root_files_prod: u64,
    pub src_root_files_test: u64,
}

/// 本番とテストに分けた数。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ClassCounts {
    pub prod: u64,
    pub test: u64,
}

/// クレート 1 つの行。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CrateRow {
    pub name: String,
    pub dep_level: u64,
    pub internal_deps: Vec<String>,
    pub redundant_deps: Vec<String>,
    pub other_deps: OtherDeps,
    pub feature_links: Vec<FeatureLink>,
    pub reexports: ClassCounts,
    pub hooks: u64,
    pub src_root: SrcRootCount,
    pub prefix_groups: Vec<PrefixGroup>,
}

/// 通常でない内部依存の相手。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OtherDeps {
    pub dev: Vec<String>,
    pub build: Vec<String>,
    pub optional: Vec<String>,
}

/// `src/` の直下の `.rs` の数。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SrcRootCount {
    pub total: u64,
    pub prod: u64,
    pub test: u64,
}

/// 2 ファイル以上が共有する接頭辞。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PrefixGroup {
    pub prefix: String,
    pub files: u64,
}

/// 依存の相手 1 つの行。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DependencyRow {
    pub from: String,
    pub to: String,
    pub kinds: Vec<DepKind>,
    pub redundant: bool,
    pub files_prod: u64,
    pub files_test: u64,
    pub features: Vec<EnabledFeature>,
}

/// 依存の行が有効にする相手の feature。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EnabledFeature {
    pub kind: DepKind,
    pub name: String,
}

/// 再公開 1 件の行。決められない物は `owner`・`item`・`definition` が無く、項目の中の物は `owner` だけが在る。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ReexportRow {
    #[serde(rename = "crate")]
    pub crate_name: String,
    pub module: String,
    pub name: String,
    pub exported_as: String,
    pub route: String,
    pub glob: bool,
    pub owner: Option<String>,
    pub item: Option<String>,
    pub definition: Option<Definition>,
    pub class: Class,
    pub file: String,
    pub line: u32,
}

/// 再公開されている項目 1 つの行。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemRow {
    pub item: String,
    pub owner: String,
    pub name: String,
    pub routes_owner: ClassCounts,
    pub routes_non_owner: ClassCounts,
    pub routes: Vec<RouteRow>,
}

/// 項目を引く道 1 つと、使うファイルの数。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RouteRow {
    pub route: String,
    pub from_owner: bool,
    pub files_prod: u64,
    pub files_test: u64,
}

/// 決められない `use` の行。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct UndecidedRow {
    #[serde(rename = "crate")]
    pub crate_name: String,
    pub file: String,
    pub line: u32,
    #[serde(rename = "use")]
    pub use_path: String,
    pub reason: UndecidedKind,
    pub class: Class,
}

/// `use` を決められない理由。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UndecidedKind {
    Glob,
    Unresolved,
}

/// 口の束 1 つの行。`hooks` は書いた順。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HookBundleRow {
    #[serde(rename = "crate")]
    pub crate_name: String,
    pub module: String,
    pub name: String,
    pub file: String,
    pub line: u32,
    pub hooks: Vec<String>,
}

/// 持ち主でないクレートにあるテストの木 1 本の行。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TestTreeRow {
    #[serde(rename = "crate")]
    pub crate_name: String,
    pub folder: String,
    pub owner: String,
    pub files: u64,
    pub lines: u64,
    pub uses: Vec<TestTreeFile>,
}

/// テストの木の中のファイル 1 つが名指すクレート。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TestTreeFile {
    pub file: String,
    pub crates: Vec<String>,
}

/// 前の値との差。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diff {
    pub totals: Vec<DiffTotal>,
    pub changed: Vec<DiffChange>,
    pub added: Vec<DiffEntry>,
    pub removed: Vec<DiffEntry>,
    pub moved: Vec<DiffMove>,
}

/// 要約の数 1 つの前と今。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffTotal {
    pub name: String,
    pub before: u64,
    pub after: u64,
    pub change: i64,
}

/// 値の変わった欄 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffChange {
    pub section: String,
    pub key: Vec<String>,
    pub field: String,
    pub before: u64,
    pub after: u64,
}

/// 片方だけに在る物 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    pub section: String,
    pub key: Vec<String>,
}

/// 置き場だけを変えた物 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffMove {
    pub section: String,
    pub key: Vec<String>,
    pub from: String,
    pub to: String,
}

impl Totals {
    /// 名前と値を、要約の順で並べる。
    pub fn entries(&self) -> [(&'static str, u64); 15] {
        [
            ("crates", self.crates),
            ("dep_levels", self.dep_levels),
            ("internal_deps", self.internal_deps),
            ("redundant_deps", self.redundant_deps),
            ("reexports_prod", self.reexports_prod),
            ("reexports_test", self.reexports_test),
            ("reexported_items", self.reexported_items),
            ("non_owner_route_items", self.non_owner_route_items),
            ("undecided_uses", self.undecided_uses),
            ("hook_bundles", self.hook_bundles),
            ("hooks", self.hooks),
            ("test_trees", self.test_trees),
            ("test_tree_lines", self.test_tree_lines),
            ("src_root_files_prod", self.src_root_files_prod),
            ("src_root_files_test", self.src_root_files_test),
        ]
    }
}

impl Report {
    /// 一覧をバイトの順に並べる。同じ鍵が残るときは、残りの欄で決める。`diff` は作る側が並べる。
    pub fn sort(&mut self) {
        for row in &mut self.crates {
            row.internal_deps.sort();
            row.redundant_deps.sort();
            row.other_deps.dev.sort();
            row.other_deps.build.sort();
            row.other_deps.optional.sort();
            row.feature_links.sort();
            row.prefix_groups.sort();
        }
        for row in &mut self.dependencies {
            row.kinds.sort();
            row.features.sort();
        }
        for row in &mut self.items {
            row.routes.sort();
        }
        for file in self.test_trees.iter_mut().flat_map(|row| &mut row.uses) {
            file.crates.sort();
        }
        for row in &mut self.test_trees {
            row.uses.sort();
        }
        self.crates.sort();
        self.dependencies.sort();
        self.reexports.sort_by(|a, b| {
            (&a.file, a.line, &a.name)
                .cmp(&(&b.file, b.line, &b.name))
                .then_with(|| a.cmp(b))
        });
        self.items.sort();
        self.undecided.sort_by(|a, b| {
            (&a.file, a.line, &a.use_path)
                .cmp(&(&b.file, b.line, &b.use_path))
                .then_with(|| a.cmp(b))
        });
        self.hook_bundles.sort();
        self.test_trees.sort();
        self.unlinked_files.sort();
    }

    /// 2 字の字下げ・LF・最後に改行 1 つの JSON。
    pub fn to_json(&self) -> String {
        let mut json =
            serde_json::to_string_pretty(self).expect("a report holds only plain values");
        json.push('\n');
        json
    }

    /// 書いた JSON を読み戻す。版は確かめない。
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
