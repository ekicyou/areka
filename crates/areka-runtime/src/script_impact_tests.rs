//! 影響の記録のテスト（出どころの呼び名・記録の件数・欄の順と渡し方）。

use areka_ghost::sink::{TalkMeta, TalkRunner, TalkSender};
use areka_kanade::talk::{
    ScriptOrigin, SecurityLevel, SenderHead, SenderType, SenderWord, SstpKind,
};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::{IMPACT_TARGET, ImpactCaller, ImpactStamp, record_command, record_kept_value, stamp};
use crate::impact_table::Impact;

const EMBED: ScriptOrigin = ScriptOrigin {
    sender_type: SenderType {
        head: SenderHead::Internal,
        rest: &[SenderWord::Embed],
    },
    sstp: SstpKind::NotSstp,
    level: SecurityLevel::Local,
};

const ORIGINS: [ScriptOrigin; 7] = [
    ScriptOrigin::GHOST,
    ScriptOrigin::HOST_POST,
    ScriptOrigin::MCP_SEND,
    ScriptOrigin::MCP_NOTIFY,
    ScriptOrigin::RAISE,
    ScriptOrigin::PROPERTY,
    EMBED,
];

fn caller(origin: ScriptOrigin, sender: TalkSender) -> ImpactCaller {
    let meta = TalkMeta {
        runner: TalkRunner {
            name: "えも".to_owned(),
            place: None,
        },
        sender,
        ..TalkMeta::default()
    };
    ImpactCaller::of_talk(&origin, &meta)
}

fn tool(name: &str) -> TalkSender {
    TalkSender::Tool(name.to_owned())
}

fn sakurascript() -> ImpactCaller {
    caller(ScriptOrigin::MCP_SEND, tool("sakurascript"))
}

fn impact_events(f: impl FnOnce()) -> Vec<CapturedEvent> {
    let ((), events) = capture(f);
    events
        .into_iter()
        .filter(|e| e.target == IMPACT_TARGET)
        .collect()
}

fn only(events: Vec<CapturedEvent>) -> CapturedEvent {
    let [event] = <[CapturedEvent; 1]>::try_from(events).expect("影響の記録はちょうど 1 件");
    event
}

fn field_order(event: &CapturedEvent) -> Vec<&str> {
    event
        .fields
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| *name != "message")
        .collect()
}

#[test]
fn a_tool_or_another_ghost_is_named_whatever_the_origin_is() {
    for origin in ORIGINS {
        for (sender, by) in [
            (tool("sakurascript"), "mcp:sakurascript"),
            (tool("raise_event"), "mcp:raise_event"),
            (TalkSender::Ghost("となり".to_owned()), "other_ghost:となり"),
        ] {
            assert_eq!(caller(origin, sender).by(), by, "{origin:?}");
        }
    }
}

#[test]
fn the_ghosts_own_script_is_told_apart_from_a_reply_to_a_script_event() {
    let expected = [
        "ghost",
        "ghost",
        "ghost",
        "ghost",
        "event_reply",
        "event_reply",
        "event_reply",
    ];
    for (origin, by) in ORIGINS.into_iter().zip(expected) {
        assert_eq!(caller(origin, TalkSender::Runner).by(), by, "{origin:?}");
    }
}

#[test]
fn equal_origins_from_mcp_and_from_shiori_get_different_names() {
    assert_eq!(ScriptOrigin::MCP_SEND, ScriptOrigin::HOST_POST);
    let post = caller(ScriptOrigin::HOST_POST, TalkSender::Runner);
    assert_eq!(sakurascript().by(), "mcp:sakurascript");
    assert_eq!(post.by(), "ghost");
}

#[test]
fn the_lowered_security_level_is_recorded() {
    let lowered = ScriptOrigin::GHOST.lowered_by(SecurityLevel::External);
    for (origin, level) in [(ScriptOrigin::GHOST, "local"), (lowered, "external")] {
        let caller = caller(origin, TalkSender::Runner);
        assert_eq!(caller.level(), Some(level));
        let event = only(impact_events(|| {
            record_command(&caller, "updatebymyself", &[])
        }));
        assert_eq!(event.field_str("security_level"), Some(level));
    }
}

#[test]
fn a_caller_that_never_began_a_talk_is_unknown_and_still_recorded() {
    let caller = ImpactCaller::default();
    assert_eq!((caller.by(), caller.level()), ("unknown", None));
    let event = only(impact_events(|| {
        record_command(&caller, "updatebymyself", &[])
    }));
    assert_eq!(event.field_str("by"), Some("unknown"));
    assert_eq!(
        field_order(&event),
        ["event", "impact", "by", "ghost", "tag"]
    );
}

#[test]
fn only_medium_and_high_tags_are_stamped_and_recorded_once() {
    let caller = sakurascript();
    let cases: [(&str, &[&str], Option<Impact>); 4] = [
        (
            "execute",
            &["install", "url", "https://example.com/a.nar"],
            Some(Impact::Medium),
        ),
        ("open", &["file", "a.txt"], Some(Impact::High)),
        ("raise", &["OnTest"], None),
        ("nosuch", &["a"], None),
    ];
    for (name, params, impact) in cases {
        let expected = impact.map(|impact| ImpactStamp {
            impact,
            caller: caller.clone(),
        });
        assert_eq!(stamp(&caller, name, params), expected, "{name}");
        let events = impact_events(|| record_command(&caller, name, params));
        let recorded: Vec<_> = events.iter().map(|e| e.field_str("impact")).collect();
        let expected: Vec<_> = impact.iter().map(|i| Some(i.as_str())).collect();
        assert_eq!(recorded, expected, "{name}");
    }
}

#[test]
fn the_jump_tag_is_stamped_by_its_carrier_name() {
    let stamped = stamp(&sakurascript(), "\\j", &["https://example.com/"]);
    assert_eq!(stamped.map(|s| s.impact), Some(Impact::High));
}

#[test]
fn a_tag_record_puts_the_caller_before_the_tag_and_keeps_single_backslashes() {
    let event = only(impact_events(|| {
        record_command(
            &sakurascript(),
            "execute",
            &["install", "path", r#"C:\nar\a.nar by="ghost""#],
        )
    }));
    assert_eq!(event.level, Level::INFO);
    assert_eq!(
        event.message(),
        "[impact] handed the command to its feature"
    );
    assert_eq!(
        field_order(&event),
        ["event", "impact", "by", "security_level", "ghost", "tag"]
    );
    assert_eq!(event.field_str("event"), Some("script_impact"));
    assert_eq!(event.field_str("impact"), Some("medium"));
    assert_eq!(event.field_str("by"), Some("mcp:sakurascript"));
    assert_eq!(event.field_str("security_level"), Some("local"));
    assert_eq!(event.field_str("ghost"), Some("えも"));
    assert_eq!(
        event.field("tag"),
        Some(r#"\![execute,install,path,C:\nar\a.nar by="ghost"]"#)
    );
}

#[test]
fn a_tag_without_arguments_is_rebuilt_without_a_comma() {
    let event = only(impact_events(|| {
        record_command(&sakurascript(), "updatebymyself", &[])
    }));
    assert_eq!(event.field("tag"), Some(r"\![updatebymyself]"));
}

#[test]
fn a_kept_value_is_recorded_with_the_tool_and_the_value_as_written() {
    let caller = ImpactCaller::of_tool("set_property", "えも");
    assert_eq!((caller.by(), caller.level()), ("mcp:set_property", None));
    let event = only(impact_events(|| {
        record_kept_value(&caller, "ghost", "areka.scaling.shell", "150")
    }));
    assert_eq!(event.level, Level::INFO);
    assert_eq!(
        event.message(),
        "[impact] wrote a value that is kept until the next start"
    );
    assert_eq!(
        field_order(&event),
        [
            "event",
            "impact",
            "by",
            "ghost",
            "layer",
            "property_name",
            "value"
        ]
    );
    for (name, value) in [
        ("event", "tool_impact"),
        ("impact", "medium"),
        ("by", "mcp:set_property"),
        ("ghost", "えも"),
        ("layer", "ghost"),
        ("property_name", "areka.scaling.shell"),
        ("value", "150"),
    ] {
        assert_eq!(event.field_str(name), Some(value), "{name}");
    }
}
