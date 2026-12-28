//! 通知の中身から `OnOSNotification` の Reference を組み立てる。

/// イベント名。
pub(super) const EVENT_ID: &str = "OnOSNotification";

/// 通知の中身。中身を持つので Debug を付けない。
pub(super) struct Content {
    pub family: Option<String>,
    pub app: Option<String>,
    pub texts: Vec<String>,
}

/// 送り元・題・本文の 3 つの Reference を組み立てる。無い値は空文字。
pub(super) fn references(content: &Content) -> Vec<String> {
    let title = content.texts.first().map(String::as_str);
    let body: Vec<String> = content.texts.iter().skip(1).map(|t| clean(t)).collect();
    vec![
        clean(content.app.as_deref().unwrap_or_default()),
        clean(title.unwrap_or_default()),
        body.join("\u{1}"),
    ]
}

/// 改行・タブ・バイト値 1 を空白にしてから、さくらスクリプトとして読まれる `\` と `%` を打ち消す。
fn clean(value: &str) -> String {
    value
        .replace("\r\n", " ")
        .replace(['\r', '\n', '\t', '\u{1}'], " ")
        .replace('\\', r"\\")
        .replace('%', r"\%")
}

#[cfg(test)]
#[path = "event_tests.rs"]
mod tests;
