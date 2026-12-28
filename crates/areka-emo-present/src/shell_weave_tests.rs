//! 相手を現れた順に読み、使うサーフェスをたどる段の決定論テスト。

use std::path::{Path, PathBuf};

use areka_parsers::shell::parse_all;
use temp_path_kit::TempPath;

use super::*;
use crate::shell_locator::LentTier;

/// 根の下の `<ゴースト>/shell/<シェル>` と `shared/<シェル>` を探す口。
pub(super) struct FolderLocator(pub(super) PathBuf);

fn key_of(dir: &Path) -> String {
    dir.to_string_lossy().to_lowercase().replace('\\', "/")
}

impl ShellLocator for FolderLocator {
    fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome) {
        (key_of(shell_dir), ShellHome::Ghost(ghost_dir.to_owned()))
    }

    fn locate(&self, home: &ShellHome, name: &LenderName) -> Result<LocatedShell, LocateMiss> {
        let shared = (self.0.join("shared"), LentTier::Shared, ShellHome::Shared);
        let inside = |ghost: PathBuf, tier| (ghost.join("shell"), tier, ShellHome::Ghost(ghost));
        let places = match (name.ghost(), home) {
            (Some(ghost), _) => vec![inside(self.0.join(ghost), LentTier::OtherGhost)],
            (None, ShellHome::Ghost(ghost)) => vec![inside(ghost.clone(), LentTier::Home), shared],
            (None, _) => vec![shared],
        };
        let mut searched = Vec::new();
        for (folder, tier, home) in places {
            let dir = folder.join(name.shell());
            if dir.is_dir() {
                let key = key_of(&dir);
                return Ok(LocatedShell {
                    dir,
                    key,
                    tier,
                    home,
                });
            }
            searched.push(folder);
        }
        Err(LocateMiss {
            searched,
            reason: "no_shell",
        })
    }
}

/// ゴースト `g` のシェル `me` を合成シェルとする根。
pub(super) struct Roots(TempPath);

impl Roots {
    /// 根の下の全部のパスと、ファイルの中身。
    pub(super) fn listing(&self) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        fn walk(dir: &Path, rows: &mut Vec<(PathBuf, Option<Vec<u8>>)>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, rows);
                    rows.push((path, None));
                } else {
                    let bytes = std::fs::read(&path).unwrap();
                    rows.push((path, Some(bytes)));
                }
            }
        }
        let mut rows = Vec::new();
        walk(self.0.path(), &mut rows);
        rows.sort();
        rows
    }

    pub(super) fn new(shells: &[(&str, &str)]) -> Self {
        let roots = Self(TempPath::under_target("shell-weave"));
        std::fs::create_dir_all(roots.dir("g/shell/me")).unwrap();
        for (place, surfaces) in shells {
            let dir = roots.dir(place);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("surfaces.txt"),
                format!("charset,UTF-8\n{surfaces}"),
            )
            .unwrap();
            std::fs::write(dir.join("descript.txt"), "charset,UTF-8\n").unwrap();
        }
        roots
    }

    pub(super) fn dir(&self, place: &str) -> PathBuf {
        self.0.path().join(place)
    }

    pub(super) fn trace(&self, own: &str) -> Traced {
        let own = parse_all(own);
        self.with_source(|source| trace(source, &own.shell, &own.lent, LoadRecords::Emit))
    }

    pub(super) fn with_source<R>(&self, run: impl FnOnce(&ShellSource<'_>) -> R) -> R {
        self.with_shell("g/shell/me", run)
    }

    /// `<ゴースト>/shell/<シェル>` を読む対象として渡す。
    pub(super) fn with_shell<R>(&self, place: &str, run: impl FnOnce(&ShellSource<'_>) -> R) -> R {
        let (ghost, _) = place.split_once('/').expect("ゴーストのフォルダ");
        run(&ShellSource {
            dir: &self.dir(place),
            ghost_dir: &self.dir(ghost),
            locator: &FolderLocator(self.0.path().to_owned()),
        })
    }
}

/// 番号 `ids` の、絵を 1 枚ずつ持つブレス。
pub(super) fn faces(ids: &[u32]) -> String {
    ids.iter()
        .map(|id| format!("surface{id}\n{{\nelement0,overlay,p{id}.png,0,0\n}}\n"))
        .collect()
}

pub(super) fn sakura(rows: &str) -> String {
    format!("sakura.surface.alias\n{{\n{rows}\n}}\n")
}

/// 借り口ごとの（書かれた名前, 側, 使う番号）。見つからない相手は番号の代わりに `None`。
fn used(traced: &Traced) -> Vec<(&str, u32, Option<Vec<u32>>)> {
    traced
        .lenders
        .iter()
        .map(|l| {
            let used = l
                .found
                .as_ref()
                .ok()
                .map(|b| b.used.iter().copied().collect());
            (l.name.shell(), l.side, used)
        })
        .collect()
}

fn borrowed(traced: &Traced, at: usize) -> &Borrowed {
    traced.lenders[at].found.as_ref().expect("読めた相手")
}

#[test]
fn only_the_surfaces_reached_from_the_written_numbers_remain() {
    let roots = Roots::new(&[(
        "g/shell/a",
        &(faces(&[3, 4, 9])
            + "surface1\n{\nelement0,overlay,2,0,0\n}\n"
            + "surface2\n{\nelement0,overlay,1,0,0\n"
            + "animation0.interval,bind\nanimation0.pattern0,overlay,3,0,0,0\n}\n"),
    )]);
    let traced = roots.trace(&sakura("x,[5,a:1,a:77]\ny,[a:78]"));
    assert_eq!(used(&traced), [("a", 0, Some(vec![1, 2, 3]))]);
    let missing: Vec<_> = borrowed(&traced, 0).missing.iter().copied().collect();
    assert_eq!(missing, [77, 78]);
    assert_eq!(traced.lenders[0].borrower, (traced.own.clone(), 0));
    assert!(traced.lenders[0].direct && traced.loops.is_empty());
}

#[test]
fn a_bulk_row_uses_every_surface_and_a_number_does_not_open_the_keys() {
    let lender = faces(&[1, 2]) + &sakura("n,[b:5]");
    let roots = Roots::new(&[("g/shell/a", &lender), ("g/shell/b", &faces(&[5, 6]))]);
    std::fs::write(roots.dir("g/shell/a/surface7.png"), "").unwrap();

    let by_number = roots.trace(&sakura("x,[a:1]"));
    assert_eq!(used(&by_number), [("a", 0, Some(vec![1]))]);

    let by_bulk = roots.trace(&sakura("x/*,[a:*]"));
    assert_eq!(
        used(&by_bulk),
        [("a", 0, Some(vec![1, 2, 7])), ("b", 0, Some(vec![5]))]
    );
    assert!(!by_bulk.lenders[1].direct);
    assert_eq!(
        by_bulk.lenders[1].borrower,
        (borrowed(&by_bulk, 0).located.key.clone(), 0)
    );
}

#[test]
fn lenders_follow_the_written_order_and_one_folder_is_read_once() {
    let roots = Roots::new(&[
        ("g/shell/a", &(faces(&[1]) + &sakura("n,[c:1]"))),
        ("g/shell/b", &faces(&[1])),
        ("g/shell/c", &faces(&[1, 2])),
    ]);
    let traced = roots.trace(
        &(sakura("p/*,[a:*]\nq,[none:1,b:1]\nr,[c:kero.2]\nr2/*,[NONE:*]")
            + "kero.surface.alias\n{\ns,[c:1,C:1]\nt/*,[b:kero.*]\n}\n"),
    );
    assert_eq!(
        used(&traced),
        [
            ("a", 0, Some(vec![1])),
            ("none", 0, None),
            ("b", 0, Some(vec![1])),
            ("c", 1, Some(vec![2])),
            ("c", 0, Some(vec![1])),
            ("b", 1, Some(vec![1])),
            ("c", 0, Some(vec![1])),
        ]
    );
    let direct: Vec<_> = traced.lenders.iter().map(|l| l.direct).collect();
    assert_eq!(direct, [true, true, true, true, true, true, false]);
    assert_eq!(traced.shells.len(), 3);
    let shells = [3, 4, 6].map(|at| borrowed(&traced, at).shell);
    assert!(shells.iter().all(|&at| at == shells[0]));
}

#[test]
fn a_nested_lender_opens_only_the_borrowed_side_and_searches_from_its_own_home() {
    let middle = faces(&[1])
        + "surface.alias\n{\ns,[deep:1]\n}\nkero.surface.alias\n{\nk/*,[deep:char2.*]\n}\n"
        + &sakura("w,[deep:2]");
    let roots = Roots::new(&[
        ("h/shell/middle", &middle),
        ("h/shell/deep", &faces(&[1, 2, 3])),
        ("shared/deep", &faces(&[9])),
    ]);
    let traced = roots.trace(&sakura("m/*,[h/middle:kero.*]"));
    assert_eq!(
        used(&traced),
        [
            ("middle", 1, Some(vec![1])),
            ("deep", 0, Some(vec![1])),
            ("deep", 2, Some(vec![1, 2, 3])),
        ]
    );
    let deep = borrowed(&traced, 1);
    assert_eq!(deep.located.dir, roots.dir("h").join("shell").join("deep"));
    assert_eq!(deep.located.tier, LentTier::Home);
    assert_eq!(
        traced.lenders[2].borrower.1, 1,
        "借りる側は中のシェルの kero"
    );
}

#[test]
fn a_missing_lender_and_an_unreadable_one_keep_their_place_and_reason() {
    let roots = Roots::new(&[("g/shell/bad", ""), ("g/shell/a", &faces(&[1]))]);
    std::fs::remove_file(roots.dir("g/shell/bad/descript.txt")).unwrap();
    let traced = roots.trace(&sakura("x,[gone:1,gone:2,bad:1,a:1]"));
    assert_eq!(
        used(&traced),
        [("gone", 0, None), ("bad", 0, None), ("a", 0, Some(vec![1]))]
    );
    assert_eq!(
        traced.lenders[0].found.as_ref().err(),
        Some(&LenderMiss::NotFound(LocateMiss {
            searched: vec![roots.dir("g").join("shell"), roots.dir("shared")],
            reason: "no_shell",
        }))
    );
    let Err(LenderMiss::Unreadable(bad)) = &traced.lenders[1].found else {
        panic!("読めない相手");
    };
    assert_eq!(bad.path.file_name().unwrap(), "descript.txt");
}

#[test]
fn naming_oneself_is_refused_in_any_spelling_and_at_any_depth() {
    let me = faces(&[1]);
    let roots = Roots::new(&[
        ("g/shell/me", &me),
        ("g/shell/a", &(me.clone() + &sakura("self,[a:1]"))),
    ]);
    let traced = roots.trace(&sakura("x,[me:1,g/ME:1]\ny/*,[me:kero.*]\nz/*,[a:*]"));
    assert_eq!(used(&traced), [("a", 0, Some(vec![1]))]);
    let refused: Vec<_> = traced
        .links
        .iter()
        .filter(|(_, number)| number.is_none())
        .map(|((borrower, name, side), _)| (borrower.0 == traced.own, name.shell(), *side))
        .collect();
    assert_eq!(refused.len(), 4);
    for row in [
        (true, "me", 0),
        (true, "ME", 0),
        (true, "me", 1),
        (false, "a", 0),
    ] {
        assert!(refused.contains(&row), "{row:?}");
    }
}

#[test]
fn bulk_rows_that_return_to_the_same_key_are_reported_once_and_end() {
    let next = |to: &str| faces(&[1]) + &sakura(&format!("*,[{to}:*]"));
    let two = Roots::new(&[("g/shell/a", &next("b")), ("g/shell/b", &next("a"))]);
    let traced = two.trace(&sakura("p/*,[a:*]\nq/*,[b:*]"));
    // 直に借りた a・b と、b が借りた a・a が借りた b。
    assert_eq!(traced.lenders.len(), 4);
    assert!(
        used(&traced)
            .iter()
            .all(|(_, _, ids)| *ids == Some(vec![1]))
    );
    assert_eq!(names(&traced), [["b", "a"]]);

    let three = Roots::new(&[
        ("g/shell/a", &next("b")),
        ("g/shell/b", &next("c")),
        ("g/shell/c", &next("a")),
    ]);
    let traced = three.trace(&sakura("p,[a:1]\nq/*,[a:*]"));
    assert_eq!(names(&traced), [["b", "c", "a"]]);

    // 合成シェル自身を通る輪。自分を直に借りたのでなければ、名前は断らない。
    let own = sakura("*,[a:*]");
    let through_me = Roots::new(&[("g/shell/me", &own), ("g/shell/a", &next("me"))]);
    let traced = through_me.trace(&own);
    assert_eq!(names(&traced), [["a", "me"]]);
    assert!(traced.lenders[0].direct && traced.lenders.len() == 2);
    assert!(traced.links.values().all(Option::is_some));
}

#[test]
fn bulk_rows_that_shorten_the_key_or_change_the_side_are_not_a_loop() {
    let back = |row: &str| faces(&[1]) + &sakura(row);
    let star = back("*,[b:*]");
    let other_side = back("s/*,[b:*]") + "kero.surface.alias\n{\n*,[b:*]\n}\n";
    for (a, b) in [
        (&star, back("x/*,[a:*]")),
        (&star, back("*,[a:kero.*]")),
        (&other_side, back("*,[a:*]")),
    ] {
        let roots = Roots::new(&[("g/shell/a", a), ("g/shell/b", &b)]);
        let traced = roots.trace(&sakura("p/*,[a:*]"));
        assert_eq!(traced.lenders.len(), 3, "{a}{b}");
        assert!(traced.loops.is_empty(), "{a}{b}");
    }
}

fn names(traced: &Traced) -> Vec<Vec<&str>> {
    let name = |&at: &usize| traced.lenders[at].name.shell();
    traced
        .loops
        .iter()
        .map(|l| l.iter().map(name).collect())
        .collect()
}

#[test]
fn nothing_is_written_under_the_lenders() {
    let roots = Roots::new(&[
        ("g/shell/a", &(faces(&[1]) + &sakura("*,[b:*]\nn,[gone:1]"))),
        ("g/shell/b", &faces(&[1])),
    ]);
    let before = roots.listing();
    let traced = roots.trace(&sakura("x/*,[a:*]\ny,[h/none:1]"));
    assert_eq!(traced.shells.len(), 2);
    assert_eq!(roots.listing(), before);
}

#[test]
fn one_folder_and_side_take_one_place_per_borrower_in_any_spelling() {
    let a = faces(&[1]) + &sakura("n,[b:1,g/b:1]");
    let roots = Roots::new(&[("g/shell/a", &a), ("g/shell/b", &faces(&[1]))]);
    let traced = roots.trace(&sakura("x,[a:1,g/a:1,A:1,a:kero.1,b:1]\ny/*,[a:*]"));
    let keys: Vec<_> = traced
        .lenders
        .iter()
        .map(|l| {
            let found = l.found.as_ref().expect("読めた相手");
            (l.borrower.clone(), found.located.key.clone(), l.side)
        })
        .collect();
    let distinct: BTreeSet<_> = keys.iter().collect();
    assert_eq!((keys.len(), distinct.len()), (4, 4), "{keys:?}");
}
