#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! 中継の実行ファイルの入口。
//!
//! 引数は読まない（つなぐ先を変える手段は `AREKA_MCP_PORT` だけ）。標準出力へ書くのは
//! 中継が返す応答の行だけで、記録は全部標準エラーへ出す。リリースのビルドは
//! 窓を持たない。標準入出力が無い起こし方では、標準入力がすぐ終わりになって終わる。

use areka_mcp_bridge::exe;

fn main() -> std::io::Result<()> {
    exe::init_log();
    exe::run()
}
