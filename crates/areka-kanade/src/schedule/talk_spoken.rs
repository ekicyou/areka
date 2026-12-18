//! 運行表のトークの喋った中身（元のイベントの付与と、出口での封）。

use std::sync::Arc;

use super::sstp::SAKURASCRIPT_TOOL;
use super::translate::ScriptSource;
use super::{Action, Phase, State};
use crate::talk::{HeardEvent, SpokenTalk, TalkSender};

/// 出どころが SHIORI のイベントなら、その元のイベントを組む（外からの台本には無い）。
pub(super) fn heard_of(source: &ScriptSource) -> Option<Arc<HeardEvent>> {
    match source {
        ScriptSource::Event(event) => Some(Arc::new(HeardEvent {
            id: Arc::from(event.id.as_str()),
            references: Arc::from(event.references.join("\u{1}")),
        })),
        ScriptSource::SstpSend(_) => None,
    }
}

/// 元のイベントの無い再生の開始に `heard` を載せる。
pub(super) fn stamp_heard(heard: Option<Arc<HeardEvent>>, actions: &mut [Action]) {
    let Some(heard) = heard else {
        return;
    };
    for action in actions {
        if let Action::StartTalk(start) = action
            && start.meta.heard.is_none()
        {
            start.meta.heard = Some(Arc::clone(&heard));
        }
    }
}

/// 喋った中身の無い再生の開始に封をし、今のトークの控えにも写す（空の台本には封をしない）。
pub(super) fn seal(state: &mut State, actions: &mut [Action]) {
    for action in actions {
        let Action::StartTalk(start) = action else {
            continue;
        };
        if start.meta.spoken.is_some() || start.script.is_empty() {
            continue;
        }
        start.meta.kinds.sstp_send_owned =
            matches!(&start.meta.sender, TalkSender::Tool(name) if name == SAKURASCRIPT_TOOL);
        let spoken = Arc::new(SpokenTalk::new(
            Arc::from(start.script.as_str()),
            start.meta.heard.take(),
            start.meta.kinds,
        ));
        if let Phase::Steady { talk: Some(active) } | Phase::BootVersion { talk: Some(active) } =
            &mut state.phase
            && active.talk_id == start.talk_id
        {
            active.spoken = Some(Arc::clone(&spoken));
        }
        start.meta.spoken = Some(spoken);
    }
}

#[cfg(test)]
#[path = "talk_spoken_tests.rs"]
mod tests;
