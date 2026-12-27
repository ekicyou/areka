//! 合成シェルが借りる相手を現れた順に読み、使うサーフェスをたどって、1 つのシェルへ写す。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use areka_emo_compose::fold::{MAX_COPIED_LINES, body_lines, expand_targets};
use areka_emo_compose::{ElementKind, EmoWorld, element_kind};
use areka_parsers::package::{BindGroupDefaults, ScopeBinds};
use areka_parsers::shell::{
    AliasOwner, AliasTarget, Animation, AppendTarget, Collision, CollisionShape, DefRef, Element,
    ElementPath, LenderId, LenderName, LentText, PatternWord, PointHost, Shell, Surface,
    pattern_word,
};

use crate::load_records::LoadRecords;
use crate::shell_locator::{LocateMiss, LocatedShell, ShellHome, ShellLocator, ShellSource};
use crate::shell_target::base_image_surface;
use number::{Numbered, Taken, assign};
use read::{ReadShell, Unreadable, read_shell};

#[path = "shell_weave_number.rs"]
pub(crate) mod number;
#[path = "shell_weave_read.rs"]
pub(crate) mod read;

/// シェルのフォルダの字と側の組。
type Side = (String, u32);

/// 借りる相手の全部と、使うサーフェス。
pub(crate) struct Traced {
    /// 合成シェル自身のフォルダの字。
    pub own: String,
    /// 借り口 1 番から順の並び。直に借りた相手が書いた順に並び、相手の相手が見つけた順に続く。無い相手も並ぶ。
    pub lenders: Vec<TracedLender>,
    /// 読んだ相手のフォルダ（1 つに 1 件・現れた順）。
    pub shells: Vec<ReadShell>,
    /// （借りる側, 書かれた名前, 側）→ `lenders` の添字。`None` は借りる側自身を指すので断った名前。
    /// 合成シェル自身が借りる側なら、側は 0。
    pub links: BTreeMap<(Side, LenderName, u32), Option<usize>>,
    /// 同じ鍵のまま戻る、`*` だけの鍵のまとめ書きの輪（`lenders` の添字の並び・最後から先頭へ戻る）。
    /// 戻る参照は鍵を引く側が断るので、`links` には残る。
    pub loops: Vec<Vec<usize>>,
}

/// 借り口 1 つ。
pub(crate) struct TracedLender {
    pub borrower: Side,
    /// 最初に書かれた綴り。
    pub name: LenderName,
    pub side: u32,
    /// 合成シェルが直に借りたか。
    pub direct: bool,
    pub found: Result<Borrowed, LenderMiss>,
}

/// 読めた相手から借りる分。
pub(crate) struct Borrowed {
    pub located: LocatedShell,
    /// `Traced.shells` の添字。
    pub shell: usize,
    /// 使うサーフェスの相手での番号。
    pub used: BTreeSet<u32>,
    /// 行き先に書かれたが、相手に無い番号。
    pub missing: BTreeSet<u32>,
}

/// 使えなかった相手。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LenderMiss {
    NotFound(LocateMiss),
    Unreadable(Unreadable),
}

/// 合成シェルの借りる書き方 `lent` から始めて、相手を読み、使うサーフェスをたどる。
pub(crate) fn trace(source: &ShellSource<'_>, lent: &LentText, records: LoadRecords) -> Traced {
    let (own, home) = source.locator.own_home(source.ghost_dir, source.dir);
    let mut tracer = Tracer {
        locator: source.locator,
        records,
        read: BTreeMap::new(),
        numbers: BTreeMap::new(),
        opened: BTreeSet::new(),
        waiting: VecDeque::new(),
        traced: Traced {
            own: own.clone(),
            lenders: Vec::new(),
            shells: Vec::new(),
            links: BTreeMap::new(),
            loops: Vec::new(),
        },
    };
    let borrower = (own, 0);
    for wish in wishes(lent, |_| true, |_| true) {
        tracer.borrow(&borrower, &home, wish, true);
    }
    while let Some((borrower, home, shell)) = tracer.waiting.pop_front() {
        let ReadShell { shell, lent, .. } = &tracer.traced.shells[shell];
        let seen =
            |owner| owner == AliasOwner::Shared || owner == AliasOwner::Character(borrower.1);
        for wish in wishes(lent, |alias| seen(shell.aliases[alias].owner), seen) {
            tracer.borrow(&borrower, &home, wish, false);
        }
    }
    let mut traced = tracer.traced;
    traced.loops = bulk_loops(&traced);
    traced
}

/// 行き先 1 つ。`id` が `None` なら、まとめ書き。
struct Wish {
    name: LenderName,
    side: u32,
    id: Option<u32>,
}

/// 借りる行の行き先を、書いた順に並べる。
fn wishes(
    lent: &LentText,
    alias_seen: impl Fn(usize) -> bool,
    bulk_seen: impl Fn(AliasOwner) -> bool,
) -> Vec<Wish> {
    let bulks = lent.bulks.iter().filter(|b| bulk_seen(b.owner)).map(|b| {
        let wish = Wish {
            name: b.lender.clone(),
            side: b.side,
            id: None,
        };
        (b.alias, wish)
    });
    let aliases = lent.aliases.iter().filter(|a| alias_seen(a.alias));
    let aliases = aliases.flat_map(|a| {
        a.targets.iter().filter_map(|target| match target {
            AliasTarget::Own(_) => None,
            AliasTarget::Lent(lent) => Some((
                a.alias,
                Wish {
                    name: lent.lender.clone(),
                    side: lent.side,
                    id: Some(lent.id),
                },
            )),
        })
    });
    // 同じ添字なら、まとめ書きの方が先に書かれている。
    let mut rows: Vec<_> = bulks.chain(aliases).collect();
    rows.sort_by_key(|&(at, _)| at);
    rows.into_iter().map(|(_, wish)| wish).collect()
}

/// 借り口が同じかを比べる相手。見つからない相手は書かれた名前（小文字）で比べる。
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Whose {
    Folder(String),
    Missing(Option<String>, String),
}

struct Tracer<'a> {
    locator: &'a dyn ShellLocator,
    records: LoadRecords,
    /// フォルダの字 → 読んだ結果（`Traced.shells` の添字）。
    read: BTreeMap<String, Result<usize, Unreadable>>,
    numbers: BTreeMap<(Side, Whose, u32), usize>,
    opened: BTreeSet<Side>,
    /// まとめ書きで借りたので、その側の別名もたどる相手（フォルダの字と側・入れ物・`Traced.shells` の添字）。
    waiting: VecDeque<(Side, ShellHome, usize)>,
    traced: Traced,
}

impl Tracer<'_> {
    fn borrow(&mut self, borrower: &Side, home: &ShellHome, wish: Wish, direct: bool) {
        let link = (borrower.clone(), wish.name, wish.side);
        let number = match self.traced.links.get(&link) {
            Some(&number) => number,
            None => {
                let number = self.find(&link, home, direct);
                self.traced.links.insert(link, number);
                number
            }
        };
        let Some(lender) = number.map(|n| &mut self.traced.lenders[n]) else {
            return;
        };
        let Ok(borrowed) = &mut lender.found else {
            return;
        };
        let uses = &self.traced.shells[borrowed.shell].uses;
        let Some(id) = wish.id else {
            borrowed.used.extend(uses.keys());
            let side = (borrowed.located.key.clone(), wish.side);
            if self.opened.insert(side.clone()) {
                let home = borrowed.located.home.clone();
                self.waiting.push_back((side, home, borrowed.shell));
            }
            return;
        };
        if !uses.contains_key(&id) {
            borrowed.missing.insert(id);
            return;
        }
        let mut next = vec![id];
        while let Some(id) = next.pop() {
            if let Some(uses) = uses.get(&id)
                && borrowed.used.insert(id)
            {
                next.extend(uses);
            }
        }
    }

    /// 名前の指す借り口の添字。無ければ相手を探して読み、並びに足す。借りる側自身を指すなら `None`。
    fn find(
        &mut self,
        (borrower, name, side): &(Side, LenderName, u32),
        home: &ShellHome,
        direct: bool,
    ) -> Option<usize> {
        let located = self.locator.locate(home, name);
        let whose = match &located {
            Ok(located) if located.key == borrower.0 => return None,
            Ok(located) => Whose::Folder(located.key.clone()),
            Err(_) => Whose::Missing(
                name.ghost().map(str::to_lowercase),
                name.shell().to_lowercase(),
            ),
        };
        let next = self.traced.lenders.len();
        let number = *self
            .numbers
            .entry((borrower.clone(), whose, *side))
            .or_insert(next);
        if number == next {
            let found = located
                .map_err(LenderMiss::NotFound)
                .and_then(|located| self.read_once(located).map_err(LenderMiss::Unreadable));
            self.traced.lenders.push(TracedLender {
                borrower: borrower.clone(),
                name: name.clone(),
                side: *side,
                direct,
                found,
            });
        }
        Some(number)
    }

    fn read_once(&mut self, located: LocatedShell) -> Result<Borrowed, Unreadable> {
        let shells = &mut self.traced.shells;
        let read = self.read.entry(located.key.clone()).or_insert_with(|| {
            shells.push(read_shell(&located.dir, self.records)?);
            Ok(shells.len() - 1)
        });
        Ok(Borrowed {
            shell: read.clone()?,
            located,
            used: BTreeSet::new(),
            missing: BTreeSet::new(),
        })
    }
}

/// 鍵の字を 1 つも減らさずに同じ借り口へ戻る、まとめ書きの輪。
fn bulk_loops(traced: &Traced) -> Vec<Vec<usize>> {
    let edges: Vec<Vec<usize>> = (0..traced.lenders.len())
        .map(|at| traced.passed_on(at).into_iter().collect())
        .collect();

    let mut loops = Vec::new();
    let mut done = vec![false; edges.len()];
    let mut depth: Vec<Option<usize>> = vec![None; edges.len()];
    for start in 0..edges.len() {
        // 側を 1 つずつ替える長い連なりが書けるので、再帰でなく積んで歩く。
        let mut path = Vec::new();
        let mut enter = (!done[start]).then_some(start);
        loop {
            if let Some(node) = enter.take() {
                depth[node] = Some(path.len());
                path.push((node, edges[node].iter()));
            }
            let Some((node, rest)) = path.last_mut() else {
                break;
            };
            let node = *node;
            match rest.next() {
                Some(&to) => {
                    if let Some(from) = depth[to] {
                        loops.push(path[from..].iter().map(|&(node, _)| node).collect());
                    } else if !done[to] {
                        enter = Some(to);
                    }
                }
                None => {
                    done[node] = true;
                    depth[node] = None;
                    path.pop();
                }
            }
        }
    }
    loops
}

impl Traced {
    /// 書かれた名前の指す借り口の添字。
    fn link(&self, borrower: &Side, name: &LenderName, side: u32) -> Option<usize> {
        let link = (borrower.clone(), name.clone(), side);
        self.links.get(&link).copied().flatten()
    }

    /// 借り口 `at` の側が、`*` だけの鍵のまとめ書きで鍵をそのまま渡す先。
    fn passed_on(&self, at: usize) -> BTreeSet<usize> {
        let lender = &self.lenders[at];
        let Ok(borrowed) = &lender.found else {
            return BTreeSet::new();
        };
        let borrower = (borrowed.located.key.clone(), lender.side);
        let bulks = self.shells[borrowed.shell].lent.bulks.iter();
        bulks
            .filter(|b| b.prefix.is_empty() && b.owner == AliasOwner::Character(lender.side))
            .filter_map(|b| self.link(&borrower, &b.lender, b.side))
            .collect()
    }
}

/// 合成シェル自身の定義。
pub(crate) struct OwnShell<'a> {
    pub shell: Shell,
    /// 別名の添字は `shell.aliases` に合わせてある。
    pub lent: &'a LentText,
    pub images: &'a BTreeMap<u32, String>,
    pub binds: &'a BindGroupDefaults,
}

/// 借りたサーフェスを写したシェル。
pub(crate) struct Copied {
    /// 自前の定義の前に、相手のブレスを番号ごとに置いたもの。自前の別名の候補は埋めてある。
    pub shell: Shell,
    /// 自前のサーフェスの番号（絵だけのものも含む）。
    pub own: BTreeSet<u32>,
    /// `numbers` は写したサーフェスだけを持つ。
    pub numbered: Numbered,
    /// 写す行の上限に収まらず断ったサーフェス。
    pub over_lines: Vec<(LenderId, u32)>,
}

/// たどったサーフェスに番号を割り当て、1 つのシェルへ写す。
pub(crate) fn copy_borrowed(own: OwnShell<'_>, traced: &Traced) -> Copied {
    copy_within(own, traced, MAX_COPIED_LINES)
}

fn copy_within(own: OwnShell<'_>, traced: &Traced, limit: usize) -> Copied {
    let OwnShell {
        mut shell,
        lent,
        images,
        binds,
    } = own;
    let own: BTreeSet<u32> = EmoWorld::build_with_images_quiet(&shell, images)
        .surface_ids()
        .collect();
    let lenders: Vec<Taken> = traced
        .lenders
        .iter()
        .map(|lender| {
            let Ok(borrowed) = &lender.found else {
                return Taken::default();
            };
            let binds = traced.shells[borrowed.shell].binds.get(&lender.side);
            Taken {
                surfaces: borrowed.used.clone(),
                dresses: binds.into_iter().flat_map(dress_numbers).collect(),
            }
        })
        .collect();
    let mut numbered = assign(
        &lenders,
        &forbidden_numbers(&own, &shell, lent, traced),
        &own_dresses(&shell, binds),
    );

    let braces: Vec<_> = traced
        .shells
        .iter()
        .map(|read| braces_by_surface(&read.shell))
        .collect();
    let sources = |lender: LenderId, id: u32| {
        let borrowed = traced.lenders[lender.0 as usize - 1].found.as_ref().ok()?;
        let defs = braces[borrowed.shell]
            .get(&id)
            .map_or(&[][..], Vec::as_slice);
        Some((&traced.shells[borrowed.shell], defs))
    };
    let mut left = limit - own_lines(&shell, limit);
    let mut over_lines = Vec::new();
    numbered.numbers.retain(|&(lender, id), _| {
        let lines = sources(lender, id).map_or(0, |(read, defs)| {
            let head = head_brace(read, id, defs).map_or(0, |head| head.elements.len());
            defs.iter()
                .fold(head, |n, &def| n.saturating_add(lines_of(&read.shell, def)))
        });
        let fits = lines <= left;
        if fits {
            left -= lines;
        } else {
            over_lines.push((lender, id));
        }
        fits
    });

    // 割り当てる番号は `i32::MAX` までなので、上から探せば重ならない。
    let mut unowned = (0..=u32::MAX).rev().filter(|id| !own.contains(id));
    let nowhere = unowned.next().unwrap_or(u32::MAX);
    let mut definitions = Vec::new();
    for (&(lender, id), &number) in &numbered.numbers {
        let Some((read, defs)) = sources(lender, id) else {
            continue;
        };
        let renumber = Renumber {
            lender,
            numbers: &numbered.numbers,
            nowhere,
        };
        copy_surface(
            &mut shell,
            &mut definitions,
            (read, id, defs),
            number,
            &renumber,
        );
    }
    shell.definitions.splice(0..0, definitions);
    fill_aliases(&mut shell, lent, &own, traced, &numbered.numbers);
    Copied {
        shell,
        own,
        numbered,
        over_lines,
    }
}

/// 相手のサーフェス 1 つを定義するブレスを `shell` へ写し、その並びを `definitions` の末尾へ足す。
fn copy_surface(
    shell: &mut Shell,
    definitions: &mut Vec<DefRef>,
    (read, id, defs): (&ReadShell, u32, &[DefRef]),
    number: u32,
    renumber: &Renumber<'_>,
) {
    let mut add = |mut brace: Surface| {
        brace.targets = vec![AppendTarget::Single(number)];
        renumber.lines(
            &mut brace.elements,
            &mut brace.collisions,
            &mut brace.animations,
        );
        shell.surfaces.push(brace);
        DefRef::Surface(shell.surfaces.len() - 1)
    };
    definitions.extend(head_brace(read, id, defs).map(&mut add));
    for &def in defs {
        definitions.push(match def {
            DefRef::Surface(at) => add(read.shell.surfaces[at].clone()),
            DefRef::Append(at) => {
                let mut brace = read.shell.appends[at].clone();
                brace.targets = vec![AppendTarget::Single(number)];
                renumber.lines(
                    &mut brace.elements,
                    &mut brace.collisions,
                    &mut brace.animations,
                );
                shell.appends.push(brace);
                DefRef::Append(shell.appends.len() - 1)
            }
            // 点は、すぐ前に写した持ち主のブレスに付ける。
            DefRef::OsuwariPoint { point, .. } => match definitions.last() {
                Some(&DefRef::Surface(at)) => DefRef::OsuwariPoint {
                    host: PointHost::Surface(at),
                    point,
                },
                Some(&DefRef::Append(at)) => DefRef::OsuwariPoint {
                    host: PointHost::Append(at),
                    point,
                },
                _ => continue,
            },
            _ => continue,
        });
    }
}

/// 借りたサーフェスに使えない番号: 自前の番号と、自前の表か `*` だけの鍵のまとめ書きで呼べる数字の鍵。
fn forbidden_numbers(
    own: &BTreeSet<u32>,
    shell: &Shell,
    lent: &LentText,
    traced: &Traced,
) -> BTreeSet<u32> {
    fn numeric_keys(shell: &Shell, seen: impl Fn(AliasOwner) -> bool) -> impl Iterator<Item = u32> {
        let rows = shell.aliases.iter().filter(move |row| seen(row.owner));
        rows.filter_map(|row| row.key.as_str().parse().ok())
    }
    let mut forbidden = own.clone();
    forbidden.extend(numeric_keys(shell, |_| true));
    let borrower = (traced.own.clone(), 0);
    let bare = lent.bulks.iter().filter(|b| b.prefix.is_empty());
    let mut next: Vec<usize> = bare
        .filter_map(|b| traced.link(&borrower, &b.lender, b.side))
        .collect();
    let mut visited = BTreeSet::new();
    while let Some(at) = next.pop() {
        let lender = &traced.lenders[at];
        let Ok(borrowed) = &lender.found else {
            continue;
        };
        if !visited.insert(at) {
            continue;
        }
        let read = &traced.shells[borrowed.shell];
        forbidden.extend(read.uses.keys());
        forbidden.extend(numeric_keys(&read.shell, |owner| match owner {
            AliasOwner::Character(side) => side == lender.side,
            _ => true,
        }));
        next.extend(traced.passed_on(at));
    }
    forbidden
}

fn dress_numbers(binds: &ScopeBinds) -> impl Iterator<Item = u32> {
    let named = binds.names.iter().map(|name| name.id);
    let on = binds.default_on.iter().copied();
    on.chain(named).chain(binds.hover.keys().copied())
}

/// 自前の着せ替えとアニメーションの番号。
fn own_dresses(shell: &Shell, binds: &BindGroupDefaults) -> BTreeSet<u32> {
    let surfaces = shell.surfaces.iter().flat_map(|s| &s.animations);
    let appends = shell.appends.iter().flat_map(|a| &a.animations);
    let animations = surfaces.chain(appends).map(|a| a.id);
    animations
        .chain(binds.values().flat_map(dress_numbers))
        .collect()
}

/// サーフェスの番号ごとの、効くブレスとお座り位置（書いた順）。
fn braces_by_surface(shell: &Shell) -> BTreeMap<u32, Vec<DefRef>> {
    let mut braces: BTreeMap<u32, Vec<DefRef>> = BTreeMap::new();
    for &def in &shell.definitions {
        for id in expand_targets(targets_of(shell, def)) {
            braces.entry(id).or_default().push(def);
        }
    }
    braces
}

fn targets_of(shell: &Shell, def: DefRef) -> &[AppendTarget] {
    match def {
        DefRef::Surface(at)
        | DefRef::OsuwariPoint {
            host: PointHost::Surface(at),
            ..
        } => &shell.surfaces[at].targets,
        DefRef::Append(at)
        | DefRef::OsuwariPoint {
            host: PointHost::Append(at),
            ..
        } => &shell.appends[at].targets,
        _ => &[],
    }
}

/// ブレス 1 つが、番号 1 つにつき写す行の数。
fn lines_of(shell: &Shell, def: DefRef) -> usize {
    match def {
        DefRef::Surface(at) => {
            let s = &shell.surfaces[at];
            body_lines(&s.elements, &s.collisions, &s.animations)
        }
        DefRef::Append(at) => {
            let a = &shell.appends[at];
            body_lines(&a.elements, &a.collisions, &a.animations)
        }
        _ => 0,
    }
}

/// 自前の定義が写す行の数。`limit` を超えるブレスは畳み込みが捨てるので数えない。
fn own_lines(shell: &Shell, limit: usize) -> usize {
    shell.definitions.iter().fold(0, |used, &def| {
        let ids = expand_targets(targets_of(shell, def)).len();
        let lines = ids.saturating_mul(lines_of(shell, def));
        if lines <= limit - used {
            used + lines
        } else {
            used
        }
    })
}

/// 絵の在るサーフェスの、相手のブレスの前に置くブレス。`element0` が在れば絵は入れない。
///
/// 絵の在る番号への `surface.append` は、番号のブレスより前に書いても効く。絵の一覧は写した先に
/// 無いので、代わりのブレスが要る。
fn head_brace(read: &ReadShell, id: u32, defs: &[DefRef]) -> Option<Surface> {
    let mut head = base_image_surface(id, read.images.get(&id)?);
    let drawn = |&def: &DefRef| match def {
        DefRef::Surface(at) => read.shell.surfaces[at]
            .elements
            .iter()
            .any(|e| e.layer == 0),
        DefRef::Append(at) => read.shell.appends[at].elements.iter().any(|e| e.layer == 0),
        _ => false,
    };
    if defs.iter().any(drawn) {
        if matches!(defs[0], DefRef::Surface(_)) {
            return None;
        }
        head.elements.clear();
    }
    Some(head)
}

/// 借り口 1 つの行の、サーフェスの番号と絵の持ち主の書き換え。アニメーションの番号は変えない。
struct Renumber<'a> {
    lender: LenderId,
    numbers: &'a BTreeMap<(LenderId, u32), u32>,
    /// 写していないサーフェスを指す番号。どこにも無い番号なので、何も描かない。
    nowhere: u32,
}

impl Renumber<'_> {
    fn number(&self, id: u32) -> u32 {
        let number = self.numbers.get(&(self.lender, id));
        number.copied().unwrap_or(self.nowhere)
    }

    fn lines(
        &self,
        elements: &mut [Element],
        collisions: &mut [Collision],
        animations: &mut [Animation],
    ) {
        for element in elements {
            let path = match element_kind(&element.path) {
                ElementKind::Surface(id) => self.number(id).to_string(),
                _ => element.path.as_str().to_string(),
            };
            element.path = ElementPath::lent(path, self.lender);
        }
        for collision in collisions {
            if let CollisionShape::Region(region) = &mut collision.shape {
                region.file = ElementPath::lent(region.file.as_str().to_string(), self.lender);
            }
        }
        for pattern in animations.iter_mut().flat_map(|a| &mut a.patterns) {
            if pattern_word(pattern.method.as_str()) == PatternWord::Draw
                && let Ok(id) = u32::try_from(pattern.surface_id)
            {
                pattern.surface_id = self.number(id).into();
            }
        }
    }
}

/// 自前の別名の候補を、書いた順のまま、見つかったものだけにする。
fn fill_aliases(
    shell: &mut Shell,
    lent: &LentText,
    own: &BTreeSet<u32>,
    traced: &Traced,
    numbers: &BTreeMap<(LenderId, u32), u32>,
) {
    for row in &mut shell.aliases {
        row.ids.retain(|id| own.contains(id));
    }
    let borrower = (traced.own.clone(), 0);
    for row in &lent.aliases {
        let found = row.targets.iter().filter_map(|target| match target {
            AliasTarget::Own(id) => own.contains(id).then_some(*id),
            AliasTarget::Lent(to) => {
                let at = traced.link(&borrower, &to.lender, to.side)?;
                numbers.get(&(LenderId(at as u32 + 1), to.id)).copied()
            }
        });
        shell.aliases[row.alias].ids = found.collect();
    }
}

#[cfg(test)]
#[path = "shell_weave_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "shell_weave_copy_tests.rs"]
mod copy_tests;
