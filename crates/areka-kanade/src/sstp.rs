//! SSTP の入口の外向けの型と検査（結果 3 種・`NotifyArgError`・`validate_notify`）。
//!
//! MCP の側の答えと送出の檻の両方が使う正本。`std` だけに依存する。

/// 外からの台本（`KanadeMsg::SstpSend`）の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SstpSendOutcome {
    /// 新しいトークとして再生を始めた（翻訳を済ませ、再生の開始を送った）。
    Accepted,
    /// 起動・終了・切替の手順の途中で受け付けなかった（何もしていない）。
    NotAccepted,
    /// この依頼の処理の中で kanade が終了系列へ進み止まった（翻訳の輸送路の失敗など）。
    Failed,
}

/// 外から頼まれたイベント（`KanadeMsg::SstpNotify`）の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SstpNotifyOutcome {
    /// SHIORI が空でない台本を返し、再生を始めた。中身は SHIORI が返したまま（翻訳の前）。
    Script(String),
    /// 返り値なし・空の台本・エラー応答（何も再生していない・今の再生に触れていない）。
    NoScript,
    /// 起動・終了・切替の手順の途中で送らなかった。
    NotAccepted,
    /// 往復が失敗した、またはこの依頼の処理の中で kanade が止まった。
    Failed,
}

/// 組を添えて外から頼まれたイベント（`KanadeMsg::SstpQuery`）の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SstpQueryOutcome {
    /// SHIORI が応答を返した（エラー応答も含む）。
    Answered(QueryAnswer),
    /// 応答の状態の番号が読めない。
    Unreadable,
    /// 起動・終了・切替の手順の途中で送らなかった。
    NotAccepted,
    /// 往復が失敗した、またはこの依頼の処理の中で kanade が止まった。
    Failed,
}

/// 問い合わせへの応答の事実と、再生を始めた台本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryAnswer {
    /// 応答の状態の番号（SHIORI4 の負の状態ではその負の数）。
    pub status: i32,
    /// 応答の運ぶ見出し（名前の全体と値・現れた順）。
    pub headers: Vec<(String, String)>,
    pub is_error: bool,
    /// 再生を始めた台本（SHIORI が返したまま・翻訳の前）。
    pub script: Option<String>,
}

/// 頭書きの行を切る 3 字（CR・LF・NUL）。外からの値の検査と取り除きはこの 1 つで書く。
pub(crate) const LINE_BREAKERS: [char; 3] = ['\r', '\n', '\0'];

/// `validate_notify` が断る理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyArgError {
    /// イベントの名前が空か空白だけ。
    EmptyEvent,
    /// イベントの名前か Reference のどれかに CR・LF・NUL が在る。
    ControlCharacter,
}

/// 名前が空か空白だけ（`str::trim` が空）なら `EmptyEvent`、名前か Reference に `'\r'`・`'\n'`・`'\0'`
/// が在れば `ControlCharacter`。それ以外（バイト値 1 などほかの制御文字を含む）は `Ok`。判定は EmptyEvent が先。
pub fn validate_notify(event: &str, references: &[String]) -> Result<(), NotifyArgError> {
    if event.trim().is_empty() {
        return Err(NotifyArgError::EmptyEvent);
    }
    let breaks = |s: &str| s.contains(LINE_BREAKERS);
    if breaks(event) || references.iter().any(|r| breaks(r)) {
        return Err(NotifyArgError::ControlCharacter);
    }
    Ok(())
}

#[cfg(test)]
#[path = "sstp_tests.rs"]
mod tests;
