//! 台本が順番待ちの隠れているゴーストへ宛てた台本とイベントを断ることのテスト。

use crate::session_tests::events_named;
use std::sync::mpsc::Receiver;

use areka_kanade::KanadeMsg;
use areka_mcp::tools::{Pending, get_status, query_shiori, raise_event, sakurascript};
use areka_session::ghost_swap;
use log_capture_kit::{CapturedEvent, capture};

use super::kanade_fake_test_support::{answer, body_and_error, try_outcome};
use super::resolve::resolve_seats_tests::two_seat_world;
use super::*;

/// 2 体のうち後のゴーストが表示中で、先の「ぱすた」が隠れている World。
fn pasta_hidden() -> (World, Vec<ActiveGhost>, Vec<Receiver<KanadeMsg>>) {
    let (mut world, actives, kanades) = two_seat_world();
    ghost_swap::install(&mut world);
    ghost_swap::enter_for_test(&mut world, actives[1].seat);
    (world, actives, kanades)
}

fn script(ghost_name: Option<&str>) -> ToolCall {
    ToolCall::Sakurascript(sakurascript::Args {
        script: r"\0hello\e".to_owned(),
        ghost_name: ghost_name.map(str::to_owned),
        strict: None,
    })
}

fn event(ghost_name: Option<&str>) -> ToolCall {
    ToolCall::RaiseEvent(raise_event::Args {
        event: "OnProbe".to_owned(),
        references: vec![],
        ghost_name: ghost_name.map(str::to_owned),
        strict: None,
    })
}

fn call(
    world: &mut World,
    actives: &[ActiveGhost],
    call: ToolCall,
) -> (Pending, Vec<CapturedEvent>) {
    let (request, pending) = ToolRequest::new(call);
    let ((), events) = capture(|| dispatch(world, actives, request));
    (pending, events)
}

fn withheld(events: &[CapturedEvent]) -> Vec<[Option<&str>; 2]> {
    events_named(events, "ghost_swap_event_withheld")
        .into_iter()
        .map(|e| [e.field_str("ghost"), e.field_str("name")])
        .collect()
}

#[test]
fn named_script_to_a_waiting_ghost_is_refused() {
    let (mut world, actives, kanades) = pasta_hidden();
    ghost_swap::hold_for_test(&mut world, actives[0].seat);

    for (tool, name) in [
        (script(Some("ぱすた")), "sakurascript"),
        (event(Some("ぱすた")), "OnProbe"),
    ] {
        let (pending, events) = call(&mut world, &actives, tool);
        assert_eq!(
            body_and_error(&answer(&pending)),
            ("NG:the ghost cannot accept a script now".to_owned(), true),
            "{name}"
        );
        assert_eq!(withheld(&events), [[Some("Pasta"), Some(name)]]);
        assert!(kanades[0].try_recv().is_err(), "{name}");
    }

    // 読むだけの道具は止めない。
    let status = ToolCall::GetStatus(get_status::Args {
        ghost_name: Some("ぱすた".to_owned()),
    });
    let _ = call(&mut world, &actives, status);
    assert!(matches!(
        kanades[0].try_recv(),
        Ok(KanadeMsg::StatusQuery { .. })
    ));

    // 省いた宛先（表示中のゴースト）へは届く。
    let _ = call(&mut world, &actives, script(None));
    let _ = call(&mut world, &actives, event(None));
    assert!(matches!(
        kanades[1].try_iter().collect::<Vec<_>>()[..],
        [KanadeMsg::SstpSend { .. }, KanadeMsg::SstpNotify { .. }]
    ));
}

#[test]
fn named_script_reaches_a_hidden_ghost_that_has_nothing_waiting() {
    let (mut world, actives, kanades) = pasta_hidden();

    for tool in [script(Some("ぱすた")), event(Some("ぱすた"))] {
        let (pending, events) = call(&mut world, &actives, tool);
        assert_eq!(try_outcome(&pending), None, "断らずに返事を待つ");
        assert!(withheld(&events).is_empty());
    }
    assert!(matches!(
        kanades[0].try_iter().collect::<Vec<_>>()[..],
        [KanadeMsg::SstpSend { .. }, KanadeMsg::SstpNotify { .. }]
    ));
}

#[test]
fn named_query_to_a_waiting_ghost_is_refused() {
    let (mut world, actives, kanades) = pasta_hidden();
    ghost_swap::hold_for_test(&mut world, actives[0].seat);
    let query = ToolCall::QueryShiori(query_shiori::Args {
        event: "OnProbeQuery".to_owned(),
        references: vec![],
        passthru: vec![],
        ghost_name: Some("ぱすた".to_owned()),
    });

    let (pending, events) = call(&mut world, &actives, query);
    assert_eq!(
        body_and_error(&answer(&pending)),
        ("NG:the ghost cannot accept a script now".to_owned(), true)
    );
    assert_eq!(withheld(&events), [[Some("Pasta"), Some("OnProbeQuery")]]);
    assert!(kanades[0].try_recv().is_err());
}
