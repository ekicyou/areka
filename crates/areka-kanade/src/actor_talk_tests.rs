//! 殻がパラレルの 1 本の開始を、前後の指示と同じ線へ順に送ることの檻。

use std::sync::mpsc;

use super::execute_actions;
use crate::schedule::Action;
use crate::talk::{StartTalk, TalkCommand, TalkId};

#[test]
fn a_parallel_start_goes_out_as_its_own_command_in_batch_order() {
    let (shiori, _calls) = mpsc::channel();
    let (sakura, talks) = mpsc::channel();
    let script = r"\![parallel]\s[5]\e";

    let result = execute_actions(
        vec![
            Action::ResolveChoice {
                talk_id: TalkId(7),
                id: "OnMenu".to_string(),
            },
            Action::StartParallel(StartTalk::new(TalkId(8), script)),
            Action::StartTalk(StartTalk::new(TalkId(9), r"\0next\e")),
        ],
        &shiori,
        &sakura,
        &(Box::new(|_, _| {}) as crate::schedule::resources::ResourceSink),
        None,
        (None, None, None),
    );

    assert!(result.last_reply.is_none(), "SHIORI へは何も送らない");
    let got: Vec<TalkCommand> = talks.try_iter().collect();
    assert!(
        matches!(
            got.as_slice(),
            [
                TalkCommand::ResolveChoice { .. },
                TalkCommand::StartParallel(start),
                TalkCommand::Start(_),
            ] if start.talk_id == TalkId(8) && start.script == script
        ),
        "{got:?}"
    );
}
