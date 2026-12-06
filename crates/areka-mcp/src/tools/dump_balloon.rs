//! `dump_balloon` の入口（定義の逐語と引数の詰め替え）。

use serde_json::{Map, Value};

use super::ToolCall;

/// 保存した JSON（doc/ssp-mcp/tools-list-ssp-2.9.42.json）のこのツールの 1 個ぶんを逐語で貼る。
pub(super) const DEFINITION: &str = r##"{
    "name": "dump_balloon",
    "title": "Dump Balloon Image",
    "description": "Get an image (PNG with transparency) of the balloon (speech bubble) of a character as last drawn. While the ghost is still talking the text may be partially drawn; wait until get_status no longer reports talking.",
    "inputSchema": {
        "type": "object",
        "properties": {
            "scope": {
                "type": "integer",
                "description": "Optional: character scope whose balloon is captured (0 = \\0, 1 = \\1, ...). Default 0"
            },
            "hide": {
                "type": "array",
                "items": {
                    "type": "string"
                },
                "description": "Optional: items to leave out; the balloon is then redrawn from its current state without them (the screen is not affected). \"balloonmarker\" = SSTP marker (sender of a script received via SSTP, or \\![set,balloonmarker] text), \"balloonnum\" = \\![set,balloonnum] text"
            },
            "ghost_name": {
                "type": "string",
                "description": "Optional: target ghost name or full path of its root folder"
            }
        }
    }
}"##;

/// `hide` で除く項目。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HideItem {
    BalloonMarker,
    BalloonNum,
}

impl HideItem {
    /// 値の綴り（理由の文に並べる順）。
    pub const NAMES: [&'static str; 2] = ["balloonmarker", "balloonnum"];

    /// 半角の英字の大小を同じとみなして照らす。前後の空白は除かない。
    pub fn parse(text: &str) -> Option<HideItem> {
        if text.eq_ignore_ascii_case(Self::NAMES[0]) {
            Some(HideItem::BalloonMarker)
        } else if text.eq_ignore_ascii_case(Self::NAMES[1]) {
            Some(HideItem::BalloonNum)
        } else {
            None
        }
    }
}

/// 型の付いた引数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub scope: Option<i64>,
    pub ghost_name: Option<String>,
    /// 除く項目（昇順・重複なし）。空なら `hide` 無しと同じ。
    pub hide: Vec<HideItem>,
}

/// 検査を通った arguments を型の付いた引数へ詰め替える（検査の後なので失敗しない）。
pub(super) fn parse(args: &Map<String, Value>) -> ToolCall {
    let mut hide: Vec<HideItem> = super::string_list(args, "hide")
        .iter()
        .filter_map(|text| HideItem::parse(text))
        .collect();
    hide.sort();
    hide.dedup();
    ToolCall::DumpBalloon(Args {
        scope: super::optional_integer(args, "scope"),
        ghost_name: super::optional_string(args, "ghost_name"),
        hide,
    })
}

/// 検査を通った arguments の `hide` の要素のうち、hide の項目でない値を断る（理由は英文）。
pub(super) fn check_values(args: &Map<String, Value>) -> Result<(), String> {
    if super::string_list(args, "hide")
        .iter()
        .all(|text| HideItem::parse(text).is_some())
    {
        Ok(())
    } else {
        Err(format!(
            "argument hide items must be one of {}",
            HideItem::NAMES.join(", ")
        ))
    }
}
