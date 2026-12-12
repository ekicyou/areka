//! 運行表の再生の開始の種類（返事の出どころから、置き換えるか・話していないときだけかを決める）。

use super::events;
use crate::talk::StartKind;

/// 話していないときに返った台本の開始の種類。
pub(super) fn of_reply(origin: &str) -> StartKind {
    if events::value_replaces_active_talk(origin) {
        StartKind::Replacing
    } else {
        StartKind::WhenIdle
    }
}

#[cfg(test)]
#[path = "start_kind_tests.rs"]
mod tests;
