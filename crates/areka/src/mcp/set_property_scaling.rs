//! `set_property` の表示倍率の 2 つの名前（`areka.scaling.shell`・`areka.scaling.balloonsync`）の検査と断りの文。
//!
//! 断りの文の正本は `doc/ssp-mcp/areka-tools.md` の `set_property` の節の答えの表。

use areka_mcp::ToolOutcome;
use areka_mcp::tools::outcome;
use areka_mcp::tools::set_property::Layer;
use areka_placement::display_scaling::{parse_balloon_sync, parse_zoom};
use areka_runtime::scaling_write::ScalingChange;
use areka_sylphya::PersistKey;
use areka_sylphya::keytable::{KEY_TABLE, rule_of};

const SHELL_REFUSED: &str = "areka.scaling.shell must be an integer from 25 to 400 (digits only, without sign, spaces, leading zeros or %); nothing was written";
const SYNC_REFUSED: &str =
    "areka.scaling.balloonsync must be true or false (lower case); nothing was written";
const LAYER_REFUSED: &str =
    "this property can be written only to the ghost layer; nothing was written";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScalingKey {
    Shell,
    BalloonSync,
}

/// 2 つの名前のどちらかなら返す（鍵の表と同じ正規化・層は見ない）。
pub(super) fn scaling_key(property_name: &str) -> Option<ScalingKey> {
    let row = rule_of(KEY_TABLE, property_name);
    [
        (PersistKey::DisplayZoom, ScalingKey::Shell),
        (PersistKey::BalloonSync, ScalingKey::BalloonSync),
    ]
    .into_iter()
    .find(|(key, _)| std::ptr::eq(row, rule_of(KEY_TABLE, &key.to_canonical_key())))
    .map(|(_, scaling)| scaling)
}

/// 書いてよい値へ直すか、断りの答えを返す。
pub(super) fn check_scaling(
    key: ScalingKey,
    layer: Layer,
    value: &str,
) -> Result<ScalingChange, ToolOutcome> {
    if layer != Layer::Ghost {
        return Err(outcome::ng(LAYER_REFUSED));
    }
    match key {
        ScalingKey::Shell => parse_zoom(value)
            .map(ScalingChange::Shell)
            .ok_or_else(|| outcome::ng(SHELL_REFUSED)),
        ScalingKey::BalloonSync => parse_balloon_sync(value)
            .map(ScalingChange::BalloonSync)
            .ok_or_else(|| outcome::ng(SYNC_REFUSED)),
    }
}

/// [`check_scaling`] を通し、断ったときは warn を 1 件残す。
pub(super) fn check_and_log(
    key: ScalingKey,
    layer: Layer,
    value: &str,
    ghost: &str,
    property_name: &str,
) -> Result<ScalingChange, ToolOutcome> {
    check_scaling(key, layer, value).inspect_err(|_| {
        tracing::warn!(
            event = "mcp_set_property_scaling_refused",
            ghost,
            property_name,
            layer = layer.as_str(),
            value,
            "[mcp] set_property: 表示倍率の値か層が受け付けられないので書かなかった"
        );
    })
}
