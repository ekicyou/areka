//! 中身（私信を含む通知の文と、それを読み上げうる台本）を記録に出さないイベントの判定。

use std::fmt::Debug;

/// 再生した台本を Reference に載せて送り直すイベント。
const SCRIPT_CARRIERS: &[&str] = &[
    "OnBalloonTimeout",
    "OnBalloonClose",
    "OnBalloonBreak",
    "OnChoiceTimeout",
];

/// 中身を記録に出さないイベントか（返事の台本も省く）。
pub(crate) fn is_private(id: &str) -> bool {
    id == "OnOSNotification"
}

/// `shiori_request` の記録に書く Reference。中身を含みうるイベントとその `OnTranslate` では省いた印を返す。
#[expect(
    clippy::ptr_arg,
    reason = "スライスは大きさが決まらず `&dyn Debug` にできない"
)]
pub(crate) fn loggable<'a>(id: &str, references: &'a Vec<String>) -> &'a dyn Debug {
    let source = match id {
        "OnTranslate" => references.get(2).map_or("", String::as_str),
        _ => id,
    };
    if is_private(source) || SCRIPT_CARRIERS.contains(&source) {
        &"（省略）"
    } else {
        references
    }
}

#[cfg(test)]
#[path = "private_event_tests.rs"]
mod tests;
