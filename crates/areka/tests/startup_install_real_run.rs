//! 実機の `--install` の試験。
//!
//! `--install` は起動の前（根を解いた後・ゴーストを決める前）に入れる。
//! - emo2 の居る根に `--install <写し> --option callghost,deletesource`: 入れたゴーストが起動中・
//!   置き場に在る・写しが消えた・開始と終わり方と消去と callghost を選んだ記録・起動の後に起動の席から
//!   2 体目として呼んで起こした記録・呼ばれた席が起動の台詞を終えて呼んだ側へ `OnGhostCallComplete` を送った記録・
//!   呼ばれた席を `\-` で降ろした記録・最後の段で決まった既定のゴーストのバルーン（経路 `DefaultGhost`・`emo2-kakukaku`）。
//! - 空の根（既定のバルーンだけ）に `--install <写し>`: 入れたゴーストが起動中・置き場に在る・
//!   経路 `Only`・写しが残る。
//!
//! 写しは `target\test-roots` の下に、利用条件の無いゴーストの書庫（`konnoyayame.nar`）を写したもの
//! （窓口の既定 `AREKA_NO_ALERT=1` では利用条件つきの書庫は拒否になるため）。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    reason = "テストごとに使う名が違い、束縛を共有するため"
)]
#[path = "support/bindings.rs"]
mod bindings;
#[path = "real_screen/common.rs"]
mod common;

use common::copy_dir;
use real_run_kit::{EndedBy, Launch, RealRun};
use sample_ghost_kit::SampleRoot;
use temp_path_kit::TempPath;

/// 入れる書庫（`vendors/sample_ghost/` の利用条件の無いゴースト）。
const NAR: &str = "konnoyayame.nar";
/// 書庫の `install.txt` の `directory`。
const FOLDER: &str = "konnoyayame";
/// 書庫のゴーストの descript の `name`（`get_active_ghost_list` の綴り）。
const GHOST_NAME: &str = "はろーYAYAわーるど";
/// 根に置く既定のバルーン（配布物の `balloon\` と同じ名前の検体）。
const BALLOON: &str = "areka-balloon";
/// emo2 が同梱するバルーンのフォルダ名。
const DEFAULT_BALLOON: &str = "emo2-kakukaku";
/// 呼ばれた席が起動の台詞を終え、呼んだ側へ知らせた記録。
const CALL_COMPLETE: &str = "notice=\"OnGhostCallComplete\"";
/// 席を 1 つだけ降ろした記録。
const UNSEATED: &str = "event=\"seat_unseated\"";

/// `target\` の下に書庫の写しを作る（写しの置き場の取っ手と写しの道）。
fn archive_copy(dir: &str) -> (TempPath, PathBuf) {
    let copies = TempPath::under_target(dir);
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendors/sample_ghost")
        .join(NAR);
    let archive = copies.child(NAR);
    std::fs::copy(&source, &archive)
        .unwrap_or_else(|e| panic!("{} を写せません: {e}", source.display()));
    (copies, archive)
}

/// `event` の行のうち、欄の綴り `field` をすべて含む行があるか。
fn has_line(out: &str, event: &str, fields: &[&str]) -> bool {
    let event = format!("event=\"{event}\"");
    out.lines()
        .any(|l| l.contains(&event) && fields.iter().all(|f| l.contains(f)))
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_install_option_installs_calls_ghost_and_deletes_source() {
    let (_copies, archive) = archive_copy("startup-install");

    let root: Arc<Mutex<Option<PathBuf>>> = Arc::default();
    let seen = Arc::clone(&root);
    let mut run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::SampleRoot {
            name: "emo2".into(),
        })
        .arg("--install")
        .arg(&archive)
        .arg("--option")
        .arg("callghost,deletesource")
        .rust_log("info,areka_session::other_ghost_notice=debug")
        // 呼んだゴーストの起動の台詞（約 20 秒）を待ってから閉じるので、負荷の下でも保険の自動終了に掛からない幅を取る。
        .safety_exit(Duration::from_secs(150))
        .deadline(Duration::from_secs(120))
        .before_spawn(move |s| {
            *seen.lock().unwrap() = Some(s.root().to_path_buf());
        })
        .spawn();
    let root = root
        .lock()
        .unwrap()
        .clone()
        .expect("before_spawn で根を控えたはず");

    let reply = run
        .call_until("get_active_ghost_list", "{}", GHOST_NAME)
        .unwrap_or_else(|e| panic!("入れたゴーストが起動中になりません: {e}\n{}", run.output()));
    let installed = root.join("ghost").join(FOLDER);
    let installed_present = installed.join("ghost").join("master").is_dir();
    let archive_present = archive.exists();

    // 閉じる知らせ 1 回で降りるのは 1 席だけ。起動の台詞の前に降ろすと呼び出しの失敗になるので、
    // 呼んだ側への知らせを待ってから呼ばれた席を台本の `\-` で降ろし、残った emo2 を閉じる。
    run.wait_for(CALL_COMPLETE).unwrap_or_else(|e| {
        panic!(
            "OnGhostCallComplete の前に子が終わりました（{:?}）。\n{}",
            e.status,
            run.output()
        )
    });
    run.call_until(
        "sakurascript",
        &format!(r#"{{"script":"\\-","ghost_name":"{GHOST_NAME}"}}"#),
        "OK",
    )
    .unwrap_or_else(|e| panic!("呼ばれたゴーストへ \\- を流せません: {e}\n{}", run.output()));
    run.wait_for(UNSEATED).unwrap_or_else(|e| {
        panic!(
            "呼ばれたゴーストの席が降りる前に子が終わりました（{:?}）。\n{}",
            e.status,
            run.output()
        )
    });

    let ended = run.close();
    let out = run.output();
    let ctx = format!("--- get_active_ghost_list ---\n{}\n{out}", reply.text);

    assert_eq!(
        ended.by,
        EndedBy::UserClose,
        "利用者と同じ閉じ方で終わるはず。\n{ctx}"
    );
    assert!(
        installed_present,
        "置き場に {} が無い。\n{ctx}",
        installed.display()
    );
    assert!(
        !archive_present,
        "写し {} が消えていない。\n{ctx}",
        archive.display()
    );
    for (event, fields) in [
        (
            "startup_install_started",
            &["before_boot", "StartupArgs"][..],
        ),
        ("startup_install_done", &["before_boot", "installed"][..]),
        ("startup_source_deleted", &[NAR][..]),
        ("startup_callghost_chosen", &[FOLDER][..]),
        ("startup_callghost_requested", &[FOLDER][..]),
        ("ghost_call_booted", &[FOLDER][..]),
        ("other_ghost_notice_sent", &[CALL_COMPLETE][..]),
        ("seat_unseated", &[GHOST_NAME][..]),
        (
            "last_resort_balloon_used",
            &["route=DefaultGhost", DEFAULT_BALLOON, FOLDER][..],
        ),
    ] {
        assert!(
            has_line(&out, event, fields),
            "記録に {event}（{fields:?}）が無い。\n{ctx}"
        );
    }
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_install_option_into_empty_root_boots_the_only_ghost() {
    let (_copies, archive) = archive_copy("startup-install-empty");

    let balloon = SampleRoot::acquire(BALLOON).expect("areka-balloon は登記済みの検体");
    let balloon_dir = balloon.folder().to_path_buf();

    let root: Arc<Mutex<Option<PathBuf>>> = Arc::default();
    let seen = Arc::clone(&root);
    let mut run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        // 既定のゴーストが居ない空の根には最後の段が無いので、既定のバルーンを根へ写す。
        .launch(Launch::Empty)
        .arg("--install")
        .arg(&archive)
        .safety_exit(Duration::from_secs(90))
        .deadline(Duration::from_secs(90))
        .before_spawn(move |s| {
            let root = s.root();
            copy_dir(&balloon_dir, &root.join("balloon").join(BALLOON));
            *seen.lock().unwrap() = Some(root.to_path_buf());
        })
        .spawn();
    let root = root
        .lock()
        .unwrap()
        .clone()
        .expect("before_spawn で根を控えたはず");

    let reply = run
        .call_until("get_active_ghost_list", "{}", GHOST_NAME)
        .unwrap_or_else(|e| panic!("入れたゴーストが起動中になりません: {e}\n{}", run.output()));
    let installed = root.join("ghost").join(FOLDER);
    let installed_present = installed.join("ghost").join("master").is_dir();
    let archive_present = archive.exists();

    let ended = run.close();
    let out = run.output();
    let ctx = format!("--- get_active_ghost_list ---\n{}\n{out}", reply.text);

    assert_eq!(
        ended.by,
        EndedBy::UserClose,
        "利用者と同じ閉じ方で終わるはず。\n{ctx}"
    );
    assert!(
        installed_present,
        "置き場に {} が無い。\n{ctx}",
        installed.display()
    );
    // deletesource を付けないので写しは残る。
    assert!(
        archive_present,
        "写し {} が消えた。\n{ctx}",
        archive.display()
    );
    assert!(
        has_line(&out, "startup_install_done", &["before_boot", "installed"]),
        "記録に起動の前の startup_install_done が無い。\n{ctx}"
    );
    assert!(
        has_line(&out, "ghost_resolved", &["route=Only", FOLDER]),
        "起こすゴーストの経路が Only でない。\n{ctx}"
    );
}
