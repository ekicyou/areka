//! SSP 2.9.42 と同じ 10 本のツールの入口。
//!
//! 10 本の表（SSP の並び）・areka 独自のツールの表（`OWN_TABLE`・今は `check_script`・`set_property`・`wait_user_response`・`query_shiori`）・
//! 検査を通った呼び出し・登録表を組む受け口・中継へ渡す定義の列（[`all_specs`]）を置く。
//! 各ツールの定義と引数の詰め替えはツールごとのファイルに持つ。

pub mod bridge;
pub mod outcome;

pub use bridge::{Answer, Pending, ReplyTo, ToolRequest};

pub mod check_script;
pub mod dump_balloon;
pub mod dump_surface;
pub mod get_active_ghost_list;
pub mod get_expression_table;
pub mod get_log;
pub mod get_property;
pub mod get_status;
pub mod query_shiori;
pub mod raise_event;
pub mod reload;
pub mod sakurascript;
pub mod set_property;
pub mod wait_user_response;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use serde_json::{Map, Value};
use tracing::error;

use crate::check::as_integer;
use crate::{ToolFuture, ToolHandler, ToolRegistry, ToolSpec};

/// 返事を待つ上限（本番の値）。
pub const REPLY_WAIT: Duration = Duration::from_secs(10);

/// 検査を通った呼び出し 1 件（型の付いた引数つき）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolCall {
    GetActiveGhostList,
    GetStatus(get_status::Args),
    GetExpressionTable(get_expression_table::Args),
    GetProperty(get_property::Args),
    GetLog(get_log::Args),
    Sakurascript(sakurascript::Args),
    RaiseEvent(raise_event::Args),
    Reload(reload::Args),
    DumpSurface(dump_surface::Args),
    DumpBalloon(dump_balloon::Args),
    /// areka 独自のツール。
    CheckScript(check_script::Args),
    /// areka 独自のツール。
    SetProperty(set_property::Args),
    /// areka 独自のツール。
    WaitUserResponse(wait_user_response::Args),
    /// areka 独自のツール。
    QueryShiori(query_shiori::Args),
}

impl ToolCall {
    /// ツール名（記録に載せる）。
    pub fn name(&self) -> &'static str {
        match self {
            ToolCall::GetActiveGhostList => "get_active_ghost_list",
            ToolCall::GetStatus(_) => "get_status",
            ToolCall::GetExpressionTable(_) => "get_expression_table",
            ToolCall::GetProperty(_) => "get_property",
            ToolCall::GetLog(_) => "get_log",
            ToolCall::Sakurascript(_) => "sakurascript",
            ToolCall::RaiseEvent(_) => "raise_event",
            ToolCall::Reload(_) => "reload",
            ToolCall::DumpSurface(_) => "dump_surface",
            ToolCall::DumpBalloon(_) => "dump_balloon",
            ToolCall::CheckScript(_) => "check_script",
            ToolCall::SetProperty(_) => "set_property",
            ToolCall::WaitUserResponse(_) => "wait_user_response",
            ToolCall::QueryShiori(_) => "query_shiori",
        }
    }
}

/// 検査を通った arguments を `ToolCall` へ詰め替える関数。
pub(crate) type Parse = fn(&Map<String, Value>) -> ToolCall;

/// 10 本の表（定義の文字列, 詰め替え）。並びの正本＝SSP 2.9.42 の `tools/list` の並び。
pub(crate) const TABLE: [(&str, Parse); 10] = [
    (
        get_active_ghost_list::DEFINITION,
        get_active_ghost_list::parse,
    ),
    (get_status::DEFINITION, get_status::parse),
    (
        get_expression_table::DEFINITION,
        get_expression_table::parse,
    ),
    (get_property::DEFINITION, get_property::parse),
    (get_log::DEFINITION, get_log::parse),
    (sakurascript::DEFINITION, sakurascript::parse),
    (raise_event::DEFINITION, raise_event::parse),
    (reload::DEFINITION, reload::parse),
    (dump_surface::DEFINITION, dump_surface::parse),
    (dump_balloon::DEFINITION, dump_balloon::parse),
];

/// areka 独自のツールの表（定義, 詰め替え, help に載せる日本語の 1 行）。SSP の 10 本の後に登録する
/// 後続のツールはここへ 1 行足す。
pub(crate) const OWN_TABLE: [(&str, Parse, &str); 4] = [
    (
        check_script::DEFINITION,
        check_script::parse,
        check_script::SUMMARY_JA,
    ),
    (
        set_property::DEFINITION,
        set_property::parse,
        set_property::SUMMARY_JA,
    ),
    (
        wait_user_response::DEFINITION,
        wait_user_response::parse,
        wait_user_response::SUMMARY_JA,
    ),
    (
        query_shiori::DEFINITION,
        query_shiori::parse,
        query_shiori::SUMMARY_JA,
    ),
];

/// 検査を通った arguments の値をツールの名前で調べる（schema に `enum` を書けない値の検査）。
pub(crate) fn check_values(tool: &str, args: &Map<String, Value>) -> Result<(), String> {
    match tool {
        "dump_balloon" => dump_balloon::check_values(args),
        "wait_user_response" => wait_user_response::check_values(args),
        _ => Ok(()),
    }
}

/// 定義の文字列（MCP のツール定義 1 個ぶん）を `ToolSpec` にする。`name` と `inputSchema`（object）は必須。
pub(crate) fn spec_from_definition(definition: &str) -> Result<ToolSpec, String> {
    let value: Value = serde_json::from_str(definition).map_err(|e| e.to_string())?;
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    Ok(ToolSpec {
        name: text("name").ok_or("definition has no name")?,
        title: text("title"),
        description: text("description"),
        input_schema: value
            .get("inputSchema")
            .and_then(Value::as_object)
            .cloned()
            .ok_or("definition has no inputSchema object")?,
    })
}

/// SSP と同じ 10 本に続けて独自のツールを登録し、アプリ本体が汲む受け口を返す（本番の入口）。
/// 受け口は 1 本で、10 本と独自のツールが同じ受け口へ届く。
/// 受け口は呼び出し側が持つ。アプリ本体へ置くまでに届いた要求は受け口に溜まる。
pub fn all_entrances(reply_wait: Duration) -> (ToolRegistry, Receiver<ToolRequest>) {
    register_rows(rows(), reply_wait)
}

/// 本番の行の並び（SSP と同じ 10 本の [`TABLE`]、続けて独自の [`OWN_TABLE`]）。登録・定義の列・テストが
/// この 1 か所から並びを取る。
pub(crate) fn rows() -> impl Iterator<Item = (&'static str, Parse)> {
    let own = OWN_TABLE
        .iter()
        .map(|&(definition, parse, _)| (definition, parse));
    TABLE.into_iter().chain(own)
}

/// 本番の登録（[`all_entrances`]）と同じ行・同じ順の、ツールの定義の列（SSP と同じ 10 本、続けて独自の
/// ツール）。中継（areka-mcp-bridge）が、areka が居ないときの組み込みの一覧をここから組む。
/// 定義が読めない行は、登録と同じく `error!` 1 件で飛ばす（本番の表では起きない）。
pub fn all_specs() -> Vec<ToolSpec> {
    let read = |(definition, _)| match spec_from_definition(definition) {
        Ok(spec) => Some(spec),
        Err(reason) => {
            error!(%reason, "MCP: ツールの定義が読めない。この行は列に入れない");
            None
        }
    };
    rows().filter_map(read).collect()
}

/// 行を順に登録する（本番の [`all_entrances`] とテストが同じ道を通る）。定義が読めない行は `error!` 1 件で
/// 登録しない（本番の表では起きない）。
pub(crate) fn register_rows(
    rows: impl IntoIterator<Item = (&'static str, Parse)>,
    reply_wait: Duration,
) -> (ToolRegistry, Receiver<ToolRequest>) {
    let (tx, rx) = mpsc::channel();
    let mut registry = ToolRegistry::default();
    for (definition, parse) in rows {
        register_row(&mut registry, &tx, definition, parse, reply_wait);
    }
    (registry, rx)
}

/// 行を 1 つ登録する。呼び出しは送信端 `tx` を通って橋へ渡る。定義が読めない行は `error!` 1 件で登録しない。
fn register_row(
    registry: &mut ToolRegistry,
    tx: &Sender<ToolRequest>,
    definition: &str,
    parse: Parse,
    reply_wait: Duration,
) {
    let spec = match spec_from_definition(definition) {
        Ok(spec) => spec,
        Err(reason) => {
            error!(%reason, "MCP: ツールの定義が読めない。この行は登録しない");
            return;
        }
    };
    let tx = tx.clone();
    let handler: ToolHandler = Arc::new(move |args: Value| -> ToolFuture {
        // object でない arguments は handler の検査が先に弾く。ここでは空として読む。
        let args = match args {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        Box::pin(bridge::call(tx.clone(), parse(&args), reply_wait))
    });
    registry.register(spec, handler);
}

// 以下は各ツールの `parse` が使う読み方。`parse` は検査（`check_arguments`）を通った後にしか呼ばれないので
// 型は合っている。必須の欄も検査が在ることを保証するが、念のため無ければ空の文字列にして panic しない。

fn required_string(args: &Map<String, Value>, key: &str) -> String {
    optional_string(args, key).unwrap_or_default()
}

/// 省略と `null` は `None`。空の文字列はそのまま `Some("")`。
fn optional_string(args: &Map<String, Value>, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn optional_integer(args: &Map<String, Value>, key: &str) -> Option<i64> {
    args.get(key).and_then(as_integer)
}

fn optional_bool(args: &Map<String, Value>, key: &str) -> Option<bool> {
    args.get(key).and_then(Value::as_bool)
}

/// 省略と `null` は空の列。
fn string_list(args: &Map<String, Value>, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tools_tests;

#[cfg(test)]
#[path = "tools_own_tests.rs"]
mod tools_own_tests;

#[cfg(test)]
#[path = "tools_own_socket_tests.rs"]
mod tools_own_socket_tests;

#[cfg(test)]
#[path = "tools_impact_doc_tests.rs"]
mod tools_impact_doc_tests;
