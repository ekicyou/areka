use super::*;
use crate::actor::round_trip_request;
use crate::msg::{EventId, ShioriCall, ShioriFailure, ShioriOutcome};
use crate::schedule::log_capture::capture;
use crate::status::{ExecutionSnapshot, ExecutionStatus};
use areka_shiori_client::pass_thru::SSTP_PASS_THRU;
use tracing::Level;

fn owned(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

#[test]
fn unusable_names_are_refused() {
    for name in ["", " ", "a b", "a:b", "a\u{1}", "a\r\nb", "名前", "a\u{7f}"] {
        assert_eq!(
            PassThru::mcp(owned(&[(name, "v")])),
            Err(PairError::UnusableName(name.to_owned())),
            "{name:?}"
        );
    }
}

#[test]
fn names_that_already_carry_the_prefix_in_use_are_refused() {
    for (prefix, name) in [
        (MCP_PASS_THRU, "X-MCP-PassThru-Command"),
        (MCP_PASS_THRU, "x-mcp-PASSTHRU-Command"),
        (MCP_PASS_THRU, "X-MCP-PassThru-"),
        (SSTP_PASS_THRU, "x-sstp-passthru-Command"),
    ] {
        assert_eq!(
            PassThru::new(prefix, owned(&[(name, "v")])),
            Err(PairError::HasPrefix(name.to_owned())),
            "{prefix} {name}"
        );
    }
}

#[test]
fn names_that_differ_only_in_case_are_refused_with_both_spellings() {
    assert_eq!(
        PassThru::mcp(owned(&[("Mood", "1"), ("Other", "2"), ("mOOD", "3")])),
        Err(PairError::Duplicate("Mood".into(), "mOOD".into()))
    );
}

#[test]
fn values_with_line_breakers_are_refused() {
    for value in ["a\rb", "a\nb", "a\0b", "\r\n"] {
        assert_eq!(
            PassThru::mcp(owned(&[("Command", value)])),
            Err(PairError::LineBreak("Command".into())),
            "{value:?}"
        );
    }
}

#[test]
fn the_first_error_is_returned_pair_by_pair_in_the_order_of_checks() {
    let unusable = |name: &str| Err(PairError::UnusableName(name.into()));
    for (pairs, expected) in [
        // 1 組の中: 使えない名前 → 頭つき → 重なり → 値の改行。
        (
            &[("X-MCP-PassThru-a b", "\n")][..],
            unusable("X-MCP-PassThru-a b"),
        ),
        (
            &[("X-MCP-PassThru-a", "\n")],
            Err(PairError::HasPrefix("X-MCP-PassThru-a".into())),
        ),
        (
            &[("a", "1"), ("A", "\n")],
            Err(PairError::Duplicate("a".into(), "A".into())),
        ),
        // 組の間: 先の組の誤りが先。
        (
            &[("a", "\n"), ("", "1")],
            Err(PairError::LineBreak("a".into())),
        ),
    ] {
        assert_eq!(PassThru::mcp(owned(pairs)), expected, "{pairs:?}");
    }
}

#[test]
fn accepted_pairs_become_headers_of_either_route_unchanged() {
    let pairs = owned(&[
        ("Command", "status"),
        ("cOmmand2", "\u{1}"),
        ("Empty", ""),
        ("Spaces", " \t前後の空白\u{3000} "),
        ("!", "a: b"),
        ("~", "好感度=80"),
    ]);
    for (prefix, built) in [
        ("X-MCP-PassThru-", PassThru::mcp(pairs.clone())),
        (
            "X-SSTP-PassThru-",
            PassThru::new(SSTP_PASS_THRU, pairs.clone()),
        ),
    ] {
        let built = built.expect(prefix);
        let expected: Vec<_> = pairs
            .iter()
            .map(|(name, value)| (format!("{prefix}{name}"), value.clone()))
            .collect();
        assert_eq!(built.prefix(), prefix);
        assert_eq!(built.headers(), expected);
    }
}

#[test]
fn no_pairs_make_no_headers() {
    assert!(PassThru::mcp(vec![]).expect("空").headers().is_empty());
}

fn id_with(name: &str, pass_thru: PassThru) -> PassThruId {
    PassThruId {
        name: name.to_owned(),
        origin: RequestOrigin::MCP_NOTIFY,
        pass_thru,
    }
}

fn unchecked(name: &str, value: &str) -> PassThru {
    PassThru {
        prefix: MCP_PASS_THRU,
        headers: owned(&[(name, value)]),
    }
}

/// 受け手の居ない通路へ往復させる。送ろうとすれば `Ipc`、檻が断れば `Internal` の失敗になる。
fn round_trip_to_nobody(id: PassThruId, references: &[&str]) -> (ShioriFailure, usize) {
    let (shiori, _) = std::sync::mpsc::channel();
    let call = ShioriCall::Get {
        id: EventId::PassThru(id),
        references: references.iter().map(|r| r.to_string()).collect(),
        status: ExecutionStatus::derive(&ExecutionSnapshot::INACTIVE),
    };
    let mut outcome = None;
    let events = capture(|| outcome = Some(round_trip_request(&shiori, call)));
    let Some(ShioriOutcome::Failed(failure)) = outcome else {
        panic!("受け手が居ないので必ず失敗する");
    };
    let refused = events
        .iter()
        .filter(|e| e.level == Level::ERROR && e.event.as_deref() == Some("event_id_not_allowed"))
        .count();
    (failure, refused)
}

#[test]
fn an_event_with_pairs_keeps_its_name_origin_and_headers() {
    let pass_thru = PassThru::mcp(owned(&[("b", "1"), ("a", "")])).expect("使える組");
    let id = EventId::PassThru(id_with("OnQuery", pass_thru.clone()));
    assert_eq!(id.as_str(), "OnQuery");
    assert_eq!(id.extra_headers(), pass_thru.headers());
    let raised = EventId::Sstp("OnQuery".into(), RequestOrigin::MCP_NOTIFY);
    assert_eq!(
        RequestOrigin::of_event(&id),
        RequestOrigin::of_event(&raised)
    );
}

#[test]
fn a_broken_event_with_pairs_is_refused_before_the_wire_with_one_record() {
    let none = || PassThru::mcp(vec![]).expect("空");
    for (id, references) in [
        (id_with("", none()), &[][..]),
        (id_with("On\nX", none()), &[]),
        (id_with("OnX", none()), &["ok", "a\r\nb"]),
        (id_with("OnX", unchecked("X-MCP-PassThru-a\rb", "v")), &[]),
        (
            id_with("OnX", unchecked("X-MCP-PassThru-a", "v\nID: OnY")),
            &[],
        ),
        (id_with("OnX", unchecked("X-MCP-PassThru-a", "v\0")), &[]),
    ] {
        let label = format!("{id:?} {references:?}");
        let (failure, refused) = round_trip_to_nobody(id, references);
        assert!(
            matches!(failure, ShioriFailure::Internal(_)),
            "{label}: {failure:?}"
        );
        assert_eq!(refused, 1, "{label}");
    }
}

#[test]
fn a_checked_event_with_pairs_passes_the_gate() {
    let pass_thru = PassThru::mcp(owned(&[("a", "\u{1} 値")])).expect("使える組");
    let (failure, refused) = round_trip_to_nobody(id_with("名前", pass_thru), &["r0"]);
    assert!(matches!(failure, ShioriFailure::Ipc(_)), "{failure:?}");
    assert_eq!(refused, 0);
}
