//! 内部依存の段・重複・使っているファイル・feature の連鎖を数える。

use std::collections::{BTreeMap, BTreeSet};

use crate::error::SurveyError;
use crate::modules::{Class, ModuleTree};
use crate::report::{DependencyRow, EnabledFeature, OtherDeps};
use crate::resolve::{Resolver, Start};
use crate::workspace::{DepKind, FeatureLink, Package, Workspace};

/// 依存の数。`crates` は `Workspace::packages` と同じ並び。
#[derive(Debug)]
pub struct Deps {
    pub crates: Vec<CrateDeps>,
    pub dependencies: Vec<DependencyRow>,
}

/// クレート 1 つの依存の数。
#[derive(Debug)]
pub struct CrateDeps {
    pub dep_level: u64,
    pub internal_deps: Vec<String>,
    pub redundant_deps: Vec<String>,
    pub other_deps: OtherDeps,
    pub feature_links: Vec<FeatureLink>,
}

/// 全クレートの依存を数える。通常の依存の輪は失敗にする。
pub fn count<'t>(tree: &'t ModuleTree<'t>, resolver: &Resolver<'t>) -> Result<Deps, SurveyError> {
    let packages = &tree.workspace.packages;
    let graph = Graph::new(tree.workspace)?;
    let naming = naming_files(tree, resolver);
    let mut crates = Vec::new();
    let mut dependencies = Vec::new();
    for (index, package) in packages.iter().enumerate() {
        let of_kind = |kind| {
            let deps = package.deps.iter().filter(|dep| dep.kind == kind);
            deps.map(|dep| dep.to.clone()).collect::<Vec<_>>()
        };
        let redundant = graph.redundant(index);
        let redundant: BTreeSet<&str> = redundant.map(|to| packages[to].name.as_str()).collect();
        let links: BTreeSet<_> = package.feature_links.iter().cloned().collect();
        crates.push(CrateDeps {
            dep_level: graph.below[index].level,
            internal_deps: of_kind(DepKind::Normal),
            redundant_deps: redundant.iter().map(ToString::to_string).collect(),
            other_deps: OtherDeps {
                dev: of_kind(DepKind::Dev),
                build: of_kind(DepKind::Build),
                optional: of_kind(DepKind::Optional),
            },
            feature_links: links.into_iter().collect(),
        });
        let files = |to, class| naming.get(&(index, to, class)).map_or(0, BTreeSet::len) as u64;
        dependencies.extend(rows(package).into_iter().map(|(to, row)| DependencyRow {
            redundant: redundant.contains(to),
            files_prod: files(to, Class::Prod),
            files_test: files(to, Class::Test),
            ..row
        }));
    }
    Ok(Deps {
        crates,
        dependencies,
    })
}

/// 相手ごとに 1 行。種類と feature だけを埋める。
fn rows(package: &Package) -> BTreeMap<&str, DependencyRow> {
    let mut rows = BTreeMap::new();
    for dep in &package.deps {
        let row = rows
            .entry(dep.to.as_str())
            .or_insert_with(|| DependencyRow {
                from: package.name.clone(),
                to: dep.to.clone(),
                kinds: Vec::new(),
                redundant: false,
                files_prod: 0,
                files_test: 0,
                features: Vec::new(),
            });
        row.kinds.push(dep.kind);
        let enabled = |name: &String| EnabledFeature {
            kind: dep.kind,
            name: name.clone(),
        };
        row.features.extend(dep.features.iter().map(enabled));
    }
    rows
}

/// 依存する側のクレート・相手・区分ごとの、相手の名前を書いているファイル。
fn naming_files<'t>(
    tree: &'t ModuleTree<'t>,
    resolver: &Resolver<'t>,
) -> BTreeMap<(usize, &'t str, Class), BTreeSet<usize>> {
    let mut naming: BTreeMap<_, BTreeSet<usize>> = BTreeMap::new();
    for (module, body) in tree.counted() {
        let package = tree.modules[module].package;
        for head in &body.content.heads {
            let deps = &tree.workspace.packages[package].deps;
            let Some(dep) = deps.iter().find(|dep| dep.code_name == head.name) else {
                continue;
            };
            // 同じ名前のモジュールや、別のクレートから `use` した同じ名前の物は、この相手ではない。
            if resolver.start_of(module, &head.name) == Start::OtherPackage(dep.to.clone()) {
                let class = tree.class_of(body, head.test);
                let files = naming.entry((package, dep.to.as_str(), class));
                files.or_default().insert(body.file);
            }
        }
    }
    naming
}

/// 通常の依存だけのグラフ。番号は `Workspace::packages` の中の物。
struct Graph {
    direct: Vec<Vec<usize>>,
    below: Vec<Below>,
}

/// クレート 1 つの下。
#[derive(Default)]
struct Below {
    level: u64,
    /// 直接か間接に依存する相手の全部。
    crates: BTreeSet<usize>,
}

impl Graph {
    fn new(workspace: &Workspace) -> Result<Self, SurveyError> {
        let packages = &workspace.packages;
        let numbers: BTreeMap<&str, usize> = (packages.iter().enumerate())
            .map(|(index, package)| (package.name.as_str(), index))
            .collect();
        let direct: Vec<Vec<usize>> = (packages.iter())
            .map(|package| {
                let normal = package
                    .deps
                    .iter()
                    .filter(|dep| dep.kind == DepKind::Normal);
                normal.map(|dep| numbers[dep.to.as_str()]).collect()
            })
            .collect();
        let mut below: Vec<Option<Below>> = packages.iter().map(|_| None).collect();
        for index in 0..packages.len() {
            visit(&direct, index, &mut Vec::new(), &mut below).map_err(|ring| {
                let crates = ring.iter().map(|&at| packages[at].name.clone()).collect();
                SurveyError::DependencyCycle { crates }
            })?;
        }
        Ok(Self {
            direct,
            below: below.into_iter().flatten().collect(),
        })
    }

    /// 別の通常の依存を通しても届く、直接の依存。
    fn redundant(&self, from: usize) -> impl Iterator<Item = usize> {
        let direct = &self.direct[from];
        let through_another =
            |to: &usize| (direct.iter()).any(|&other| self.below[other].crates.contains(to));
        direct.iter().copied().filter(through_another)
    }
}

/// `at` の下を決める。`path` に戻ったら、輪のクレートを依存の順に返す。
fn visit(
    direct: &[Vec<usize>],
    at: usize,
    path: &mut Vec<usize>,
    below: &mut [Option<Below>],
) -> Result<(), Vec<usize>> {
    if below[at].is_some() {
        return Ok(());
    }
    if let Some(start) = path.iter().position(|&passed| passed == at) {
        return Err(path[start..].to_vec());
    }
    path.push(at);
    let mut own = Below::default();
    for &to in &direct[at] {
        visit(direct, to, path, below)?;
        if let Some(next) = &below[to] {
            own.level = own.level.max(next.level + 1);
            own.crates.insert(to);
            own.crates.extend(&next.crates);
        }
    }
    path.pop();
    below[at] = Some(own);
    Ok(())
}

#[cfg(test)]
#[path = "deps_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "deps_files_tests.rs"]
mod files_tests;
