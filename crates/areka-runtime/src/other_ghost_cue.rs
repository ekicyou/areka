//! `\![raiseother]`・`\![notifyother]`・`\![set,otherghosttalk]` とトークの始まり・終わりを席の線で UI へ運ぶ受け口。

use std::sync::Arc;
use std::sync::mpsc::Sender;

use areka_ghost::sink::{BootCueSink, TalkMeta};
use areka_kanade::talk::{ScriptOrigin, SecurityLevel, SpokenTalk, TalkId};
use dola::cue::TalkCue;
use tracing::{debug, warn};
use wintf::ecs::world::TickWaker;

/// 席の線を UI のスレッドへ流れる値。
#[derive(Debug, Clone, PartialEq)]
pub enum OtherGhostCue {
    Send(OtherGhostSend),
    SetTalkNotice(TalkNoticeMode),
    Began(Arc<SpokenTalk>),
    Ended(Arc<SpokenTalk>),
}

/// 他のゴーストへイベントを送る頼み。
#[derive(Debug, Clone, PartialEq)]
pub struct OtherGhostSend {
    pub verb: OtherGhostVerb,
    /// 名前の欄（バイト値 1 区切りのまま・宛先を引くのは UI）。
    pub targets: String,
    pub event: String,
    pub references: Arc<[Arc<str>]>,
    pub level: SecurityLevel,
    /// 記録用（タグを書いたトーク）。
    pub talk_id: TalkId,
}

/// 送り方（`raiseother` か `notifyother` か）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherGhostVerb {
    Raise,
    Notify,
}

/// 他のゴーストのトークを知らせてもらう時機。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TalkNoticeMode {
    #[default]
    Off,
    Before,
    After,
}

impl TalkNoticeMode {
    /// 知らせの値を読む（`true`・`after` → After、`before` → Before、`false` → Off、ほか → None・小文字だけ）。
    pub fn parse(value: &str) -> Option<TalkNoticeMode> {
        match value {
            "true" | "after" => Some(TalkNoticeMode::After),
            "before" => Some(TalkNoticeMode::Before),
            "false" => Some(TalkNoticeMode::Off),
            _ => None,
        }
    }
}

/// 他のゴーストとのやりとりのタグと喋りの始まり・終わりを席の線へ送る受け口。
pub struct OtherGhostCueSink {
    tx: Sender<OtherGhostCue>,
    talk_id: TalkId,
    level: SecurityLevel,
    spoken: Option<Arc<SpokenTalk>>,
}

impl OtherGhostCueSink {
    /// 席の線の送り端から受け口を組む。
    pub fn new(tx: Sender<OtherGhostCue>) -> Self {
        Self {
            tx,
            talk_id: TalkId(0),
            level: SecurityLevel::Local,
            spoken: None,
        }
    }

    fn send(&self, cue: OtherGhostCue) {
        if self.tx.send(cue).is_err() {
            debug!(
                event = "other_ghost_cue_line_closed",
                talk_id = self.talk_id.0
            );
        } else {
            TickWaker::new().wake();
        }
    }

    fn send_event(&self, verb: OtherGhostVerb, name: &str, params: &[&str]) {
        let event = params.get(1).copied().unwrap_or_default();
        if event.is_empty() {
            warn!(
                event = "other_ghost_cue_no_event",
                tag = %tag_text(name, params),
                talk_id = self.talk_id.0,
                "イベント名の無いタグなので送らない"
            );
            return;
        }
        let references: Arc<[Arc<str>]> = params.iter().skip(2).map(|r| Arc::from(*r)).collect();
        self.send(OtherGhostCue::Send(OtherGhostSend {
            verb,
            targets: params[0].to_owned(),
            event: event.to_owned(),
            references,
            level: self.level,
            talk_id: self.talk_id,
        }));
    }
}

fn tag_text(name: &str, params: &[&str]) -> String {
    std::iter::once(name)
        .chain(params.iter().copied())
        .collect::<Vec<_>>()
        .join(",")
}

impl BootCueSink for OtherGhostCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self::new(self.tx.clone()))
    }

    fn begin_talk(&mut self, talk_id: TalkId, origin: ScriptOrigin, meta: &TalkMeta) {
        self.talk_id = talk_id;
        self.level = if origin.is_external_treated() {
            SecurityLevel::External
        } else {
            SecurityLevel::Local
        };
        match &meta.spoken {
            Some(spoken) => {
                self.spoken = Some(spoken.clone());
                self.send(OtherGhostCue::Began(spoken.clone()));
            }
            None => debug!(event = "other_ghost_talk_unsealed", talk_id = talk_id.0),
        }
    }
}

impl Drop for OtherGhostCueSink {
    fn drop(&mut self) {
        if let Some(spoken) = self.spoken.take() {
            self.send(OtherGhostCue::Ended(spoken));
        }
    }
}

impl dola::cue::CueSink for OtherGhostCueSink {
    fn emit(&mut self, cue: TalkCue) {
        let Some((name, params)) = cue.command.as_command_carrier() else {
            return;
        };
        match (name, params.first().copied().unwrap_or_default()) {
            ("raiseother", _) => self.send_event(OtherGhostVerb::Raise, name, &params),
            ("notifyother", _) => self.send_event(OtherGhostVerb::Notify, name, &params),
            ("set", "otherghosttalk") => {
                let value = params.get(1).copied().unwrap_or_default();
                match TalkNoticeMode::parse(value) {
                    Some(mode) => self.send(OtherGhostCue::SetTalkNotice(mode)),
                    None => warn!(
                        event = "other_ghost_cue_bad_notice_mode",
                        value,
                        talk_id = self.talk_id.0,
                        "知らせの値が読めないので変えない"
                    ),
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "other_ghost_cue_tests.rs"]
mod tests;
