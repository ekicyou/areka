//! `set_property` の入口（定義・層の名前・型の付いた引数・詰め替え・help の 1 行）。

use serde_json::{Map, Value};

use super::ToolCall;

/// このツールの定義。`check_script` と同じ形で、`property_name`・`ghost_name` の説明は `get_property` と同じ文。
pub(super) const DEFINITION: &str = r##"{
    "name": "set_property",
    "title": "Set Property",
    "description": "areka's own tool (SSP does not have it). Writes a property value by name, the counterpart of get_property. areka decides which names can be written; a name it does not allow is answered with an error and nothing is written. Read the written value back with get_property.",
    "inputSchema": {
        "type": "object",
        "properties": {
            "property_name": {
                "type": "string",
                "description": "Property name"
            },
            "value": {
                "type": "string",
                "description": "Value to write"
            },
            "layer": {
                "type": "string",
                "enum": ["app", "ghost", "shell", "balloon"],
                "description": "Optional: layer to write to; ghost when omitted"
            },
            "ghost_name": {
                "type": "string",
                "description": "Optional: target ghost name or full path of its root folder"
            }
        },
        "required": [
            "property_name",
            "value"
        ]
    }
}"##;

/// help のページに載せる日本語の 1 行。help は HTML へエスケープせずに埋め込むので、`<`・`>`・`&` を書かない。
pub(super) const SUMMARY_JA: &str = "名前を指定して値を書く（書いてよい名前は areka が決める・書いた値は get_property で読み返せる）";

/// 書き込み先の層。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    App,
    Ghost,
    Shell,
    Balloon,
}

impl Layer {
    /// 定義の `enum` と答えの文に載せる名前。
    pub fn as_str(self) -> &'static str {
        match self {
            Layer::App => "app",
            Layer::Ghost => "ghost",
            Layer::Shell => "shell",
            Layer::Balloon => "balloon",
        }
    }
}

/// 型の付いた引数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub property_name: String,
    pub value: String,
    pub layer: Layer,
    pub ghost_name: Option<String>,
}

/// 検査を通った arguments を型の付いた引数へ詰め替える。`layer` の省略と `null` は `ghost`。
pub(super) fn parse(args: &Map<String, Value>) -> ToolCall {
    let layer = match super::optional_string(args, "layer").as_deref() {
        Some("app") => Layer::App,
        Some("shell") => Layer::Shell,
        Some("balloon") => Layer::Balloon,
        _ => Layer::Ghost,
    };
    ToolCall::SetProperty(Args {
        property_name: super::required_string(args, "property_name"),
        value: super::required_string(args, "value"),
        layer,
        ghost_name: super::optional_string(args, "ghost_name"),
    })
}

#[cfg(test)]
#[path = "set_property_tests.rs"]
mod set_property_tests;
