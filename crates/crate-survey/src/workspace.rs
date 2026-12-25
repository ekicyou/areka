//! `cargo metadata` からワークスペースのクレート・ターゲット・依存・feature を読む。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::ascii::{os_error, to_ascii};
use crate::error::SurveyError;

const STDERR_LINES: usize = 5;

/// ワークスペース。`packages` は名前の順で、どのフォルダも `root` の下に在る。
#[derive(Debug)]
pub struct Workspace {
    pub root: PathBuf,
    pub packages: Vec<Package>,
}

/// クレート 1 つ。`lib_name` はソースの中での名前。
#[derive(Debug)]
pub struct Package {
    pub name: String,
    pub dir: PathBuf,
    pub lib_name: Option<String>,
    pub targets: Vec<Target>,
    pub deps: Vec<InternalDep>,
    pub feature_links: Vec<FeatureLink>,
}

/// 組み立ての対象 1 つ。
#[derive(Debug, PartialEq, Eq)]
pub struct Target {
    pub kind: TargetKind,
    pub name: String,
    pub root_file: PathBuf,
}

/// 組み立ての対象の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TargetKind {
    #[serde(
        alias = "rlib",
        alias = "cdylib",
        alias = "dylib",
        alias = "staticlib",
        alias = "proc-macro"
    )]
    Lib,
    Bin,
    Example,
    Test,
    Bench,
    #[serde(rename = "custom-build")]
    BuildScript,
}

/// 同じワークスペースの別のクレートへの依存。相手と種類ごとに 1 つ。
#[derive(Debug, PartialEq, Eq)]
pub struct InternalDep {
    pub to: String,
    /// ソースの中での名前。
    pub code_name: String,
    pub kind: DepKind,
    /// 依存の行が有効にする相手の feature。
    pub features: Vec<String>,
}

/// 依存の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DepKind {
    Normal,
    Dev,
    Build,
    Optional,
}

impl DepKind {
    /// 出力と表に書く名前。
    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Dev => "dev",
            Self::Build => "build",
            Self::Optional => "optional",
        }
    }
}

/// 自分の feature から内部依存へのつながり 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FeatureLink {
    pub feature: String,
    /// 相手のパッケージの名前。
    pub to: String,
    /// 有効にする相手の feature。
    pub to_feature: Option<String>,
    /// 任意の依存そのものを有効にするか。
    pub activates: bool,
}

#[derive(Deserialize)]
struct RawMetadata {
    workspace_root: PathBuf,
    packages: Vec<RawPackage>,
}

#[derive(Deserialize)]
struct RawPackage {
    name: String,
    manifest_path: PathBuf,
    targets: Vec<RawTarget>,
    dependencies: Vec<RawDependency>,
    features: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct RawTarget {
    name: String,
    kind: Vec<TargetKind>,
    src_path: PathBuf,
}

#[derive(Deserialize)]
struct RawDependency {
    name: String,
    kind: Option<RawDepKind>,
    rename: Option<String>,
    optional: bool,
    features: Vec<String>,
    path: Option<PathBuf>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RawDepKind {
    Dev,
    Build,
}

/// `current_dir` の属するワークスペースを読む。コンパイルもネットワークも使わない。
pub fn load(current_dir: &Path) -> Result<Workspace, SurveyError> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .current_dir(current_dir)
        .output()
        .map_err(|e| failure(format!("cannot run cargo: {}", os_error(&e))))?;
    if !output.status.success() {
        return Err(failure(first_lines(&output.stderr)));
    }
    parse(&output.stdout)
}

fn parse(json: &[u8]) -> Result<Workspace, SurveyError> {
    let raw: RawMetadata = serde_json::from_slice(json)
        .map_err(|e| failure(format!("unexpected cargo output: {e}")))?;
    let mut packages = raw
        .packages
        .iter()
        .map(|package| base_package(&raw.workspace_root, package))
        .collect::<Result<Vec<_>, _>>()?;
    let linked: Vec<_> = raw
        .packages
        .iter()
        .map(|package| {
            let internal = internal_dependencies(package, &packages);
            (merge(&internal), feature_links(package, &internal))
        })
        .collect();
    for (package, (deps, feature_links)) in packages.iter_mut().zip(linked) {
        package.deps = deps;
        package.feature_links = feature_links;
    }
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Workspace {
        root: raw.workspace_root,
        packages,
    })
}

/// 依存と feature のつながりのほかを埋める。
fn base_package(root: &Path, raw: &RawPackage) -> Result<Package, SurveyError> {
    let dir = match raw.manifest_path.parent() {
        Some(dir) if dir.starts_with(root) => dir.to_path_buf(),
        _ => {
            return Err(failure(format!(
                "package {} is outside the workspace root",
                raw.name
            )));
        }
    };
    let targets = raw
        .targets
        .iter()
        .map(|target| match target.kind.first() {
            Some(&kind) => Ok(Target {
                kind,
                name: target.name.clone(),
                root_file: target.src_path.clone(),
            }),
            None => Err(failure(format!(
                "target {} of package {} has no kind",
                target.name, raw.name
            ))),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let lib_name = targets
        .iter()
        .find(|target| target.kind == TargetKind::Lib)
        .map(|target| in_source(&target.name));
    Ok(Package {
        name: raw.name.clone(),
        dir,
        lib_name,
        targets,
        deps: Vec::new(),
        feature_links: Vec::new(),
    })
}

fn internal_dependencies<'a>(
    package: &'a RawPackage,
    packages: &'a [Package],
) -> Vec<(&'a RawDependency, &'a Package)> {
    package
        .dependencies
        .iter()
        .filter(|dependency| dependency.name != package.name)
        .filter_map(|dependency| {
            let to = packages.iter().find(|candidate| {
                candidate.name == dependency.name
                    && dependency.path.as_ref() == Some(&candidate.dir)
            })?;
            Some((dependency, to))
        })
        .collect()
}

fn merge(internal: &[(&RawDependency, &Package)]) -> Vec<InternalDep> {
    let mut merged: BTreeMap<(&str, DepKind), (String, BTreeSet<&str>)> = BTreeMap::new();
    for (dependency, to) in internal {
        let kind = match dependency.kind {
            _ if dependency.optional => DepKind::Optional,
            None => DepKind::Normal,
            Some(RawDepKind::Dev) => DepKind::Dev,
            Some(RawDepKind::Build) => DepKind::Build,
        };
        let (_, features) = merged.entry((&to.name, kind)).or_insert_with(|| {
            let name = dependency.rename.as_ref().or(to.lib_name.as_ref());
            (in_source(name.unwrap_or(&to.name)), BTreeSet::new())
        });
        features.extend(dependency.features.iter().map(String::as_str));
    }
    merged
        .into_iter()
        .map(|((to, kind), (code_name, features))| InternalDep {
            to: to.to_string(),
            code_name,
            kind,
            features: features.into_iter().map(String::from).collect(),
        })
        .collect()
}

fn feature_links(
    package: &RawPackage,
    internal: &[(&RawDependency, &Package)],
) -> Vec<FeatureLink> {
    // feature の値は、相手を `Cargo.toml` の依存の行の名前で指す。
    let mut optional_by_key: BTreeMap<&str, (&str, bool)> = BTreeMap::new();
    for (dependency, to) in internal {
        let key = dependency.rename.as_ref().unwrap_or(&dependency.name);
        optional_by_key.entry(key).or_insert((&to.name, false)).1 |= dependency.optional;
    }
    let mut links = Vec::new();
    for (feature, values) in &package.features {
        for value in values {
            let Some((key, to_feature, weak)) = split_value(value, &package.features) else {
                continue;
            };
            let Some(&(to, optional)) = optional_by_key.get(key) else {
                continue;
            };
            links.push(FeatureLink {
                feature: feature.clone(),
                to: to.to_string(),
                to_feature: to_feature.map(String::from),
                activates: optional && !weak,
            });
        }
    }
    links
}

/// feature の値を、依存の名前・相手の feature・`?` の有無に分ける。自分の feature なら `None`。
fn split_value<'a>(
    value: &'a str,
    features: &BTreeMap<String, Vec<String>>,
) -> Option<(&'a str, Option<&'a str>, bool)> {
    if let Some((key, to_feature)) = value.split_once('/') {
        return Some(match key.strip_suffix('?') {
            Some(key) => (key, Some(to_feature), true),
            None => (key, Some(to_feature), false),
        });
    }
    if let Some(key) = value.strip_prefix("dep:") {
        return Some((key, None, false));
    }
    // `dep:` で指されない任意の依存 `x` には、cargo が feature `x = ["dep:x"]` を足して返す。
    let implicit = features.get(value)?;
    (*implicit == [format!("dep:{value}")]).then_some((value, None, false))
}

fn in_source(name: &str) -> String {
    name.replace('-', "_")
}

fn first_lines(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let lines: Vec<&str> = text.lines().take(STDERR_LINES).collect();
    to_ascii(&lines.join("\n"))
}

fn failure(detail: String) -> SurveyError {
    SurveyError::Metadata { detail }
}

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;
