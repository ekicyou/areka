//! 最上位のシェルを含む切替先の解決の決定論テスト。
//!
//! 確かめること: 名前の照合の段の順・識別子で引けないこと・`random` が最上位を選ばないこと・
//! 最上位へ入れたシェルの `lastinstalled` がどのゴーストでも当たり、隠れているときは当たらないこと。

use std::fs;
use std::path::PathBuf;

use areka_ghost::{Aliases, ShellAlias};
use temp_path_kit::TempPath;

use super::*;

const NO_MEMO: Result<&InstalledSkin, NotFoundReason> = Err(NotFoundReason::LastInstalledNone);

fn never(_: usize) -> usize {
    panic!("乱数は引かない")
}

fn by_name(name: &str) -> SkinSpec {
    SkinSpec::Name(name.to_owned())
}

fn write_descript(dir: &Path, body: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join("descript.txt"),
        format!("charset,UTF-8\r\n{body}\r\n"),
    )
    .unwrap();
}

/// 中のシェル `master`（通常）だけを持つゴースト `A`・`B` と、最上位の `dress`（`master`）・
/// `hat`（通常）・`scarf`（`hat`）を持つ根。
fn plant() -> (TempPath, BasewareRoots) {
    let temp = TempPath::under_target("areka-shared-shell-resolve");
    for ghost in ["A", "B"] {
        write_descript(&shell_dir(&temp, ghost, "master"), "name,通常");
    }
    write_descript(&shared_dir(&temp, "dress"), "name,master\r\nid,dress-id");
    write_descript(&shared_dir(&temp, "hat"), "name,通常");
    write_descript(&shared_dir(&temp, "scarf"), "name,hat");
    let roots = BasewareRoots::single(temp.path().to_path_buf());
    (temp, roots)
}

fn ghost_dir(temp: &TempPath, ghost: &str) -> PathBuf {
    temp.path().join("ghost").join(ghost)
}

fn shell_dir(temp: &TempPath, ghost: &str, folder: &str) -> PathBuf {
    ghost_dir(temp, ghost).join("shell").join(folder)
}

fn shared_dir(temp: &TempPath, folder: &str) -> PathBuf {
    temp.path().join("shell").join(folder)
}

/// 最上位でない候補の `name` → フォルダ名の後に、最上位の `name` → フォルダ名を見る。
#[test]
fn a_name_is_matched_tier_by_tier() {
    let (temp, roots) = plant();
    let dev = temp.path().join("dev").join("wip");
    write_descript(&dev, "name,scarf");
    let roots = roots.with_aliases(Aliases {
        shells: vec![ShellAlias {
            ghost: "A".to_owned(),
            dir: dev.clone(),
        }],
        ..Default::default()
    });
    let cands = shell_candidates_in(&roots, &ghost_dir(&temp, "A"));
    let marks: Vec<(&str, bool)> = cands
        .iter()
        .map(|c| (c.folder.as_str(), c.shared))
        .collect();
    assert_eq!(
        marks,
        [
            ("master", false),
            ("wip", false),
            ("dress", true),
            ("hat", true),
            ("scarf", true),
        ]
    );

    let dir = |spec: SkinSpec| {
        resolve_skin_target(&cands, &spec, Some("master"), NO_MEMO, never).map(|c| c.dir)
    };
    let master = shell_dir(&temp, "A", "master");
    assert_eq!(
        dir(by_name("master")),
        Ok(master.clone()),
        "最上位の name より中のフォルダ名"
    );
    assert_eq!(dir(by_name("通常")), Ok(master), "同じ name は中");
    assert_eq!(dir(by_name("scarf")), Ok(dev), "エイリアスも最上位より先");
    assert_eq!(
        dir(by_name("hat")),
        Ok(shared_dir(&temp, "scarf")),
        "最上位の中では name が先"
    );
    assert_eq!(dir(by_name("DRESS")), Ok(shared_dir(&temp, "dress")));
    assert_eq!(
        dir(SkinSpec::Folder("hat".to_owned())),
        Ok(shared_dir(&temp, "hat")),
        "フォルダの名指しは name を見ない"
    );
    assert_eq!(
        dir(by_name("dress-id")),
        Err(NotFoundReason::NoMatch),
        "識別子では引けない"
    );
}

/// `random` は最上位を候補に入れない。ほかに候補が無ければ、最上位でも今のシェルを返す。
#[test]
fn random_never_picks_another_shared_shell() {
    let (temp, roots) = plant();
    let ghost = ghost_dir(&temp, "A");
    let random = |roots: &BasewareRoots, current: &str, count: usize| {
        let cands = shell_candidates_in(roots, &ghost);
        resolve_skin_target(&cands, &by_name("random"), Some(current), NO_MEMO, |n| {
            assert_eq!(n, count);
            n - 1
        })
        .map(|c| c.dir)
    };
    assert_eq!(
        random(&roots, "master", 0),
        Ok(shell_dir(&temp, "A", "master")),
        "最上位しか残らなければ今のもの"
    );
    assert_eq!(
        random(&roots, "dress", 1),
        Ok(shell_dir(&temp, "A", "master"))
    );

    fs::remove_dir_all(shell_dir(&temp, "A", "master")).unwrap();
    assert_eq!(random(&roots, "dress", 0), Ok(shared_dir(&temp, "dress")));
}

/// 控えを入口と同じ順（控え → 解決）で解く。
fn lastinstalled(
    world: &World,
    roots: &BasewareRoots,
    ghost: &Path,
) -> Result<PathBuf, NotFoundReason> {
    let installed = installed_for(world, SkinKind::Shell, ghost);
    resolve_skin_target(
        &shell_candidates_in(roots, ghost),
        &by_name("lastinstalled"),
        Some("master"),
        installed.as_ref().map_err(|e| *e),
        never,
    )
    .map(|c| c.dir)
}

/// 最上位へ入れたシェルはどのゴーストでも相手になり、隠れているゴーストでだけ該当なしになる。
#[test]
fn a_shared_install_is_lastinstalled_for_every_ghost_that_can_see_it() {
    let (temp, roots) = plant();
    let (a, b) = (ghost_dir(&temp, "A"), ghost_dir(&temp, "B"));
    let mut world = World::new();
    record_installed_shell(&mut world, None, "Dress".to_owned());
    let dress = shared_dir(&temp, "dress");
    assert_eq!(lastinstalled(&world, &roots, &a), Ok(dress.clone()));
    assert_eq!(lastinstalled(&world, &roots, &b), Ok(dress.clone()));

    write_descript(&shell_dir(&temp, "A", "dress"), "name,中の服");
    assert_eq!(
        lastinstalled(&world, &roots, &a),
        Err(NotFoundReason::LastInstalledHidden),
        "中の同じ名前に隠れている"
    );
    assert_eq!(lastinstalled(&world, &roots, &b), Ok(dress));

    let dev = temp.path().join("dev").join("dress");
    write_descript(&dev, "name,開発の服");
    let aliased = roots.clone().with_aliases(Aliases {
        shells: vec![ShellAlias {
            ghost: "B".to_owned(),
            dir: dev,
        }],
        ..Default::default()
    });
    assert_eq!(
        lastinstalled(&world, &aliased, &b),
        Err(NotFoundReason::LastInstalledHidden),
        "エイリアスに隠れている"
    );

    record_installed_shell(&mut world, None, "gone".to_owned());
    assert_eq!(
        lastinstalled(&world, &roots, &b),
        Err(NotFoundReason::LastInstalledMissing)
    );
}

/// ゴーストへ入れたシェルの控えは、同じフォルダ名の最上位のシェルを相手にしない。
#[test]
fn a_ghost_install_is_not_answered_by_a_shared_shell() {
    let (temp, roots) = plant();
    let a = ghost_dir(&temp, "A");
    let mut world = World::new();
    record_installed_shell(&mut world, Some("A".to_owned()), "dress".to_owned());
    assert_eq!(
        lastinstalled(&world, &roots, &a),
        Err(NotFoundReason::LastInstalledHidden)
    );

    let inner = shell_dir(&temp, "A", "dress");
    write_descript(&inner, "name,中の服");
    assert_eq!(lastinstalled(&world, &roots, &a), Ok(inner));
}
