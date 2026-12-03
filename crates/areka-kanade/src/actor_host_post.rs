//! 殻が SHIORI からの post（`KanadeMsg::HostPost`）を運行表の入力へ写す。

use crate::host_post::{HostPost, PostTicket};
use crate::schedule::Input;
use crate::schedule::sstp::SstpAsk;

/// post を入力へ写す（返事の控えは作らない）。
pub(crate) fn input_of(post: HostPost) -> Input {
    match post {
        HostPost::Send {
            script,
            options,
            tag,
        } => Input::SstpSend {
            script,
            ask: SstpAsk::post(options, tag, "SEND"),
        },
        HostPost::Notify {
            event,
            references,
            options,
            tag,
        } => Input::SstpNotify {
            event,
            references,
            ask: SstpAsk::post(options, tag, "NOTIFY"),
        },
        HostPost::Invalid { command, tag } => Input::PostInvalid {
            ticket: PostTicket { command, tag },
        },
    }
}

#[cfg(test)]
#[path = "actor_host_post_tests.rs"]
mod tests;
