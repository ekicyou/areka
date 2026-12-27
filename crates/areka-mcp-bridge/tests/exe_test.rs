//! 建てた `areka-mcp-bridge.exe` を起こす通しのテスト（本体は `common/exe_cases.rs`）。

use std::process::Command;

#[path = "common/exe_cases.rs"]
mod exe_cases;

fn bridge() -> Command {
    Command::new(env!("CARGO_BIN_EXE_areka-mcp-bridge"))
}
