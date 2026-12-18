//! 要求の出どころの規則の檻。
//!
//! 写しの表の 5 行・5 つのカテゴリの基本の出どころ・応答のレベルの解釈の 4 通りを見る。

use super::*;
use crate::schedule::log_capture::{capture, logged_once};
use tracing::Level;

/// 要件の値の 4 つのヘッダ（`SecurityOrigin` は常に `null`）。
fn row(security_level: &'static str, sender: &'static str, sender_type: &str) -> OriginWire {
    OriginWire {
        security_level,
        security_origin: "null",
        sender: sender.into(),
        sender_type: sender_type.to_string(),
    }
}

#[test]
fn areka_events_are_areka_internal_local() {
    // 表の 1 行目: 運行表・選択肢・アンカーのイベント。
    for id in [
        EventId::Static("OnBoot"),
        EventId::Static("OnAnchorSelectEx"),
        EventId::Choice("OnMyChoice".to_string()),
    ] {
        assert_eq!(
            RequestOrigin::of_event(&id).wire(),
            row("local", "areka", "internal"),
            "{id:?}"
        );
    }
}

#[test]
fn raise_event_is_mcp_external_sstp() {
    // 表の 2 行目: MCP の raise_event。
    let id = EventId::Sstp("OnInstallCompleteEx".to_string(), RequestOrigin::MCP_NOTIFY);
    assert_eq!(
        RequestOrigin::of_event(&id).wire(),
        row("local", "MCP", "external,sstp")
    );
}

#[test]
fn external_event_takes_the_requester_origin() {
    let id = EventId::Sstp("OnX".to_string(), HOST_POST);
    assert_eq!(RequestOrigin::of_event(&id), HOST_POST);
    assert_eq!(
        RequestOrigin::of_event(&id).wire(),
        row("local", "areka", "internal")
    );
}

#[test]
fn host_complete_is_areka_ghost() {
    let id = EventId::HostComplete(vec![("Tag".to_string(), "t".to_string())]);
    assert_eq!(id.as_str(), "OnHostComplete");
    assert_eq!(
        RequestOrigin::of_event(&id),
        RequestOrigin {
            sender: SenderName::Areka,
            origin: ScriptOrigin::GHOST,
        }
    );
    assert_eq!(
        RequestOrigin::of_event(&id).wire(),
        row("local", "areka", "internal")
    );
}

#[test]
fn only_host_complete_carries_extra_headers() {
    let extra = vec![
        ("Tag".to_string(), "t".to_string()),
        ("Status".to_string(), "200".to_string()),
    ];
    assert_eq!(
        EventId::HostComplete(extra.clone()).extra_headers(),
        extra.as_slice()
    );
    for id in [
        EventId::Static("OnBoot"),
        EventId::Choice("OnMyChoice".to_string()),
        EventId::Sstp("OnX".to_string(), HOST_POST),
        EventId::Translate(RequestOrigin::MCP_SEND_TRANSLATE),
        EventId::Property("OnP".to_string()),
    ] {
        assert!(id.extra_headers().is_empty(), "{id:?}");
    }
}

const HOST_POST: RequestOrigin = RequestOrigin {
    sender: SenderName::Areka,
    origin: ScriptOrigin::HOST_POST,
};

#[test]
fn sakurascript_translate_is_mcp_internal() {
    // 表の 3 行目: MCP の sakurascript の OnTranslate。
    let id = EventId::Translate(RequestOrigin::MCP_SEND_TRANSLATE);
    assert_eq!(
        RequestOrigin::of_event(&id).wire(),
        row("local", "MCP", "internal")
    );
    assert_eq!(id.as_str(), "OnTranslate");
}

#[test]
fn ghost_reply_translate_is_areka_internal() {
    // 表の 4 行目: ゴースト自身の応答の OnTranslate。
    for source in [
        EventId::Static("OnBoot"),
        EventId::Choice("OnMyChoice".to_string()),
    ] {
        let id = EventId::Translate(RequestOrigin::for_translated(&source));
        assert_eq!(
            RequestOrigin::of_event(&id).wire(),
            row("local", "areka", "internal"),
            "{source:?}"
        );
    }
}

#[test]
fn raise_event_reply_translate_is_areka_external_sstp() {
    // 表の 5 行目: raise_event の応答の OnTranslate。
    let source = EventId::Sstp("OnInstallCompleteEx".to_string(), RequestOrigin::MCP_NOTIFY);
    let id = EventId::Translate(RequestOrigin::for_translated(&source));
    assert_eq!(
        RequestOrigin::of_event(&id).wire(),
        row("local", "areka", "external,sstp")
    );
}

#[test]
fn property_event_is_areka_internal_property_local() {
    // `\![get,property]` の返しのイベント。名前を問わず同じ 4 つの文字。
    for name in ["OnPastaShellScale", "PastaShellScale"] {
        let id = EventId::Property(name.to_string());
        assert_eq!(
            RequestOrigin::of_event(&id).wire(),
            row("local", "areka", "internal,property"),
            "{name}"
        );
    }
}

#[test]
fn base_origins_of_the_five_categories() {
    assert_eq!(
        RequestOrigin::base_of(&EventId::Static("OnBoot")),
        ScriptOrigin::GHOST
    );
    assert_eq!(
        RequestOrigin::base_of(&EventId::Choice("OnMyChoice".to_string())),
        ScriptOrigin::GHOST
    );
    assert_eq!(
        RequestOrigin::base_of(&EventId::Sstp("OnX".to_string(), RequestOrigin::MCP_NOTIFY)),
        ScriptOrigin::MCP_NOTIFY
    );
    assert_eq!(
        RequestOrigin::base_of(&EventId::Translate(RequestOrigin::MCP_SEND_TRANSLATE)),
        ScriptOrigin::MCP_SEND
    );
    assert_eq!(
        RequestOrigin::base_of(&EventId::Property("OnPastaShellScale".to_string())),
        ScriptOrigin::PROPERTY
    );
}

#[test]
fn response_level_absent_is_local() {
    let events = capture(|| {
        assert_eq!(read_response_level(None, "OnBoot"), SecurityLevel::Local);
    });
    assert!(events.is_empty(), "{events:#?}");
}

#[test]
fn response_level_local_is_local() {
    assert_eq!(
        read_response_level(Some("LOCAL"), "OnBoot"),
        SecurityLevel::Local
    );
}

#[test]
fn response_level_external_is_external_ignoring_case() {
    assert_eq!(
        read_response_level(Some("External"), "OnBoot"),
        SecurityLevel::External
    );
}

#[test]
fn response_level_unreadable_warns_once_and_is_local() {
    let events = capture(|| {
        assert_eq!(
            read_response_level(Some("remote"), "OnBoot"),
            SecurityLevel::Local
        );
    });
    let ev = logged_once(&events, Level::WARN, "response_security_level_unreadable");
    assert_eq!(ev.fields.get("id").map(String::as_str), Some("OnBoot"));
    assert_eq!(ev.fields.get("value").map(String::as_str), Some("remote"));
    assert_eq!(events.len(), 1, "{events:#?}");
}

#[test]
fn script_raise_is_areka_internal_raise_with_the_script_level() {
    let local = EventId::ScriptRaise("OnX".to_string(), SecurityLevel::Local);
    assert_eq!(
        RequestOrigin::of_event(&local).wire(),
        row("local", "areka", "internal,raise")
    );
    let external = EventId::ScriptRaise("OnX".to_string(), SecurityLevel::External);
    assert_eq!(
        RequestOrigin::of_event(&external).wire(),
        row("external", "areka", "internal,raise")
    );
}

#[test]
fn script_raise_base_origin_is_raise_lowered_by_the_script_level() {
    for level in [SecurityLevel::Local, SecurityLevel::External] {
        let id = EventId::ScriptRaise("OnX".to_string(), level);
        assert_eq!(
            RequestOrigin::base_of(&id),
            ScriptOrigin::RAISE.lowered_by(level)
        );
    }
}

fn other_ghost(from: Option<&str>, level: SecurityLevel) -> EventId {
    EventId::OtherGhost(crate::other_ghost::OtherGhostId {
        name: "OnHello".to_string(),
        from: from.map(Into::into),
        level,
    })
}

#[test]
fn other_ghost_event_with_a_sender_is_that_ghost_internal_raise() {
    let id = other_ghost(Some("ぱすた"), SecurityLevel::Local);
    assert_eq!(id.as_str(), "OnHello");
    assert_eq!(
        RequestOrigin::of_event(&id),
        RequestOrigin {
            sender: SenderName::Ghost("ぱすた".into()),
            origin: ScriptOrigin::RAISE,
        }
    );
    assert_eq!(
        RequestOrigin::of_event(&id).wire(),
        row("local", "ぱすた", "internal,raise")
    );
}

#[test]
fn other_ghost_event_from_an_external_script_stays_external() {
    let id = other_ghost(Some("ぱすた"), SecurityLevel::External);
    assert_eq!(
        RequestOrigin::of_event(&id).wire(),
        row("external", "ぱすた", "internal,raise")
    );
    assert_eq!(
        RequestOrigin::base_of(&id),
        ScriptOrigin::RAISE.lowered_by(SecurityLevel::External)
    );
}

#[test]
fn other_ghost_event_without_a_sender_is_an_areka_event() {
    for level in [SecurityLevel::Local, SecurityLevel::External] {
        let id = other_ghost(None, level);
        assert_eq!(
            RequestOrigin::of_event(&id),
            RequestOrigin::of_event(&EventId::Static("OnBoot")),
            "{level:?}"
        );
        assert_eq!(
            RequestOrigin::of_event(&id).wire(),
            row("local", "areka", "internal")
        );
    }
}
