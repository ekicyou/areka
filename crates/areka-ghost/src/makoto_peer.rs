//! MAKOTO の DLL 1 本の相手（補助のプロセスか偽物）の口と、往復・読み込みの失敗の種類、補助のプロセスを使う相手。

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use areka_kanade::shiori::real::HELPER_EXIT_GRACE;
use areka_shiori_client::helper_select::{HelperArch, HelperSet, ImageMachine, read_image_machine};
use areka_shiori_client::lifecycle::{EXIT_OBSERVE_TIMEOUT, UNLOAD_ACK_TIMEOUT};
use areka_shiori_client::{
    ExitKind, HelperHandle, HelperLifecycle, HelperStatus, ParentMessageWindow, SendError,
};
use areka_shiori_host_ipc::frames::LoadAck;
use areka_shiori_host_ipc::{IpcError, MsgTag};

use crate::helper_launch::{HelperLaunch, LaunchError, launch_helper};
use crate::makoto_link::{KillSlot, LOG_TARGET};
use crate::shiori_wiring::helper_load_dir;

/// 上限より前に往復が失敗したとき、補助のプロセスの終わりを待つ上限。
///
/// 終わりかけのプロセスへの送信は、窓が消えた時点で戻る。プロセスの終わりはその後になり、機械が忙しいほど遅れる。
const EARLY_FAILURE_EXIT_GRACE: Duration = Duration::from_secs(5);

/// DLL 1 本の相手。接続のスレッドの上だけで生きる（`Send` を要求しない）。
pub trait MakotoPeer {
    /// 要求を 1 つ送り、応答を待つ。
    ///
    /// # Errors
    /// 応答を受け取れなかった理由を返す。
    fn exchange(&mut self, request: &[u8]) -> Result<Vec<u8>, ExchangeFailure>;
    /// 終わっているか（待たない・一度真になったら戻らない）。
    fn exited(&mut self) -> bool;
    /// DLL を降ろし、相手の終わりを待つ。
    ///
    /// # Errors
    /// 降ろせなかった理由を返す。
    fn unload(&mut self) -> Result<(), String>;
    /// 手空きの間の保守（窓のメッセージを流すなど）。
    fn on_idle(&mut self) {}
}

/// 往復の失敗の種類。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExchangeFailure {
    /// 相手が終わっていた。
    Exited,
    /// 応答を待つ上限に達した。
    TimedOut,
    /// 送れない・受け取れない（理由）。
    Broken(String),
}

/// 相手を外から終わらせる手。どのスレッドからでも、何度呼んでもよい。
pub type KillPeer = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// DLL を読み込んで相手を作る手。接続のスレッドが 1 回だけ呼ぶ。
///
/// 相手を起こしたら、すぐに終わらせる手を [`KillSlot::install`] で据える。
pub type MakotoConnector =
    Box<dyn FnOnce(&KillSlot) -> Result<Box<dyn MakotoPeer>, MakotoLoadFailure> + Send>;

/// 読み込みの失敗。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MakotoLoadFailure {
    /// 失敗した段。
    pub stage: LoadStage,
    /// 詳しい理由（記録に書く）。
    pub detail: String,
}

/// 読み込みのどの段で失敗したか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadStage {
    /// DLL のファイルが無い。
    FileMissing,
    /// DLL のファイルを読めない。
    FileUnreadable,
    /// DLL の形式でない。
    NotADll,
    /// 32 ビット（x86）の DLL でない。
    Not32bit,
    /// 補助の exe が無いか、種類が違う。
    HelperMissing,
    /// 親の窓か、渡すフォルダのパスを作れない。
    Window,
    /// 補助のプロセスを起こせない。
    Spawn,
    /// 補助のプロセスとの握手が上限までに終わらない。
    Handshake,
    /// 読み込みの返事が来ない。
    LoadNoReply,
    /// DLL の読み込みを断られた。
    LoadRefused,
    /// MAKOTO でなく、SHIORI の新しい口で応じた。
    NotLegacyEntry,
}

impl LoadStage {
    /// 記録の `stage` に書く語。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FileMissing => "file_missing",
            Self::FileUnreadable => "file_unreadable",
            Self::NotADll => "not_a_dll",
            Self::Not32bit => "not_32bit",
            Self::HelperMissing => "helper_missing",
            Self::Window => "window",
            Self::Spawn => "spawn",
            Self::Handshake => "handshake",
            Self::LoadNoReply => "load_no_reply",
            Self::LoadRefused => "load_refused",
            Self::NotLegacyEntry => "not_legacy_entry",
        }
    }
}

/// 32 ビットの補助のプロセスに DLL を読ませる手を作る。呼ぶまでは、ファイルを読まず、何も起こさない。
///
/// `dll` は `side_dir` からの相対パスで、書かれた名前のファイルだけを読む。
pub(crate) fn helper_connector(
    helpers: &HelperSet,
    side_dir: &Path,
    dll: &str,
    request_timeout: Duration,
) -> MakotoConnector {
    let helper_exe = helpers.path_for(HelperArch::X86).map(Path::to_path_buf);
    let side_dir = side_dir.to_path_buf();
    let dll = dll.to_owned();
    Box::new(move |slot| {
        check_dll(&side_dir.join(&dll))?;
        let helper_exe = check_helper(helper_exe)?;
        let load_dir =
            helper_load_dir(&side_dir).map_err(|e| failure(LoadStage::Window, e.to_string()))?;
        let window =
            ParentMessageWindow::create().map_err(|e| failure(LoadStage::Window, e.to_string()))?;
        let (helper, ack) = launch_helper(
            &window,
            HelperLaunch {
                helper_exe: &helper_exe,
                load_dir: &load_dir,
                dll_name: &dll,
                load_params: &[],
            },
            |helper| hand_over_kill(slot, helper),
            |_| {},
        )
        .map_err(launch_failure)?;
        if ack != LoadAck::Legacy {
            return Err(failure(
                LoadStage::NotLegacyEntry,
                format!("answered as {ack:?}"),
            ));
        }
        Ok(Box::new(HelperPeer {
            helper: HelperLifecycle::new(helper),
            window,
            request_timeout,
        }) as Box<dyn MakotoPeer>)
    })
}

fn failure(stage: LoadStage, detail: impl Into<String>) -> MakotoLoadFailure {
    MakotoLoadFailure {
        stage,
        detail: detail.into(),
    }
}

/// DLL の見出しだけを読んで、32 ビットの DLL かを確かめる。
fn check_dll(path: &Path) -> Result<(), MakotoLoadFailure> {
    match read_image_machine(path) {
        Ok(ImageMachine::X86) => Ok(()),
        Ok(ImageMachine::NotPe) => Err(failure(LoadStage::NotADll, "no PE header")),
        Ok(machine) => Err(failure(
            LoadStage::Not32bit,
            format!("machine is {machine:?}"),
        )),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            Err(failure(LoadStage::FileMissing, e.to_string()))
        }
        Err(e) => Err(failure(LoadStage::FileUnreadable, e.to_string())),
    }
}

/// 補助の exe が在り、32 ビットであることを確かめる。
fn check_helper(exe: Option<PathBuf>) -> Result<PathBuf, MakotoLoadFailure> {
    let exe = exe.ok_or_else(|| failure(LoadStage::HelperMissing, "no x86 helper is set"))?;
    let why = match read_image_machine(&exe) {
        Ok(ImageMachine::X86) => return Ok(exe),
        Ok(machine) => format!("machine is {machine:?}"),
        Err(e) => e.to_string(),
    };
    Err(failure(
        LoadStage::HelperMissing,
        format!("{}: {why}", exe.display()),
    ))
}

/// 起こした補助のプロセスを外から終わらせる手を据える。既に切られていれば、その場で終わらせる。
fn hand_over_kill(slot: &KillSlot, helper: &HelperHandle) {
    let kill: KillPeer = match helper.terminator() {
        Ok(terminator) => Arc::new(move || terminator.terminate().map_err(|e| e.to_string())),
        Err(e) => {
            let reason = format!("no process handle: {e}");
            Arc::new(move || Err(reason.clone()))
        }
    };
    if slot.install(Arc::clone(&kill)).is_err()
        && let Err(detail) = kill()
    {
        // ゴースト・側・DLL の名前は、接続のスレッドの span が付ける。
        tracing::warn!(
            target: LOG_TARGET,
            event = "makoto_kill_failed",
            detail,
            "MAKOTO の補助のプロセスを終わらせられなかった"
        );
    }
}

/// 起こす手順の失敗を、読み込みの段と理由にする。
fn launch_failure(error: LaunchError) -> MakotoLoadFailure {
    match error {
        LaunchError::Spawn(e) => failure(LoadStage::Spawn, e.to_string()),
        LaunchError::Handshake { exit: None } => failure(LoadStage::Handshake, "no HELLO in time"),
        LaunchError::Handshake { exit: Some(kind) } => failure(
            LoadStage::Handshake,
            format!("the helper ended before HELLO: {kind:?}"),
        ),
        LaunchError::LoadRoundTrip(e) => failure(LoadStage::LoadNoReply, e.to_string()),
        LaunchError::LoadRefused(ack) => {
            failure(LoadStage::LoadRefused, format!("load ack is {ack:?}"))
        }
    }
}

/// 補助のプロセスに読ませた DLL 1 本。
struct HelperPeer {
    // 窓より先に落とす。動いている補助のプロセスに、無くなった窓へ送らせないため。
    helper: HelperLifecycle,
    window: ParentMessageWindow,
    request_timeout: Duration,
}

impl MakotoPeer for HelperPeer {
    fn exchange(&mut self, request: &[u8]) -> Result<Vec<u8>, ExchangeFailure> {
        let started = Instant::now();
        self.window
            .send_request(MsgTag::Request, request, self.request_timeout)
            .map_err(|e| {
                let left = self.request_timeout.saturating_sub(started.elapsed());
                exchange_failure(self.helper.status_within(exit_grace(left)), &e, left)
            })
    }

    fn exited(&mut self) -> bool {
        self.helper.status() != HelperStatus::Running
    }

    fn unload(&mut self) -> Result<(), String> {
        let ack = self
            .window
            .send_request(MsgTag::Unload, &[], UNLOAD_ACK_TIMEOUT)
            .map_err(|e| e.to_string())?;
        if ack != [1] {
            return Err(format!("unload ack is {ack:?}"));
        }
        match self.helper.status_within(EXIT_OBSERVE_TIMEOUT) {
            HelperStatus::Exited(ExitKind::Clean) => Ok(()),
            HelperStatus::Exited(kind) => Err(format!("the helper ended with {kind:?}")),
            HelperStatus::Running => Err("the helper did not end after unload".to_owned()),
        }
    }

    fn on_idle(&mut self) {
        self.window.pump_pending_messages();
    }
}

/// 往復が失敗してから、補助のプロセスの終わりを待つ長さ。`left` は、失敗した時点での上限までの残り。
///
/// 往復と合わせて、上限を [`HELPER_EXIT_GRACE`] より長くは超えない。
fn exit_grace(left: Duration) -> Duration {
    left.clamp(HELPER_EXIT_GRACE, EARLY_FAILURE_EXIT_GRACE)
}

/// 往復の失敗を分ける。`left` は [`exit_grace`] と同じ値。
///
/// 終わったプロセスへの送信は上限と同じ形で失敗するので、先にプロセスの状態を見る。
fn exchange_failure(status: HelperStatus, error: &SendError, left: Duration) -> ExchangeFailure {
    match (status, error) {
        (HelperStatus::Exited(_), _) => ExchangeFailure::Exited,
        (HelperStatus::Running, SendError::Ipc(IpcError::Timeout)) => {
            if left <= HELPER_EXIT_GRACE {
                ExchangeFailure::TimedOut
            } else {
                ExchangeFailure::Broken(
                    "the exchange ended before the limit without a reply".into(),
                )
            }
        }
        (HelperStatus::Running, error) => ExchangeFailure::Broken(error.to_string()),
    }
}

#[cfg(test)]
#[path = "makoto_peer_tests.rs"]
mod makoto_peer_tests;
