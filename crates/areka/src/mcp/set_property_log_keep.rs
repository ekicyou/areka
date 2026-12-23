//! `set_property` の記録を残す日数の名前（`areka.log.keepdays`）の検査と断りの文。
//!
//! 断りの文の正本は `doc/ssp-mcp/areka-tools.md` の `set_property` の節の答えの表。

use areka_mcp::ToolOutcome;
use areka_mcp::tools::outcome;
use areka_mcp::tools::set_property::Layer;
use areka_session::log_file::retention::parse_keep_days;
use areka_sylphya::PersistKey;
use areka_sylphya::keytable::{KEY_TABLE, rule_of};

const LAYER_REFUSED: &str =
    "this property can be written only to the app layer; nothing was written";
const VALUE_REFUSED: &str = "areka.log.keepdays must be an integer from 1 to 9999999999 (digits only, without sign, spaces or leading zeros); nothing was written";

/// 残す日数の名前か（鍵の表と同じ正規化・層は見ない）。
pub(super) fn is_log_keep(property_name: &str) -> bool {
    std::ptr::eq(
        rule_of(KEY_TABLE, property_name),
        rule_of(KEY_TABLE, &PersistKey::LogKeepDays.to_canonical_key()),
    )
}

/// 層、値の順に見て、書いてよい日数か断りの答えを返す。断ったときは warn を 1 件残す。
pub(super) fn check(
    layer: Layer,
    value: &str,
    ghost: &str,
    property_name: &str,
) -> Result<u64, ToolOutcome> {
    let checked = if layer == Layer::App {
        parse_keep_days(value).ok_or(VALUE_REFUSED)
    } else {
        Err(LAYER_REFUSED)
    };
    checked.map_err(|refused| {
        tracing::warn!(
            event = "mcp_set_property_log_keep_refused",
            ghost,
            property_name,
            layer = layer.as_str(),
            value,
            "[mcp] set_property: 記録を残す日数の値か層が受け付けられないので書かなかった"
        );
        outcome::ng(refused)
    })
}
