//! SHIORI からの post の入口の型と、完了の知らせの語の定数。

/// post の `Option` のうち効く 3 つ。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PostOptions {
    pub nobreak: bool,
    pub notranslate: bool,
    pub strict: bool,
}

/// 受け側が読み終えた post（返事を持たない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostPost {
    Send {
        script: String,
        options: PostOptions,
        tag: Option<String>,
    },
    Notify {
        event: String,
        references: Vec<String>,
        options: PostOptions,
        tag: Option<String>,
    },
    /// 不正だった `Tag` 付きの post（400 を返すためだけに運ぶ）。
    Invalid { command: String, tag: String },
}

/// `Tag` 付きの post の控え（完了の知らせの宛て）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct PostTicket {
    pub command: String,
    pub tag: String,
}

/// 完了の知らせのイベント名。
pub const COMPLETE_EVENT: &str = "OnHostComplete";
/// 完了の知らせの `Tag` ヘッダ名。
pub const HEADER_TAG: &str = "Tag";
/// 完了の知らせの `Status` ヘッダ名。
pub const HEADER_STATUS: &str = "Status";
/// 最後まで再生した完了の語。
pub const OUTCOME_COMPLETED: &str = "completed";
/// 割り込まれた完了の語。
pub const OUTCOME_INTERRUPTED: &str = "interrupted";
