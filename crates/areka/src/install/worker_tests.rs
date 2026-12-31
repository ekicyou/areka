//! 背景のスレッドの口の決定論テスト。
//!
//! 窓口の代わりに素の受信端で頼みを受けて答える。確かめること: kanade の結果 5 値と返信端の
//! 切断の写し（「定常でない」は送り直しの印つきで 2 回目の頼みが来る）・窓口が居ないときの
//! 閉じた扱い・門が閉じていれば宛先に 1 バイトも書かずに「入らなかった」・スレッドが依頼を
//! 1 件走らせて終わりを知らせる。
//!
//! 本番の道筋は、切替の土台（[`SwitchRig`]）の上で本物の窓口・kanade・背景のスレッド・口を通し、
//! 締めの知らせの列（`OnInstallCompleteEx` の応えで旧仕様へ続くか）と切替の要求が 0 件であることを
//! 偽の SHIORI に届いた列で確かめる。
//!
//! 実時間の待ちに依らない: 口は返信端の受け取りで、窓口の代わりは受信端の受け取りで揃える。

use areka_placement::seat::SeatMapForTest as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread;

use areka_kanade::RaiseOutcome;
use areka_nar::NarArchive;
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture, events_named};
use temp_path_kit::TempPath;

use super::*;
use crate::install::desk::InstallDesk;
use crate::install::procedure::procedure_test_support::{ghost_nar, order_of, write_nar};
use crate::install::{InstallOrigin, SubmitVerdict, submit};
use crate::sample_test_support::switch_rig;
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_runtime::spine::{
    Progress, RecordedCall, WaitFailure, join_bounded, join_thread_bounded, wait_recv,
};
use areka_session::descript_file_test_support::write_descript;
use areka_session::exit_wait::{begin_close, register_gate};
use areka_session::ghost_switch::LastInstalledGhost;
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

// ---------------------------------------------------------------- 道具立て

const EVENT: &str = "OnInstallBegin";

fn refs() -> Vec<String> {
    vec!["a".to_owned(), "b".to_owned()]
}

/// 窓口の代わりが次の頼みを待つ（上限つき）。
fn next_ask(asks: &Receiver<DeskAsk>) -> Result<DeskAsk, WaitFailure> {
    wait_recv("窓口への頼み", Progress::Unknown, asks)
}

/// 本物の口と、窓口の代わりの受信端と、門。
fn ports() -> (DeskPorts, Receiver<DeskAsk>, Arc<WorkGate>) {
    let (desk, asks) = wintf::ecs::world::waking_channel();
    let gate = Arc::new(WorkGate::default());
    (DeskPorts::new(desk, gate.clone()), asks, gate)
}

/// 窓口の代わりに、イベントの頼みを `answers` の数だけ受けて順に答え（None は返信端を落とす）、
/// 頼みの送り直しの印を順に返す。答えの数より多く頼みが来たら赤。
fn raise_with(answers: &[Option<RaiseOutcome>]) -> (Raised, Vec<bool>, Vec<CapturedEvent>) {
    let (mut ports, asks, _gate) = ports();
    let answers = answers.to_vec();
    let desk = thread::spawn(move || {
        let mut resends = Vec::new();
        for answer in answers {
            let Ok(DeskAsk::Raise {
                id,
                references,
                resend,
                reply,
            }) = next_ask(&asks)
            else {
                panic!("イベントの頼みが届く");
            };
            assert_eq!(id, EVENT);
            assert_eq!(references, refs());
            resends.push(resend);
            if let Some(outcome) = answer {
                let _ = reply.send(outcome);
            }
        }
        assert!(
            matches!(next_ask(&asks), Err(WaitFailure::Disconnected { .. })),
            "頼みは答えの数だけ"
        );
        resends
    });
    let (raised, events) = capture(|| ports.raise(EVENT, refs()));
    drop(ports);
    let resends = join_thread_bounded("desk", None, desk).expect("窓口の代わりが最後まで走る");
    (raised, resends, events)
}

/// 素性（根だけが意味を持つ）。
fn facts_at(root: &Path) -> GhostFacts {
    GhostFacts {
        roots: areka_ghost::BasewareRoots::single(root.to_path_buf()),
        dir: root.to_path_buf(),
        folder: Some("running".to_owned()),
        running_dir: None,
        name: "Running".to_owned(),
        sakura_name: None,
        install_accept: Vec::new(),
    }
}

/// ゴースト `newbie` の書庫を `dir` へ置いて開く。
fn ghost_archive(dir: &TempPath) -> (PathBuf, NarArchive) {
    let path = write_nar(dir, "newbie.nar", ghost_nar("newbie", &[]));
    let archive = NarArchive::open(&path).expect("書庫を開ける");
    (path, archive)
}

/// 窓口の代わりに素性の頼みを 1 件受けて答えた後の口（根を覚えている）。
fn ports_after_facts(root: &Path) -> (DeskPorts, Receiver<DeskAsk>, Arc<WorkGate>) {
    let (mut ports, asks, gate) = ports();
    let facts = facts_at(root);
    // 口が倒れたら `ports` と一緒に送出端が落ち、窓口の代わりも受け取りで倒れて終わる
    // （scope で包むと、倒れた口が送出端を握ったまま窓口の代わりを待って止まる）。
    let desk = thread::spawn(move || {
        let Ok(DeskAsk::Facts { reply }) = next_ask(&asks) else {
            panic!("素性の頼みが届く");
        };
        let _ = reply.send(Some(facts));
        asks
    });
    assert_eq!(ports.ghost_facts(), Some(facts_at(root)));
    let asks = join_thread_bounded("desk", None, desk).expect("窓口の代わりが最後まで走る");
    (ports, asks, gate)
}

/// 根の下にある物の数（入れていなければ 0）。
fn entries_under(root: &Path) -> usize {
    std::fs::read_dir(root).expect("根を読める").count()
}

// ---------------------------------------------------------------- イベントの写し

/// 台本が返れば `Script`。頼みは 1 回で送り直しの印は無い。
#[test]
fn script_is_script() {
    let (raised, resends, events) = raise_with(&[Some(RaiseOutcome::Script)]);
    assert_eq!(raised, Raised::Script);
    assert_eq!(resends, [false]);
    assert!(
        events.iter().all(|e| e.level != tracing::Level::ERROR),
        "{events:?}"
    );
}

/// 返事なしは `NoReply`。
#[test]
fn no_reply_is_no_reply() {
    let (raised, resends, events) = raise_with(&[Some(RaiseOutcome::NoReply)]);
    assert_eq!(raised, Raised::NoReply);
    assert_eq!(resends, [false]);
    assert!(
        events.iter().all(|e| e.level != tracing::Level::ERROR),
        "{events:?}"
    );
}

/// 許可表に無い名前は `error!` を 1 件残して `NoReply`（手続きは続ける）。
#[test]
fn not_allowed_is_logged_and_read_as_no_reply() {
    let (raised, resends, events) = raise_with(&[Some(RaiseOutcome::NotAllowed)]);
    assert_eq!(raised, Raised::NoReply);
    assert_eq!(resends, [false]);
    let logged = events_named(&events, "install_event_not_allowed");
    assert_eq!(logged.len(), 1, "{events:?}");
    assert_eq!(logged[0].level, tracing::Level::ERROR);
    assert_eq!(logged[0].field_str("id"), Some(EVENT));
}

/// 往復の失敗は `error!(install_event_failed)` を 1 件残して `Closed`（以後は送らない）。
#[test]
fn failed_is_logged_and_read_as_closed() {
    let (raised, resends, events) = raise_with(&[Some(RaiseOutcome::Failed)]);
    assert_eq!(raised, Raised::Closed);
    assert_eq!(resends, [false]);
    let logged = events_named(&events, "install_event_failed");
    assert_eq!(logged.len(), 1, "{events:?}");
    assert_eq!(logged[0].level, tracing::Level::ERROR);
    assert_eq!(logged[0].field_str("id"), Some(EVENT));
}

/// 定常でなければ、送り直しの印を付けて頼み直す。2 回目の答えが口の答えになる。
#[test]
fn not_steady_asks_again_with_resend_mark() {
    let (raised, resends, _) =
        raise_with(&[Some(RaiseOutcome::NotSteady), Some(RaiseOutcome::Script)]);
    assert_eq!(raised, Raised::Script);
    assert_eq!(resends, [false, true]);
}

/// 返信端が答えずに落ちたら `Closed`（終了が始まった・kanade が止まった）。
#[test]
fn dropped_reply_is_closed() {
    let (raised, resends, _) = raise_with(&[None]);
    assert_eq!(raised, Raised::Closed);
    assert_eq!(resends, [false]);
}

/// 窓口が居なければ、どの口も閉じた扱い（素性は None・上書きは Closed・記録は戻る）。
#[test]
fn every_port_reads_a_missing_desk_as_closed() {
    let (mut ports, asks, _gate) = ports();
    drop(asks);
    assert_eq!(ports.raise(EVENT, refs()), Raised::Closed);
    assert_eq!(ports.ghost_facts(), None);
    let dir = TempPath::new("install-worker-archive");
    let (_, archive) = ghost_archive(&dir);
    assert!(matches!(
        ports.overwrite_running(archive, None),
        Overwritten::Closed
    ));
    ports.record(InstalledRecord {
        kind: areka_nar::InstallKind::Ghost,
        object_name: "あたらしい".to_owned(),
        folder: "newbie".to_owned(),
        ghost_folder: Some("newbie".to_owned()),
    });
}

/// 窓口は場所だけを答え、`sakura.name`・`install.accept` は口がその場所の descript から読む。
#[test]
fn facts_read_the_install_keys_from_the_answered_dir() {
    let root = TempPath::new("install-worker-facts");
    write_descript(
        &root.path().join("ghost").join("master"),
        "sakura.name,さくら\r\ninstall.accept,甲, 乙",
    );
    let (mut ports, asks, _gate) = ports();
    let facts = facts_at(root.path());
    let desk = thread::spawn(move || {
        let Ok(DeskAsk::Facts { reply }) = next_ask(&asks) else {
            panic!("素性の頼みが届く");
        };
        let _ = reply.send(Some(facts));
    });
    let got = ports.ghost_facts();
    join_thread_bounded("desk", None, desk).expect("窓口の代わりが最後まで走る");
    assert_eq!(
        got,
        Some(GhostFacts {
            sakura_name: Some("さくら".to_owned()),
            install_accept: vec!["甲".to_owned(), "乙".to_owned()],
            ..facts_at(root.path())
        })
    );
}

// ---------------------------------------------------------------- 門

/// 門が閉じていれば、宛先に 1 バイトも書かずに None。窓口へも頼まない。
#[test]
fn closed_gate_installs_nothing() {
    let root = TempPath::new("install-worker-root");
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let (mut ports, asks, gate) = ports_after_facts(root.path());
    ports.begin_archive(&path);
    let mut world = World::new();
    register_gate(&mut world, "install", gate);
    let _ = begin_close(&mut world);

    assert!(ports.install_elsewhere(&archive, None).is_none());
    assert_eq!(entries_under(root.path()), 0, "根の下に何も置かない");
    assert!(asks.try_recv().is_err(), "窓口へ頼まない");
}

/// 対照: 門が開いていれば入れる。書庫を扱い終えたら門を手放している（後で終了が始まっても
/// 途中でやめた書庫として記録されない）。
#[test]
fn open_gate_installs_and_releases_the_gate() {
    let root = TempPath::new("install-worker-root");
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let (mut ports, _asks, gate) = ports_after_facts(root.path());
    ports.begin_archive(&path);

    let outcome = ports
        .install_elsewhere(&archive, None)
        .expect("門が開いていれば入る")
        .expect("入れられる");
    assert_eq!(outcome.name, "あたらしい");
    assert!(root.path().join("ghost").join("newbie").is_dir());

    let mut world = World::new();
    register_gate(&mut world, "install", gate);
    let (_, events) = capture(|| begin_close(&mut world));
    assert!(
        events_named(&events, "exit_wait_abandoned").is_empty(),
        "{events:?}"
    );
}

/// 書庫を始めた後・展開の前（利用条件の画面・読み取りと検査の段）に終了が始まったら、
/// 途中でやめた書庫として書庫のパスが 1 件記録される。
#[test]
fn exit_before_writing_records_the_archive() {
    let dir = TempPath::new("install-worker-archive");
    let path = dir.child("newbie.nar");
    let (mut ports, _asks, gate) = ports();
    ports.begin_archive(&path);

    let mut world = World::new();
    register_gate(&mut world, "install", gate);
    let (_, events) = capture(|| begin_close(&mut world));
    let abandoned = events_named(&events, "exit_wait_abandoned");
    assert_eq!(abandoned.len(), 1, "{events:?}");
    assert_eq!(
        abandoned[0].field_str("label"),
        Some(path.display().to_string().as_str())
    );
}

/// 門の記録の名前には、書庫のパスと宛先の両方が載る。
#[test]
fn gate_label_names_archive_and_destination() {
    let root = TempPath::new("install-worker-root");
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let roots = areka_ghost::BasewareRoots::single(root.path().to_path_buf());
    let label = gate_label(&path, None, &roots, &archive, Some("target"));
    assert!(label.contains(&path.display().to_string()), "{label}");
    assert!(
        label.contains(&root.path().display().to_string()),
        "{label}"
    );
    assert!(label.contains("newbie"), "{label}");
    assert!(label.contains("target"), "{label}");
}

/// 今終了が始まったら、途中でやめた仕事として記録される名前。
fn abandoned_labels(gate: Arc<WorkGate>) -> Vec<String> {
    let mut world = World::new();
    register_gate(&mut world, "install", gate);
    let (_, events) = capture(|| begin_close(&mut world));
    events_named(&events, "exit_wait_abandoned")
        .iter()
        .map(|event| event.field_str("label").expect("名前が載る").to_owned())
        .collect()
}

/// 門の名前は扱い始めた中身へ替わる（1 つ目を書き終えて門を手放した後の 2 つ目も載る）。
#[test]
fn exit_before_writing_a_later_content_records_its_folder() {
    let root = TempPath::new("install-worker-root");
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let (mut ports, _asks, gate) = ports_after_facts(root.path());
    ports.begin_archive(&path);
    ports.begin_content(&path, "first");
    ports
        .install_elsewhere(&archive, None)
        .expect("門が開いていれば入る")
        .expect("入れられる");
    ports.begin_content(&path, "second");

    assert_eq!(
        abandoned_labels(gate),
        [format!("{} の中身 second", path.display())]
    );
}

/// 書く前に断った中身で終わっても、中身を全部終えたら門に名前が残らない。
#[test]
fn contents_done_releases_the_gate() {
    let path = Path::new("bundle.nar");
    let (mut ports, _asks, gate) = ports();
    ports.begin_archive(path);
    ports.begin_content(path, "refused");
    ports.contents_done();

    assert_eq!(ports.content, None);
    assert_eq!(abandoned_labels(gate), Vec::<String>::new());
}

/// 中身の途中で口が閉じても（門は開いたまま）、中身の終わりで門を手放す。
#[test]
fn contents_done_releases_the_gate_after_the_port_closed_midway() {
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let (mut ports, asks, gate) = ports();
    ports.begin_archive(&path);
    ports.begin_content(&path, "running");
    drop(asks);
    assert!(matches!(
        ports.overwrite_running(archive, None),
        Overwritten::Closed
    ));
    ports.contents_done();

    assert_eq!(abandoned_labels(gate), Vec::<String>::new());
}

/// 次の書庫の名前に、前のパッケージの中身のフォルダ名は残らない。
#[test]
fn the_next_archive_drops_the_content_folder() {
    let (mut ports, _asks, gate) = ports();
    ports.begin_archive(Path::new("bundle.nar"));
    ports.begin_content(Path::new("bundle.nar"), "inner");
    assert_eq!(ports.content.as_deref(), Some("inner"));
    ports.begin_archive(Path::new("next.nar"));

    assert_eq!(ports.content, None, "書く段の名前にも載らない");
    assert_eq!(abandoned_labels(gate), ["next.nar"]);
}

/// 終了が始まった後に中身を始めても終えても、門に名前は載らず、書く段へも入らない。
#[test]
fn a_content_begun_after_closing_writes_nothing() {
    let root = TempPath::new("install-worker-root");
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let (mut ports, _asks, gate) = ports_after_facts(root.path());
    ports.begin_archive(&path);
    assert_eq!(abandoned_labels(gate.clone()).len(), 1);

    let ((), events) = capture(|| ports.begin_content(&path, "late"));
    let closed = events_named(&events, "install_gate_closed");
    assert_eq!(closed.len(), 1, "{events:?}");
    assert_eq!(closed[0].field_str("content"), Some("late"));
    assert!(ports.install_elsewhere(&archive, None).is_none());
    ports.contents_done();
    assert_eq!(entries_under(root.path()), 0, "根の下に何も置かない");
    assert_eq!(abandoned_labels(gate), Vec::<String>::new());
}

/// 書く段の名前には、書庫の次に中身のフォルダ名が載る。
#[test]
fn gate_label_names_the_content_folder() {
    let root = TempPath::new("install-worker-root");
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let roots = areka_ghost::BasewareRoots::single(root.path().to_path_buf());
    let label = gate_label(&path, Some("inner"), &roots, &archive, None);
    assert!(
        label.starts_with(&format!("{} の中身 inner → 根 ", path.display())),
        "{label}"
    );
}

// ---------------------------------------------------------------- 終了の問い

/// 終了の問いは窓口の答えをそのまま返し、返信端が落ちたか窓口が居なければ真とする。
#[test]
fn exit_started_follows_the_desk_and_reads_silence_as_true() {
    for (answer, expected) in [(Some(true), true), (Some(false), false), (None, true)] {
        let (mut ports, asks, _gate) = ports();
        let desk = thread::spawn(move || {
            let Ok(DeskAsk::ExitStarted { reply }) = next_ask(&asks) else {
                panic!("終了の問いが届く");
            };
            if let Some(answer) = answer {
                let _ = reply.send(answer);
            }
        });
        assert_eq!(ports.exit_started(), expected, "{answer:?}");
        // 口が尋ねなければ、送出端が落ちて窓口の代わりが倒れる。
        drop(ports);
        join_thread_bounded("desk", None, desk).expect("窓口の代わりが最後まで走る");
    }

    let (mut ports, asks, _gate) = ports();
    drop(asks);
    assert!(ports.exit_started());
}

// ---------------------------------------------------------------- スレッド

/// スレッドは依頼を 1 件走らせ、窓口へ終わりを知らせる。依頼の送出端が落ちたら終わる。
#[test]
fn worker_runs_an_order_and_reports_done() {
    let (desk, asks) = wintf::ecs::world::waking_channel();
    let gate = Arc::new(WorkGate::default());
    let (orders, handle) = spawn_worker(desk, gate.clone());
    let dir = TempPath::new("install-worker-order");
    orders
        .send(order_of(&[&dir.child("missing.nar")]))
        .expect("スレッドが受け取る");

    // 読めない書庫: 始まりの知らせ → 失敗の知らせ → 依頼の終わり。
    let mut raised = Vec::new();
    loop {
        match next_ask(&asks).expect("頼みが届く") {
            DeskAsk::Raise { id, reply, .. } => {
                raised.push(id);
                let _ = reply.send(RaiseOutcome::NoReply);
            }
            DeskAsk::OrderDone => break,
            _ => panic!("読めない書庫ではイベントの頼みと終わりだけが届く"),
        }
    }
    assert_eq!(raised, ["OnInstallBegin", "OnInstallFailure"]);

    // 依頼を終えた門には何も残らない（失敗した書庫を途中でやめた書庫として記録しない）。
    let mut world = World::new();
    register_gate(&mut world, "install", gate);
    let (_, events) = capture(|| begin_close(&mut world));
    assert!(
        events_named(&events, "exit_wait_abandoned").is_empty(),
        "{events:?}"
    );

    drop(orders);
    join_bounded("install-worker", handle).expect("スレッドが終わる");
}

/// 本番の結線: 手続きは書庫の始め（`OnInstallBegin` を送る前）に門へ書庫のパスを置く。
/// 始まりの知らせの返事を待っている間に終了が始まれば、途中でやめた書庫として 1 件記録される。
/// その後に返信端を落とすと、スレッドは閉じた扱いで抜けて依頼の終わりを知らせる。
#[test]
fn worker_names_the_archive_on_the_gate_before_the_first_event() {
    let (desk, asks) = wintf::ecs::world::waking_channel();
    let gate = Arc::new(WorkGate::default());
    let (orders, handle) = spawn_worker(desk, gate.clone());
    let dir = TempPath::new("install-worker-order");
    let path = dir.child("waiting.nar");
    orders
        .send(InstallOrder {
            seat: None,
            archives: vec![path.clone()],
            origin: InstallOrigin::Script,
        })
        .expect("スレッドが受け取る");

    // 始まりの知らせの頼みを受け取るが、まだ答えない（スレッドは返事待ちで止まっている）。
    let DeskAsk::Raise { id, reply, .. } = next_ask(&asks).expect("頼みが届く") else {
        panic!("最初の頼みはイベント");
    };
    assert_eq!(id, "OnInstallBegin");

    let mut world = World::new();
    register_gate(&mut world, "install", gate);
    let (_, events) = capture(|| begin_close(&mut world));
    let abandoned = events_named(&events, "exit_wait_abandoned");
    assert_eq!(abandoned.len(), 1, "{events:?}");
    assert_eq!(
        abandoned[0].field_str("label"),
        Some(path.display().to_string().as_str())
    );

    drop(reply);
    assert!(
        matches!(next_ask(&asks), Ok(DeskAsk::OrderDone)),
        "閉じた扱いで抜けて依頼の終わりが届く"
    );
    drop(orders);
    join_bounded("install-worker", handle).expect("スレッドが終わる");
}

/// 窓口が「降ろした」と答えたら、このスレッドで起動中のゴーストのフォルダへ展開して門を手放し、
/// 展開し終えたと窓口へ知らせて返事を待ってから結果を返す。展開の記録はこのスレッドが残す。完了の
/// 知らせを待つ間に終了が始まっても、書く前にやめた書庫として記録されない。
#[test]
fn overwrite_extracts_after_down_and_waits_for_the_desk() {
    let root = TempPath::new("install-worker-root");
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let (mut ports, asks, gate) = ports();
    ports.begin_archive(&path);

    let roots = BasewareRoots::single(root.path().to_path_buf());
    let installed = root.path().join("ghost").join("newbie");
    let desk = thread::spawn(move || {
        let Ok(DeskAsk::Overwrite { archive, reply, .. }) = next_ask(&asks) else {
            panic!("上書きの頼みが届く");
        };
        let _ = reply.send(OverwriteAnswer::Down {
            archive,
            roots,
            running: None,
        });
        let Ok(DeskAsk::Extracted { reply }) = next_ask(&asks) else {
            panic!("展開し終えた知らせが届く");
        };
        let placed = installed.is_dir();
        let _ = reply.send(());
        placed
    });
    let (overwritten, events) = capture(|| ports.overwrite_running(archive, None));
    assert!(matches!(overwritten, Overwritten::Ran(Ok(_))));
    assert!(
        join_thread_bounded("desk", None, desk).expect("窓口の代わりが最後まで走る"),
        "知らせより前に展開している"
    );
    let done = events_named(&events, "install_overwrite_done");
    assert_eq!(done.len(), 1, "{events:?}");
    assert_eq!(done[0].target, "areka::install::worker");
    assert_eq!(done[0].field("ok"), Some("true"));

    let mut world = World::new();
    register_gate(&mut world, "install", gate);
    let (_, events) = capture(|| begin_close(&mut world));
    assert!(
        events_named(&events, "exit_wait_abandoned").is_empty(),
        "{events:?}"
    );
}

/// 「降ろした」の後に終了が始まっていれば、書かずに閉じた扱いで止まる（窓口へも知らせない）。
#[test]
fn overwrite_after_closing_writes_nothing() {
    let root = TempPath::new("install-worker-root");
    let dir = TempPath::new("install-worker-archive");
    let (path, archive) = ghost_archive(&dir);
    let (mut ports, asks, gate) = ports();
    ports.begin_archive(&path);
    let mut world = World::new();
    register_gate(&mut world, "install", gate);

    let roots = BasewareRoots::single(root.path().to_path_buf());
    let desk = thread::spawn(move || {
        let Ok(DeskAsk::Overwrite { archive, reply, .. }) = next_ask(&asks) else {
            panic!("上書きの頼みが届く");
        };
        let _ = begin_close(&mut world);
        let _ = reply.send(OverwriteAnswer::Down {
            archive,
            roots,
            running: None,
        });
        asks
    });
    assert!(matches!(
        ports.overwrite_running(archive, None),
        Overwritten::Closed
    ));
    let asks = join_thread_bounded("desk", None, desk).expect("窓口の代わりが最後まで走る");
    assert!(asks.try_recv().is_err(), "窓口へ知らせない");
    assert_eq!(entries_under(root.path()), 0, "根の下に何も置かない");
}

// ---------------------------------------------------------------- 本番の道筋

/// 本番の道筋（受付 → 窓口の取り出しの系 → 背景のスレッド → 手続き → 本物の口 → 窓口 → kanade →
/// 偽の SHIORI）で、よそへ入れるゴーストの書庫 1 本を入れる。`complete_ex` は
/// `OnInstallCompleteEx` の応え（None は 204）。起こした後に偽の SHIORI へ届いた呼び出しの名前の列・
/// 切替の要求が出たか（予約が一度でも在った・`ghost_switch_requested` の記録）・受け皿を返す。
///
/// 依頼の終わりは窓口が背景のスレッドから終わりの知らせを受けたこと（待っている依頼が無く、
/// 扱っている最中でもない）で揃える。kanade は返事を往復の後に送るので、そのとき列は出そろっている。
fn install_through_production_path(
    complete_ex: Option<&'static str>,
) -> (Vec<String>, bool, Option<String>) {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(move || {
            standard_script(r"\0A\e")
                .get("OnInstallBegin", Ok(None))
                .get("OnInstallCompleteEx", Ok(complete_ex.map(str::to_owned)))
                .get("OnInstallComplete", Ok(None))
        })),
    )]);
    rig.boot("A");
    assert!(rig.wait_steady(), "A が定常に着く");
    let booted = rig.calls("A")[0].len();

    let dir = TempPath::new("install-worker-e2e");
    let (path, _) = ghost_archive(&dir);
    assert_eq!(
        submit(&mut rig.world, order_of(&[&path])),
        SubmitVerdict::Queued
    );

    // 切替の予約が在る間は窓口がイベントを送らず依頼が終わらないので、予約を見たらそこで止める。
    let mut reserved = false;
    let (finished, events) = capture(|| {
        rig.pump_input_until(|rig| {
            reserved |= rig.world.first_seat_map::<SwitchInFlight>().is_some();
            let desk = rig.world.non_send::<InstallDesk>();
            reserved || (desk.queue.is_empty() && !desk.busy)
        })
    });
    assert!(finished, "依頼が終わる（期限切れ）: {events:?}");

    let boots = rig.calls("A");
    assert_eq!(boots.len(), 1, "A を起こし直さない");
    let calls = boots[0][booted..]
        .iter()
        .map(|call| match call {
            RecordedCall::Get { id, .. } | RecordedCall::Notify { id, .. } => id.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    let switched = reserved || !events_named(&events, "ghost_switch_requested").is_empty();
    let last = rig
        .world
        .get_resource::<LastInstalledGhost>()
        .map(|g| g.0.clone());
    assert!(rig.shutdown());
    (calls, switched, last)
}

/// `OnInstallCompleteEx` に返事が無ければ、続けて `OnInstallComplete` を 1 件送る。受け皿へは
/// 書くが、切替は要求しない。
#[test]
fn production_path_follows_a_silent_complete_ex_with_the_legacy_complete() {
    let (calls, switched, last) = install_through_production_path(None);
    assert!(!switched, "切替を要求しない");
    assert_eq!(
        calls,
        ["OnInstallBegin", "OnInstallCompleteEx", "OnInstallComplete"]
    );
    assert_eq!(last.as_deref(), Some("newbie"));
}

/// `OnInstallCompleteEx` に台本が返れば、`OnInstallComplete` は送らない（台本を再生の前にかける
/// `OnTranslate` だけが続く）。切替も要求しない。
#[test]
fn production_path_sends_no_legacy_complete_after_a_complete_ex_script() {
    let (calls, switched, last) = install_through_production_path(Some(r"\0入れたよ\e"));
    assert!(!switched, "切替を要求しない");
    assert_eq!(
        calls,
        ["OnInstallBegin", "OnInstallCompleteEx", "OnTranslate"]
    );
    assert_eq!(last.as_deref(), Some("newbie"));
}

/// 消すのは出どころが台本で置き場の直下の書庫だけ。置き場の外と台本でない依頼の書庫は残る。
#[test]
fn remove_downloaded_removes_only_script_archives_under_the_dir() {
    let tmp = TempPath::new("install-remove-downloaded");
    let dir = tmp.child("download");
    let outside = tmp.child("elsewhere");
    std::fs::create_dir_all(&dir).expect("フォルダを作れる");
    std::fs::create_dir_all(&outside).expect("フォルダを作れる");
    let fetched = dir.join("fetched.nar");
    let foreign = outside.join("foreign.nar");
    let menu = dir.join("menu.nar");
    for path in [&fetched, &foreign, &menu] {
        std::fs::write(path, b"nar").expect("書ける");
    }

    let script = InstallOrder {
        seat: None,
        archives: vec![fetched.clone(), foreign.clone()],
        origin: InstallOrigin::Script,
    };
    remove_downloaded(&script, &dir);
    remove_downloaded(&order_of(&[&menu]), &dir);

    assert!(!fetched.exists(), "台本の置き場の直下の物は消える");
    assert!(foreign.exists(), "置き場の外の物は残る");
    assert!(menu.exists(), "台本でない依頼の物は残る");
}
