//! `set_property` の処理（書きの結果から答えへの写し）。
//!
//! 答えの文の正本は `doc/ssp-mcp/areka-tools.md` の `set_property` の節の答えの表。

use areka_mcp::ToolOutcome;
use areka_mcp::tools::outcome;
use areka_mcp::tools::set_property::Layer;
use areka_sylphya::WriteOutcome;
use areka_sylphya::keytable::{ByName, KEY_TABLE, Refusal, rule_of};

const FAILED: &str = "failed to write the property";
const REFUSED: &str = "this property cannot be written by name";
const WITHHELD: &str = "areka is running read-only; nothing was written";

/// 公開の鍵の表を引き直して断りの理由を読む（判断はしない）。
#[cfg_attr(not(test), allow(dead_code))]
fn refusal_of(name: &str) -> Option<Refusal> {
    match rule_of(KEY_TABLE, name).by_name {
        ByName::Refused(reason) => Some(reason),
        ByName::Writable => None,
    }
}

/// 書きの結果を答えにする。鍵の表は断ったときだけ引く。
#[cfg_attr(not(test), allow(dead_code))]
fn answer_reading_the_table(
    outcome: WriteOutcome,
    layer: Layer,
    ghost: &str,
    property_name: &str,
) -> ToolOutcome {
    let refusal = match outcome {
        WriteOutcome::Refused => refusal_of(property_name),
        _ => None,
    };
    answer(outcome, layer, refusal, ghost, property_name)
}

/// 書きの結果と断りの理由を答えの文にする。控えたときと理由が引けない断りのときだけ記録を 1 件残す。
#[cfg_attr(not(test), allow(dead_code))]
fn answer(
    outcome: WriteOutcome,
    layer: Layer,
    refusal: Option<Refusal>,
    ghost: &str,
    property_name: &str,
) -> ToolOutcome {
    match outcome {
        WriteOutcome::Written => outcome::ok(&format!("written to the {} layer", layer.as_str())),
        WriteOutcome::Refused => match refusal {
            Some(reason) => {
                let why = match reason {
                    Refusal::RuntimeCommand => "reserved as a runtime command",
                    Refusal::FixedWriterOnly => "only areka itself writes it",
                    Refusal::NotSettable => "a canonical name that cannot be set",
                };
                outcome::ng(format!("{REFUSED} ({why})"))
            }
            None => {
                tracing::error!(
                    event = "mcp_set_property_reason_missing",
                    ghost,
                    property_name,
                    "[mcp] set_property: 断られたのに鍵の表から断りの理由が引けない"
                );
                outcome::ng(REFUSED)
            }
        },
        WriteOutcome::Failed(_) => outcome::ng(FAILED),
        WriteOutcome::Withheld => {
            tracing::warn!(
                event = "mcp_set_property_withheld",
                ghost,
                property_name,
                layer = layer.as_str(),
                "[mcp] set_property: 読み取りだけの走りなので書かなかった"
            );
            outcome::ng(WITHHELD)
        }
    }
}

#[cfg(test)]
#[path = "set_property_tests.rs"]
mod set_property_tests;
