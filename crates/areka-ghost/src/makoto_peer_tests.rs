//! 補助のプロセスを使う相手のテスト。プロセスを起こす前に決まる段と、失敗の分け方と、終わらせる手。
//!
//! 窓は message-only だけ。補助のプロセスの代わりに、HELLO を送らない `ping.exe` を使う。

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use areka_shiori_client::helper_select::HelperSet;
use areka_shiori_client::process_host::spawn_command;
use areka_shiori_client::{
    Charset, CharsetNegotiator, ExitKind, HandshakeError, HelperHandle, HelperLifecycle,
    HelperStatus, ParentMessageWindow, SendError, SpawnError,
};
use areka_shiori_host_ipc::IpcError;
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;
use crate::makoto_link::{LinkBoard, spawn_link};
use crate::makoto_wiring::{LinkPlan, MakotoSide};
use crate::test_log_capture::capture_events;
use crate::test_support::run_bounded;

const LIMIT: Duration = Duration::from_secs(40);
/// 起こしたプロセスの終わりを待つ上限。
const ENDS: Duration = Duration::from_secs(10);

const X86: u16 = 0x014c;
const X64: u16 = 0x8664;
const ARM64: u16 = 0xAA64;
const ARM: u16 = 0x01c4;

/// 機械の種類までしか無い PE の見出し。
fn pe(machine: u16) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x40];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3C] = 0x40;
    bytes.extend_from_slice(b"PE\0\0");
    bytes.extend_from_slice(&machine.to_le_bytes());
    bytes
}

fn put(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("write the fixture");
    path
}

/// 接続の手の中で `work` を走らせる材料。
fn plan(
    work: impl FnOnce(&KillSlot) -> Result<Box<dyn MakotoPeer>, MakotoLoadFailure> + Send + 'static,
) -> LinkPlan {
    LinkPlan {
        ghost: "emo".to_owned(),
        side: MakotoSide::Ghost,
        order: 1,
        dll: "makoto.dll".to_owned(),
        dll_path: PathBuf::from("makoto.dll"),
        negotiator: CharsetNegotiator::new(Charset::UTF_8, false),
        charset_source: "default",
        connect: Box::new(work),
    }
}

/// 接続のスレッドの上で読み込ませ、失敗を返す。
fn load_failure(helpers: &HelperSet, side_dir: &Path, dll: &str) -> MakotoLoadFailure {
    let connect = helper_connector(helpers, side_dir, dll, Duration::from_secs(1));
    let (done, failed) = channel();
    let _link = spawn_link(
        &Arc::new(LinkBoard::default()),
        plan(move |slot| {
            let result = connect(slot);
            let failure = result.err().expect("nothing here can be loaded");
            done.send(failure.clone()).expect("the test waits");
            Err(failure)
        }),
        LIMIT,
    );
    failed.recv_timeout(LIMIT).expect("the connector returns")
}

#[test]
fn a_dll_that_is_not_32bit_is_refused_from_its_header() {
    let temp = TempPath::new("makoto-peer-dll");
    let dir = temp.path();
    // 補助の exe が無いので、DLL を通してしまえば `HelperMissing` になる。
    let helpers = HelperSet::default();
    put(dir, "empty.dll", b"");
    put(dir, "text.dll", b"not a dll");
    put(
        dir,
        "other.dll",
        &[&pe(X86)[..0x40], b"NE\0\0\x4c\x01"].concat(),
    );
    put(dir, "cut_dos.dll", &pe(X86)[..0x20]);
    put(dir, "cut_pe.dll", &pe(X86)[..0x44]);
    put(dir, "x64.dll", &pe(X64));
    put(dir, "arm64.dll", &pe(ARM64));
    put(dir, "arm.dll", &pe(ARM));
    put(dir, "x86.dll", &pe(X86));
    std::fs::create_dir(dir.join("folder.dll")).expect("create the folder");

    for (dll, stage, detail) in [
        ("none.dll", LoadStage::FileMissing, ""),
        ("no-such-folder\\makoto.dll", LoadStage::FileMissing, ""),
        ("folder.dll", LoadStage::FileUnreadable, ""),
        ("cut_dos.dll", LoadStage::FileUnreadable, "truncated"),
        ("cut_pe.dll", LoadStage::FileUnreadable, "truncated"),
        ("empty.dll", LoadStage::NotADll, ""),
        ("text.dll", LoadStage::NotADll, ""),
        ("other.dll", LoadStage::NotADll, ""),
        ("x64.dll", LoadStage::Not32bit, "X64"),
        ("arm64.dll", LoadStage::Not32bit, "Arm64"),
        ("arm.dll", LoadStage::Not32bit, "Other"),
        ("x86.dll", LoadStage::HelperMissing, "x86"),
    ] {
        let failure = load_failure(&helpers, dir, dll);
        assert_eq!(failure.stage, stage, "{dll}: {failure:?}");
        assert!(failure.detail.contains(detail), "{dll}: {failure:?}");
        assert!(!failure.detail.is_empty(), "{dll}");
    }
}

#[test]
fn a_64bit_name_beside_the_dll_is_never_read() {
    let temp = TempPath::new("makoto-peer-suffix");
    put(temp.path(), "makoto.x64.dll", &pe(X86));
    let failure = load_failure(&HelperSet::default(), temp.path(), "makoto.dll");
    assert_eq!(failure.stage, LoadStage::FileMissing);
}

#[test]
fn a_missing_or_wrong_helper_is_found_before_anything_starts() {
    let temp = TempPath::new("makoto-peer-helper");
    let dir = temp.path();
    put(dir, "makoto.dll", &pe(X86));
    let x64 = put(dir, "x64.exe", &pe(X64));
    let text = put(dir, "text.exe", b"not an exe");
    let none = dir.join("none.exe");

    for (exe, detail) in [
        (None, "x86"),
        (Some(none), "none.exe"),
        (Some(x64.clone()), "X64"),
        (Some(text), "NotPe"),
    ] {
        let helpers = HelperSet::explicit(exe, Some(x64.clone()), None);
        let failure = load_failure(&helpers, dir, "makoto.dll");
        assert_eq!(failure.stage, LoadStage::HelperMissing, "{failure:?}");
        assert!(failure.detail.contains(detail), "{failure:?}");
    }
}

#[test]
fn a_helper_that_cannot_start_is_a_spawn_failure() {
    let temp = TempPath::new("makoto-peer-spawn");
    put(temp.path(), "makoto.dll", &pe(X86));
    // 見出ししか無いので、種類の確かめは通るが起こせない。
    let exe = put(temp.path(), "stub.exe", &pe(X86));
    let helpers = HelperSet::explicit(Some(exe), None, None);
    let failure = load_failure(&helpers, temp.path(), "makoto.dll");
    assert_eq!(failure.stage, LoadStage::Spawn, "{failure:?}");
}

#[test]
fn launch_errors_map_to_their_stages() {
    let incomplete = || SendError::Handshake(HandshakeError::Incomplete);
    for (error, stage, detail) in [
        (
            LaunchError::Spawn(SpawnError::Spawn(std::io::Error::other("denied"))),
            LoadStage::Spawn,
            "denied",
        ),
        (
            LaunchError::Handshake { exit: None },
            LoadStage::Handshake,
            "HELLO",
        ),
        (
            LaunchError::Handshake {
                exit: Some(ExitKind::Abnormal(2)),
            },
            LoadStage::Handshake,
            "Abnormal(2)",
        ),
        (
            LaunchError::LoadRoundTrip(incomplete()),
            LoadStage::LoadNoReply,
            "handshake",
        ),
        (
            LaunchError::LoadRefused(vec![0]),
            LoadStage::LoadRefused,
            "[0]",
        ),
    ] {
        let failure = launch_failure(error);
        assert_eq!(failure.stage, stage);
        assert!(failure.detail.contains(detail), "{failure:?}");
    }
}

#[test]
fn an_ended_helper_wins_over_the_kind_of_error() {
    let timeout = SendError::Ipc(IpcError::Timeout);
    let refused = SendError::Ipc(IpcError::SendFailed);
    let ended = HelperStatus::Exited(ExitKind::Abnormal(1));
    for left in [Duration::ZERO, LIMIT, Duration::MAX] {
        for error in [&timeout, &refused] {
            assert_eq!(
                exchange_failure(ended, error, left),
                ExchangeFailure::Exited
            );
        }
        assert_eq!(
            exchange_failure(HelperStatus::Running, &refused, left),
            ExchangeFailure::Broken(refused.to_string())
        );
    }
}

#[test]
fn a_running_helper_timed_out_only_when_the_limit_was_reached() {
    let timeout = SendError::Ipc(IpcError::Timeout);
    // 時計の刻みで少し早く戻っても、上限に達したと見る。
    for left in [Duration::ZERO, HELPER_EXIT_GRACE] {
        assert_eq!(
            exchange_failure(HelperStatus::Running, &timeout, left),
            ExchangeFailure::TimedOut,
            "{left:?}"
        );
    }
    for left in [HELPER_EXIT_GRACE * 2, LIMIT, Duration::MAX] {
        let failure = exchange_failure(HelperStatus::Running, &timeout, left);
        assert!(
            matches!(&failure, ExchangeFailure::Broken(why) if why.contains("before the limit")),
            "{left:?}: {failure:?}"
        );
    }
}

#[test]
fn an_early_failure_waits_longer_for_the_end_but_not_past_the_limit() {
    let second = Duration::from_secs(1);
    for (left, grace) in [
        (Duration::ZERO, HELPER_EXIT_GRACE),
        (HELPER_EXIT_GRACE / 2, HELPER_EXIT_GRACE),
        (second, second),
        (LIMIT, EARLY_FAILURE_EXIT_GRACE),
        (Duration::MAX, EARLY_FAILURE_EXIT_GRACE),
    ] {
        assert_eq!(exit_grace(left), grace, "{left:?}");
    }
}

/// 終わらせなければ `seconds` 秒ほど生きる、HELLO を送らないプロセス。
fn lives_for(seconds: u32) -> HelperHandle {
    let mut command = Command::new("ping.exe");
    command
        .args(["-n", &(seconds + 1).to_string(), "127.0.0.1"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    spawn_command(command).expect("start ping")
}

fn long_lived() -> HelperHandle {
    lives_for(60)
}

fn silent_peer(helper: HelperHandle, request_timeout: Duration) -> HelperPeer {
    HelperPeer {
        helper: HelperLifecycle::new(helper),
        window: ParentMessageWindow::create().expect("create the window"),
        request_timeout,
    }
}

fn killed() -> HelperStatus {
    HelperStatus::Exited(ExitKind::Abnormal(1))
}

#[test]
fn a_silent_helper_is_broken_while_it_runs_and_exited_once_it_ended() {
    let helper = long_lived();
    let terminator = helper.terminator().expect("copy the handle");
    let mut peer = silent_peer(helper, Duration::ZERO);
    let events = capture_events(|| {
        peer.on_idle();
        assert!(!peer.exited());
        assert!(matches!(
            peer.exchange(b"x"),
            Err(ExchangeFailure::Broken(_))
        ));
        assert!(peer.unload().is_err());

        terminator.terminate().expect("end ping");
        assert_eq!(peer.helper.status_within(ENDS), killed());
        assert!(peer.exited());
        assert!(peer.exited());
        assert_eq!(peer.exchange(b"x"), Err(ExchangeFailure::Exited));
        assert!(peer.unload().is_err());
        drop(peer);
    });
    assert!(
        events.iter().all(|e| e.level != Level::ERROR),
        "the link thread writes the one record: {events:?}"
    );
}

#[test]
fn a_helper_that_ends_a_while_after_an_early_failure_is_exited() {
    // HELLO が無いので、送信はすぐ失敗する。プロセスは、その 1 秒ほど後に終わる。
    let mut peer = silent_peer(lives_for(1), LIMIT);
    assert_eq!(peer.exchange(b"x"), Err(ExchangeFailure::Exited));
}

/// 接続の手の中でプロセスを起こし、期限切れで切る。`cut_first` なら、起こす前に切る。
fn cut_while_connecting(cut_first: bool) -> HelperStatus {
    let board = Arc::new(LinkBoard::default());
    let (ready, is_ready) = channel();
    let (cut, was_cut) = channel();
    let (done, ended) = channel();
    let _link = spawn_link(
        &board,
        plan(move |slot| {
            if cut_first {
                ready.send(()).expect("the test waits");
                was_cut.recv_timeout(LIMIT).expect("the test cuts");
            }
            let helper = long_lived();
            hand_over_kill(slot, &helper);
            if !cut_first {
                ready.send(()).expect("the test waits");
            }
            let status = HelperLifecycle::new(helper).status_within(ENDS);
            done.send(status).expect("the test waits");
            Err(failure(LoadStage::Handshake, "ended"))
        }),
        LIMIT,
    );
    is_ready.recv_timeout(LIMIT).expect("the connector runs");
    board.wait_unloaded(Instant::now());
    // 先に起こした場合は、誰も受け取らない。
    let _ = cut.send(());
    ended.recv_timeout(LIMIT).expect("the connector returns")
}

#[test]
fn a_cut_ends_the_helper_whether_it_comes_before_or_after_the_start() {
    for cut_first in [true, false] {
        let status = run_bounded("cut", LIMIT, move || cut_while_connecting(cut_first));
        assert_eq!(status, killed(), "cut_first={cut_first}");
    }
}
