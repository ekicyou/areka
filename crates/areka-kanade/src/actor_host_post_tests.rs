//! post の写し（[`super::input_of`]）の檻。

use super::input_of;
use crate::host_post::{HostPost, PostOptions, PostTicket};
use crate::request_origin::{RequestOrigin, SenderName};
use crate::schedule::Input;
use crate::talk::{ScriptOrigin, TalkSender};

const ALL: PostOptions = PostOptions {
    nobreak: true,
    notranslate: true,
    strict: true,
};

fn ticket(command: &str) -> Option<PostTicket> {
    Some(PostTicket {
        command: command.into(),
        tag: "t1".into(),
    })
}

#[test]
fn send_maps_to_external_script_with_post_requester() {
    let input = input_of(HostPost::Send {
        script: r"\h\e".into(),
        options: ALL,
        tag: Some("t1".into()),
    });
    let Input::SstpSend { script, ask } = input else {
        panic!("SEND は外からの台本へ写る");
    };
    assert_eq!(script, r"\h\e");
    assert_eq!(
        ask.origin,
        RequestOrigin {
            sender: SenderName::Areka,
            origin: ScriptOrigin::HOST_POST,
        }
    );
    assert_eq!(ask.sender, TalkSender::Runner);
    assert!(ask.nobreak && ask.notranslate);
    assert_eq!(ask.strict, Some(true));
    assert_eq!(ask.ticket, ticket("SEND"));
}

#[test]
fn notify_maps_to_external_event_with_post_requester() {
    let input = input_of(HostPost::Notify {
        event: "OnX".into(),
        references: vec!["a".into(), "".into()],
        options: PostOptions::default(),
        tag: None,
    });
    let Input::SstpNotify {
        event,
        references,
        ask,
    } = input
    else {
        panic!("NOTIFY は外から頼まれたイベントへ写る");
    };
    assert_eq!(event, "OnX");
    assert_eq!(references, ["a", ""]);
    assert_eq!(ask.sender, TalkSender::Runner);
    assert!(!ask.nobreak && !ask.notranslate);
    assert_eq!(ask.strict, None);
    assert_eq!(ask.ticket, None);
}

#[test]
fn tagged_notify_carries_ticket() {
    let Input::SstpNotify { ask, .. } = input_of(HostPost::Notify {
        event: "OnX".into(),
        references: vec![],
        options: PostOptions::default(),
        tag: Some("t1".into()),
    }) else {
        panic!("NOTIFY は外から頼まれたイベントへ写る");
    };
    assert_eq!(ask.ticket, ticket("NOTIFY"));
}

#[test]
fn invalid_maps_to_post_invalid() {
    let Input::PostInvalid { ticket } = input_of(HostPost::Invalid {
        command: "SEND".into(),
        tag: "t1".into(),
    }) else {
        panic!("不正は不正の入力へ写る");
    };
    assert_eq!(
        ticket,
        PostTicket {
            command: "SEND".into(),
            tag: "t1".into()
        }
    );
}
