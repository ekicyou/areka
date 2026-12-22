//! 最上位のシェルの更新の決定論テスト。
//!
//! 窓口の対象の解決から本物のスレッド `update`（手続き・エンジン）までを通し、取得口だけを偽物にする。
//! 確かめること: 今のシェルと `updateother` の名前で最上位のシェルが更新される・配布物のシェルは
//! 書ける根の写しが更新され元が変わらない・`homeurl` の無いシェルは写さず飛ばす・エイリアスと重なる
//! シェル（ジャンクションの先・写し先・待つ間にできた物）は 1 バイトも書かずに断る。

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use areka_ghost::{Aliases, BasewareRoot, BasewareRoots, ShellAlias};
use areka_kanade::online::OnlineCounter;
use areka_kanade::resources::ResourceOutcome;
use areka_kanade::{KanadeMsg, RaiseOutcome};
use areka_runtime::spine::{Progress, join_bounded, wait_recv};
use temp_path_kit::TempPath;

use super::*;
use crate::install::fetch_url_test_support::FakeFetch;
use crate::session_tests::{junction, tree, write_descript};
use crate::update::{SummaryKind, UpdateOrder};

const HOMEURL: &str = "https://example.invalid/dress/";
/// 配る 1 ファイルとその本文・MD5。
const FILE: &str = "update-probe.txt";
const BODY: &[u8] = b"hello";
const BODY_MD5: &str = "5d41402abc4b2a76b9719d911017c592";

/// `<根>/shell/dress`（名前 `Dress`・更新先あり）。
fn put_dress(root: &Path) -> PathBuf {
    let dir = root.join("shell").join("dress");
    write_descript(&dir, &format!("name,Dress\r\nhomeurl,{HOMEURL}"));
    dir
}

/// ゴースト `emo` が最上位のシェル `shell` を使っている所。
fn wearing(roots: Vec<BasewareRoot>, ghost_dir: PathBuf, shell: &Path) -> Here {
    write_descript(&ghost_dir.join("ghost").join("master"), "name,Emo");
    Here {
        roots: BasewareRoots::new(roots),
        balloon_dir: ghost_dir.join("no-balloon"),
        ghost_dir,
        ghost_name: None,
        shell_dir: Some(shell.to_path_buf()),
    }
}

/// 書ける根 `user`・実行ファイルの隣 `exe` と、`exe` の `dress` を使うゴースト。
fn bundled(tmp: &TempPath) -> (PathBuf, PathBuf, Here) {
    let (user, exe) = (tmp.child("user"), tmp.child("exe"));
    std::fs::create_dir_all(&user).expect("書ける根");
    let shell = put_dress(&exe);
    let roots = vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ];
    let here = wearing(roots, user.join("ghost").join("emo"), &shell);
    (user, exe, here)
}

fn with_shell_alias(mut here: Here, dir: &Path) -> Here {
    here.roots = here.roots.clone().with_aliases(Aliases {
        shells: vec![ShellAlias {
            ghost: "other".to_owned(),
            dir: dir.to_path_buf(),
        }],
        ..Aliases::default()
    });
    here
}

fn current() -> RawUpdateRequest {
    RawUpdateRequest::Current(vec![TargetKind::Shell])
}

fn other(names: &[&str]) -> RawUpdateRequest {
    let named = |name: &&str| (TargetKind::Shell, (*name).to_owned());
    RawUpdateRequest::Other(names.iter().map(named).collect())
}

/// 要求を解いて背景スレッドで 1 件回し、送られたイベントの名前と Reference を返す。`before_reply` は、
/// 照会（`resources`）とイベントに答える前に毎回呼ぶ。
fn update(
    here: &Here,
    raw: &RawUpdateRequest,
    exe_dir: Option<&Path>,
    mut before_reply: impl FnMut(&str),
) -> Vec<(String, Vec<String>)> {
    static UNOBSERVED: OnlineCounter = OnlineCounter::new();
    let manifest = format!("{FILE}\x01{BODY_MD5}\r\n");
    let site = FakeFetch::new()
        .serve(&format!("{HOMEURL}updates2.dau"), manifest.as_bytes())
        .serve(&format!("{HOMEURL}{FILE}"), BODY);
    let (desk, asks) = waking_channel();
    let (jobs, handle) = spawn_worker(desk, Arc::default(), site.maker(), &UNOBSERVED);
    let (kanade, rx) = mpsc::channel();
    jobs.send(UpdateJob {
        order: UpdateOrder {
            targets: resolve(here, raw),
            reason: UpdateReason::Script,
            summary: SummaryKind::ResultEx,
            ghost_dir: here.ghost_dir.clone(),
            ghost_folder: Some("emo".to_owned()),
            seat: GhostSeatId::FIRST,
        },
        kanade,
        roots: here.roots.clone(),
        exe_dir: exe_dir.map(Path::to_path_buf),
    })
    .expect("仕事を渡す");
    drop(jobs);

    let mut events = Vec::new();
    // 依頼が終わると口ごと送出端が落ちる。
    while let Ok(msg) = wait_recv("kanade への送出", Progress::Unknown, &rx) {
        match msg {
            KanadeMsg::ResourceQuery { ids, reply } => {
                before_reply("resources");
                let answers = ids.into_iter().map(|id| (id, ResourceOutcome::NoContent));
                let _ = reply.send(answers.collect());
            }
            KanadeMsg::RaiseEvent {
                id,
                references,
                reply,
                ..
            } => {
                before_reply(&id);
                events.push((id, references));
                if let Some(reply) = reply {
                    let _ = reply.send(RaiseOutcome::NoReply);
                }
            }
            _ => panic!("照会とイベントだけが届く"),
        }
    }
    join_bounded("update", handle).expect("スレッドは終わる");
    assert!(
        asks.try_iter().any(|ask| ask == DeskAsk::OrderDone),
        "依頼を終える"
    );
    events
}

fn ids(events: &[(String, Vec<String>)]) -> Vec<&str> {
    events.iter().map(|(id, _)| id.as_str()).collect()
}

/// 始まりのイベントが載せたフォルダ。
fn begun(events: &[(String, Vec<String>)]) -> Vec<PathBuf> {
    events
        .iter()
        .filter(|(id, _)| id == "OnUpdateOtherBegin")
        .map(|(_, references)| PathBuf::from(&references[1]))
        .collect()
}

fn placed(dir: &Path) -> bool {
    std::fs::read(dir.join(FILE)).is_ok_and(|bytes| bytes == BODY)
}

/// 断りの一周: 始まり → `readonly` の失敗 → 総括だけで、進捗のイベントは無い。
fn assert_refused(events: &[(String, Vec<String>)], what: &str) {
    assert_eq!(
        ids(events),
        [
            "OnUpdateOtherBegin",
            "OnUpdateOtherFailure",
            "OnUpdateResultEx"
        ],
        "{what}"
    );
    assert_eq!(events[1].1[0], "readonly", "{what}");
}

#[test]
fn the_current_and_the_named_top_shell_are_updated() {
    for raw in [current(), other(&["Dress"])] {
        let tmp = TempPath::under_target("update-shared-shell");
        let shell = put_dress(tmp.path());
        let roots = vec![BasewareRoot::new(tmp.path().to_path_buf())];
        let here = wearing(roots, tmp.child("ghost").join("emo"), &shell);

        let events = update(&here, &raw, None, |_| {});

        assert_eq!(begun(&events), [shell.as_path()], "{raw:?}");
        assert!(
            ids(&events).contains(&"OnUpdateOtherComplete"),
            "{events:?}"
        );
        assert!(placed(&shell), "{raw:?}");
    }
}

#[test]
fn updateother_takes_the_shell_inside_the_ghost_before_the_top_one() {
    let tmp = TempPath::under_target("update-shared-shell-order");
    let shell = put_dress(tmp.path());
    let roots = vec![BasewareRoot::new(tmp.path().to_path_buf())];
    let here = wearing(roots, tmp.child("ghost").join("emo"), &shell);
    let inner = here.ghost_dir.join("shell").join("zzz");
    write_descript(&inner, &format!("name,Dress\r\nhomeurl,{HOMEURL}"));

    let events = update(&here, &other(&["Dress"]), None, |_| {});

    assert_eq!(begun(&events), [inner.as_path()]);
    assert!(placed(&inner) && !placed(&shell));
}

#[test]
fn a_bundled_top_shell_is_copied_and_only_the_copy_is_updated() {
    for raw in [current(), other(&["Dress"])] {
        let tmp = TempPath::under_target("update-shared-shell-copy");
        let (user, exe, here) = bundled(&tmp);
        let before = tree(&exe);

        let events = update(&here, &raw, Some(&exe), |_| {});

        let copy = user.join("shell").join("dress");
        assert_eq!(begun(&events), [copy.as_path()], "{raw:?}");
        assert!(placed(&copy), "{raw:?}");
        assert!(copy.join("descript.txt").is_file(), "元の中身も写る");
        assert_eq!(tree(&exe), before, "{raw:?}");
    }
}

#[test]
fn a_top_shell_without_homeurl_is_skipped_and_not_copied() {
    for raw in [current(), other(&["Dress"])] {
        let tmp = TempPath::under_target("update-shared-shell-no-homeurl");
        let (user, exe, here) = bundled(&tmp);
        write_descript(&exe.join("shell").join("dress"), "name,Dress");
        let before = tree(&exe);

        let events = update(&here, &raw, Some(&exe), |_| {});

        assert!(events.is_empty(), "{raw:?}: {events:?}");
        assert!(!user.join("shell").exists(), "{raw:?}");
        assert_eq!(tree(&exe), before);
    }
}

/// `<根>/shell/dress` がエイリアスのフォルダを指すジャンクションなら、書くとエイリアスの先が変わる。
#[test]
fn a_top_shell_that_is_a_junction_to_an_alias_is_refused_unwritten() {
    for raw in [current(), other(&["Dress"])] {
        let tmp = TempPath::under_target("update-shared-shell-junction");
        let dev = put_dress(&tmp.child("work"));
        let link = tmp.child("root").join("shell").join("dress");
        junction(&link, &dev);
        let roots = vec![BasewareRoot::new(tmp.child("root"))];
        let here = wearing(roots, tmp.child("root").join("ghost").join("emo"), &link);
        let here = with_shell_alias(here, &dev);
        let before = tree(&dev);

        let events = update(&here, &raw, None, |_| {});

        assert_refused(&events, &format!("{raw:?}"));
        assert_eq!(tree(&dev), before, "{raw:?}");
    }
}

#[test]
fn a_bundled_top_shell_whose_copy_would_land_in_an_alias_is_refused_unwritten() {
    let tmp = TempPath::under_target("update-shared-shell-copy-alias");
    let (user, exe, here) = bundled(&tmp);
    let dev = tmp.child("dev");
    write_descript(&dev, "name,Dev");
    junction(&user.join("shell"), &dev);
    let here = with_shell_alias(here, &dev);
    let before = (tree(&dev), tree(&exe));

    let events = update(&here, &current(), Some(&exe), |_| {});

    assert_refused(&events, "写し先");
    assert_eq!((tree(&dev), tree(&exe)), before);
}

/// 要求を解いた後、照会の答えや前の対象の更新を待つ間に、シェルのフォルダがエイリアスを指す
/// ジャンクションに替わる。
#[test]
fn a_junction_to_an_alias_made_while_waiting_is_still_refused() {
    for swap_at in ["resources", "OnUpdateOtherComplete"] {
        let tmp = TempPath::under_target("update-shared-shell-late-junction");
        let root = tmp.child("root");
        let first = root.join("shell").join("hat");
        write_descript(&first, &format!("name,Hat\r\nhomeurl,{HOMEURL}"));
        let shell = put_dress(&root);
        let dev = put_dress(&tmp.child("work"));
        let roots = vec![BasewareRoot::new(root.clone())];
        let here = wearing(roots, root.join("ghost").join("emo"), &shell);
        let here = with_shell_alias(here, &dev);
        let before = tree(&dev);

        let mut swapped = false;
        let events = update(&here, &other(&["Hat", "Dress"]), None, |id| {
            if id == swap_at && !std::mem::replace(&mut swapped, true) {
                std::fs::remove_dir_all(&shell).expect("元のシェルを除ける");
                junction(&shell, &dev);
            }
        });

        assert!(swapped && placed(&first), "{swap_at}: 前の対象は更新する");
        let at = events
            .iter()
            .rposition(|(id, _)| id == "OnUpdateOtherBegin")
            .expect("2 つ目の始まり");
        assert_eq!(begun(&events)[1], shell);
        assert_eq!(events[at + 1].0, "OnUpdateOtherFailure", "{swap_at}");
        assert_eq!(events[at + 1].1[0], "readonly", "{swap_at}");
        assert_eq!(tree(&dev), before, "{swap_at}");
    }
}
