//! `\![raise]`・`\![notify]` の受け口。

use std::sync::mpsc::Sender;

use areka_kanade::sstp::validate_notify;
use areka_kanade::{KanadeMsg, ScriptRaise, ShioriMethod};
use areka_sakura::contract::{CueCommand, CueSink, ScriptOrigin, TalkCue, TalkId};
use areka_talk::{SecurityLevel, TalkMeta};
use tracing::{debug, warn};

use crate::sink::BootCueSink;

/// `\![raise,…]` の運搬名。
pub const SCRIPT_RAISE_CUE_NAME: &str = "raise";
/// `\![notify,…]` の運搬名。
pub const SCRIPT_NOTIFY_CUE_NAME: &str = "notify";

/// `\![raise]`・`\![notify]` の台本のスレッド側の受け口。
///
/// `Clone` を持たない: 複製は前のトークの番号を引き継がず、`begin_talk` で受け直す。
pub struct ScriptRaiseCueSink {
    kanade: Sender<KanadeMsg>,
    talk: Option<(TalkId, ScriptOrigin)>,
}

impl ScriptRaiseCueSink {
    /// kanade の送出端から作る。
    pub fn new(kanade: Sender<KanadeMsg>) -> Self {
        Self { kanade, talk: None }
    }
}

fn method_of(name: &str) -> Option<ShioriMethod> {
    match name {
        SCRIPT_RAISE_CUE_NAME => Some(ShioriMethod::Get),
        SCRIPT_NOTIFY_CUE_NAME => Some(ShioriMethod::Notify),
        _ => None,
    }
}

impl CueSink for ScriptRaiseCueSink {
    fn emit(&mut self, cue: TalkCue) {
        let Some((tag, tokens)) = cue.command.as_command_carrier() else {
            match &cue.command {
                CueCommand::Custom { command, .. } if method_of(command).is_some() => warn!(
                    event = "script_raise_non_canonical",
                    command = ?cue.command,
                    "ScriptRaiseCueSink: 自分宛の非正準 Custom params を送らない"
                ),
                _ => debug!(
                    command = ?cue.command,
                    "ScriptRaiseCueSink: 非キャリア／他人宛の cue を良性スキップ（担当外）"
                ),
            }
            return;
        };
        let Some(method) = method_of(tag) else {
            debug!(name = tag, "ScriptRaiseCueSink: 担当外の命令を良性スキップ");
            return;
        };

        let Some((talk_id, origin)) = self.talk else {
            warn!(
                event = "script_raise_no_talk",
                tag,
                name = ?tokens.first(),
                "ScriptRaiseCueSink: トークの番号を受ける前に着いたため送らない"
            );
            return;
        };
        let level = if origin.is_external_treated() {
            SecurityLevel::External
        } else {
            SecurityLevel::Local
        };

        let id = match tokens.first() {
            Some(id) if !id.trim().is_empty() => *id,
            _ => {
                warn!(
                    event = "script_raise_empty_event",
                    tag,
                    tokens = ?tokens,
                    talk_id = talk_id.0,
                    sender_type = %origin.sender_type.render(),
                    security_level = level.wire(),
                    "ScriptRaiseCueSink: イベント名が無い・空・空白だけのため送らない"
                );
                return;
            }
        };
        let references: Vec<String> = tokens[1..].iter().map(|s| s.to_string()).collect();

        if let Err(error) = validate_notify(id, &references) {
            warn!(
                event = "script_raise_control_char",
                tag,
                name = ?id,
                reference_count = references.len(),
                error = ?error,
                "ScriptRaiseCueSink: イベント名か Reference に改行・NUL があるため送らない"
            );
            return;
        }

        let msg = KanadeMsg::ScriptRaise(ScriptRaise {
            id: id.to_string(),
            references,
            method,
            talk_id,
            level,
        });
        if self.kanade.send(msg).is_err() {
            warn!(
                event = "script_raise_kanade_gone",
                tag,
                name = ?id,
                "ScriptRaiseCueSink: kanade が止まっているため送れない"
            );
        }
    }
}

impl BootCueSink for ScriptRaiseCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self::new(self.kanade.clone()))
    }

    fn begin_talk(&mut self, talk_id: TalkId, origin: ScriptOrigin, _meta: &TalkMeta) {
        self.talk = Some((talk_id, origin));
    }
}

#[cfg(test)]
#[path = "script_raise_sink_tests.rs"]
mod script_raise_sink_tests;
