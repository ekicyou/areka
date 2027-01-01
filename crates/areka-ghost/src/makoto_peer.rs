//! MAKOTO の DLL 1 本の相手（補助のプロセスか偽物）の口と、往復・読み込みの失敗の種類。

use std::sync::Arc;

use crate::makoto_link::KillSlot;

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
