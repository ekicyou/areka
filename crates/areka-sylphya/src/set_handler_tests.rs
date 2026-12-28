//! 名前での書きが番人を通って受け手へ渡ること・断りの答えと警告のテスト。

use std::sync::Mutex;

use log_capture_kit::CapturedEvent;
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;
use crate::key::selector_text;
use crate::persist::withhold::WithholdGuard;
use crate::store::{FsBackend, MemBackend};
use crate::test_log_capture::capture;
use crate::{
    AskerId, Kvs, PersistScope, ScopeRoots, SylphyaInit, SylphyaParts, WriteFailed, WriteOutcome,
    spawn_sylphya,
};

const SHAPE: &str = "currentghost.seriko.tooltip.scope(*).textlist(*).text";
const KEY: &str = "CurrentGhost.seriko.tooltip.scope(0).textlist(Head.Top).text";
const SECRET: &str = "secret-value-7f3a";
const REASON: &str = "the region name is empty";
const GHOST_ONLY: &str = "this property can be written only to the ghost layer";
const LAYERS: [PersistScope; 4] = [
    PersistScope::App,
    PersistScope::Ghost,
    PersistScope::Shell,
    PersistScope::Balloon,
];

/// 受けた（読んだ名前, 書かれた綴り, 値）を控え、決めた答えを返す受け手。
struct Recorder {
    seen: Mutex<Vec<(String, String, String)>>,
    answer: Result<(), &'static str>,
}

impl Recorder {
    fn answering(answer: Result<(), &'static str>) -> Arc<Self> {
        Arc::new(Recorder {
            seen: Mutex::default(),
            answer,
        })
    }

    fn seen(&self) -> Vec<(String, String, String)> {
        self.seen.lock().unwrap().clone()
    }
}

impl SetHandler for Recorder {
    fn set(&self, request: SetRequest<'_>) -> Result<(), &'static str> {
        self.seen.lock().unwrap().push((
            request.path.to_canonical_string(),
            request.raw_key.to_owned(),
            request.value.to_owned(),
        ));
        self.answer
    }
}

fn spawn() -> SylphyaParts {
    spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()))
}

fn shape() -> PullShape {
    PullShape::parse(SHAPE).unwrap()
}

fn stop(parts: SylphyaParts) {
    parts.publisher.close();
    parts.handle.join().expect("join");
}

/// 番人を起こして受け手を登録し、`f` の間から番人が止まるまでの記録を返す。
fn with_receiver(handler: &Arc<Recorder>, f: impl FnOnce(&Kvs)) -> Vec<CapturedEvent> {
    capture(|| {
        let parts = spawn();
        parts.reader.clone().register_set(shape(), handler.clone());
        f(&parts.reader.kvs(AskerId::new("ghost/a")));
        stop(parts);
    })
}

fn warnings(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events.iter().filter(|e| e.level <= Level::WARN).collect()
}

fn assert_no_value_logged(events: &[CapturedEvent]) {
    for e in events {
        for (field, value) in &e.fields {
            assert!(!value.debug.contains(SECRET), "{field} in {e:?}");
        }
    }
}

#[test]
fn a_write_by_name_reaches_the_receiver_with_both_names_and_leaves_no_value() {
    let handler = Recorder::answering(Ok(()));
    let events = with_receiver(&handler, |kvs| {
        assert_eq!(
            kvs.set(PersistScope::Ghost, KEY, SECRET),
            WriteOutcome::Written
        );
        assert_eq!(kvs.get(KEY), None, "住み場所には置かない");
    });
    assert_eq!(
        handler.seen(),
        [(KEY.to_ascii_lowercase(), KEY.to_owned(), SECRET.to_owned())]
    );
    assert!(warnings(&events).is_empty(), "{events:?}");
    assert_no_value_logged(&events);
}

#[test]
fn a_rejection_returns_the_reason_and_leaves_one_warning_without_the_value() {
    let handler = Recorder::answering(Err(REASON));
    let events = with_receiver(&handler, |kvs| {
        assert_eq!(
            kvs.set(PersistScope::Ghost, KEY, SECRET),
            WriteOutcome::Rejected(REASON)
        );
    });
    assert_eq!(handler.seen().len(), 1);
    assert_one_rejection(&events, REASON);
}

fn assert_one_rejection(events: &[CapturedEvent], reason: &str) {
    let warned = warnings(events);
    assert_eq!(warned.len(), 1, "{warned:?}");
    let warned = warned[0];
    assert_eq!(
        (
            warned.level,
            warned.field_str("event"),
            warned.field_str("asker"),
            warned.field_str("key"),
            warned.field_str("reason"),
        ),
        (
            Level::WARN,
            Some("property_set_rejected"),
            Some("ghost/a"),
            Some(KEY),
            Some(reason),
        )
    );
    assert_no_value_logged(events);
}

#[test]
fn a_write_to_another_layer_is_rejected_without_calling_the_receiver() {
    for layer in LAYERS {
        if layer == PersistScope::Ghost {
            continue;
        }
        let handler = Recorder::answering(Ok(()));
        let events = with_receiver(&handler, |kvs| {
            assert_eq!(
                kvs.set(layer, KEY, SECRET),
                WriteOutcome::Rejected(GHOST_ONLY),
                "{layer:?}"
            );
        });
        assert!(handler.seen().is_empty(), "{layer:?}");
        assert_one_rejection(&events, GHOST_ONLY);
    }
}

#[test]
fn only_a_write_by_name_of_the_registered_shape_reaches_the_receiver() {
    let handler = Recorder::answering(Ok(()));
    with_receiver(&handler, |kvs| {
        let ghost = PersistScope::Ghost;
        assert_eq!(kvs.unset(ghost, KEY), WriteOutcome::Refused);
        assert!(matches!(
            kvs.put(ghost, &[(KEY, "x")]),
            WriteOutcome::Failed(WriteFailed::Volatile { .. })
        ));
        for key in [
            "currentghost.seriko.tooltip.scope(0).textlist(Head).name",
            "currentghost.seriko.tooltip.scope(0).textlist.count",
            "currentghost.seriko.tooltip.scope(4294967296).textlist(Head).text",
            "areka.boot.count",
        ] {
            assert_eq!(kvs.set(ghost, key, "x"), WriteOutcome::Refused, "{key}");
        }
        assert_eq!(kvs.set(ghost, "my.flag", "on"), WriteOutcome::Written);
        assert_eq!(kvs.get("my.flag").as_deref(), Some("on"));
    });
    assert_eq!(handler.seen(), []);
}

#[test]
fn registering_the_same_shape_again_replaces_the_receiver() {
    let first = Recorder::answering(Ok(()));
    let second = Recorder::answering(Ok(()));
    let parts = spawn();
    parts.reader.register_set(shape(), first.clone());
    parts.reader.register_set(shape(), second.clone());
    parts
        .reader
        .kvs(AskerId::new("ghost/a"))
        .set(PersistScope::Ghost, KEY, "x");
    assert_eq!((first.seen().len(), second.seen().len()), (0, 1));
    stop(parts);
}

#[test]
fn a_read_only_run_still_reaches_the_receiver() {
    let handler = Recorder::answering(Ok(()));
    let dir = TempPath::under_target("sylphya-held-receiver");
    let _withhold = WithholdGuard::under(dir.path());
    let roots = ScopeRoots {
        ghost: Some(dir.child("ghost")),
        ..ScopeRoots::default()
    };
    let parts = spawn_sylphya(SylphyaInit::new(roots, FsBackend::with_manual_clock()));
    parts.reader.register_set(shape(), handler.clone());
    assert_eq!(
        parts
            .reader
            .kvs(AskerId::new("ghost/a"))
            .set(PersistScope::Ghost, KEY, "x"),
        WriteOutcome::Written
    );
    assert_eq!(handler.seen().len(), 1);
    stop(parts);
}

#[test]
fn the_spelling_inside_the_parens_is_cut_where_the_name_reader_cuts() {
    let cases = [
        (KEY, 4, Some("Head.Top")),
        (KEY, 3, Some("0")),
        (KEY, 5, None),
        (KEY, 6, None),
        ("a(B(c).D).e(007)", 0, Some("B(c).D")),
        ("a(B(c).D).e(007)", 1, Some("007")),
        ("a().b", 0, Some("")),
        ("a(b", 0, None),
        ("a(b)c", 0, None),
    ];
    for (key, at, expected) in cases {
        assert_eq!(selector_text(key, at), expected, "{key} @ {at}");
    }
}
