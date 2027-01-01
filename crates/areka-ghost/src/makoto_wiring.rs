//! MAKOTO の鎖の材料（起こす DLL 1 本の材料と、待つ上限）。

use std::path::PathBuf;
use std::time::Duration;

use areka_shiori_client::CharsetNegotiator;

use crate::makoto_peer::MakotoConnector;

/// 鎖のどちら側か。台詞はゴースト側、シェル側の順に通る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MakotoSide {
    /// ゴーストの `ghost/master`。
    Ghost,
    /// シェルのフォルダ。
    Shell,
}

impl MakotoSide {
    /// 記録の `side` とスレッドの名前に書く語。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ghost => "ghost",
            Self::Shell => "shell",
        }
    }
}

/// 起こす DLL 1 本の材料。
pub struct LinkPlan {
    /// ゴーストの名前（記録に使う）。
    pub ghost: String,
    /// DLL を置いた側。
    pub side: MakotoSide,
    /// 鎖の中の順番（1 から。記録に使う）。
    pub order: usize,
    /// DLL の名前（記録に使う）。
    pub dll: String,
    /// DLL のパス（読み込みの失敗の記録に使う）。
    pub dll_path: PathBuf,
    /// 最初の文字コードを持つ、この DLL だけの交渉の状態。
    pub negotiator: CharsetNegotiator,
    /// 最初の文字コードを採った鍵（記録に使う）。
    pub charset_source: &'static str,
    /// DLL を読み込む手。
    pub connect: MakotoConnector,
}

/// MAKOTO を待つ時間の上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MakotoLimits {
    /// 1 回の往復で応答を待つ時間。
    pub request_timeout: Duration,
    /// 片付けに入ってから、応答か読み込みを待つ時間。
    pub teardown_grace: Duration,
    /// 期限の無い終わり方で、降ろしを始めてから待つ時間。
    pub unload_limit: Duration,
}
