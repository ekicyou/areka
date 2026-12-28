//! 根の並びで探す口が、根を求める時と、相手ごとの答えの決定論テスト。

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use areka_ghost::BasewareRoot;
use areka_ghost::catalog_roots::{Aliases, ShellAlias, same_root};
use temp_path_kit::TempPath;

use super::*;

/// 根 `a` と、ゴースト `emo2`（借りる側）・`other`。
struct Fixture {
    _tmp: TempPath,
    a: PathBuf,
    emo2: PathBuf,
    other: PathBuf,
    aliased: PathBuf,
    locator: RootsShellLocator,
    asked: Arc<AtomicUsize>,
}

fn put(dir: PathBuf) -> PathBuf {
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("descript.txt"), "name,N").unwrap();
    dir
}

fn put_shell(base: &Path, folder: &str) -> PathBuf {
    put(base.join("shell").join(folder))
}

fn fixture(label: &str) -> Fixture {
    let tmp = TempPath::under_target(label);
    let a = tmp.child("a");
    let ghost = |folder: &str| {
        let dir = a.join("ghost").join(folder);
        put(dir.join("ghost").join("master"));
        dir
    };
    let (emo2, other) = (ghost("emo2"), ghost("other"));
    let aliased = put_shell(&tmp.child("work"), "aliased");
    let roots = BasewareRoots::new(vec![BasewareRoot::new(a.clone())]).with_aliases(Aliases {
        shells: vec![ShellAlias {
            ghost: "emo2".to_owned(),
            dir: aliased.clone(),
        }],
        ..Aliases::default()
    });
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    Fixture {
        _tmp: tmp,
        a,
        emo2,
        other,
        aliased,
        locator: RootsShellLocator::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
            roots
        }),
        asked,
    }
}

impl Fixture {
    fn locate(&self, home: &ShellHome, name: &str) -> Result<LocatedShell, LocateMiss> {
        self.locator.locate(home, &LenderName::new(name).unwrap())
    }

    #[track_caller]
    fn assert_located(
        &self,
        home: &ShellHome,
        name: &str,
        (dir, tier, lender_home): (&Path, LentTier, &ShellHome),
    ) {
        let got = self.locate(home, name).expect("見つかる");
        assert_eq!(
            (got.dir.as_path(), got.tier, &got.home),
            (dir, tier, lender_home)
        );
        // 出すシェル自身の字と比べて、同じフォルダと分かる。
        assert_eq!(got.key, self.locator.own_home(&self.emo2, dir).0);
    }
}

#[test]
fn roots_are_resolved_at_the_first_question_and_only_once() {
    let f = fixture("runtime-shell-locator-lazy");
    let home = ShellHome::Ghost(f.emo2.clone());
    let asked = || f.asked.load(Ordering::Relaxed);
    assert_eq!(asked(), 0);

    f.locate(&home, "aliased").unwrap();
    assert_eq!(asked(), 1);
    f.locate(&home, "gone").unwrap_err();
    f.locator.own_home(&f.emo2, &f.aliased);
    assert_eq!(asked(), 1);
}

#[test]
fn each_tier_answers_its_folder_and_the_home_of_the_lender() {
    let f = fixture("runtime-shell-locator-tiers");
    let inner = put_shell(&f.emo2, "inner");
    let foreign = put_shell(&f.other, "foreign");
    let shared = put_shell(&f.a, "shared");
    let emo2 = ShellHome::Ghost(f.emo2.clone());
    let other = ShellHome::Ghost(f.other.clone());

    f.assert_located(&emo2, "aliased", (&f.aliased, LentTier::Alias, &emo2));
    f.assert_located(&emo2, "INNER", (&inner, LentTier::Home, &emo2));
    f.assert_located(
        &emo2,
        "shared",
        (&shared, LentTier::Shared, &ShellHome::Shared),
    );
    f.assert_located(
        &emo2,
        "other/foreign",
        (&foreign, LentTier::OtherGhost, &other),
    );
}

#[test]
fn the_home_of_a_lender_is_where_its_own_lenders_are_searched() {
    let f = fixture("runtime-shell-locator-nested");
    put_shell(&f.other, "foreign");
    put_shell(&f.a, "shared");
    let base = put_shell(&f.other, "base");
    let emo2 = ShellHome::Ghost(f.emo2.clone());
    assert_eq!(f.locate(&emo2, "base").unwrap_err().reason, "no_shell");

    let foreign = f.locate(&emo2, "other/foreign").unwrap().home;
    f.assert_located(&foreign, "base", (&base, LentTier::Home, &foreign));
    let shared = f.locate(&emo2, "shared").unwrap().home;
    assert_eq!(f.locate(&shared, "aliased").unwrap_err().reason, "no_shell");
}

#[test]
fn a_miss_names_the_searched_folders_and_the_reason() {
    let f = fixture("runtime-shell-locator-miss");
    let home = ShellHome::Ghost(f.emo2.clone());
    let own = f.emo2.join("shell");
    std::fs::create_dir_all(own.join("bare")).unwrap();
    std::fs::create_dir_all(f.a.join("shell")).unwrap();

    for (name, searched, reason) in [
        ("gone", vec![own.clone(), f.a.join("shell")], "no_shell"),
        ("bare", vec![own], "no_descript"),
        ("nobody/dress", vec![f.a.join("ghost")], "no_ghost"),
        ("other/dress", vec![f.other.join("shell")], "no_shell"),
    ] {
        assert_eq!(
            f.locate(&home, name),
            Err(LocateMiss { searched, reason }),
            "{name}"
        );
    }
}

#[test]
fn the_own_home_follows_where_the_shell_is() {
    let f = fixture("runtime-shell-locator-own");
    let inner = put_shell(&f.emo2, "inner");
    let shared = put_shell(&f.a, "shared");
    let home = |shell: &Path| f.locator.own_home(&f.emo2, shell).1;

    assert_eq!(home(&inner), ShellHome::Ghost(f.emo2.clone()));
    assert_eq!(home(&f.aliased), ShellHome::Ghost(f.emo2.clone()));
    assert_eq!(home(&shared), ShellHome::Shared);

    let respelled = PathBuf::from(format!("{}\\", inner.display().to_string().to_uppercase()));
    assert!(same_root(&inner, &respelled));
    let key = |shell: &Path| f.locator.own_home(&f.emo2, shell).0;
    assert_eq!(key(&inner), key(&respelled));
    assert_ne!(key(&inner), key(&shared));
}
