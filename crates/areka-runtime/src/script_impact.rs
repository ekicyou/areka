//! 影響の記録（演技を超えるタグの実行と、残る値の書き込みを、段と出どころを付けて残す）。

use areka_talk::{ScriptOrigin, SenderWord, TalkMeta, TalkSender};

use crate::impact_table::{Impact, impact_of_command};

/// 影響の記録の宛先。
pub const IMPACT_TARGET: &str = "areka::impact";

/// 「誰がしたか」の控え（受け口が `begin_talk` で作る）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpactCaller {
    by: String,
    level: Option<&'static str>,
    ghost: String,
}

impl ImpactCaller {
    /// 台本の出どころと送り手から作る。
    pub fn of_talk(origin: &ScriptOrigin, meta: &TalkMeta) -> Self {
        let replies_to_script_event = origin.sender_type.rest.iter().any(|word| {
            matches!(
                word,
                SenderWord::Raise | SenderWord::Property | SenderWord::Embed
            )
        });
        let by = match &meta.sender {
            TalkSender::Tool(tool) => format!("mcp:{tool}"),
            TalkSender::Ghost(ghost) => format!("other_ghost:{ghost}"),
            TalkSender::Runner if replies_to_script_event => "event_reply".to_owned(),
            TalkSender::Runner => "ghost".to_owned(),
        };
        Self {
            by,
            level: Some(origin.level.wire()),
            ghost: meta.runner.name.clone(),
        }
    }

    /// 台本を通らない MCP の道具の控えを作る（セキュリティレベルは無い）。
    pub fn of_tool(tool: &str, ghost: &str) -> Self {
        Self {
            by: format!("mcp:{tool}"),
            level: None,
            ghost: ghost.to_owned(),
        }
    }

    /// 出どころの呼び名（記録の欄 `by`）。
    pub fn by(&self) -> &str {
        &self.by
    }

    /// 実効のセキュリティレベル（台本を通らない道具では `None`）。
    pub fn level(&self) -> Option<&'static str> {
        self.level
    }
}

/// `begin_talk` を受けていない控え（`by` は `unknown`）。
impl Default for ImpactCaller {
    fn default() -> Self {
        Self {
            by: "unknown".to_owned(),
            level: None,
            ghost: String::new(),
        }
    }
}

/// 中か高のタグ 1 つの段と出どころ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpactStamp {
    pub impact: Impact,
    pub caller: ImpactCaller,
}

/// 段が中か高なら、段と出どころの組を作る（低・段なしなら `None`）。
pub fn stamp(caller: &ImpactCaller, name: &str, params: &[&str]) -> Option<ImpactStamp> {
    let impact = impact_of_command(name, params).filter(|impact| *impact > Impact::Low)?;
    Some(ImpactStamp {
        impact,
        caller: caller.clone(),
    })
}

/// `\!` のタグの要求を送れた後に呼び、段が中か高のときだけ 1 件残す。
pub fn record_command(caller: &ImpactCaller, name: &str, params: &[&str]) {
    let Some(ImpactStamp { impact, caller }) = stamp(caller, name, params) else {
        return;
    };
    let args = [&[name], params].concat().join(",");
    // 綴りには台本の字がそのまま入るので、本物の欄を必ず前に置く。
    tracing::info!(
        target: IMPACT_TARGET,
        event = "script_impact",
        impact = impact.as_str(),
        by = caller.by,
        security_level = caller.level,
        ghost = caller.ghost,
        tag = %format_args!("\\![{args}]"),
        "[impact] handed the command to its feature"
    );
}

/// 次の起動まで残る値を道具が書けた後に呼び、必ず 1 件残す（段は中）。
pub fn record_kept_value(caller: &ImpactCaller, layer: &str, property_name: &str, value: &str) {
    tracing::info!(
        target: IMPACT_TARGET,
        event = "tool_impact",
        impact = Impact::Medium.as_str(),
        by = caller.by,
        ghost = caller.ghost,
        layer,
        property_name,
        value,
        "[impact] wrote a value that is kept until the next start"
    );
}

#[cfg(test)]
#[path = "script_impact_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "script_impact_boot_count_tests.rs"]
mod boot_count_tests;

#[cfg(any(test, feature = "test-support"))]
#[path = "script_impact_test_support.rs"]
pub mod test_support;
