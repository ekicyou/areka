//! 呼び返しの口（`Resource` の構造体が持つ関数ポインタとクロージャの箱）を数える。

use std::collections::BTreeSet;

use crate::modules::{Class, ModuleId, ModuleTree};
use crate::report::HookBundleRow;
use crate::resolve::{NamedType, Resolver};
use crate::source::cursor::Cursor;
use crate::source::items::TypeAlias;
use crate::source::lex::TokenKind;

/// 中の型を見る包み。列の端（`Receiver` など）は、ここに無いので見ない。
const WRAPPERS: &[&str] = &[
    "Option",
    "Vec",
    "VecDeque",
    "Box",
    "Rc",
    "Arc",
    "Weak",
    "Pin",
    "Cell",
    "RefCell",
    "OnceCell",
    "Mutex",
    "RwLock",
    "OnceLock",
    "LazyLock",
    "HashMap",
    "BTreeMap",
    "HashSet",
    "BTreeSet",
    "ManuallyDrop",
    "SyncCell",
];

/// 口の数。`crate_hooks` は `Workspace::packages` と同じ並び。
#[derive(Debug)]
pub struct Hooks {
    pub crate_hooks: Vec<u64>,
    pub bundles: Vec<HookBundleRow>,
}

/// 本番の構造体の口を全部数える。
pub fn count<'t>(tree: &'t ModuleTree<'t>, resolver: &Resolver<'t>) -> Hooks {
    let packages = &tree.workspace.packages;
    let resources = implemented(tree, resolver);
    let judge = Judge { tree, resolver };
    let mut crate_hooks = vec![0; packages.len()];
    let mut bundles = Vec::new();
    for (module, body) in tree.counted() {
        let place = &tree.modules[module];
        let site = Site { module, call: None };
        for found in &body.content.structs {
            let resource = found.resource || resources.contains(&(place.body, found.name.as_str()));
            if !resource || tree.class_of(body, found.test) == Class::Test {
                continue;
            }
            let hooks: Vec<String> = (found.fields.iter())
                .filter(|field| !field.test && judge.is_hook(field.ty.start, &site))
                .map(|field| field.name.clone())
                .collect();
            if hooks.is_empty() {
                continue;
            }
            crate_hooks[place.package] += hooks.len() as u64;
            bundles.push(HookBundleRow {
                crate_name: packages[place.package].name.clone(),
                module: place.path.join("::"),
                name: found.name.clone(),
                file: tree.files[body.file].source.path.clone(),
                line: found.line,
                hooks,
            });
        }
    }
    Hooks {
        crate_hooks,
        bundles,
    }
}

/// 本番の `impl … Resource for` が指す型の、宣言の在る `Body` の番号と名前。
fn implemented<'t>(
    tree: &'t ModuleTree<'t>,
    resolver: &Resolver<'t>,
) -> BTreeSet<(usize, &'t str)> {
    let mut found = BTreeSet::new();
    for (module, body) in tree.counted() {
        if tree.class_of(body, false) == Class::Test {
            continue;
        }
        for path in &body.content.resource_impls {
            let path: Vec<&str> = path.iter().map(String::as_str).collect();
            if let Some(NamedType::Declared(at, name)) = resolver.named_type(module, &path, false) {
                found.insert((tree.modules[at].body, name));
            }
        }
    }
    found
}

/// 型を書いた場所。
struct Site<'s, 't> {
    module: ModuleId,
    /// 別名の中身なら、その別名の使い方。
    call: Option<Call<'s, 't>>,
}

/// 別名の使い方。`args` は `caller` に書いた型の引数の番号。
struct Call<'s, 't> {
    alias: &'t TypeAlias,
    args: Vec<usize>,
    caller: &'s Site<'s, 't>,
}

impl Site<'_, '_> {
    /// `alias` の中身の中に在るか。
    fn is_inside(&self, alias: &TypeAlias) -> bool {
        self.call
            .as_ref()
            .is_some_and(|call| std::ptr::eq(call.alias, alias) || call.caller.is_inside(alias))
    }
}

/// 型に書いた道。`args` は最後の名前に付く型と定数の引数の番号。
struct TypePath<'t> {
    absolute: bool,
    names: Vec<&'t str>,
    args: Vec<usize>,
}

struct Judge<'r, 't> {
    tree: &'t ModuleTree<'t>,
    resolver: &'r Resolver<'t>,
}

impl<'t> Judge<'_, 't> {
    /// `at` から始まる型が口か。`at` は `site` のモジュールのファイルの字句の番号。
    fn is_hook(&self, at: usize, site: &Site<'_, 't>) -> bool {
        let cursor = self.cursor(site);
        match cursor.text(at) {
            "&" => {
                let mut inner = at + 1;
                while is_lifetime(cursor, inner) || cursor.text(inner) == "mut" {
                    inner += 1;
                }
                self.is_hook(inner, site)
            }
            "[" => self.is_hook(at + 1, site),
            "(" => elements(cursor, at + 1).any(|element| self.is_hook(element, site)),
            "dyn" => self.is_closure(at + 1, site),
            _ if is_fn_pointer(cursor, at) => true,
            _ if cursor.is_ident(at) || cursor.text(at) == "::" => {
                self.names_hook(&type_path(cursor, at), site)
            }
            _ => false,
        }
    }

    fn names_hook(&self, path: &TypePath<'t>, site: &Site<'_, 't>) -> bool {
        if let (Some(call), false, &[name]) = (&site.call, path.absolute, &path.names[..])
            && let Some(index) = call.alias.params.iter().position(|param| param == name)
        {
            let arg = call.args.get(index);
            return arg.is_some_and(|&arg| self.is_hook(arg, call.caller));
        }
        match self.named(path, site) {
            Some(NamedType::Declared(module, name)) => {
                let content = &self.tree.bodies[self.tree.modules[module].body].content;
                let mut aliases = content.aliases.iter();
                aliases.any(|alias| {
                    if alias.name != name || alias.test || site.is_inside(alias) {
                        return false;
                    }
                    let call = Some(Call {
                        alias,
                        args: path.args.clone(),
                        caller: site,
                    });
                    self.is_hook(alias.ty.start, &Site { module, call })
                })
            }
            Some(NamedType::Outside(name)) => {
                WRAPPERS.contains(&name) && path.args.iter().any(|&arg| self.is_hook(arg, site))
            }
            None => false,
        }
    }

    /// `dyn` の後に並ぶトレイトのどれかが、クロージャの物か。
    fn is_closure(&self, mut at: usize, site: &Site<'_, 't>) -> bool {
        let cursor = self.cursor(site);
        let end = cursor.type_end(at);
        while at < end {
            let bound = after_binder(cursor, at + usize::from(cursor.text(at) == "("));
            if let Some(NamedType::Outside("Fn" | "FnMut" | "FnOnce")) =
                self.named(&type_path(cursor, bound), site)
            {
                return true;
            }
            while at < end && cursor.text(at) != "+" {
                at = cursor.next_in_type(at);
            }
            at += 1;
        }
        false
    }

    fn named(&self, path: &TypePath<'t>, site: &Site<'_, 't>) -> Option<NamedType<'t>> {
        self.resolver
            .named_type(site.module, &path.names, path.absolute)
    }

    fn cursor(&self, site: &Site<'_, 't>) -> Cursor<'t, 't> {
        let file = self.tree.bodies[self.tree.modules[site.module].body].file;
        Cursor {
            tokens: &self.tree.files[file].tokens,
        }
    }
}

fn is_lifetime(cursor: Cursor<'_, '_>, at: usize) -> bool {
    (cursor.tokens.get(at)).is_some_and(|token| token.kind == TokenKind::Lifetime)
}

/// `for<'a>` の次。無ければ `at`。
fn after_binder(cursor: Cursor<'_, '_>, at: usize) -> usize {
    match cursor.text(at) {
        "for" => cursor.next_in_type(at + 1),
        _ => at,
    }
}

fn is_fn_pointer(cursor: Cursor<'_, '_>, at: usize) -> bool {
    cursor.text(cursor.item_keyword(after_binder(cursor, at))) == "fn"
}

/// `at` から閉じる所まで、`,` で区切った型を並べる。ライフタイムは除く。
fn elements<'t>(cursor: Cursor<'t, 't>, at: usize) -> impl Iterator<Item = usize> {
    let after = move |&at: &usize| {
        let end = cursor.type_end(at);
        (cursor.text(end) == ",").then_some(end + 1)
    };
    std::iter::successors(Some(at), after).filter(move |&at| !is_lifetime(cursor, at))
}

fn type_path<'t>(cursor: Cursor<'t, 't>, at: usize) -> TypePath<'t> {
    let absolute = cursor.text(at) == "::";
    let mut at = at + usize::from(absolute);
    let mut names = Vec::new();
    loop {
        names.push(cursor.text(at));
        at += 1;
        if cursor.text(at) == "::" && cursor.text(at + 1) == "<" {
            at += 1;
        }
        let mut args = Vec::new();
        if cursor.text(at) == "<" {
            args = elements(cursor, at + 1).collect();
            at = cursor.next_in_type(at);
        }
        if cursor.text(at) != "::" {
            return TypePath {
                absolute,
                names,
                args,
            };
        }
        at += 1;
    }
}

#[cfg(test)]
#[path = "hooks_test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "hooks_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "hooks_types_tests.rs"]
mod types_tests;
