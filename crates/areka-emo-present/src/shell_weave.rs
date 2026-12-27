//! 取り込みの入口。合成シェルが借りる相手を現れた順に読み、使うサーフェスをたどる。

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use areka_emo_atlas::UseSelfAlpha;
use areka_emo_compose::{Lenders, LentKeys};
use areka_parsers::shell::{AliasOwner, AliasTarget, LenderId, LenderName, LentText, Shell};

use crate::load_records::LoadRecords;
use crate::shell_locator::{LocateMiss, LocatedShell, ShellHome, ShellLocator, ShellSource};
use copy::{Copied, OwnShell, copy_borrowed};
use read::{ReadShell, Unreadable, read_shell};

#[path = "shell_weave_copy.rs"]
pub(crate) mod copy;
#[path = "shell_weave_log.rs"]
pub(crate) mod log;
#[path = "shell_weave_number.rs"]
pub(crate) mod number;
#[path = "shell_weave_read.rs"]
pub(crate) mod read;
#[path = "shell_weave_sets.rs"]
pub(crate) mod sets;
#[path = "shell_weave_tables.rs"]
mod tables;

/// 取り込みの結果。
pub(crate) struct Woven {
    /// 借りたサーフェスを写したシェル。
    pub shell: Shell,
    pub lenders: Arc<Lenders>,
    pub keys: LentKeys,
    /// 絵の組ごとのフォルダ（添字は `SetId`・0 は合成シェル）。
    pub dirs: Vec<SetDir>,
    /// たどった相手の全部（相手ごとの記録の元）。
    pub traced: Traced,
    /// 番号が入りきらず断ったサーフェス。
    pub unfit: Vec<(LenderId, u32)>,
    /// 写す行の上限に収まらず断ったサーフェス。
    pub over_lines: Vec<(LenderId, u32)>,
}

/// 絵の組 1 つの、絵を読むフォルダと透過の設定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SetDir {
    pub dir: PathBuf,
    pub use_self_alpha: UseSelfAlpha,
}

/// 借りる相手を読み、使うサーフェスを合成シェルの定義へ取り込む。
///
/// `own` は、`alias.txt` の別名を混ぜ、自前の数字だけの `element` の欄を決めた後のもの。
pub(crate) fn weave(
    source: &ShellSource<'_>,
    own: OwnShell<'_>,
    use_self_alpha: UseSelfAlpha,
    records: LoadRecords,
) -> Woven {
    let lent = own.lent;
    let traced = trace(source, lent, records);
    let copied = copy_borrowed(own, &traced);
    let own_dir = SetDir {
        dir: source.dir.to_path_buf(),
        use_self_alpha,
    };
    let lender_dirs = traced.shells.iter().map(|read| SetDir {
        dir: read.dir.clone(),
        use_self_alpha: read.use_self_alpha,
    });
    let dirs = std::iter::once(own_dir).chain(lender_dirs).collect();
    let lenders = Arc::new(tables::lenders(&traced, &copied.numbered));
    let keys = tables::lent_keys(&traced, lent, &copied);
    let Copied {
        shell,
        numbered,
        over_lines,
        ..
    } = copied;
    Woven {
        shell,
        lenders,
        keys,
        dirs,
        traced,
        unfit: numbered.unfit,
        over_lines,
    }
}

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
    /// 借りる側自身を指すので断った行き先（借りる側のフォルダの字, 書かれた字）。
    pub selves: BTreeSet<(String, String)>,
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
            selves: BTreeSet::new(),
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

impl Wish {
    /// 行き先の字（`[ゴースト/]シェル:[側.]番号`）。
    fn text(&self) -> String {
        let name = log::written(&self.name);
        let side = match self.side {
            0 => String::new(),
            1 => "kero.".to_string(),
            n => format!("char{n}."),
        };
        let id = self.id.map_or("*".to_string(), |id| id.to_string());
        format!("{name}:{side}{id}")
    }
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
        let text = wish.text();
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
            self.traced.selves.insert((borrower.0.clone(), text));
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

#[cfg(test)]
#[path = "shell_weave_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "shell_weave_doc_tests.rs"]
mod doc_tests;
