//! 借りる相手のフォルダを探す順と、止まり方の決定論テスト。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use temp_path_kit::TempPath;

use super::{
    FoundLender, LenderHome, LenderMiss, LenderMissReason, LenderTier, find_lender, lender_home,
};
use crate::catalog::BasewareRoot;
use crate::catalog::test_support::{put, put_ghost_in, two_roots};
use crate::catalog_roots::{Aliases, BasewareRoots, ShellAlias};

/// 根 `a`・`b` と、`a` のゴースト `emo2`（借りる側）・`b` のゴースト `Other`・エイリアスの置き場 `work`。
struct Fixture {
    tmp: TempPath,
    a: PathBuf,
    b: PathBuf,
    emo2: PathBuf,
    other: PathBuf,
    work: PathBuf,
    roots: BasewareRoots,
}

fn fixture(label: &str) -> Fixture {
    let (tmp, a, b, roots) = two_roots(label);
    Fixture {
        emo2: put_ghost_in(&a.join("ghost"), "emo2", "name,E"),
        other: put_ghost_in(&b.join("ghost"), "Other", "name,O"),
        work: tmp.child("work"),
        tmp,
        a,
        b,
        roots,
    }
}

impl Fixture {
    fn home(&self) -> LenderHome {
        LenderHome::Ghost(self.emo2.clone())
    }

    fn alias_shells(&mut self, rows: &[(&str, &Path)]) {
        let mut aliases = self.roots.aliases().clone();
        aliases.shells = rows
            .iter()
            .map(|(ghost, dir)| ShellAlias {
                ghost: ghost.to_string(),
                dir: dir.to_path_buf(),
            })
            .collect();
        self.roots = self.roots.clone().with_aliases(aliases);
    }

    /// 探す前後で、フォルダの一覧と中身が変わらないことも確かめる。
    fn find(
        &self,
        home: &LenderHome,
        ghost: Option<&str>,
        shell: &str,
    ) -> Result<FoundLender, LenderMiss> {
        let before = contents(self.tmp.path());
        let got = find_lender(&self.roots, home, ghost, shell);
        assert_eq!(contents(self.tmp.path()), before);
        got
    }
}

/// `dir` の下の全部のフォルダ（`None`）とファイルの中身。
fn contents(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut all = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all.extend(contents(&path));
            all.insert(path, None);
        } else {
            let body = std::fs::read(&path).unwrap();
            all.insert(path, Some(body));
        }
    }
    all
}

/// `<base>/shell/<folder>/descript.txt` を置き、シェルのフォルダを返す。
fn put_shell(base: &Path, folder: &str) -> PathBuf {
    let dir = base.join("shell").join(folder);
    put(&dir.join("descript.txt"), "name,名前\r\nid,Identifier");
    dir
}

/// `descript.txt` の無い `<base>/shell/<folder>`。
fn put_bare(base: &Path, folder: &str) {
    put(&base.join("shell").join(folder).join("surfaces.txt"), "");
}

#[track_caller]
fn assert_found(
    got: Result<FoundLender, LenderMiss>,
    dir: &Path,
    tier: LenderTier,
    home: LenderHome,
) {
    let got = got.expect("見つかる");
    assert_eq!((got.entry.dir.as_path(), got.tier), (dir, tier));
    assert_eq!(got.home, home);
}

fn miss<const N: usize>(
    searched: [PathBuf; N],
    reason: LenderMissReason,
) -> Result<FoundLender, LenderMiss> {
    Err(LenderMiss {
        searched: searched.to_vec(),
        reason,
    })
}

#[test]
fn a_shell_name_is_looked_up_in_the_alias_then_the_ghost_then_the_shared_store() {
    let mut f = fixture("catalog-lender-order");
    let lower = put_shell(&f.b, "dress");
    assert_found(
        f.find(&f.home(), None, "dress"),
        &lower,
        LenderTier::Shared,
        LenderHome::Shared,
    );
    let upper = put_shell(&f.a, "dress");
    assert_found(
        f.find(&f.home(), None, "dress"),
        &upper,
        LenderTier::Shared,
        LenderHome::Shared,
    );
    let inner = put_shell(&f.emo2, "dress");
    assert_found(
        f.find(&f.home(), None, "dress"),
        &inner,
        LenderTier::Home,
        f.home(),
    );
    let alias = put_shell(&f.work, "dress");
    f.alias_shells(&[("other", &alias)]);
    assert_found(
        f.find(&f.home(), None, "dress"),
        &inner,
        LenderTier::Home,
        f.home(),
    );
    f.alias_shells(&[("EMO2", &alias)]);
    assert_found(
        f.find(&f.home(), None, "dress"),
        &alias,
        LenderTier::Alias,
        f.home(),
    );
}

#[test]
fn a_shell_that_only_another_ghost_has_is_not_found_by_its_shell_name() {
    let f = fixture("catalog-lender-other-only");
    put_shell(&f.other, "dress");
    let shared = [f.a.join("shell"), f.b.join("shell")];

    let [a, b] = shared.clone();
    assert_eq!(
        f.find(&f.home(), None, "dress"),
        miss([f.emo2.join("shell"), a, b], LenderMissReason::NoShell)
    );
    assert_eq!(
        f.find(&LenderHome::Shared, None, "dress"),
        miss(shared, LenderMissReason::NoShell)
    );
}

#[test]
fn a_shared_composite_shell_looks_only_into_the_shared_store() {
    let mut f = fixture("catalog-lender-shared");
    put_shell(&f.emo2, "dress");
    let alias = put_shell(&f.work, "dress");
    f.alias_shells(&[("emo2", &alias)]);
    let stores = [f.a.join("shell"), f.b.join("shell")];
    assert_eq!(
        f.find(&LenderHome::Shared, None, "dress"),
        miss(stores, LenderMissReason::NoShell)
    );

    let shared = put_shell(&f.b, "dress");
    assert_found(
        f.find(&LenderHome::Shared, None, "dress"),
        &shared,
        LenderTier::Shared,
        LenderHome::Shared,
    );
}

#[test]
fn a_named_ghost_is_searched_alias_first_and_never_beyond_itself() {
    let mut f = fixture("catalog-lender-named");
    let foreign = put_shell(&f.work.join("foreign"), "dress");
    f.alias_shells(&[("emo2", &foreign)]);
    put_shell(&f.emo2, "dress");
    put_shell(&f.a, "dress");
    for home in [f.home(), LenderHome::Shared] {
        assert_eq!(
            f.find(&home, Some("other"), "dress"),
            miss([f.other.join("shell")], LenderMissReason::NoShell)
        );
    }

    let inner = put_shell(&f.other, "dress");
    for home in [f.home(), LenderHome::Shared] {
        assert_found(
            f.find(&home, Some("other"), "dress"),
            &inner,
            LenderTier::OtherGhost,
            LenderHome::Ghost(f.other.clone()),
        );
    }

    let alias = put_shell(&f.work, "dress");
    f.alias_shells(&[("emo2", &foreign), ("other", &alias)]);
    assert_found(
        f.find(&f.home(), Some("other"), "dress"),
        &alias,
        LenderTier::Alias,
        LenderHome::Ghost(f.other.clone()),
    );
}

#[test]
fn naming_the_ghost_the_composite_shell_is_in_answers_its_own_home() {
    let f = fixture("catalog-lender-own-name");
    let inner = put_shell(&f.emo2, "dress");

    assert_found(
        f.find(&f.home(), Some("EMO2"), "dress"),
        &inner,
        LenderTier::Home,
        f.home(),
    );
}

#[test]
fn a_ghost_name_uses_the_ghost_alias_before_the_roots_and_upper_roots_first() {
    let mut f = fixture("catalog-lender-ghost-alias");
    put_shell(&f.other, "dress");
    let upper = put_ghost_in(&f.a.join("ghost"), "other", "name,Upper");
    let upper_dress = put_shell(&upper, "dress");
    assert_found(
        f.find(&f.home(), Some("other"), "dress"),
        &upper_dress,
        LenderTier::OtherGhost,
        LenderHome::Ghost(upper),
    );

    let alias = put_ghost_in(&f.work, "OTHER", "name,Alias");
    f.roots = f.roots.clone().with_aliases(Aliases {
        ghosts: vec![alias.clone()],
        ..Aliases::default()
    });
    assert_eq!(
        f.find(&f.home(), Some("other"), "dress"),
        miss([alias.join("shell")], LenderMissReason::NoShell)
    );
    let alias_dress = put_shell(&alias, "dress");
    assert_found(
        f.find(&f.home(), Some("other"), "dress"),
        &alias_dress,
        LenderTier::OtherGhost,
        LenderHome::Ghost(alias),
    );
}

#[test]
fn an_unknown_ghost_is_reported_with_the_ghost_stores() {
    let f = fixture("catalog-lender-no-ghost");
    put_shell(&f.emo2, "dress");

    // `descript.txt` の `name` では引けない。
    for ghost in ["ghost9", "O"] {
        assert_eq!(
            f.find(&f.home(), Some(ghost), "dress"),
            miss(
                [f.a.join("ghost"), f.b.join("ghost")],
                LenderMissReason::NoGhost
            )
        );
    }
}

#[test]
fn a_folder_without_descript_stops_the_search_at_its_tier() {
    let f = fixture("catalog-lender-bare");
    put_shell(&f.b, "dress");
    put_bare(&f.emo2, "Dress");
    put_bare(&f.other, "dress");

    assert_eq!(
        f.find(&f.home(), None, "dress"),
        miss([f.emo2.join("shell")], LenderMissReason::NoDescript)
    );
    assert_eq!(
        f.find(&f.home(), Some("other"), "dress"),
        miss([f.other.join("shell")], LenderMissReason::NoDescript)
    );

    put_bare(&f.a, "bare");
    assert_eq!(
        f.find(&LenderHome::Shared, None, "BARE"),
        miss(
            [f.a.join("shell"), f.b.join("shell")],
            LenderMissReason::NoDescript
        )
    );
}

#[test]
fn an_alias_whose_folder_has_no_descript_lets_the_next_step_answer() {
    let mut f = fixture("catalog-lender-bare-alias");
    put_bare(&f.work, "dress");
    let alias = f.work.join("shell").join("dress");
    f.alias_shells(&[("emo2", &alias)]);
    let shared = put_shell(&f.a, "dress");
    assert_found(
        f.find(&f.home(), None, "dress"),
        &shared,
        LenderTier::Shared,
        LenderHome::Shared,
    );

    let inner = put_shell(&f.emo2, "dress");
    assert_found(
        f.find(&f.home(), None, "dress"),
        &inner,
        LenderTier::Home,
        f.home(),
    );
}

#[test]
fn an_unreadable_folder_in_an_upper_shared_store_does_not_hide_a_lower_one() {
    let f = fixture("catalog-lender-bare-upper");
    put_bare(&f.a, "dress");
    let lower = put_shell(&f.b, "dress");

    for home in [f.home(), LenderHome::Shared] {
        assert_found(
            f.find(&home, None, "dress"),
            &lower,
            LenderTier::Shared,
            LenderHome::Shared,
        );
    }
}

#[test]
fn folder_names_ignore_case_and_descript_names_do_not_count() {
    let f = fixture("catalog-lender-names");
    let inner = put_shell(&f.emo2, "Dress");
    let shared = put_shell(&f.a, "Coat");
    let other = put_shell(&f.other, "Hat");

    let dir = |ghost, shell| {
        let found = f.find(&f.home(), ghost, shell).ok()?;
        Some(found.entry.dir)
    };
    assert_eq!(dir(None, "dRESS"), Some(inner));
    assert_eq!(dir(None, "cOAT"), Some(shared));
    assert_eq!(dir(Some("oTHER"), "hAT"), Some(other));
    for written in ["名前", "Identifier"] {
        assert_eq!(dir(None, written), None);
        assert_eq!(dir(Some("other"), written), None);
    }
}

#[test]
fn shells_hidden_from_the_menu_can_be_borrowed_at_every_tier() {
    let mut f = fixture("catalog-lender-hidden");
    let inner = put_shell(&f.emo2, "inner");
    let shared = put_shell(&f.a, "shared");
    let alias = put_shell(&f.work, "alias");
    let other = put_shell(&f.other, "other");
    for dir in [&inner, &shared, &alias, &other] {
        put(&dir.join("descript.txt"), "name,H\r\nmenu,hidden");
    }
    f.alias_shells(&[("emo2", &alias)]);

    for (ghost, shell, dir) in [
        (None, "inner", inner),
        (None, "shared", shared),
        (None, "alias", alias),
        (Some("other"), "other", other),
    ] {
        assert_eq!(f.find(&f.home(), ghost, shell).unwrap().entry.dir, dir);
    }
}

#[test]
fn stores_that_hold_no_shared_shells_are_not_named_as_searched() {
    let mut f = fixture("catalog-lender-stores");
    let temporary = f.tmp.child("t");
    put_shell(&temporary, "dress");
    f.roots = BasewareRoots::new(vec![
        BasewareRoot::temporary(temporary),
        BasewareRoot::new(f.a.clone()),
        BasewareRoot::new(f.tmp.child("gone")),
    ]);

    assert_eq!(
        f.find(&LenderHome::Shared, None, "dress"),
        miss([f.a.join("shell")], LenderMissReason::NoShell)
    );
}

#[test]
fn the_home_is_the_ghost_for_inner_and_aliased_shells_and_shared_otherwise() {
    let mut f = fixture("catalog-lender-home");
    let inner = put_shell(&f.emo2, "inner");
    let shared = put_shell(&f.a, "shared");
    let alias = put_shell(&f.work, "alias");
    f.alias_shells(&[("emo2", &alias)]);

    let home = |shell: &Path| lender_home(&f.roots, &f.emo2, shell);
    assert_eq!(home(&inner), f.home());
    assert_eq!(home(&alias), f.home());
    assert_eq!(home(&shared), LenderHome::Shared);
}
