//! モジュールの木を作り、ファイルを本番とテストに分ける。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{SourceFault, SourceReason, SurveyError};
use crate::io::relative_path;
use crate::source::files::{SourceFile, Sources};
use crate::source::items::{Decl, DeclKind, ModBody, ModDecl, Vis, extract};
use crate::source::lex::{LexFault, Token, lex};
use crate::workspace::{TargetKind, Workspace};

/// `ModuleTree::modules` の中の番号。
pub type ModuleId = usize;

/// 全ターゲットのモジュールの木と、ファイルの区分。
#[derive(Debug)]
pub struct ModuleTree<'a> {
    pub workspace: &'a Workspace,
    /// 木の根は `parent` が無い。クレート、ターゲットの順に並ぶ。
    pub modules: Vec<Module>,
    /// `Sources::files` と同じ並び。
    pub files: Vec<File<'a>>,
    /// 中身。何個の木に入っていても 1 つだけ持つ。
    pub bodies: Vec<Body>,
    /// どの木にも入らないファイルのパス。
    pub unlinked: Vec<String>,
}

/// 木の中のモジュール 1 つ。同じファイルが 2 つの木に入れば、木ごとに 1 つずつ在る。
#[derive(Debug)]
pub struct Module {
    /// `Workspace::packages` の中の番号。
    pub package: usize,
    /// `Package::targets` の中の番号。
    pub target: usize,
    /// クレートの根からの名前。根は空。
    pub path: Vec<String>,
    pub vis: Vis,
    pub parent: Option<ModuleId>,
    /// 引く順（本番、書いた順）。違うファイルを指す同じ名前の `mod` は両方在る。
    pub children: Vec<ModuleId>,
    /// `ModuleTree::bodies` の中の番号。
    pub body: usize,
    /// 本番の木から、テストの条件を通らずに届く。
    production: bool,
    /// 中身を読み込んだファイルの、根のモジュール。
    mount: ModuleId,
}

/// ファイルか、中身を持つ `mod` の中身。
#[derive(Debug)]
pub struct Body {
    /// `ModuleTree::files` の中の番号。
    pub file: usize,
    /// `mods` の中身は別の `Body` に分けてある。子は `Module::children` で引く。
    pub content: ModBody,
    /// `content.mods` の順の、中身を持つ `mod` の `Body` の番号。
    inline: Vec<Option<usize>>,
    home: Option<ModuleId>,
}

/// ファイル 1 つ。`tokens` は、中身の持つ型の範囲が指す字句。
#[derive(Debug)]
pub struct File<'a> {
    pub source: &'a SourceFile,
    pub tokens: Vec<Token<'a>>,
    pub class: Class,
}

/// 本番かテストか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Prod,
    Test,
}

/// クレートごとの、ソースに在る名前。宣言・モジュール・マクロの中の名前と、クレートそのものの名前を含む。
#[derive(Debug)]
pub struct NameIndex {
    by_package: BTreeMap<String, BTreeSet<String>>,
}

/// 全ターゲットの木を作る。読めないソースと見つからない `mod` は、全部集めてから失敗にする。
pub fn build<'a>(
    workspace: &'a Workspace,
    sources: &'a Sources,
) -> Result<ModuleTree<'a>, SurveyError> {
    let mut parsed = parse(workspace, sources);
    let mut trees = Trees {
        sources,
        parsed: &parsed,
        modules: Vec::new(),
        missing: BTreeSet::new(),
    };
    for (index, package) in workspace.packages.iter().enumerate() {
        for target in 0..package.targets.len() {
            trees.target(workspace, index, target);
        }
    }
    let Trees {
        modules, missing, ..
    } = trees;
    let mut faults = std::mem::take(&mut parsed.faults);
    faults.extend(missing.into_iter().map(|(path, line, name)| SourceFault {
        path,
        line,
        reason: SourceReason::ModuleNotFound(name),
    }));
    if !faults.is_empty() {
        faults.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
        return Err(SurveyError::Sources(faults));
    }
    let mut tree = ModuleTree {
        workspace,
        modules,
        files: parsed.files,
        bodies: parsed.bodies,
        unlinked: Vec::new(),
    };
    tree.settle_files();
    tree.hoist_exported_macros();
    Ok(tree)
}

impl ModuleTree<'_> {
    /// 中身を 1 つずつ、名前を引き始めるモジュールと組で返す。
    ///
    /// 何個の木に入るファイルも 1 回だけ出る。場所は、本番の木、クレートの名前、モジュールの道の
    /// 順で最初の物。どの木にも入らないファイルは出ない。
    pub fn counted(&self) -> impl Iterator<Item = (ModuleId, &Body)> {
        self.bodies
            .iter()
            .filter_map(|body| Some((body.home?, body)))
    }

    /// `body` に書いた項目の区分。`test` は項目の持つ印。
    pub fn class_of(&self, body: &Body, test: bool) -> Class {
        if test {
            Class::Test
        } else {
            self.files[body.file].class
        }
    }

    /// 門が名前の有無を見るための集まりを作る。
    pub fn name_index(&self) -> NameIndex {
        let mut by_package: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for module in &self.modules {
            let package = &self.workspace.packages[module.package].name;
            let names = by_package.entry(package.clone()).or_default();
            let content = &self.bodies[module.body].content;
            names.extend(content.decls.iter().map(|decl| decl.name.clone()));
            names.extend(content.macro_names.iter().cloned());
            names.extend(module.path.last().cloned());
        }
        for package in &self.workspace.packages {
            let names = by_package.entry(package.name.clone()).or_default();
            names.extend(package.lib_name.clone());
        }
        NameIndex { by_package }
    }

    /// ファイルごとに数える場所を選び、区分を決める。
    fn settle_files(&mut self) {
        let mut first: Vec<Option<ModuleId>> = vec![None; self.files.len()];
        for (id, module) in self.modules.iter().enumerate() {
            let best = &mut first[self.bodies[module.body].file];
            if module.mount == id
                && best.is_none_or(|best| self.order(module) < self.order(&self.modules[best]))
            {
                *best = Some(id);
            }
        }
        for (id, module) in self.modules.iter().enumerate() {
            let body = &mut self.bodies[module.body];
            if first[body.file] == Some(module.mount) {
                body.home = Some(id);
            }
        }
        for (file, first) in self.files.iter_mut().zip(first) {
            let only_tests = first.is_some_and(|first| !self.modules[first].production);
            if only_tests || in_test_folder(self.workspace, file.source) {
                file.class = Class::Test;
            }
            if first.is_none() {
                self.unlinked.push(file.source.path.clone());
            }
        }
    }

    fn order<'m>(&self, module: &'m Module) -> (bool, bool, usize, &'m [String]) {
        let target = &self.workspace.packages[module.package].targets[module.target];
        (
            !module.production,
            !is_production(target.kind),
            module.package,
            &module.path,
        )
    }

    /// `#[macro_export]` のマクロの宣言を、木の根へ移す。
    fn hoist_exported_macros(&mut self) {
        let is_exported = |decl: &Decl| decl.kind == DeclKind::Macro && decl.vis == Vis::Public;
        let mut exported: Vec<(usize, Decl)> = Vec::new();
        let mut root = 0;
        for module in &self.modules {
            if module.parent.is_none() {
                root = module.body;
            }
            let decls = &self.bodies[module.body].content.decls;
            for decl in decls.iter().filter(|decl| is_exported(decl)) {
                let test = decl.test || !module.production;
                exported.push((
                    root,
                    Decl {
                        test,
                        ..decl.clone()
                    },
                ));
            }
        }
        for body in &mut self.bodies {
            body.content.decls.retain(|decl| !is_exported(decl));
        }
        for (root, decl) in exported {
            let decls = &mut self.bodies[root].content.decls;
            if !decls.contains(&decl) {
                decls.push(decl);
            }
        }
    }
}

impl NameIndex {
    /// パッケージ `package` のソースに `name` が在るか。
    pub fn contains(&self, package: &str, name: &str) -> bool {
        self.by_package
            .get(package)
            .is_some_and(|names| names.contains(name))
    }
}

/// 木を作る前の、ファイルごとの読み取りの結果。
struct Parsed<'a> {
    files: Vec<File<'a>>,
    bodies: Vec<Body>,
    /// ファイルごとの、全体の `Body` の番号。読めないファイルでは無い。
    whole: Vec<Option<usize>>,
    faults: Vec<SourceFault>,
}

fn parse<'a>(workspace: &Workspace, sources: &'a Sources) -> Parsed<'a> {
    // 別のクレートのフォルダから借りたファイルは、借りた側の依存の名前で読む必要がある。
    // どの木に入るかはまだ分からないので、全クレートの名前を使う。
    let code_names: BTreeSet<String> = workspace
        .packages
        .iter()
        .flat_map(|package| package.deps.iter().map(|dep| dep.code_name.clone()))
        .collect();
    let mut parsed = Parsed {
        files: Vec::new(),
        bodies: Vec::new(),
        whole: Vec::new(),
        faults: Vec::new(),
    };
    for (index, source) in sources.files.iter().enumerate() {
        let read = lex(&source.text).and_then(|tokens| {
            let content = extract(&tokens, &code_names)?;
            Ok((tokens, content))
        });
        let (tokens, whole) = match read {
            Ok((tokens, content)) => (tokens, Some(split(index, content, &mut parsed.bodies))),
            Err(LexFault { line, reason }) => {
                parsed.faults.push(SourceFault {
                    path: source.path.clone(),
                    line: Some(line),
                    reason,
                });
                (Vec::new(), None)
            }
        };
        parsed.whole.push(whole);
        parsed.files.push(File {
            source,
            tokens,
            class: Class::Prod,
        });
    }
    parsed
}

/// 中身を持つ `mod` を 1 つずつの `Body` に分け、`content` の番号を返す。
fn split(file: usize, mut content: ModBody, bodies: &mut Vec<Body>) -> usize {
    let inline = content
        .mods
        .iter_mut()
        .map(|decl| Some(split(file, decl.body.take()?, bodies)))
        .collect();
    bodies.push(Body {
        file,
        content,
        inline,
        home: None,
    });
    bodies.len() - 1
}

struct Trees<'p, 'a> {
    sources: &'a Sources,
    parsed: &'p Parsed<'a>,
    modules: Vec<Module>,
    /// 見つからないファイルの、宣言の場所と名前。何個の木から見つけても 1 つにする。
    missing: BTreeSet<(String, Option<u32>, String)>,
}

/// 子のファイルを探すフォルダ。
struct Folders {
    /// `#[path]` の始まり。
    path: String,
    /// 子の名前の始まり。
    name: String,
}

/// 木へ足す前の子。
struct Child {
    name: String,
    vis: Vis,
    /// `mod` の行か、中身の `#![cfg]` がテストの条件。
    test: bool,
    body: usize,
    is_file: bool,
    folders: Folders,
}

impl Trees<'_, '_> {
    fn target(&mut self, workspace: &Workspace, package: usize, target: usize) {
        let found = &workspace.packages[package].targets[target];
        let path = relative_path(&workspace.root, &found.root_file)
            .unwrap_or_else(|| found.root_file.display().to_string());
        let Some(file) = self.sources.index_of(&path) else {
            self.missing.insert((path, None, found.name.clone()));
            return;
        };
        let Some(body) = self.parsed.whole[file] else {
            return;
        };
        let root = Module {
            package,
            target,
            path: Vec::new(),
            vis: Vis::Public,
            parent: None,
            children: Vec::new(),
            body,
            production: is_production(found.kind) && !self.parsed.bodies[body].content.test,
            mount: self.modules.len(),
        };
        self.grow(root, &Folders::of_file(&path, true));
    }

    /// モジュールと、その下の全部を足す。
    fn grow(&mut self, module: Module, folders: &Folders) -> ModuleId {
        let id = self.modules.len();
        let repeats = self.is_inside_itself(&module);
        let body = module.body;
        self.modules.push(module);
        if repeats {
            return id;
        }
        for child in self.children(body, folders) {
            let parent = &self.modules[id];
            let mut path = parent.path.clone();
            path.push(child.name);
            let module = Module {
                package: parent.package,
                target: parent.target,
                path,
                vis: child.vis,
                parent: Some(id),
                children: Vec::new(),
                body: child.body,
                production: parent.production && !child.test,
                mount: if child.is_file {
                    self.modules.len()
                } else {
                    parent.mount
                },
            };
            let child_id = self.grow(module, &child.folders);
            self.modules[id].children.push(child_id);
        }
        id
    }

    fn is_inside_itself(&self, module: &Module) -> bool {
        let mut parent = module.parent;
        while let Some(id) = parent {
            if self.modules[id].body == module.body {
                return true;
            }
            parent = self.modules[id].parent;
        }
        false
    }

    /// `body` の直下の子を、引く順に並べる。
    fn children(&mut self, body: usize, folders: &Folders) -> Vec<Child> {
        let body = &self.parsed.bodies[body];
        let mut children: Vec<Child> = Vec::new();
        for (decl, &inline) in body.content.mods.iter().zip(&body.inline) {
            let (body, folders) = if let Some(inline) = inline {
                (inline, folders.of_inline(decl))
            } else if let Some((file, folders)) = self.find(decl, folders) {
                match self.parsed.whole[file] {
                    Some(body) => (body, folders),
                    None => continue,
                }
            } else {
                let path = self.sources.files[body.file].path.clone();
                self.missing
                    .insert((path, Some(decl.line), decl.name.clone()));
                continue;
            };
            let test = decl.test || self.parsed.bodies[body].content.test;
            let declared = children
                .iter_mut()
                .find(|child| child.body == body && child.name == decl.name);
            if let Some(declared) = declared {
                declared.vis = wider(declared.vis, decl.vis);
                declared.test &= test;
                continue;
            }
            children.push(Child {
                name: decl.name.clone(),
                vis: decl.vis,
                test,
                body,
                is_file: inline.is_none(),
                folders,
            });
        }
        children.sort_by_key(|child| child.test);
        children
    }

    fn find(&self, decl: &ModDecl, folders: &Folders) -> Option<(usize, Folders)> {
        let find = |base: &str, relative: &str, owns_folder: bool| {
            let path = join(base, relative);
            let file = self.sources.index_of(&path)?;
            Some((file, Folders::of_file(&path, owns_folder)))
        };
        let name = &decl.name;
        match &decl.path {
            Some(path) => find(&folders.path, path, true),
            None => find(&folders.name, &format!("{name}.rs"), false)
                .or_else(|| find(&folders.name, &format!("{name}/mod.rs"), true)),
        }
    }
}

impl Folders {
    /// `owns_folder` は、子を `x/` でなく同じフォルダから探すファイル（根・`mod.rs`・`#[path]`）。
    fn of_file(path: &str, owns_folder: bool) -> Self {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let name = if owns_folder {
            folder
        } else {
            path.strip_suffix(".rs").unwrap_or(path)
        };
        Self {
            path: folder.to_owned(),
            name: name.to_owned(),
        }
    }

    fn of_inline(&self, decl: &ModDecl) -> Self {
        let folder = match &decl.path {
            Some(path) => join(&self.path, path),
            None => join(&self.name, &decl.name),
        };
        Self {
            path: folder.clone(),
            name: folder,
        }
    }
}

/// `/` 区切りのパスをつなぎ、`.` と `..` を字面で畳む。根より上へ出た分の `..` は残す。
fn join(base: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in base.split('/').chain(relative.split(['/', '\\'])) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

fn wider(a: Vis, b: Vis) -> Vis {
    match (a, b) {
        (Vis::Public, _) | (_, Vis::Public) => Vis::Public,
        (Vis::Restricted, _) | (_, Vis::Restricted) => Vis::Restricted,
        _ => Vis::Private,
    }
}

fn is_production(kind: TargetKind) -> bool {
    matches!(
        kind,
        TargetKind::Lib | TargetKind::Bin | TargetKind::BuildScript
    )
}

/// クレートの直下の `tests/`・`examples/`・`benches/` の下か。
fn in_test_folder(workspace: &Workspace, source: &SourceFile) -> bool {
    let package = &workspace.packages[source.package];
    let file = workspace.root.join(&source.path);
    let inside = file.strip_prefix(&package.dir).ok();
    ["tests", "examples", "benches"]
        .iter()
        .any(|folder| inside.is_some_and(|inside| inside.starts_with(folder)))
}

#[cfg(test)]
#[path = "modules_test_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "modules_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "modules_class_tests.rs"]
mod class_tests;

#[cfg(test)]
#[path = "modules_fault_tests.rs"]
mod fault_tests;
