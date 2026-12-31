//! 他のゴーストから届くイベントの口の型（届けるイベント・受け手での結果・イベントの識別子）。

use crate::change::ShioriMethod;
use areka_actor::ReplySender;
use areka_talk::SecurityLevel;
use std::sync::Arc;

/// 他のゴーストへ届けるイベント（送るのは UI のスレッド）。
pub struct OtherGhostEvent {
    pub id: String,
    /// 受け手の数だけ写さないよう、受け手どうしで共有する。kanade が自分のスレッドで String へ写す。
    pub references: Arc<[Arc<str>]>,
    pub method: ShioriMethod,
    /// Some: 送り手のゴーストの本体側名（`Sender` に使う・raiseother と notifyother）。
    /// None: areka が送る知らせ（OnOtherGhostTalk）。
    pub from: Option<Arc<str>>,
    pub level: SecurityLevel,
    pub reply: Option<ReplySender<OtherGhostOutcome>>,
}

/// 1 つの受け手での結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherGhostOutcome {
    /// GET: 中身のある台本が返った。NOTIFY: 200・204 ほかエラーでない状態。
    Delivered,
    /// GET: 中身のある台本が返らなかった（204・空の台本・エラー応答）。NOTIFY: 400 番台・500 番台と、値を使わない `ErrorLevel` つき。
    Declined { status: u16 },
    /// 受け手の kanade が受けられる相でなかった。
    NotAccepted,
    /// 受け手の SHIORI が返事をせずに失敗した・降ろされていた。
    Failed,
}

/// 他のゴーストから届いたイベントの識別子（名前・送り手・送り手の台本の安全度）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherGhostId {
    pub name: String,
    pub from: Option<Arc<str>>,
    pub level: SecurityLevel,
}

/// 送れないイベントの名前か（空・空白か制御文字だけ・CR／LF／NUL を含む）。許可の表は見ない。
pub(crate) fn is_invalid_name(name: &str) -> bool {
    name.contains(crate::sstp::LINE_BREAKERS)
        || name.chars().all(|c| c.is_whitespace() || c.is_control())
}
