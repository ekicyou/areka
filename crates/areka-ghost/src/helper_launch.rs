//! 補助のプロセスを起こし、握手して DLL を読ませるまでの手順（SHIORI と MAKOTO が共用する）。

use std::path::Path;
use std::time::Duration;

use areka_shiori_client::process_host::LOAD_ACK_TIMEOUT;
use areka_shiori_client::{
    ExitKind, HelperHandle, ParentMessageWindow, SendError, SpawnError, poll_exit_kind, spawn,
};
use areka_shiori_host_ipc::MsgTag;
use areka_shiori_host_ipc::frames::LoadAck;

/// ハンドシェイク（HELLO 受領）の上限時間。
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// 起こす helper と、読ませる DLL。
pub(crate) struct HelperLaunch<'a> {
    pub helper_exe: &'a Path,
    pub load_dir: &'a Path,
    pub dll_name: &'a str,
    pub load_params: &'a [u8],
}

/// 起こす手順のどの段で失敗したか。
pub(crate) enum LaunchError {
    Spawn(SpawnError),
    /// 上限時間内に HELLO が来なかった。`exit` は helper が既に終わっていたときの終わり方。
    Handshake {
        exit: Option<ExitKind>,
    },
    LoadRoundTrip(SendError),
    /// 成功の ack が返らなかった（返ったバイト列）。
    LoadRefused(Vec<u8>),
}

/// helper を起こし、HELLO を待ち、LOAD の返事を読む。
///
/// `on_spawned` は起こした直後（HELLO を待つ前）、`on_hello` は HELLO の直後（LOAD を送る前）に
/// helper の窓の番号を渡して呼ぶ。失敗したときは起こした helper を落としてから戻る。
pub(crate) fn launch_helper(
    window: &ParentMessageWindow,
    launch: HelperLaunch<'_>,
    on_spawned: impl FnOnce(&HelperHandle),
    on_hello: impl FnOnce(u32),
) -> Result<(HelperHandle, LoadAck), LaunchError> {
    let mut helper = spawn(
        launch.helper_exe,
        launch.load_dir,
        launch.dll_name,
        window.hwnd_u32(),
    )
    .map_err(LaunchError::Spawn)?;
    // HELLO の送り手をこの子に縛る。ポンプの後に呼ぶと確かめが飛ぶので必ずここ。
    window.expect_helper_pid(helper.pid());
    on_spawned(&helper);

    let Some(helper_hwnd) = window.pump_until_hello_or(HANDSHAKE_TIMEOUT) else {
        // すぐ終わった helper（引数の誤りなど）なら終わり方を添える。
        return Err(LaunchError::Handshake {
            exit: poll_exit_kind(&mut helper),
        });
    };
    on_hello(helper_hwnd);

    // LOAD 先行（helper 内に DLL を確立＝REQUEST の構造的前提）。
    let load_ack = window
        .send_request(MsgTag::Load, launch.load_params, LOAD_ACK_TIMEOUT)
        .map_err(LaunchError::LoadRoundTrip)?;
    match LoadAck::from_frame(&load_ack) {
        Ok(LoadAck::Failed) | Err(_) => Err(LaunchError::LoadRefused(load_ack)),
        Ok(ack) => Ok((helper, ack)),
    }
}

#[cfg(test)]
#[path = "helper_launch_tests.rs"]
mod helper_launch_tests;
