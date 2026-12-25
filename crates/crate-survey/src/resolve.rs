//! `use` の道をたどり、項目と持ち主を決める。

use serde::{Deserialize, Serialize};

use crate::modules::{ModuleId, ModuleTree};
use crate::names::{self, Head, LAST, Lost, Names, Place, Trail};
use crate::source::items::UseItem;

/// 項目の見分け。`owner` はパッケージの名前で、ワークスペースの外なら書いてあるクレートの名前。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemId {
    pub owner: String,
    /// 定義しているモジュールの道。
    pub module: Vec<String>,
    /// 元の名前。クレートそのものなら、ソースの中での名前。
    pub name: String,
}

/// 道の先の物。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Item {
        id: ItemId,
        definition: Definition,
    },
    /// 項目の中の物（列挙型の中身など）。
    Associated(ItemId),
    /// 中身を読めない `*` から来た名前かもしれない。
    Undecided,
}

/// 項目の定義の形。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Definition {
    Declared,
    Module,
    Crate,
    /// マクロの中に名前だけが在る。
    MacroMade,
    /// 道のとおりには見つからない。持ち主は、最後に探したクレート。
    NotFound,
    /// ワークスペースの外。
    External,
}

/// 道の先頭が指す所。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Start {
    OwnPackage,
    /// 中身はパッケージの名前。
    OtherPackage(String),
    OutsideWorkspace,
}

/// 型の道の先の物。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedType<'t> {
    /// ワークスペースの宣言の、在るモジュールと名前。
    Declared(ModuleId, &'t str),
    /// ワークスペースの外の型の、元の名前。たどれない道では、書いてある最後の名前。
    Outside(&'t str),
}

/// `use` の項目 1 つをたどった結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub start: Start,
    /// クレートの名前から、項目の名前の手前まで。`*` では `*` の手前まで。
    pub route: Vec<String>,
    /// `*` では、開く先のモジュールか型。
    pub target: Target,
}

/// 道を引く表。
pub struct Resolver<'t> {
    names: Names<'t>,
}

impl<'t> Resolver<'t> {
    pub fn new(tree: &'t ModuleTree<'t>) -> Self {
        Self {
            names: Names::new(tree),
        }
    }

    /// `module` に書いた `use` をたどる。`item` は `module` の中身に在る物を渡す。
    pub fn resolve_use(&self, module: ModuleId, item: &'t UseItem) -> Resolved {
        let mut path = names::path(item);
        let mut trail = Trail::new();
        trail.follow(module, item);
        let target = self.target(module, &path, item.absolute, &mut trail);
        let start = self.start(module, &mut path, item.absolute, &mut trail);
        if !item.glob {
            path.pop();
        }
        Resolved {
            start,
            route: owned(&path),
            target,
        }
    }

    /// `module` に書いた道の、先頭の名前が指す所。
    pub fn start_of(&self, module: ModuleId, head: &'t str) -> Start {
        // 後に続く名前が在る形にする。1 つだけの道は、関数や定数にも当たる。
        self.start(module, &mut vec![head, ""], false, &mut Trail::new())
    }

    /// `module` に書いた型の道が指す物。モジュールと、マクロで作る型では無い。
    pub fn named_type(
        &self,
        module: ModuleId,
        path: &[&'t str],
        absolute: bool,
    ) -> Option<NamedType<'t>> {
        let mut trail = Trail::new();
        let walked = self
            .names
            .walk(module, path, absolute, names::MIDDLE, &mut trail);
        match walked {
            Ok(Place::Declared(module, decl)) => Some(NamedType::Declared(module, &decl.name)),
            Ok(Place::External(path)) => path.last().copied().map(NamedType::Outside),
            Ok(_) => None,
            Err(_) => path.last().copied().map(NamedType::Outside),
        }
    }

    /// `*` の `use` が出す、先のモジュールの `pub` の項目を全部並べる。
    pub fn glob_items(&self, module: ModuleId, item: &'t UseItem) -> Vec<(ItemId, Definition)> {
        let mut trail = Trail::new();
        trail.follow(module, item);
        let path = names::path(item);
        let source = self
            .names
            .walk(module, &path, item.absolute, LAST, &mut trail);
        let Ok(Place::Module(source)) = source else {
            return Vec::new();
        };
        let places = self.names.public_places(source);
        let mut items: Vec<_> = places
            .into_iter()
            .filter_map(|place| match self.describe(place) {
                Target::Item { id, definition } => Some((id, definition)),
                Target::Associated(_) | Target::Undecided => None,
            })
            .collect();
        items.sort();
        items.dedup();
        items
    }

    /// 先頭の指す所を決め、`use` で名付けた先頭を、その `use` の道に置き換える。
    fn start(
        &self,
        module: ModuleId,
        path: &mut Vec<&'t str>,
        mut absolute: bool,
        trail: &mut Trail<'t>,
    ) -> Start {
        loop {
            let Some(&first) = path.first() else {
                return Start::OutsideWorkspace;
            };
            if !absolute && matches!(first, "crate" | "self" | "super") {
                return Start::OwnPackage;
            }
            let alone = path.len() == 1;
            match self.names.head(module, first, absolute, alone, trail) {
                Head::Here => return Start::OwnPackage,
                Head::Use(item) => {
                    if !trail.follow(module, item) {
                        return Start::OutsideWorkspace;
                    }
                    let named = usize::from(!item.glob);
                    path.splice(..named, names::path(item));
                    absolute = item.absolute;
                }
                Head::Crate(root) => {
                    return if self.package(root) == self.package(module) {
                        Start::OwnPackage
                    } else {
                        Start::OtherPackage(self.package(root).to_owned())
                    };
                }
                Head::Outside => return Start::OutsideWorkspace,
            }
        }
    }

    fn target(
        &self,
        module: ModuleId,
        path: &[&'t str],
        absolute: bool,
        trail: &mut Trail<'t>,
    ) -> Target {
        let miss = match self.names.walk(module, path, absolute, LAST, trail) {
            Ok(place) => return self.describe(place),
            Err(miss) => miss,
        };
        match self.names.explain(&miss, path, trail) {
            Lost::Undecided => Target::Undecided,
            Lost::NotFound(module, mut rest) => {
                let name = rest.pop().unwrap_or_default();
                let mut id = self.item_in(module, name);
                id.module.extend(owned(&rest));
                Target::Item {
                    id,
                    definition: Definition::NotFound,
                }
            }
        }
    }

    fn describe(&self, place: Place<'t>) -> Target {
        let (id, definition) = match place {
            Place::Module(id) => return self.describe_module(id),
            Place::Declared(id, decl) => (self.item_in(id, &decl.name), Definition::Declared),
            Place::MacroMade(id, name) => (self.item_in(id, name), Definition::MacroMade),
            Place::Within(id, name) => return Target::Associated(self.item_in(id, name)),
            Place::External(path) => {
                let id = ItemId {
                    owner: path[0].to_owned(),
                    module: owned(path.get(1..path.len() - 1).unwrap_or_default()),
                    name: path[path.len() - 1].to_owned(),
                };
                (id, Definition::External)
            }
        };
        Target::Item { id, definition }
    }

    fn describe_module(&self, id: ModuleId) -> Target {
        let module = &self.names.tree.modules[id];
        let package = &self.names.tree.workspace.packages[module.package];
        let (id, definition) = match (module.parent, module.path.last()) {
            (Some(parent), Some(name)) => (self.item_in(parent, name), Definition::Module),
            _ => {
                let target = &package.targets[module.target].name;
                let name = package.lib_name.as_ref().unwrap_or(target);
                (self.item_in(id, name), Definition::Crate)
            }
        };
        Target::Item { id, definition }
    }

    fn item_in(&self, module: ModuleId, name: &str) -> ItemId {
        ItemId {
            owner: self.package(module).to_owned(),
            module: self.names.tree.modules[module].path.clone(),
            name: name.to_owned(),
        }
    }

    fn package(&self, module: ModuleId) -> &'t str {
        let tree = self.names.tree;
        &tree.workspace.packages[tree.modules[module].package].name
    }
}

fn owned(path: &[&str]) -> Vec<String> {
    path.iter().map(ToString::to_string).collect()
}

#[cfg(test)]
#[path = "resolve_test_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "resolve_head_tests.rs"]
mod head_tests;

#[cfg(test)]
#[path = "resolve_glob_tests.rs"]
mod glob_tests;

#[cfg(test)]
#[path = "resolve_ring_tests.rs"]
mod ring_tests;
