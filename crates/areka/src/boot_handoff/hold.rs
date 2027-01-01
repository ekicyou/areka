//! 見張りと MCP の待受の取っ手をまとめ、決まった順に放す。

use areka_mcp::McpServer;
use areka_session::boot_guard::BootGuard;
use areka_session::boot_handoff::BootDoor;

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

    /// 箱を閉じ切って残っていた頼みを記録し、MCP の待受を畳む。
    fn close_entrances(&mut self) {
        if let Some(guard) = &self.guard {
            for ask in guard.inbox().shut() {
                tracing::warn!(
                    event = "boot_request_dropped",
                    reason = "closing",
                    ask = ?ask,
                    progress = "not_taken",
                    "[boot_handoff] areka が終わるので、受け取っていない頼みを捨てます"
                );
            }
        }
        // 見張りより後に畳むと、次の areka の待受の番号が隣へずれる。
        self.mcp = None;
    }
}

impl Drop for ProcessHold {
    fn drop(&mut self) {
        self.let_go();
    }
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod tests;
