//! 再公開と、再公開されている項目を引く道と、決められない `use` を数える。

use std::collections::{BTreeMap, BTreeSet};

use crate::modules::{Class, ModuleTree};
use crate::report::{ClassCounts, ItemRow, ReexportRow, RouteRow, UndecidedKind, UndecidedRow};
use crate::resolve::{Definition, ItemId, Resolved, Resolver, Start, Target};
use crate::source::items::{UseItem, Vis};

/// 型の入口の数。`crate_reexports` は `Workspace::packages` と同じ並び。
#[derive(Debug)]
pub struct Entries {
    pub crate_reexports: Vec<ClassCounts>,
    pub reexports: Vec<ReexportRow>,
    pub items: Vec<ItemRow>,
    pub undecided: Vec<UndecidedRow>,
}

/// 項目 1 つを引く道と、使うファイル。鍵は道の文と、持ち主から始まるかどうか。
type Routes = BTreeMap<(String, bool), BTreeSet<(Class, usize)>>;

/// `use` を書いた場所。
struct Site<'t> {
    package: &'t str,
    module: &'t [String],
    file: &'t str,
    class: Class,
}

/// 別のパッケージを引く `use` を全部数える。
pub fn count<'t>(tree: &'t ModuleTree<'t>, resolver: &Resolver<'t>) -> Entries {
    let packages = &tree.workspace.packages;
    let mut reexports = Vec::new();
    let mut undecided = Vec::new();
    let mut listed: BTreeSet<ItemId> = BTreeSet::new();
    let mut routes: BTreeMap<ItemId, Routes> = BTreeMap::new();
    for (module, body) in tree.counted() {
        for item in &body.content.uses {
            let found = resolver.resolve_use(module, item);
            let Start::OtherPackage(start) = &found.start else {
                continue;
            };
            let site = Site {
                package: &packages[tree.modules[module].package].name,
                module: &tree.modules[module].path,
                file: &tree.files[body.file].source.path,
                class: tree.class_of(body, item.test),
            };
            let public = item.vis == Vis::Public;
            if public {
                reexports.push(reexport_row(&site, item, &found));
            }
            if item.glob {
                undecided.push(undecided_row(&site, item, UndecidedKind::Glob));
                if public {
                    let opened = resolver.glob_items(module, item);
                    listed.extend(opened.into_iter().map(|(id, _)| id));
                }
                continue;
            }
            match found.target {
                Target::Item { id, definition } => {
                    let from_owner = id.owner == *start;
                    if public || (!from_owner && definition != Definition::External) {
                        listed.insert(id.clone());
                    }
                    let route = (found.route.join("::"), from_owner);
                    let files = routes.entry(id).or_default().entry(route).or_default();
                    files.insert((site.class, body.file));
                }
                Target::Associated(_) => {}
                Target::Undecided => {
                    undecided.push(undecided_row(&site, item, UndecidedKind::Unresolved));
                }
            }
        }
    }
    let crate_reexports = packages.iter().map(|package| {
        by_class(|class| {
            let own = |row: &&ReexportRow| row.crate_name == package.name && row.class == class;
            reexports.iter().filter(own).count()
        })
    });
    let items = listed.iter().map(|id| {
        let routes = routes.remove(id).unwrap_or_default();
        item_row(id, routes)
    });
    Entries {
        crate_reexports: crate_reexports.collect(),
        items: items.collect(),
        reexports,
        undecided,
    }
}

fn reexport_row(site: &Site<'_>, item: &UseItem, found: &Resolved) -> ReexportRow {
    let (owner, target) = match &found.target {
        Target::Item { id, definition } => (Some(&id.owner), Some((id, *definition))),
        Target::Associated(id) => (Some(&id.owner), None),
        Target::Undecided => (None, None),
    };
    let (name, exported_as) = match item.segments.last() {
        Some(last) if !item.glob => (
            target.map_or(last, |(id, _)| &id.name).as_str(),
            item.alias.as_ref().unwrap_or(last).as_str(),
        ),
        _ => ("*", "*"),
    };
    ReexportRow {
        crate_name: site.package.to_owned(),
        module: site.module.join("::"),
        name: name.to_owned(),
        exported_as: exported_as.to_owned(),
        route: found.route.join("::"),
        glob: item.glob,
        owner: owner.cloned(),
        item: target.map(|(id, _)| item_path(id)),
        definition: target.map(|(_, definition)| definition),
        class: site.class,
        file: site.file.to_owned(),
        line: item.line,
    }
}

fn undecided_row(site: &Site<'_>, item: &UseItem, reason: UndecidedKind) -> UndecidedRow {
    let mut path = item.segments.clone();
    path.extend(item.glob.then(|| "*".to_owned()));
    UndecidedRow {
        crate_name: site.package.to_owned(),
        file: site.file.to_owned(),
        line: item.line,
        use_path: path.join("::"),
        reason,
        class: site.class,
    }
}

fn item_row(id: &ItemId, routes: Routes) -> ItemRow {
    let routes: Vec<RouteRow> = (routes.into_iter())
        .map(|((route, from_owner), files)| {
            let files = by_class(|class| files.iter().filter(|(of, _)| *of == class).count());
            RouteRow {
                route,
                from_owner,
                files_prod: files.prod,
                files_test: files.test,
            }
        })
        .collect();
    let used = |from_owner| {
        by_class(|class| {
            let files = |row: &RouteRow| match class {
                Class::Prod => row.files_prod,
                Class::Test => row.files_test,
            };
            let used = |row: &&RouteRow| row.from_owner == from_owner && files(row) > 0;
            routes.iter().filter(used).count()
        })
    };
    ItemRow {
        item: item_path(id),
        owner: id.owner.clone(),
        name: id.name.clone(),
        routes_owner: used(true),
        routes_non_owner: used(false),
        routes,
    }
}

fn by_class(count: impl Fn(Class) -> usize) -> ClassCounts {
    ClassCounts {
        prod: count(Class::Prod) as u64,
        test: count(Class::Test) as u64,
    }
}

/// `持ち主::モジュールの道::名前`。
fn item_path(id: &ItemId) -> String {
    let mut path = vec![id.owner.as_str()];
    path.extend(id.module.iter().map(String::as_str));
    path.push(&id.name);
    path.join("::")
}

#[cfg(test)]
#[path = "entries_test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "entries_reexports_tests.rs"]
mod reexports_tests;

#[cfg(test)]
#[path = "entries_items_tests.rs"]
mod items_tests;

#[cfg(test)]
#[path = "entries_routes_tests.rs"]
mod routes_tests;
