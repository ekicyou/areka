//! 台本の頭と追記の始まりの数え方の検査。

use areka_sakura::contract::APPEND_TAG_CARRIER;
use dola::cue::{ActorKey, CueCommand, TalkCue};

use super::TalkOpenings;
use crate::actor::TextLayerRuntime;
use crate::actor::test_support::{emote, instant, text};
use crate::state::TextLayerConfig;

fn append_cue() -> TalkCue {
    instant(
        "0",
        CueCommand::command_carrier(APPEND_TAG_CARRIER, Vec::new()),
    )
}

fn runtime() -> TextLayerRuntime {
    TextLayerRuntime::new(TextLayerConfig::default())
}

fn openings(heads: u64, appends: u64) -> TalkOpenings {
    TalkOpenings { heads, appends }
}

#[test]
fn each_talk_head_and_append_signal_counts_once() {
    let mut rt = runtime();
    assert_eq!(rt.talk_openings(), openings(0, 0));
    for (cue, expected) in [
        (instant("0", CueCommand::ClearAll), openings(1, 0)),
        (append_cue(), openings(1, 1)),
        (instant("0", CueCommand::ClearAll), openings(2, 1)),
        (append_cue(), openings(2, 2)),
    ] {
        rt.apply_cue(&cue);
        assert_eq!(rt.talk_openings(), expected, "{:?}", cue.command);
    }
}

#[test]
fn clear_text_and_expression_changes_do_not_count() {
    let mut rt = runtime();
    for cue in [
        text("0", "はい"),
        emote("0", "1"),
        instant("0", CueCommand::Clear),
        text("1", "ええ"),
    ] {
        rt.apply_cue(&cue);
        assert_eq!(rt.talk_openings(), openings(0, 0), "{:?}", cue.command);
    }
}

#[test]
fn the_preview_of_upcoming_cues_does_not_count() {
    let mut rt = runtime();
    rt.preview_talk(&[instant("0", CueCommand::ClearAll), text("0", "はい")]);
    rt.preview_talk(&[append_cue(), text("0", "ええ")]);
    assert_eq!(rt.talk_openings(), openings(0, 0));
}

#[test]
fn forgetting_an_actor_keeps_the_counts() {
    let mut rt = runtime();
    rt.apply_cue(&instant("0", CueCommand::ClearAll));
    rt.apply_cue(&append_cue());
    rt.forget_actor(&mut bevy_ecs::world::World::new(), &ActorKey::from("0"));
    assert_eq!(rt.talk_openings(), openings(1, 1));
}
