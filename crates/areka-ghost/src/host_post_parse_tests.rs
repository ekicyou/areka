use super::{ParsedPost, parse_post};
use crate::test_log_capture::{assert_logged_event, capture};
use areka_kanade::host_post::{HostPost, PostOptions};
use tracing::Level;

fn msg(lines: &[&str]) -> String {
    let mut s = lines.join("\r\n");
    s.push_str("\r\n");
    s
}

fn send(script: &str, options: PostOptions, tag: Option<&str>) -> ParsedPost {
    ParsedPost::Deliver(HostPost::Send {
        script: script.to_owned(),
        options,
        tag: tag.map(str::to_owned),
    })
}

fn notify(event: &str, references: &[&str], tag: Option<&str>) -> ParsedPost {
    ParsedPost::Deliver(HostPost::Notify {
        event: event.to_owned(),
        references: references.iter().map(|r| (*r).to_owned()).collect(),
        options: PostOptions::default(),
        tag: tag.map(str::to_owned),
    })
}

fn invalid(command: &str, tag: &str, reason: &'static str) -> ParsedPost {
    ParsedPost::Invalid {
        post: HostPost::Invalid {
            command: command.to_owned(),
            tag: tag.to_owned(),
        },
        reason,
    }
}

fn is_unreportable(p: &ParsedPost) -> bool {
    matches!(p, ParsedPost::Unreportable { .. })
}

#[test]
fn send_reads_script() {
    let p = parse_post(&msg(&["Command: SEND", r"Script: \0hello\e"]));
    assert_eq!(p, send(r"\0hello\e", PostOptions::default(), None));
}

#[test]
fn notify_reads_event_and_references() {
    let p = parse_post(&msg(&[
        "Command: NOTIFY",
        "Event: OnMyEvent",
        "Reference0: a",
        "Reference1: b",
    ]));
    assert_eq!(p, notify("OnMyEvent", &["a", "b"], None));
}

#[test]
fn notify_without_references_has_empty_list() {
    let p = parse_post(&msg(&["Command: NOTIFY", "Event: OnX"]));
    assert_eq!(p, notify("OnX", &[], None));
}

#[test]
fn command_must_match_verbatim() {
    for command in ["send", "Send", "notify", "SEND ", "EXECUTE", ""] {
        let line = format!("Command: {command}");
        let p = parse_post(&msg(&[&line, "Script: x", "Event: OnX"]));
        assert!(is_unreportable(&p), "{command:?} -> {p:?}");
    }
}

#[test]
fn missing_command_is_unreportable_without_tag() {
    assert!(is_unreportable(&parse_post(&msg(&["Script: x"]))));
}

#[test]
fn bad_command_with_tag_is_invalid_post_carrying_command() {
    let p = parse_post(&msg(&["Command: send", "Tag: t1", "Script: x"]));
    assert_eq!(p, invalid("send", "t1", "unknown_command"));
}

#[test]
fn missing_command_with_tag_is_invalid_post_with_empty_command() {
    let p = parse_post(&msg(&["Tag: t1", "Script: x"]));
    assert_eq!(p, invalid("", "t1", "unknown_command"));
}

#[test]
fn options_pick_three_words_trimmed() {
    let p = parse_post(&msg(&[
        "Command: SEND",
        "Script: x",
        "Option:  nobreak , notranslate,strict ",
    ]));
    let all = PostOptions {
        nobreak: true,
        notranslate: true,
        strict: true,
    };
    assert_eq!(p, send("x", all, None));
}

#[test]
fn options_ignore_other_words() {
    let p = parse_post(&msg(&[
        "Command: SEND",
        "Script: x",
        "Option: nodescript,notify,NOBREAK,no break,,unknown",
    ]));
    assert_eq!(p, send("x", PostOptions::default(), None));
}

#[test]
fn options_apply_to_notify() {
    let p = parse_post(&msg(&["Command: NOTIFY", "Event: OnX", "Option: nobreak"]));
    assert_eq!(
        p,
        ParsedPost::Deliver(HostPost::Notify {
            event: "OnX".to_owned(),
            references: vec![],
            options: PostOptions {
                nobreak: true,
                ..PostOptions::default()
            },
            tag: None,
        })
    );
}

#[test]
fn empty_tag_is_still_tagged() {
    let p = parse_post(&msg(&["Command: SEND", "Tag:", "Script: x"]));
    assert_eq!(p, send("x", PostOptions::default(), Some("")));
}

#[test]
fn empty_tag_on_invalid_post_is_reported() {
    let p = parse_post(&msg(&["Command: SEND", "Tag:"]));
    assert_eq!(p, invalid("SEND", "", "empty_script"));
}

#[test]
fn tag_value_is_carried_unchanged() {
    let p = parse_post(&msg(&["Command: SEND", "Tag: a b\u{3000} ", "Script: x"]));
    assert_eq!(p, send("x", PostOptions::default(), Some("a b\u{3000} ")));
}

#[test]
fn send_does_not_read_event() {
    let p = parse_post(&msg(&["Command: SEND", "Event: OnX", "Script: x"]));
    assert_eq!(p, send("x", PostOptions::default(), None));
    let p = parse_post(&msg(&["Command: SEND", "Event: OnX"]));
    assert!(is_unreportable(&p));
}

#[test]
fn notify_does_not_read_script() {
    let p = parse_post(&msg(&["Command: NOTIFY", "Script: x", "Event: OnX"]));
    assert_eq!(p, notify("OnX", &[], None));
    let p = parse_post(&msg(&["Command: NOTIFY", "Script: x"]));
    assert!(is_unreportable(&p));
}

#[test]
fn destination_sender_and_charset_are_not_read() {
    let p = parse_post(&msg(&[
        "Command: SEND",
        "IfGhost: someone",
        "Ghost: other",
        "Sender: elsewhere",
        "Charset: Shift_JIS",
        "Script: x",
    ]));
    assert_eq!(p, send("x", PostOptions::default(), None));
}

#[test]
fn reference_gaps_fill_with_empty_strings() {
    let p = parse_post(&msg(&[
        "Command: NOTIFY",
        "Event: OnX",
        "Reference3: d",
        "Reference0: a",
    ]));
    assert_eq!(p, notify("OnX", &["a", "", "", "d"], None));
}

#[test]
fn reference_names_are_case_insensitive() {
    let p = parse_post(&msg(&[
        "Command: NOTIFY",
        "Event: OnX",
        "reference0: a",
        "REFERENCE1: b",
    ]));
    assert_eq!(p, notify("OnX", &["a", "b"], None));
}

#[test]
fn duplicate_reference_keeps_first() {
    let p = parse_post(&msg(&[
        "Command: NOTIFY",
        "Event: OnX",
        "Reference0: first",
        "reference0: second",
    ]));
    assert_eq!(p, notify("OnX", &["first"], None));
}

#[test]
fn reference_999_is_read() {
    let p = parse_post(&msg(&["Command: NOTIFY", "Event: OnX", "Reference999: z"]));
    let ParsedPost::Deliver(HostPost::Notify { references, .. }) = p else {
        panic!("{p:?}");
    };
    assert_eq!(references.len(), 1000);
    assert_eq!(references[999], "z");
}

#[test]
fn reference_out_of_range_is_skipped_with_warn() {
    let mut parsed = None;
    let events = capture(|| {
        parsed = Some(parse_post(&msg(&[
            "Command: NOTIFY",
            "Event: OnX",
            "Reference0: a",
            "Reference1000: big",
            "Reference99999999999999999999999: huge",
        ])));
    });
    assert_eq!(parsed.unwrap(), notify("OnX", &["a"], None));
    assert_logged_event(
        &events,
        Level::WARN,
        "shiori4-host",
        "host_post_reference_out_of_range",
    );
    assert!(events.iter().all(|e| !e.message.contains("big")));
}

#[test]
fn reference_lines_ignored_by_send() {
    let p = parse_post(&msg(&["Command: SEND", "Script: x", "Reference0: a"]));
    assert_eq!(p, send("x", PostOptions::default(), None));
}

#[test]
fn send_without_or_with_empty_script_is_invalid() {
    assert!(is_unreportable(&parse_post(&msg(&["Command: SEND"]))));
    assert!(is_unreportable(&parse_post(&msg(&[
        "Command: SEND",
        "Script:"
    ]))));
    assert_eq!(
        parse_post(&msg(&["Command: SEND", "Tag: t", "Script:"])),
        invalid("SEND", "t", "empty_script")
    );
}

#[test]
fn notify_without_or_with_blank_event_is_invalid() {
    assert!(is_unreportable(&parse_post(&msg(&["Command: NOTIFY"]))));
    assert!(is_unreportable(&parse_post(&msg(&[
        "Command: NOTIFY",
        "Event:"
    ]))));
    assert_eq!(
        parse_post(&msg(&["Command: NOTIFY", "Tag: t"])),
        invalid("NOTIFY", "t", "missing_event")
    );
}

#[test]
fn notify_breaking_control_character_check_is_invalid() {
    let p = parse_post(&msg(&["Command: NOTIFY", "Tag: t", "Event: On\0X"]));
    assert_eq!(p, invalid("NOTIFY", "t", "bad_event"));
    let p = parse_post(&msg(&[
        "Command: NOTIFY",
        "Tag: t",
        "Event: OnX",
        "Reference0: a\rb",
    ]));
    assert_eq!(p, invalid("NOTIFY", "t", "bad_event"));
}

#[test]
fn tag_with_remaining_cr_is_unreportable() {
    let p = parse_post("Command: SEND\r\nTag: t\r\r\nScript: x\r\n");
    assert!(is_unreportable(&p), "{p:?}");
    let p = parse_post("Command: send\r\nTag: t\rx\r\n");
    assert!(is_unreportable(&p), "{p:?}");
}

#[test]
fn lf_only_lines_are_read() {
    let p = parse_post("Command: SEND\nTag: t\nScript: x\n");
    assert_eq!(p, send("x", PostOptions::default(), Some("t")));
}
