//! `set_property` の「話すときに手前に出る」の名前（`areka.window.raiseontalk`）の検査と断りの文。
//!
//! 断りの文の正本は `doc/ssp-mcp/areka-tools.md` の `set_property` の節の答えの表。

use areka_mcp::ToolOutcome;
use areka_mcp::tools::outcome;
use areka_mcp::tools::set_property::Layer;
use areka_placement::display_scaling::parse_balloon_sync;
use areka_sylphya::PersistKey;
use areka_sylphya::keytable::{KEY_TABLE, rule_of};

const LAYER_REFUSED: &str =
    "this property can be written only to the ghost layer; nothing was written";
const VALUE_REFUSED: &str =
    "areka.window.raiseontalk must be true or false (lower case); nothing was written";

/// 「話すときに手前に出る」の名前か（鍵の表と同じ正規化・層は見ない）。
pub(super) fn is_raise_on_talk(property_name: &str) -> bool {
    std::ptr::eq(
        rule_of(KEY_TABLE, property_name),
        rule_of(KEY_TABLE, &PersistKey::RaiseOnTalk.to_canonical_key()),
    )
}

/// 層、値の順に見て、書いてよい入／切か断りの答えを返す。断ったときは warn を 1 件残す。
pub(super) fn check(
    layer: Layer,
    value: &str,
    ghost: &str,
    property_name: &str,
) -> Result<bool, ToolOutcome> {
    let checked = if layer == Layer::Ghost {
        parse_balloon_sync(value).ok_or(VALUE_REFUSED)
    } else {
        Err(LAYER_REFUSED)
    };
    checked.map_err(|refused| {
        tracing::warn!(
            event = "mcp_set_property_raise_on_talk_refused",
            ghost,
            property_name,
            layer = layer.as_str(),
            value,
            "[mcp] set_property: 「話すときに手前に出る」の値か層が受け付けられないので書かなかった"
        );
        outcome::ng(refused)
    })
}
