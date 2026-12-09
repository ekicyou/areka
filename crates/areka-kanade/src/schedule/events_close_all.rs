//! `OnCloseAll` の GET と NOTIFY の組み立て（Reference は 1 体へ直した値の `OnClose` と同じ）。

use super::events::{on_close, on_close_notify};
use crate::msg::{CloseReason, EventId, ShioriCall};
use crate::status::ExecutionSnapshot;

const ON_CLOSE_ALL: EventId = EventId::Static("OnCloseAll");

/// `OnCloseAll`（GET・Ref0=`user`／`system`・利用者起因は Ref1／Ref2＝スコープ番号）。
///
/// `reason` が「すべて」の値でも「1 体」の値でも、Reference は `reason.one()` の [`on_close`] と同じ。
pub fn on_close_all(reason: CloseReason, snapshot: &ExecutionSnapshot) -> ShioriCall {
    renamed(on_close(reason.one(), snapshot))
}

/// `OnCloseAll`（NOTIFY・強制終了の通知・Ref0 のみ）。
///
/// Reference は `reason.one()` の [`on_close_notify`] と同じ。
pub fn on_close_all_notify(reason: CloseReason, snapshot: &ExecutionSnapshot) -> ShioriCall {
    renamed(on_close_notify(reason.one(), snapshot))
}

fn renamed(mut call: ShioriCall) -> ShioriCall {
    let (ShioriCall::Get { id, .. } | ShioriCall::Notify { id, .. }) = &mut call;
    *id = ON_CLOSE_ALL;
    call
}

#[cfg(test)]
#[path = "events_close_all_tests.rs"]
mod tests;
