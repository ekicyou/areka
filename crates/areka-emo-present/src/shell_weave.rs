//! 取り込みの入口。合成シェルが借りる相手を現れた順に読み、使うサーフェスをたどる。

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use areka_emo_atlas::UseSelfAlpha;
use areka_emo_compose::{Lenders, LentKeys};
use areka_parsers::shell::{
    AliasOwner, AliasTarget, DefRef, LenderId, LenderName, LentText, Shell,
};

use crate::load_records::LoadRecords;
use crate::shell_locator::{LocateMiss, LocatedShell, ShellHome, ShellLocator, ShellSource};
use crate::shell_target::digit_image::{nested_clips, settle_clips};
use copy::{Copied, OwnShell, copy_borrowed};
use overrides::{
    LentRows, LentWritten, OverrideNote, OverrideTo, WrittenOn, brace_key, lent_rows, lines_in,
    written_on,
};
use picture::{LentClip, PictureTo, RefusedPicture, lent_fields};
use read::{ReadShell, Unreadable, read_shell};

#[path = "shell_weave_copy.rs"]
pub(crate) mod copy;
#[path = "shell_weave_log.rs"]
pub(crate) mod log;
#[path = "shell_weave_number.rs"]
pub(crate) mod number;
#[path = "shell_weave_override_log.rs"]
pub(crate) mod override_log;
#[path = "shell_weave_override.rs"]
pub(crate) mod overrides;
#[path = "shell_weave_picture.rs"]
pub(crate) mod picture;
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
    /// 自前の `surfaces`・`appends` の数（写したブレスはその後ろに並ぶ）。
    pub own_braces: (usize, usize),
    /// `surfaces`、`appends` の順に並べた、ブレスごとの書いたシェルの借り口。
    pub writers: Vec<LenderId>,
    /// 当てられなかった上書き。
    pub override_notes: Vec<OverrideNote>,
    /// 自前の行が切り抜く、相手の画像。
    pub own_clips: Vec<LentClip>,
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
    let traced = trace(source, &own.shell, lent, records);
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
    let keys = tables::lent_keys(&traced, lent, &copied);
    let Copied {
        shell,
        numbered,
        over_lines,
        animation_writers,
        own_braces,
        writers,
        override_notes,
        own_clips,
        ..
    } = copied;
    let lenders = tables::lenders(&traced, &numbered).with_writers(animation_writers);
    let lenders = Arc::new(lenders);
    Woven {
        shell,
        lenders,
        keys,
        dirs,
        traced,
        unfit: numbered.unfit,
        over_lines,
        own_braces,
        writers,
        override_notes,
        own_clips,
    }
}

/// シェルのフォルダの字と側の組。
type Side = (String, u32);

/// 借りる相手の全部と、使うサーフェス。
pub(crate) struct Traced {
    /// 合成シェル自身のフォルダの字。
    pub own: String,
    /// 借り口 1 番から順の並び。別名で直に借りた相手が書いた順に並び、別名をたどった
    /// 相手の相手が見つけた順に続く。その後に、`element` の欄だけが指す相手が、自前の欄、相手の欄の順に並ぶ。無い相手も並ぶ。
    /// 最後に、別の相手へ上書きを書いた相手ごとに、その行の持ち主（自分から自分を借りる形）が 1 つずつ並ぶ。
    pub lenders: Vec<TracedLender>,
    /// 読んだ相手のフォルダ（1 つに 1 件・現れた順）。
    pub shells: Vec<ReadShell>,
    /// （借りる側, 書かれた名前, 側）→ `lenders` の添字。`None` は借りる側自身を指すので断った名前。
    /// 合成シェル自身が借りる側なら、側は 0。
    pub links: BTreeMap<(Side, LenderName, u32), Option<usize>>,
    /// 借りる側自身を指すので断った行き先（借りる側のフォルダの字, 書かれた字）。
    pub selves: BTreeSet<(String, String)>,
    /// （書いたシェルのフォルダの字と側, `element` の欄に書かれた字）→ 指す先。合成シェル自身の側は 0。
    pub pictures: BTreeMap<(Side, String), PictureTo>,
    pub refused_pictures: BTreeSet<RefusedPicture>,
    /// 同じ鍵のまま戻る、`*` だけの鍵のまとめ書きの輪（`lenders` の添字の並び・最後から先頭へ戻る）。
    /// 戻る参照は鍵を引く側が断るので、`links` には残る。
    pub loops: Vec<Vec<usize>>,
    /// （借りる側, 上書きの見出しに書いた相手の名前）→ 指す先。合成シェル自身が借りる側なら、側は 0。
    pub overrides: BTreeMap<(Side, LenderName), OverrideTo>,
    /// まとめ書きで借りたので別名もたどった側 → 初めにそれを借りた借り口（`lenders` の添字）。
    pub opened: BTreeMap<Side, usize>,
    /// 別のシェルを借りうる側（`opened` と、`element` の欄で借りた側）→ 初めにそれを借りた借り口。
    pub borrowing: BTreeMap<Side, usize>,
    /// 借りた相手が、その相手の直に借りたサーフェスへ書いた上書き。鍵は（借り口, 相手での番号）。
    lent_rows: BTreeMap<(LenderId, u32), LentRows>,
    /// 借りた相手が書いた上書きのうち、当てられなかったもの。
    pub lent_notes: Vec<OverrideNote>,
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

/// 合成シェル `shell` の借りる書き方から始めて、相手を読み、使うサーフェスをたどる。
pub(crate) fn trace(
    source: &ShellSource<'_>,
    shell: &Shell,
    lent: &LentText,
    records: LoadRecords,
) -> Traced {
    let (own, home) = source.locator.own_home(source.ghost_dir, source.dir);
    let mut tracer = Tracer {
        locator: source.locator,
        records,
        me: (shell, lent),
        homes: BTreeMap::from([(own.clone(), home)]),
        written: BTreeMap::new(),
        next: VecDeque::new(),
        owned: BTreeMap::new(),
        read: BTreeMap::new(),
        numbers: BTreeMap::new(),
        waiting: VecDeque::new(),
        traced: Traced {
            own: own.clone(),
            lenders: Vec::new(),
            shells: Vec::new(),
            links: BTreeMap::new(),
            selves: BTreeSet::new(),
            pictures: BTreeMap::new(),
            refused_pictures: BTreeSet::new(),
            loops: Vec::new(),
            overrides: BTreeMap::new(),
            opened: BTreeMap::new(),
            borrowing: BTreeMap::new(),
            lent_rows: BTreeMap::new(),
            lent_notes: Vec::new(),
        },
    };
    let borrower = (own, 0);
    for wish in wishes(lent, |_| true, |_| true) {
        tracer.borrow(&borrower, wish);
    }
    while let Some((borrower, shell)) = tracer.waiting.pop_front() {
        let ReadShell { shell, lent, .. } = &tracer.traced.shells[shell];
        let seen =
            |owner| owner == AliasOwner::Shared || owner == AliasOwner::Character(borrower.1);
        for wish in wishes(lent, |alias| seen(shell.aliases[alias].owner), seen) {
            tracer.borrow(&borrower, wish);
        }
    }
    for &def in &shell.definitions {
        let elements = match def {
            DefRef::Surface(at) => &shell.surfaces[at].elements,
            DefRef::Append(at) => &shell.appends[at].elements,
            _ => continue,
        };
        for field in lent_fields(elements) {
            tracer.lend(&borrower, &field);
        }
    }
    tracer.follow();
    tracer.aim_all(&borrower);
    for side in tracer.traced.borrowing.clone().into_keys() {
        tracer.aim_all(&side);
    }
    tracer.settle_clips();
    let Tracer {
        mut traced,
        written,
        owned,
        ..
    } = tracer;
    traced.loops = bulk_loops(&traced);
    let LentWritten {
        rows,
        owners,
        notes,
    } = lent_rows(&traced, &written, owned);
    traced.lent_rows = rows;
    traced.lent_notes = notes;
    traced.lenders.extend(owners);
    traced
}

/// 上書きの見出しに書いた相手の名前。
fn names_of(lent: &LentText) -> BTreeSet<LenderName> {
    let targets = lent.overrides.iter().flat_map(|row| &row.targets);
    targets.map(|(name, _)| name.clone()).collect()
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
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Whose {
    Folder(String),
    Missing(Option<String>, String),
}

impl Whose {
    fn of(located: &Result<LocatedShell, LocateMiss>, name: &LenderName) -> Self {
        match located {
            Ok(located) => Self::Folder(located.key.clone()),
            Err(_) => Self::Missing(
                name.ghost().map(str::to_lowercase),
                name.shell().to_lowercase(),
            ),
        }
    }
}

/// 使うサーフェスの持ち主。
enum Holder {
    /// 借り口（`Traced.lenders` の添字）。
    Lender(usize),
    /// 別の相手へ書いた上書きの行が使う、書いたシェルのその側の写し。
    Writer(Side),
}

struct Tracer<'a> {
    locator: &'a dyn ShellLocator,
    records: LoadRecords,
    /// 合成シェル自身の定義と借りる書き方。
    me: (&'a Shell, &'a LentText),
    /// フォルダの字 → 属する入れ物。
    homes: BTreeMap<String, ShellHome>,
    /// 上書きを書いたシェルのフォルダの字 → 書いた上書き。
    written: BTreeMap<String, Rc<WrittenOn>>,
    /// 使うと決めたが、まだ先をたどっていないサーフェス。
    next: VecDeque<(Holder, u32)>,
    /// [`Holder::Writer`] の使うサーフェス。
    owned: BTreeMap<Side, BTreeSet<u32>>,
    /// フォルダの字 → 読んだ結果（`Traced.shells` の添字）。
    read: BTreeMap<String, Result<usize, Unreadable>>,
    numbers: BTreeMap<(Side, Whose, u32), usize>,
    /// まとめ書きで借りたので、その側の別名もたどる相手（フォルダの字と側・`Traced.shells` の添字）。
    waiting: VecDeque<(Side, usize)>,
    traced: Traced,
}

impl Tracer<'_> {
    fn borrow(&mut self, borrower: &Side, wish: Wish) {
        let text = wish.text();
        let Some(at) = self.entry(borrower, &wish.name, wish.side) else {
            self.traced.selves.insert((borrower.0.clone(), text));
            return;
        };
        let Ok(borrowed) = &mut self.traced.lenders[at].found else {
            return;
        };
        let uses = &self.traced.shells[borrowed.shell].uses;
        let Some(id) = wish.id else {
            let side = (borrowed.located.key.clone(), wish.side);
            if let Entry::Vacant(opened) = self.traced.opened.entry(side.clone()) {
                opened.insert(at);
                self.traced.borrowing.insert(side.clone(), at);
                self.waiting.push_back((side, borrowed.shell));
            }
            for id in uses.keys().copied().collect::<Vec<_>>() {
                self.take(&Holder::Lender(at), id);
            }
            return;
        };
        if uses.contains_key(&id) {
            self.take(&Holder::Lender(at), id);
        } else {
            borrowed.missing.insert(id);
        }
    }

    /// 名前の指す借り口の添字。借りる側自身を指すなら `None`。
    fn entry(&mut self, borrower: &Side, name: &LenderName, side: u32) -> Option<usize> {
        let link = (borrower.clone(), name.clone(), side);
        if let Some(&number) = self.traced.links.get(&link) {
            return number;
        }
        let number = self.find(borrower, name, side);
        self.traced.links.insert(link, number);
        number
    }

    /// 相手を探して読み、まだ無ければ借り口の並びに足す。
    fn find(&mut self, borrower: &Side, name: &LenderName, side: u32) -> Option<usize> {
        let located = self.locator.locate(&self.homes[&borrower.0], name);
        if located.as_ref().is_ok_and(|l| l.key == borrower.0) {
            return None;
        }
        let whose = Whose::of(&located, name);
        let next = self.traced.lenders.len();
        let number = *self
            .numbers
            .entry((borrower.clone(), whose, side))
            .or_insert(next);
        if number == next {
            if let Ok(located) = &located {
                let home = self.homes.entry(located.key.clone());
                home.or_insert_with(|| located.home.clone());
            }
            let found = located
                .map_err(LenderMiss::NotFound)
                .and_then(|located| self.read_once(located).map_err(LenderMiss::Unreadable));
            self.traced.lenders.push(TracedLender {
                borrower: borrower.clone(),
                name: name.clone(),
                side,
                direct: *borrower == (self.traced.own.clone(), 0),
                found,
            });
        }
        Some(number)
    }

    /// 相手に在るサーフェス `id` を使うものに足す。
    fn take(&mut self, holder: &Holder, id: u32) {
        let (shell, used, holder) = match holder {
            Holder::Lender(at) => {
                let Ok(borrowed) = &mut self.traced.lenders[*at].found else {
                    return;
                };
                (borrowed.shell, &mut borrowed.used, Holder::Lender(*at))
            }
            Holder::Writer(side) => {
                let Some(Ok(shell)) = self.read.get(&side.0) else {
                    return;
                };
                let used = self.owned.entry(side.clone()).or_default();
                (*shell, used, Holder::Writer(side.clone()))
            }
        };
        if self.traced.shells[shell].uses.contains_key(&id) && used.insert(id) {
            self.next.push_back((holder, id));
        }
    }

    /// 使うサーフェスの `element`・コマ・上書きの行の指す先を、相手をまたいで最後までたどる。
    ///
    /// 上書きが置き換えるサーフェスでは、捨てる相手の行の先をたどらない。
    fn follow(&mut self) {
        while let Some((holder, id)) = self.next.pop_front() {
            let (side, shell, borrower) = match &holder {
                Holder::Lender(at) => {
                    let lender = &self.traced.lenders[*at];
                    let Ok(borrowed) = &lender.found else {
                        continue;
                    };
                    let side = (borrowed.located.key.clone(), lender.side);
                    (side, borrowed.shell, Some(lender.borrower.clone()))
                }
                Holder::Writer(side) => {
                    let Some(Ok(shell)) = self.read.get(&side.0) else {
                        continue;
                    };
                    (side.clone(), *shell, None)
                }
            };
            if let Some(borrower) = borrower {
                let written = self.written_by(&borrower.0);
                if let Some(written) = written.get(&(side.0.clone(), id)) {
                    // 合成シェル自身の行の指す先は、当たるかによらず初めに足してある。
                    if borrower != (self.traced.own.clone(), 0) {
                        self.follow_written(&borrower, &written.defs);
                    }
                    if written.replaces {
                        continue;
                    }
                }
            }
            let read = &self.traced.shells[shell];
            let ids: Vec<u32> = read.uses[&id].iter().copied().collect();
            let fields = read.lent_fields.get(&id).cloned().unwrap_or_default();
            for id in ids {
                self.take(&holder, id);
            }
            if let Holder::Lender(at) = holder
                && !fields.is_empty()
            {
                self.traced.borrowing.entry(side.clone()).or_insert(at);
            }
            for field in fields {
                self.lend(&side, &field);
            }
        }
    }

    /// 相手 `writer` が別の相手へ書いた行の指す先を足す。
    fn follow_written(&mut self, writer: &Side, defs: &[DefRef]) {
        let Some(&Ok(shell)) = self.read.get(&writer.0) else {
            return;
        };
        for brace in defs.iter().filter_map(|&def| brace_key(def)) {
            let (ids, fields) = lines_in(&self.traced.shells[shell].shell, brace);
            for id in ids {
                self.take(&Holder::Writer(writer.clone()), id);
            }
            for field in fields {
                self.lend(writer, &field);
            }
        }
    }

    /// `folder` のシェルが相手へ書いた上書き。
    fn written_by(&mut self, folder: &str) -> Rc<WrittenOn> {
        if let Some(written) = self.written.get(folder) {
            return written.clone();
        }
        let (shell, lent) = match self.read.get(folder) {
            _ if folder == self.traced.own => self.me,
            Some(&Ok(at)) => {
                let read = &self.traced.shells[at];
                (&read.shell, &read.lent)
            }
            _ => return Rc::default(),
        };
        let written = Rc::new(written_on(shell, lent, |name| {
            let located = self.locator.locate(self.homes.get(folder)?, name).ok()?;
            (located.key != folder).then_some(located.key)
        }));
        self.written.insert(folder.to_string(), written.clone());
        written
    }

    /// `borrower` が上書きの見出しに書いた名前の指す先を引く。借り口を並べ終えた後に呼ぶ。
    fn aim_all(&mut self, borrower: &Side) {
        let lent = match self.read.get(&borrower.0) {
            _ if borrower.0 == self.traced.own => self.me.1,
            Some(&Ok(at)) => &self.traced.shells[at].lent,
            _ => return,
        };
        for name in names_of(lent) {
            let to = self.aim(borrower, &name);
            self.traced.overrides.insert((borrower.clone(), name), to);
        }
    }

    fn aim(&self, borrower: &Side, name: &LenderName) -> OverrideTo {
        let located = self.locator.locate(&self.homes[&borrower.0], name);
        if located.as_ref().is_ok_and(|l| l.key == borrower.0) {
            return OverrideTo::Own;
        }
        let whose = Whose::of(&located, name);
        let sides = (borrower.clone(), whose, 0)..;
        let rows = self.numbers.range(sides.clone());
        let same = |(by, to, _): &(Side, Whose, u32)| *by == sides.start.0 && *to == sides.start.1;
        let ats: Vec<usize> = (rows.take_while(|(key, _)| same(key)))
            .map(|(_, &at)| at)
            .collect();
        match located {
            _ if !ats.is_empty() => OverrideTo::Lent(ats),
            Ok(_) => OverrideTo::NotBorrowed,
            Err(miss) => OverrideTo::NotFound(miss),
        }
    }

    /// 相手の `シェル:番号` の行の、切り抜きの崩れを決まった読み方に合わせる。
    fn settle_clips(&mut self) {
        for (folder, at) in &self.read {
            if let Ok(at) = *at {
                let mut issues = std::mem::take(&mut self.traced.shells[at].issues);
                let is_image = |field: &str| self.traced.reads_as_image(folder, field);
                let nested = nested_clips(&self.traced.shells[at].shell);
                settle_clips(&mut issues, nested, is_image);
                self.traced.shells[at].issues = issues;
            }
        }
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
    rings(&edges)
}

/// 指す先の並び `edges`（添字が節）の中の輪。
fn rings(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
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
        // 番号で借りただけの側では、同じ相手を `element` の欄で借りていても、鍵は引かれない。
        if !self.opened.contains_key(&borrower) {
            return BTreeSet::new();
        }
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
