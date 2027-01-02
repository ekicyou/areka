//! 見張りと MCP の待受の取っ手をまとめ、決まった順に放す。

use areka_mcp::McpServer;
use areka_session::boot_guard::BootGuard;
use areka_session::boot_handoff::BootDoor;
use areka_session::seat_closing::reaping_cut;
use areka_session::session_end::SessionEnded;
use bevy_ecs::world::World;

use super::shut_inbox;

/// 見張りと MCP の待受の取っ手。落とすと [`ProcessHold::let_go`] と同じ順で放す。
pub(crate) struct ProcessHold {
    mcp: Option<McpServer>,
    guard: Option<BootGuard>,
}

impl ProcessHold {
    /// 見張り（無ければ `None`）を預かる。
    pub fn new(guard: Option<BootGuard>) -> Self {
        Self { mcp: None, guard }
    }

    /// 2 つ目の areka からの受け口を開ける。
    pub fn open_door(&mut self) {
        if let Some(guard) = &mut self.guard {
            guard.open_door();
        }
    }

    /// MCP の待受を預かる。
    pub fn keep_mcp(&mut self, mcp: Option<McpServer>) {
        self.mcp = mcp;
    }

    /// World に置く、届いた頼みの箱。
    pub fn door(&self) -> Option<BootDoor> {
        let guard = self.guard.as_ref()?;
        Some(BootDoor(guard.inbox().clone()))
    }

    /// 残っていた頼みを記録して捨て、MCP の待受・受け口・見張りの順に放す（2 回目からは何もしない）。
    pub fn let_go(&mut self) {
        self.close_entrances();
        if let Some(guard) = self.guard.take() {
            // 箱は上で閉じ切ったので、返る頼みは無い。
            let _ = guard.release();
        }
    }

    /// MCP の待受だけを畳み、見張りと受け口をプロセスの終わりまで残す。
    pub fn keep_until_exit(&mut self) {
        self.close_entrances();
        std::mem::forget(self.guard.take());
    }

    /// 終了の後始末の終わり。記憶を全部書き終えていれば放し、まだ書かれうるならプロセスの終わりまで残す。
    pub fn end(&mut self, seats_written: bool, works_written: bool) {
        if seats_written && works_written {
            self.let_go();
        } else {
            self.keep_until_exit();
        }
    }

    /// 箱を閉じ切って残っていた頼みを記録し、MCP の待受を畳む。
    fn close_entrances(&mut self) {
        if let Some(guard) = &self.guard {
            shut_inbox(guard.inbox());
        }
        // 見張りより後に畳むと、次の areka の待受の番号が隣へずれる。
        self.mcp = None;
    }
}

/// 先に降ろした席の記憶が、もう書かれないと言えるか（降ろし中の席を待った後に読む）。
pub(crate) fn seats_written(world: &World) -> bool {
    // OS のセッションの終了の道は、背景の書き込みを待ちきれたかを残さないので、書き終えたとは言えない。
    !reaping_cut(world) && !world.contains_resource::<SessionEnded>()
}

impl Drop for ProcessHold {
    fn drop(&mut self) {
        self.let_go();
    }
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod tests;
