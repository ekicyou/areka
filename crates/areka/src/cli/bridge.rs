//! 中継の引数の見分けと、中継の起動。

use areka_mcp::BridgeCommand;
use areka_mcp_bridge::exe;

use super::parse::{self, ParseNote};

/// 中継の起動と一緒に渡され、効かせなかった物。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BridgeRequest {
    /// 中継の引数に `=` で値が付いていた。
    value_ignored: bool,
    /// 起動オプションの名前（`=` より前・ASCII に直した綴り）。
    options: Vec<String>,
    /// 起動オプションの名前でない引数の数。
    values: usize,
}

/// 中継の引数が在れば Some。記録の用意より前に呼べる。
pub(crate) fn request() -> Option<BridgeRequest> {
    let args: Vec<String> = std::env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    request_from(&args)
}

/// `request` の中身（純粋）。`args[0]` は exe。
fn request_from(args: &[String]) -> Option<BridgeRequest> {
    let is_bridge = |arg: &&String| {
        arg.split('=')
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(BridgeCommand::ARG))
    };
    let (bridge, others): (Vec<&String>, Vec<&String>) = args.iter().skip(1).partition(is_bridge);
    if bridge.is_empty() {
        return None;
    }
    let options: Vec<String> = others
        .iter()
        .filter_map(|arg| option_name(arg))
        .map(|name| name.escape_default().to_string())
        .collect();
    Some(BridgeRequest {
        // `--mcp-bridge=` は `parse` と同じく値なし。
        value_ignored: bridge.iter().any(|arg| {
            arg.split_once('=')
                .is_some_and(|(_, value)| !value.is_empty())
        }),
        values: others.len() - options.len(),
        options,
    })
}

/// 名前の引数なら `=` より前。
fn option_name(arg: &str) -> Option<&str> {
    if arg.starts_with("--") {
        return arg.split('=').next();
    }
    // フォルダ（`/c`）や値（`-1`）と見分けられないので、短い形は表に在る 1 字だけを名前と見る。
    let short = arg.starts_with(['-', '/'])
        && !parse::parse(&[String::new(), arg.to_owned()])
            .notes
            .iter()
            .any(|note| matches!(note, ParseNote::Unknown { .. }));
    short.then_some(arg)
}

/// 中継を動かす。
pub(crate) fn run(request: &BridgeRequest) -> windows_core::Result<()> {
    exe::init_log();
    request.log();
    exe::run().map_err(|error| {
        // OS の失敗の文は日本語になりうるので、種類と番号だけを出す。
        tracing::error!(
            kind = ?error.kind(),
            code = ?error.raw_os_error(),
            "[bridge] could not start the bridge"
        );
        error.into()
    })
}

impl BridgeRequest {
    /// 効かせなかった物の warn を出す。値は数だけにする（`--password` の値などを記録に残さない）。
    fn log(&self) {
        if self.value_ignored {
            tracing::warn!("[bridge] the value of {} is ignored", BridgeCommand::ARG);
        }
        if !self.options.is_empty() || self.values > 0 {
            tracing::warn!(
                options = %self.options.join(" "),
                values = self.values,
                "[bridge] other arguments are ignored"
            );
        }
    }
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod bridge_tests;
