//! 借りる相手の数と行の上限の決定論テスト。

use std::cell::Cell;
use std::path::Path;

use areka_emo_compose::{EmoWorld, KeyAnswer};
use areka_parsers::package::BindGroupDefaults;
use areka_parsers::shell::parse_all;

use super::tests::{FolderLocator, Roots, faces, sakura};
use super::*;

const NO_LIMIT: usize = usize::MAX;

/// 側を変えながら互いを丸ごと借り返す `b` と `c`。借り口は、`b` の sakura を借りると約 `2 * sides^2` 個になる。
pub(super) fn mutual(sides: usize) -> Roots {
    let rows = |to: &str| -> String {
        let rows = (2..sides + 2).map(|n| format!("a{n}/*,[{to}:char{n}.*]\n"));
        format!("surface.alias\n{{\n{}}}\n", rows.collect::<String>())
    };
    Roots::new(&[
        ("g/shell/b", &(faces(&[1]) + &rows("c"))),
        ("g/shell/c", &(faces(&[1]) + &rows("b"))),
    ])
}

fn traced(roots: &Roots, own: &str, entries: usize, rows: usize) -> Traced {
    let own = parse_all(own);
    let limits = Limits {
        entries,
        rows,
        lines: NO_LIMIT,
    };
    roots.with_source(|source| {
        trace_within(source, &own.shell, &own.lent, LoadRecords::Emit, limits)
    })
}

type Entry = (Side, String, u32, Vec<u32>);

fn entries(traced: &Traced) -> Vec<Entry> {
    let row = |l: &TracedLender| {
        let used = l.found.as_ref().map(|b| b.used.iter().copied().collect());
        let used = used.unwrap_or_default();
        (l.borrower.clone(), l.name.shell().to_string(), l.side, used)
    };
    traced.lenders.iter().map(row).collect()
}

fn crowded(traced: &Traced) -> Option<(&str, usize, &str)> {
    let crowded = traced.crowded.as_ref()?;
    Some((crowded.name.shell(), crowded.lenders, crowded.limit))
}

#[test]
fn lenders_over_the_limit_are_dropped_and_the_earlier_ones_do_not_change() {
    let roots = mutual(3);
    let own = sakura("p/*,[b:*]");
    let whole = entries(&traced(&roots, &own, NO_LIMIT, NO_LIMIT));
    // 合成シェルから 1、`b` の sakura から 3、`b` と `c` の 3 つずつの側から 3 ずつ。
    assert_eq!(whole.len(), 22);

    let exact = traced(&roots, &own, 22, NO_LIMIT);
    assert_eq!(entries(&exact), whole);
    assert!(exact.crowded.is_none());

    for limit in [1, 2, 4, 5, 21] {
        let cut = traced(&roots, &own, limit, NO_LIMIT);
        assert_eq!(entries(&cut), whole[..limit], "{limit}");
        let name = crowded(&cut).map(|(_, lenders, limit)| (lenders, limit));
        assert_eq!(name, Some((limit, "借り口の数")));
        assert!(cut.selves.is_empty(), "自分を指す行と取り違えない");
        assert!(cut.links.values().all(|at| at.is_some_and(|at| at < limit)));
    }
}

#[test]
fn a_lender_whose_rows_do_not_fit_is_dropped_with_the_later_ones() {
    let long = faces(&[1]) + &sakura(&"k,[1,1,1]\n".repeat(20));
    let roots = Roots::new(&[
        ("g/shell/a", &faces(&[1, 2])),
        ("g/shell/long", &long),
        ("g/shell/z", &faces(&[1])),
    ]);
    let own = sakura("x,[a:1,long:1,z:1,a:2]\ny,[a:kero.1]");
    let cut = traced(&roots, &own, NO_LIMIT, 40);
    assert_eq!(crowded(&cut), Some(("long", 1, "相手のファイルの行の数")));
    let kept: Vec<_> = entries(&cut).into_iter().map(|e| (e.1, e.3)).collect();
    assert_eq!(kept, [("a".to_string(), vec![1, 2])]);

    // 面 2 つの相手を 2 つの側で、面 1 つと別名 20 行（候補 3 つずつ）の相手と、面 1 つの相手を 1 度ずつ借りる。
    let all = 2 + 2 + (1 + 20 * 4) + 1;
    assert!(traced(&roots, &own, NO_LIMIT, all).crowded.is_none());
    assert!(traced(&roots, &own, NO_LIMIT, all - 1).crowded.is_some());
}

#[test]
fn the_own_lines_after_the_limit_are_neither_errors_nor_self_references() {
    let roots = Roots::new(&[
        ("g/shell/a", &faces(&[1, 2])),
        ("g/shell/b", &faces(&[1])),
        ("g/shell/me", ""),
    ]);
    let own = sakura("x,[a:1]\ny,[b:1,me:1,a:2]")
        + "surface0\n{\nelement0,overlay,b:p1.png,0,0\nelement1,overlay,a:p1.png,0,0\n}\n";
    let cut = traced(&roots, &own, 1, NO_LIMIT);
    assert_eq!(crowded(&cut), Some(("b", 1, "借り口の数")));
    assert_eq!(entries(&cut)[0].3, [1, 2]);
    let selves: Vec<&str> = cut.selves.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(selves, ["me:1"]);
    assert!(cut.refused_pictures.is_empty());
    let picture = |field: &str| &cut.pictures[&((cut.own.clone(), 0), field.to_string())];
    assert!(matches!(picture("b:p1.png"), PictureTo::Nothing));
    assert!(matches!(picture("a:p1.png"), PictureTo::Image(0, _)));
}

struct Counting(FolderLocator, Cell<usize>);

impl ShellLocator for Counting {
    fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome) {
        self.0.own_home(ghost_dir, shell_dir)
    }

    fn locate(&self, home: &ShellHome, name: &LenderName) -> Result<LocatedShell, LocateMiss> {
        self.1.set(self.1.get() + 1);
        self.0.locate(home, name)
    }
}

#[test]
fn a_name_is_searched_once_per_folder_however_many_sides_write_it() {
    let roots = mutual(10);
    let locator = Counting(FolderLocator(roots.dir("")), Cell::new(0));
    let own = parse_all(&sakura("p/*,[b:*]\nq,[b:kero.1]"));
    let source = ShellSource {
        dir: &roots.dir("g/shell/me"),
        ghost_dir: &roots.dir("g"),
        locator: &locator,
    };
    let limits = Limits {
        entries: 50,
        rows: NO_LIMIT,
        lines: NO_LIMIT,
    };
    let traced = trace_within(&source, &own.shell, &own.lent, LoadRecords::Emit, limits);
    assert_eq!((traced.lenders.len(), traced.shells.len()), (50, 2));
    assert_eq!(locator.1.get(), 3, "合成シェルの b、b の c、c の b");
}

#[test]
fn hundreds_of_sides_stop_at_the_real_limit_and_the_accepted_keys_work() {
    let roots = mutual(200);
    let parsed = parse_all(&sakura("p/*,[b:*]"));
    let own = OwnShell {
        shell: parsed.shell,
        lent: &parsed.lent,
        images: &BTreeMap::new(),
        binds: &BindGroupDefaults::new(),
    };
    let woven =
        roots.with_source(|source| weave(source, own, UseSelfAlpha::Full, LoadRecords::Emit));
    assert_eq!(woven.traced.lenders.len(), LIMITS.entries);
    assert_eq!(crowded(&woven.traced).map(|c| c.1), Some(LIMITS.entries));
    let tables = &woven.keys.tables;
    let bulks = tables.iter().flat_map(|table| &table.bulks);
    assert!(bulks.clone().all(|bulk| bulk.table < tables.len()));
    // 借り口を断った側の表は、行を持たない。
    assert!(tables.iter().filter(|table| table.bulks.is_empty()).count() > 700);

    let mut world = EmoWorld::build_with_images_quiet(&woven.shell, &BTreeMap::new());
    world.set_lenders(woven.lenders.clone(), woven.keys.clone());
    let keys = world.alias_snapshot();
    let number = |at: u32| KeyAnswer::Surface(1_000_000_001 + at * 1_000_000);
    assert_eq!(keys.resolve(Some(0), "p/1"), number(0));
    assert_eq!(keys.resolve(Some(0), "p/a201/1"), number(200));
    assert_eq!(keys.resolve(Some(0), "p/a2/a3/1"), number(202));
    assert_eq!(
        keys.resolve(Some(0), "p/a201/a201/1"),
        KeyAnswer::Unresolved
    );
}
