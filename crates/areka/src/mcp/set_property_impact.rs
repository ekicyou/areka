//! `set_property` の影響の記録（次の起動まで残る名前へ書けたときだけ残す）。

use areka_mcp::tools::set_property::Layer;
use areka_runtime::script_impact::{ImpactCaller, record_kept_value};
use areka_sylphya::WriteOutcome;
use areka_sylphya::keytable::{Home, KEY_TABLE, rule_of};

/// 書けて、その名前が次の起動まで残るなら、影響の記録を 1 件残す。
///
/// 答えの届かない書きも記録に残るように、書きの列のスレッドで、結果を UI へ返すより前に呼ぶ。
pub(super) fn record_if_kept(
    outcome: &WriteOutcome,
    ghost: &str,
    layer: Layer,
    property_name: &str,
    value: &str,
) {
    if *outcome == WriteOutcome::Written
        && rule_of(KEY_TABLE, property_name).home == Some(Home::File)
    {
        let caller = ImpactCaller::of_tool("set_property", ghost);
        record_kept_value(&caller, layer.as_str(), property_name, value);
    }
}
