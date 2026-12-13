//! `BalloonFaceCueSink` の選別と表への書きの決定論テスト。

use std::collections::BTreeMap;

use super::*;
use crate::balloon_props::{BalloonQuantity, FaceProps};
use crate::consumer_ledger::test_support::{broken_custom_cue, carrier_cue};
use dola::cue::ActorKey;
use log_capture_kit::capture;

pub(super) fn props() -> FaceProps {
    FaceProps {
        validwidth: 10,
        validwidth_initial: 9,
        validheight: 20,
        validheight_initial: 19,
        lines: 3,
        lines_initial: 2,
        basepos: (1, 2),
        char_width: Some(8),
        background: None,
        vertical: false,
    }
}

fn table_with(scope: u32, ids: &[u32]) -> BalloonPropsTable {
    let table = BalloonPropsTable::default();
    let faces: BTreeMap<u32, FaceProps> = ids.iter().map(|&id| (id, props())).collect();
    table.install(scope, faces, ids.len() as u32);
    table
}

fn num(table: &BalloonPropsTable, scope: u32) -> Option<String> {
    table.scope_text(scope, BalloonQuantity::Num)
}

fn cue(actor: &str, command: CueCommand) -> TalkCue {
    TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from(actor.to_owned()),
        command,
        dola::TimeSpan::ZERO,
    )
}

fn face(actor: &str, key: &str) -> TalkCue {
    cue(actor, CueCommand::BalloonSurface { key: key.into() })
}

fn run(table: &BalloonPropsTable, cues: Vec<TalkCue>) {
    let mut sink = BalloonFaceCueSink::new(table.clone());
    for c in cues {
        sink.emit(c);
    }
}

#[test]
fn numeric_id_writes_requested_face_for_speaking_scope() {
    let table = table_with(1, &[0, 2, 5]);
    run(&table, vec![face("1", "2")]);
    assert_eq!(num(&table, 1).as_deref(), Some("2"));
    run(&table, vec![face("1", "5"), face("1", "0")]);
    assert_eq!(num(&table, 1).as_deref(), Some("0"), "合図の順の最後が勝つ");
}

#[test]
fn pending_scope_remembers_request_until_install() {
    let table = BalloonPropsTable::default();
    run(&table, vec![face("1", "2")]);
    let faces: BTreeMap<u32, FaceProps> = [0, 2].into_iter().map(|id| (id, props())).collect();
    table.install(1, faces, 2);
    assert_eq!(num(&table, 1).as_deref(), Some("2"));
}

#[test]
fn hide_name_form_and_invalid_keys_are_skipped() {
    let table = table_with(1, &[0, 2]);
    run(&table, vec![face("1", "2")]);
    for key in ["-1", "kami", "-2", "4294967296", ""] {
        run(&table, vec![face("1", key)]);
        assert_eq!(num(&table, 1).as_deref(), Some("2"), "key={key:?}");
    }
}

#[test]
fn over_cap_and_non_numeric_speakers_are_skipped() {
    let table = table_with(0, &[0, 2]);
    run(
        &table,
        vec![face("2147483648", "2"), face("kero", "2"), face("", "2")],
    );
    assert_eq!(num(&table, 0).as_deref(), Some("0"));
}

#[test]
fn other_cues_are_ignored() {
    let table = table_with(1, &[0, 2]);
    run(
        &table,
        vec![carrier_cue("wait", &["1"]), broken_custom_cue("1", "wait")],
    );
    assert_eq!(num(&table, 1).as_deref(), Some("0"));
}

#[test]
fn result_is_logged_at_debug() {
    let table = table_with(1, &[0, 2]);
    let ((), events) = capture(|| run(&table, vec![face("1", "2")]));
    assert!(
        events.iter().any(|e| e.level == tracing::Level::DEBUG
            && e.field_str("event") == Some("balloon_face_requested")),
        "{events:?}"
    );
}
