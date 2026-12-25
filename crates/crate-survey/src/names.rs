//! モジュールの木の上で、名前を 1 段ずつ引く。

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use crate::modules::{Module, ModuleId, ModuleTree};
use crate::source::items::{Decl, DeclKind, ModBody, UseItem, Vis};
use crate::workspace::TargetKind;

/// `*` の先と輪の中の名前は互いを使って決まるので、変わらなくなるまでくり返す。輪で振れる物はここで止める。
const MAX_ROUNDS: usize = 16;

/// 途中の問いをこれより深く重ねない。再公開の鎖より十分に長く、輪の多いクレートでもスタックを使い切らない。
const MAX_DEPTH: usize = 200;

/// 途中の名前に当てる物。
pub(crate) const MIDDLE: &[Want] = &[Want::Path, Want::MacroMade];
/// 最後の名前に当てる物。
pub(crate) const LAST: &[Want] = &[Want::Item, Want::Module, Want::MacroMade];

/// 名前に当てる物。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Want {
    /// 道の途中と先頭になれる、モジュールか型。
    Path,
    /// モジュールでない物。
    Item,
    Module,
    MacroMade,
}

/// 道をたどって着いた所。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place<'t> {
    /// クレートは根のモジュール。
    Module(ModuleId),
    Declared(ModuleId, &'t Decl),
    MacroMade(ModuleId, &'t str),
    /// 項目の中（列挙型の中身など）。名前は項目の物。
    Within(ModuleId, &'t str),
    /// ワークスペースの外の道。先頭はクレートの名前。
    External(Vec<&'t str>),
}

/// 見つからなかった所。道の `at` 番目の名前が `module` に無い。
pub(crate) struct Miss {
    module: ModuleId,
    at: usize,
    view: View,
}

/// たどれなかった道。
pub(crate) enum Lost<'t> {
    /// 中身を読めない `*` から来た名前かもしれない。
    Undecided,
    /// `module` の下に無い道。
    NotFound(ModuleId, Vec<&'t str>),
}

/// 道の先頭の名前の出どころ。
pub(crate) enum Head<'t> {
    /// 今のモジュールの宣言か子のモジュール。
    Here,
    /// 今のモジュールの `use`。
    Use(&'t UseItem),
    /// ワークスペースのクレートの根。
    Crate(ModuleId),
    Outside,
}

/// 見る側から見える範囲。狭い順。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum View {
    Public,
    Crate,
    All,
}

impl View {
    fn allows(self, vis: Vis) -> bool {
        match vis {
            Vis::Public => true,
            Vis::Restricted => self >= Self::Crate,
            Vis::Private => self == Self::All,
        }
    }
}

type Key<'t> = (ModuleId, &'t str, Want, View);

/// モジュールに書いた `use` 1 つ。
type Using = (ModuleId, *const UseItem);

/// 名前の問い。後ろは今たどっている `use` で、自分の道の探し先にならない。
type Ask<'t> = (Key<'t>, Option<Using>);

/// 見つけた物と、問いのモジュールでそれを入れた `use`。
type Found<'t> = (Place<'t>, Option<&'t UseItem>);

/// 答えと、見つからなかった訳が輪でやめた枝に在るかどうか。
type Answer<'t> = (Option<Found<'t>>, bool);

/// 今たどっている途中の `use` と問い。
pub(crate) struct Trail<'t> {
    /// 外側から順。最後の物が、名前の探し先から外れる。後ろは、その `use` が付ける名前。
    uses: Vec<(Using, Option<&'t str>)>,
    /// 答えを出している途中の問い。同じ問いに戻った枝はやめる。
    asking: Vec<Ask<'t>>,
    /// この周で出した答え。
    round: HashMap<Ask<'t>, Answer<'t>>,
    /// 前の周の答え。やめた枝はこれを使う。
    guess: HashMap<Ask<'t>, Answer<'t>>,
    /// やめた枝を使った回数。
    cuts: usize,
}

impl<'t> Trail<'t> {
    pub fn new() -> Self {
        Self {
            uses: Vec::new(),
            asking: Vec::new(),
            round: HashMap::new(),
            guess: HashMap::new(),
            cuts: 0,
        }
    }

    /// `item` の道をたどり始める。もう たどっている物なら偽。
    pub fn follow(&mut self, module: ModuleId, item: &'t UseItem) -> bool {
        let using: Using = (module, item);
        let new = self.uses.iter().all(|(on, _)| *on != using);
        if new {
            self.uses.push((using, name_of(item)));
        }
        new
    }

    /// `name` を探すときに外す `use`。別の名前を付ける `use` は、探し先に出てこない。
    fn skip(&self, name: &str) -> Option<Using> {
        let (using, named) = self.uses.last()?;
        named.is_none_or(|named| named == name).then_some(*using)
    }
}

/// 中身 1 つの、名前ごとの宣言と `use`。どちらも本番、書いた順。
#[derive(Default)]
struct Named<'t> {
    decls: Vec<&'t Decl>,
    uses: Vec<&'t UseItem>,
}

struct Glob<'t> {
    item: &'t UseItem,
    /// 道をたどれなければ無い。
    source: Option<Place<'t>>,
}

/// 木の中の名前を引く表。
pub(crate) struct Names<'t> {
    pub tree: &'t ModuleTree<'t>,
    /// モジュールごとの、木の根。
    roots: Vec<ModuleId>,
    /// `Workspace::packages` の順の、ライブラリの根。
    libs: Vec<Option<ModuleId>>,
    /// `ModuleTree::bodies` の順。
    named: Vec<HashMap<&'t str, Named<'t>>>,
    /// モジュールごとの `*`。本番、書いた順。
    globs: Vec<Vec<Glob<'t>>>,
    /// 決まった答え。
    memo: RefCell<HashMap<Ask<'t>, Answer<'t>>>,
}

impl<'t> Names<'t> {
    pub fn new(tree: &'t ModuleTree<'t>) -> Self {
        let mut roots: Vec<ModuleId> = Vec::with_capacity(tree.modules.len());
        let mut libs = vec![None; tree.workspace.packages.len()];
        for (id, module) in tree.modules.iter().enumerate() {
            roots.push(module.parent.map_or(id, |parent| roots[parent]));
            let target = &tree.workspace.packages[module.package].targets[module.target];
            if module.parent.is_none() && target.kind == TargetKind::Lib {
                libs[module.package] = Some(id);
            }
        }
        let globs = |module: &Module| {
            let uses = &tree.bodies[module.body].content.uses;
            let mut globs: Vec<Glob<'t>> = uses
                .iter()
                .filter(|item| item.glob && !item.in_block)
                .map(|item| Glob { item, source: None })
                .collect();
            globs.sort_by_key(|glob| glob.item.test);
            globs
        };
        let mut names = Self {
            tree,
            roots,
            libs,
            named: tree.bodies.iter().map(|b| by_name(&b.content)).collect(),
            globs: tree.modules.iter().map(globs).collect(),
            memo: RefCell::default(),
        };
        for _ in 0..MAX_ROUNDS {
            if !names.settle_globs() {
                break;
            }
        }
        names
    }

    /// 今分かっている `*` の先を使って、全部の `*` の先を決め直す。変わった物があれば真。
    fn settle_globs(&mut self) -> bool {
        let mut changes = Vec::new();
        for (module, globs) in self.globs.iter().enumerate() {
            for (at, glob) in globs.iter().enumerate() {
                let source = self.follow(module, glob.item, MIDDLE, &mut Trail::new());
                if source != glob.source {
                    changes.push((module, at, source));
                }
            }
        }
        let changed = !changes.is_empty();
        for (module, at, source) in changes {
            self.globs[module][at].source = source;
        }
        if changed {
            self.memo.get_mut().clear();
        }
        changed
    }

    /// `from` に書いた道をたどる。
    pub fn walk(
        &self,
        from: ModuleId,
        path: &[&'t str],
        absolute: bool,
        wants: &[Want],
        trail: &mut Trail<'t>,
    ) -> Result<Place<'t>, Miss> {
        let miss = |module, at| Miss {
            module,
            at,
            view: self.view(from, module),
        };
        let Some((&first, rest)) = path.split_first() else {
            return Err(miss(from, 0));
        };
        let alone = rest.is_empty().then_some(wants);
        let mut place = self
            .first(from, first, absolute, alone, trail)
            .ok_or(miss(from, 0))?;
        for (at, name) in (1..).zip(rest) {
            place = match place {
                Place::Module(id) if *name == "super" => {
                    Place::Module(self.tree.modules[id].parent.ok_or(miss(id, at))?)
                }
                Place::Module(id) => {
                    let wants = if at == rest.len() { wants } else { MIDDLE };
                    let view = self.view(from, id);
                    wants
                        .iter()
                        .find_map(|&want| self.lookup((id, name, want, view), trail))
                        .ok_or(miss(id, at))?
                }
                Place::Declared(id, decl) => Place::Within(id, &decl.name),
                Place::MacroMade(id, name) => Place::Within(id, name),
                Place::Within(..) => place,
                Place::External(mut path) => {
                    path.push(name);
                    Place::External(path)
                }
            };
        }
        if wants.iter().any(|want| want.accepts(&place)) {
            Ok(place)
        } else {
            Err(miss(from, 0))
        }
    }

    /// 道の先頭の名前を引く。`alone` は、道の名前が 1 つだけのときに当てる物。
    fn first(
        &self,
        from: ModuleId,
        name: &'t str,
        absolute: bool,
        alone: Option<&[Want]>,
        trail: &mut Trail<'t>,
    ) -> Option<Place<'t>> {
        let named_crate = || self.crate_named(from, name).map(Place::Module);
        if absolute {
            return named_crate().or_else(|| Some(Place::External(vec![name])));
        }
        match name {
            "crate" => return Some(Place::Module(self.roots[from])),
            "self" => return Some(Place::Module(from)),
            "super" => return self.tree.modules[from].parent.map(Place::Module),
            _ => {}
        }
        let cuts = trail.cuts;
        let head = self
            .lookup((from, name, Want::Path, View::All), trail)
            .or_else(|| Some(self.made_and_used(from, name, trail)?.0))
            .or_else(named_crate);
        // 輪でやめた名前は、外のクレートの名前とは限らない。
        let outside = |trail: &Trail<'t>| (trail.cuts == cuts).then(|| Place::External(vec![name]));
        let Some(wants) = alone else {
            return head.or_else(|| outside(trail));
        };
        if let Some(head) = &head
            && wants.iter().any(|want| want.accepts(head))
        {
            return Some(head.clone());
        }
        if head.is_some() && !wants.contains(&Want::Item) {
            return None;
        }
        // 関数やマクロに着く名前は、求める物でなくても、外のクレートの名前ではない。
        let item = self
            .lookup((from, name, Want::Item, View::All), trail)
            .or_else(|| self.macro_in_scope(from, name));
        if item.is_some() {
            return item.filter(|item| wants.iter().any(|want| want.accepts(item)));
        }
        if head.is_none() { outside(trail) } else { None }
    }

    /// 先頭の名前の出どころ。`alone` は、道の名前が 1 つだけのとき真。
    pub fn head(
        &self,
        from: ModuleId,
        name: &'t str,
        absolute: bool,
        alone: bool,
        trail: &mut Trail<'t>,
    ) -> Head<'t> {
        let root = self.crate_named(from, name);
        let cuts = trail.cuts;
        let named = |trail: &mut _| {
            self.origin((from, name, Want::Path, View::All), trail)
                .or_else(|| self.made_and_used(from, name, trail))
        };
        if !absolute && let Some((place, item)) = named(trail) {
            // `use super::*;` などの `*` で入ったクレートの名前は、直接書いた名前と同じ物。
            return match (item, root) {
                (Some(item), Some(root)) if item.glob && place == Place::Module(root) => {
                    Head::Crate(root)
                }
                (Some(item), _) => Head::Use(item),
                (None, _) => Head::Here,
            };
        }
        if let Some(root) = root {
            return Head::Crate(root);
        }
        if alone && !absolute {
            if let Some((_, item)) = self.origin((from, name, Want::Item, View::All), trail) {
                return item.map_or(Head::Here, Head::Use);
            }
            if self.macro_in_scope(from, name).is_some() {
                return Head::Here;
            }
        }
        // 輪でやめた名前は、今のモジュールの `use` が付けた物。
        if trail.cuts != cuts {
            return Head::Here;
        }
        Head::Outside
    }

    /// `use` で名付けた、マクロで作る型。
    ///
    /// マクロの中には依存のクレートの名前も出るので、`module` の中のマクロは見ない。
    fn made_and_used(
        &self,
        module: ModuleId,
        name: &'t str,
        trail: &mut Trail<'t>,
    ) -> Option<Found<'t>> {
        let found = self.origin((module, name, Want::MacroMade, View::All), trail)?;
        found.1.is_some_and(|item| !item.glob).then_some(found)
    }

    /// モジュールの中の名前を、宣言・子のモジュール・`use`・`*`・マクロの中の名前の順に探す。
    fn lookup(&self, key: Key<'t>, trail: &mut Trail<'t>) -> Option<Place<'t>> {
        Some(self.origin(key, trail)?.0)
    }

    /// モジュールの中の名前と、それを入れた `use`。
    fn origin(&self, key: Key<'t>, trail: &mut Trail<'t>) -> Option<Found<'t>> {
        let ask = (key, trail.skip(key.1));
        let (found, stopped) = if trail.asking.is_empty() {
            self.settle(ask, trail)
        } else {
            self.answer(ask, trail)
        };
        trail.cuts += usize::from(stopped);
        found
    }

    /// いちばん外の問いの答えを決める。輪の中の答えは、変わらなくなるまで出し直す。
    fn settle(&self, ask: Ask<'t>, trail: &mut Trail<'t>) -> Answer<'t> {
        let mut answer = (None, false);
        for _ in 0..MAX_ROUNDS {
            let cuts = trail.cuts;
            answer = self.answer(ask, trail);
            let settled = trail.cuts == cuts || trail.round == trail.guess;
            trail.guess = std::mem::take(&mut trail.round);
            if settled {
                break;
            }
        }
        self.memo.borrow_mut().extend(trail.guess.drain());
        answer
    }

    fn answer(&self, ask: Ask<'t>, trail: &mut Trail<'t>) -> Answer<'t> {
        if let Some(answer) = self.memo.borrow().get(&ask) {
            return answer.clone();
        }
        if let Some(answer) = trail.round.get(&ask) {
            return answer.clone();
        }
        if trail.asking.len() >= MAX_DEPTH || trail.asking.contains(&ask) {
            let guess = trail.guess.get(&ask);
            return (guess.and_then(|(found, _)| found.clone()), true);
        }
        let cuts = trail.cuts;
        trail.asking.push(ask);
        let found = self.search(ask, &mut BTreeSet::new(), trail);
        trail.asking.pop();
        let stopped = found.is_none() && trail.cuts != cuts;
        let answer = (found, stopped);
        trail.round.insert(ask, answer.clone());
        answer
    }

    fn search(
        &self,
        ask: Ask<'t>,
        seen: &mut BTreeSet<(ModuleId, View)>,
        trail: &mut Trail<'t>,
    ) -> Option<Found<'t>> {
        let ((module, name, want, view), _) = ask;
        if !seen.insert((module, view)) {
            return None;
        }
        if let Some(found) = self.direct(ask, trail) {
            return Some(found);
        }
        for glob in &self.globs[module] {
            if let Some(place) = self.through(ask, glob, seen, trail) {
                return Some((place, Some(glob.item)));
            }
        }
        let made = self.content(module).macro_names.get(name);
        made.filter(|_| want == Want::MacroMade)
            .map(|name| (Place::MacroMade(module, name), None))
    }

    /// `glob` の先のモジュールを同じ順に探す。
    fn through(
        &self,
        ((module, name, want, view), skip): Ask<'t>,
        glob: &Glob<'t>,
        seen: &mut BTreeSet<(ModuleId, View)>,
        trail: &mut Trail<'t>,
    ) -> Option<Place<'t>> {
        let Some(Place::Module(source)) = glob.source else {
            return None;
        };
        if !view.allows(glob.item.vis) || skip == Some((module, glob.item)) {
            return None;
        }
        let view = self.view_through(module, view, source);
        let found = self.search(((source, name, want, view), skip), seen, trail)?;
        Some(found.0)
    }

    /// 宣言・子のモジュール・名前を付けた `use` の順に探す。
    fn direct(
        &self,
        ((module, name, want, view), skip): Ask<'t>,
        trail: &mut Trail<'t>,
    ) -> Option<Found<'t>> {
        let named = self.named(module, name);
        let decls = named.map_or(&[][..], |named| &named.decls);
        for decl in decls.iter().filter(|decl| view.allows(decl.vis)) {
            let place = Place::Declared(module, decl);
            if want.accepts(&place) {
                return Some((place, None));
            }
        }
        if want.accepts(&Place::Module(module)) {
            let modules = &self.tree.modules;
            let child = modules[module].children.iter().find(|&&child| {
                let child = &modules[child];
                view.allows(child.vis) && child.path.last().is_some_and(|last| last == name)
            });
            if let Some(&child) = child {
                return Some((Place::Module(child), None));
            }
        }
        let uses = named.map_or(&[][..], |named| &named.uses);
        uses.iter()
            .filter(|&&item| view.allows(item.vis) && skip != Some((module, item)))
            .find_map(|item| {
                let place = self.follow(module, item, &[want], trail)?;
                Some((place, Some(*item)))
            })
    }

    /// `use` の道をたどる。
    fn follow(
        &self,
        module: ModuleId,
        item: &'t UseItem,
        wants: &[Want],
        trail: &mut Trail<'t>,
    ) -> Option<Place<'t>> {
        trail.uses.push(((module, item), name_of(item)));
        let walked = self.walk(module, &path(item), item.absolute, wants, trail);
        trail.uses.pop();
        walked.ok()
    }

    /// 自分のパッケージの依存か、自分のクレートの根。
    fn crate_named(&self, from: ModuleId, name: &str) -> Option<ModuleId> {
        let workspace = self.tree.workspace;
        let root = self.roots[from];
        let own = self.tree.modules[from].package;
        let externs = &self.content(root).externs;
        let renamed = externs
            .iter()
            .find(|declared| declared.alias.as_deref() == Some(name));
        let name = renamed.map_or(name, |declared| &declared.name);
        if renamed.is_some() && name == "self" {
            return Some(root);
        }
        let package = &workspace.packages[own];
        if let Some(dep) = package.deps.iter().find(|dep| dep.code_name == name) {
            let found = workspace.packages.iter().position(|p| p.name == dep.to);
            return found.and_then(|package| self.libs[package]);
        }
        let own_name = package.lib_name.as_deref() == Some(name);
        self.libs[own].filter(|&lib| own_name && lib != root)
    }

    /// 書いた場所を囲むモジュールの `macro_rules!`。外へ出すマクロの宣言は根に在る。
    fn macro_in_scope(&self, from: ModuleId, name: &str) -> Option<Place<'t>> {
        let parent = |&id: &ModuleId| self.tree.modules[id].parent;
        std::iter::successors(Some(from), parent).find_map(|id| {
            let mut decls = self.named(id, name)?.decls.iter();
            let found = decls.find(|decl| decl.kind == DeclKind::Macro)?;
            Some(Place::Declared(id, found))
        })
    }

    /// たどれなかった訳を決める。`path` は [`Self::walk`] に渡した道。
    pub fn explain(&self, miss: &Miss, path: &[&'t str], trail: &mut Trail<'t>) -> Lost<'t> {
        let rest = path.get(miss.at..).unwrap_or_default();
        let Some(name) = rest.first() else {
            return Lost::NotFound(miss.module, Vec::new());
        };
        let named = self.named(miss.module, name);
        for item in named.map_or(&[][..], |named| &named.uses) {
            if !miss.view.allows(item.vis) || !trail.follow(miss.module, item) {
                continue;
            }
            let mut path = self::path(item);
            path.extend(&rest[1..]);
            let walked = self.walk(miss.module, &path, item.absolute, LAST, trail);
            let lost = walked.err().map(|miss| self.explain(&miss, &path, trail));
            trail.uses.pop();
            if let Some(lost) = lost {
                return lost;
            }
        }
        if self.leads_out(miss.module, miss.view, &mut BTreeSet::new()) {
            Lost::Undecided
        } else {
            Lost::NotFound(miss.module, rest.to_vec())
        }
    }

    /// `*` が、自分のクレートの中の中継を通って、別のパッケージへ出ているか。
    fn leads_out(
        &self,
        module: ModuleId,
        view: View,
        seen: &mut BTreeSet<(ModuleId, View)>,
    ) -> bool {
        if !seen.insert((module, view)) {
            return false;
        }
        let package = |id: ModuleId| self.tree.modules[id].package;
        let mut visible = self.globs[module]
            .iter()
            .filter(|glob| view.allows(glob.item.vis));
        visible.any(|glob| match glob.source {
            Some(Place::Module(source)) if package(source) == package(module) => {
                self.leads_out(source, self.view_through(module, view, source), seen)
            }
            Some(Place::Declared(id, _) | Place::MacroMade(id, _) | Place::Within(id, _)) => {
                package(id) != package(module)
            }
            _ => true,
        })
    }

    /// `module` の `pub` の名前が指す物を全部集める。マクロで作る型の宣言は入らない。
    pub fn public_places(&self, module: ModuleId) -> Vec<Place<'t>> {
        let mut names = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut waiting = vec![module];
        while let Some(module) = waiting.pop() {
            if !seen.insert(module) {
                continue;
            }
            for (&name, named) in &self.named[self.tree.modules[module].body] {
                if named.decls.iter().any(|decl| decl.vis == Vis::Public)
                    || named.uses.iter().any(|item| item.vis == Vis::Public)
                {
                    names.insert(name);
                }
            }
            for &child in &self.tree.modules[module].children {
                let child = &self.tree.modules[child];
                let name = child.path.last().filter(|_| child.vis == Vis::Public);
                names.extend(name.map(String::as_str));
            }
            for glob in &self.globs[module] {
                if let (Vis::Public, Some(Place::Module(source))) = (glob.item.vis, &glob.source) {
                    waiting.push(*source);
                }
            }
        }
        let find = |name, want| self.lookup((module, name, want, View::Public), &mut Trail::new());
        let mut places = Vec::new();
        for name in names {
            let before = places.len();
            places.extend(find(name, Want::Item));
            places.extend(find(name, Want::Module));
            if places.len() == before {
                places.extend(find(name, Want::MacroMade));
            }
        }
        places
    }

    fn content(&self, module: ModuleId) -> &'t ModBody {
        &self.tree.bodies[self.tree.modules[module].body].content
    }

    fn named(&self, module: ModuleId, name: &str) -> Option<&Named<'t>> {
        self.named[self.tree.modules[module].body].get(name)
    }

    /// `from` から `module` の中を見るときの範囲。
    fn view(&self, from: ModuleId, module: ModuleId) -> View {
        if self.roots[from] != self.roots[module] {
            return View::Public;
        }
        let parent = |&id: &ModuleId| self.tree.modules[id].parent;
        if std::iter::successors(Some(from), parent).any(|id| id == module) {
            View::All
        } else {
            View::Crate
        }
    }

    /// `view` で見ている `module` の `*` を通して、`source` の中を見るときの範囲。
    fn view_through(&self, module: ModuleId, view: View, source: ModuleId) -> View {
        // `*` は、公開の範囲の狭い物を広げない。クレートの中では、`*` を書いた所から見える
        // 物の全部を通す（`pub(super) use super::*;` で兄弟へ配る形のため）。
        match view {
            View::Public => View::Public,
            _ => self.view(module, source),
        }
    }
}

impl Want {
    fn accepts(self, place: &Place<'_>) -> bool {
        match self {
            Self::Path => match place {
                Place::Declared(_, decl) => decl.kind == DeclKind::Type,
                Place::Module(_) | Place::External(_) => true,
                Place::MacroMade(..) | Place::Within(..) => false,
            },
            Self::Item => matches!(
                place,
                Place::Declared(..) | Place::Within(..) | Place::External(_)
            ),
            Self::Module => matches!(place, Place::Module(_)),
            Self::MacroMade => matches!(place, Place::MacroMade(..)),
        }
    }
}

/// `use` の道の名前の並び。
pub(crate) fn path(item: &UseItem) -> Vec<&str> {
    item.segments.iter().map(String::as_str).collect()
}

/// `use` が付ける名前。`*` には無い。
fn name_of(item: &UseItem) -> Option<&str> {
    let name = item.alias.as_ref().or(item.segments.last());
    name.filter(|_| !item.glob).map(String::as_str)
}

fn by_name(content: &ModBody) -> HashMap<&str, Named<'_>> {
    let mut names: HashMap<&str, Named<'_>> = HashMap::new();
    for decl in &content.decls {
        names.entry(&decl.name).or_default().decls.push(decl);
    }
    for item in &content.uses {
        if let Some(name) = name_of(item).filter(|name| !item.in_block && *name != "_") {
            names.entry(name).or_default().uses.push(item);
        }
    }
    for named in names.values_mut() {
        named.decls.sort_by_key(|decl| decl.test);
        named.uses.sort_by_key(|item| item.test);
    }
    names
}
