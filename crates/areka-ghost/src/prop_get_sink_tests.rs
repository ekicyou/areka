//! `PropGetCueSink` の檻。
//!
//! 偽の読み口＝FakeIo の sylphya に点付きの値を publish したもの、偽の kanade＝`mpsc` の受信端。
//! 受信端に届いた知らせ（`KanadeMsg::PropertyEvent`）と、捕捉した記録の段で振る舞いを固定する。

use super::*;
use crate::prop_write_queue::{
    PropWritePort, PropWriteQueue, ghost_layer_port, spawn_prop_write_queue,
};
use crate::test_log_capture::{CapturedEvent, assert_logged_event, capture, capture_events};
use areka_sylphya::fast::FastHome;
use areka_sylphya::{
    PersistScope, PropPath, PullShape, ScopeRoots, SylphyaInit, SylphyaParts, spawn_sylphya,
};
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::{TimePoint, TimeSpan};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use tracing::Level;

const TARGET: &str = "areka_ghost::prop_get_sink";
const ASKER: &str = "ghost/a";

/// `\![name,tokens...]` の汎用キャリア cue（正準形）。
fn carrier(name: &str, tokens: &[&str]) -> TalkCue {
    dola::cue::test_support::carrier_cue("0", name, tokens)
}

/// 倍率の速い住み場所（倍率はどのスコープも `150,150`）。
struct ScaleHome;

impl FastHome for ScaleHome {
    fn read_text(&self, _path: &PropPath) -> Option<String> {
        Some("150,150".to_string())
    }
    fn write_text(&self, _path: &PropPath, _value: &str) -> Result<(), String> {
        Err("read-only".to_string())
    }
    fn clear(&self) {}
}

/// 点付きの値（`baseware.name`・速い住み場所の `currentghost.scope(*).scaling`）を持つ読み口と、受け口と受信端。
fn rig() -> (SylphyaParts, PropGetCueSink, Receiver<KanadeMsg>) {
    let (parts, sink, rx, _writes) = rig_with_port(None);
    (parts, sink, rx)
}

type Rig = (
    SylphyaParts,
    PropGetCueSink,
    Receiver<KanadeMsg>,
    PropWriteQueue,
);

/// `port` が無ければ本番と同じ書く口で列を起こす。
fn rig_with_port(port: Option<PropWritePort>) -> Rig {
    let parts = spawn_sylphya(SylphyaInit::new(
        ScopeRoots::default(),
        areka_sylphya::store::MemBackend::new(),
    ));
    parts.publisher.publish_static(
        AskerId::new(ASKER),
        vec![],
        vec![
            ("baseware.name".to_string(), "areka".to_string()),
            ("bad.value".to_string(), "a\r\nb".to_string()),
            ("nul.value".to_string(), "a\0b".to_string()),
        ],
    );
    parts
        .publisher
        .barrier()
        .expect("barrier while actor alive");
    parts.reader.register_fast(
        PullShape::parse("currentghost.scope(*).scaling").unwrap(),
        PersistScope::Ghost,
        Arc::new(ScaleHome),
    );
    let (tx, rx) = mpsc::channel();
    let port = port.unwrap_or_else(|| ghost_layer_port(parts.reader.clone(), AskerId::new(ASKER)));
    let (writes, _handle) = spawn_prop_write_queue(port);
    let sink = PropGetCueSink::new(
        parts.reader.clone(),
        AskerId::new(ASKER),
        tx,
        writes.clone(),
    );
    (parts, sink, rx, writes)
}

/// 受信端に届いた知らせを全部取り出す。
fn drained(rx: &Receiver<KanadeMsg>) -> Vec<(String, Vec<String>)> {
    rx.try_iter()
        .map(|m| match m {
            KanadeMsg::PropertyEvent { id, references } => (id, references),
            _ => panic!("PropertyEvent 以外が届いた"),
        })
        .collect()
}

fn warns(events: &[CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| e.target == TARGET && e.level == Level::WARN)
        .count()
}

/// 値は名前の順に Reference0 から並び、無い名前は空で番号をずらさない。
/// 受け手は名前を問わない（`baseware.name`）。送るのは 1 回だけで、成功は debug。
#[test]
fn values_in_order_missing_is_empty_and_sent_once() {
    let (_parts, mut sink, rx) = rig();
    let events = capture(|| {
        sink.emit(carrier(
            "get",
            &[
                "property",
                "OnX",
                "currentghost.scope(0).scaling",
                "no.such.name",
                "baseware.name",
            ],
        ))
    });
    assert_eq!(
        drained(&rx),
        vec![(
            "OnX".to_string(),
            vec!["150,150".to_string(), String::new(), "areka".to_string()]
        )]
    );
    assert_logged_event(&events, Level::DEBUG, TARGET, "property_get_sent");
    assert_eq!(warns(&events), 0);
}

/// `On` で始まらない名前もそのまま送る。
#[test]
fn event_name_not_starting_with_on_is_sent() {
    let (_parts, mut sink, rx) = rig();
    sink.emit(carrier(
        "get",
        &["property", "pasta_scale", "baseware.name"],
    ));
    assert_eq!(
        drained(&rx),
        vec![("pasta_scale".to_string(), vec!["areka".to_string()])]
    );
}

/// イベント名が空・空白だけ・無いは送らず warn 1 件。
#[test]
fn empty_blank_or_missing_event_name_warns_and_does_not_send() {
    for tokens in [
        &["property", "", "baseware.name"][..],
        &["property", "  \t", "baseware.name"][..],
        &["property"][..],
    ] {
        let (_parts, mut sink, rx) = rig();
        let events = capture(|| sink.emit(carrier("get", tokens)));
        assert!(drained(&rx).is_empty(), "送ってはならない: {tokens:?}");
        assert_logged_event(&events, Level::WARN, TARGET, "property_get_empty_event");
        assert_eq!(warns(&events), 1, "{tokens:?}");
    }
}

/// 名前が 1 つも無いときは値を引く前に debug で打ち切り、送らない。
#[test]
fn no_names_stops_below_warn() {
    let (_parts, mut sink, rx) = rig();
    let events = capture(|| sink.emit(carrier("get", &["property", "OnX"])));
    assert!(drained(&rx).is_empty());
    assert_logged_event(&events, Level::DEBUG, TARGET, "property_get_no_names");
    assert_eq!(warns(&events), 0);
}

/// 引いた値・イベント名に CR・LF・NUL があれば warn で送らない。
#[test]
fn control_characters_warn_and_do_not_send() {
    for tokens in [
        &["property", "OnX", "bad.value"][..],
        &["property", "OnX", "nul.value"][..],
        &["property", "On\nX", "baseware.name"][..],
        &["property", "On\0X", "baseware.name"][..],
    ] {
        let (_parts, mut sink, rx) = rig();
        let events = capture(|| sink.emit(carrier("get", tokens)));
        assert!(drained(&rx).is_empty(), "送ってはならない: {tokens:?}");
        assert_logged_event(&events, Level::WARN, TARGET, "property_get_control_char");
        assert_eq!(warns(&events), 1, "{tokens:?}");
    }
}

/// 担当外（`\![get,other]`・`\![set,property]`・非キャリア）は warn より下で読み飛ばす。
#[test]
fn not_mine_is_skipped_below_warn() {
    let (_parts, mut sink, rx) = rig();
    let events = capture(|| {
        sink.emit(carrier("get", &["other", "OnX", "baseware.name"]));
        sink.emit(carrier("set", &["property", "OnX", "baseware.name"]));
        sink.emit(TalkCue::scheduled(
            TimePoint::ZERO,
            TimeSpan::ZERO,
            ActorKey::from("0"),
            CueCommand::Text("hi".into()),
            TimeSpan::ZERO,
        ));
    });
    assert!(drained(&rx).is_empty());
    assert_eq!(warns(&events), 0);
}

/// kanade が落ちていても panic せず warn を残す。
#[test]
fn kanade_gone_warns_without_panic() {
    let (_parts, mut sink, rx) = rig();
    drop(rx);
    let events = capture(|| sink.emit(carrier("get", &["property", "OnX", "baseware.name"])));
    assert_logged_event(&events, Level::WARN, TARGET, "property_get_kanade_gone");
}

/// 遅い書く口の列に積んだ直後の読みは、書いた後の値を返す。
#[test]
fn read_after_enqueue_sees_the_written_value() {
    let (gate_tx, gate) = mpsc::channel::<()>();
    let (entered_tx, entered) = mpsc::channel::<()>();
    let parts = spawn_sylphya(SylphyaInit::new(
        ScopeRoots::default(),
        areka_sylphya::store::MemBackend::new(),
    ));
    let kvs = parts.reader.kvs(AskerId::new(ASKER));
    let port: PropWritePort = Box::new(move |name, value| {
        entered_tx.send(()).unwrap();
        gate.recv().unwrap();
        kvs.set(PersistScope::Ghost, name, value)
    });
    let (writes, _handle) = spawn_prop_write_queue(port);
    let (tx, rx) = mpsc::channel();
    let mut sink = PropGetCueSink::new(
        parts.reader.clone(),
        AskerId::new(ASKER),
        tx,
        writes.clone(),
    );
    writes.enqueue("my.flag", "v").unwrap();
    entered.recv().unwrap();

    let reader = std::thread::spawn(move || {
        sink.emit(carrier("get", &["property", "OnX", "my.flag"]));
    });
    assert!(
        rx.recv_timeout(std::time::Duration::from_millis(100))
            .is_err()
    );
    gate_tx.send(()).unwrap();
    reader.join().unwrap();
    assert_eq!(
        drained(&rx),
        vec![("OnX".to_string(), vec!["v".to_string()])]
    );
}

/// 列が止まっていても読みは返り、`error!` が 1 件残る。
#[test]
fn stopped_queue_still_reads_and_logs_one_error() {
    let port: PropWritePort = Box::new(|_, _| panic!("書く口の中の panic"));
    let (_parts, mut sink, rx, writes) = rig_with_port(Some(port));
    writes.enqueue("a", "1").unwrap();
    let events = capture(|| {
        sink.emit(carrier("get", &["property", "OnX", "baseware.name"]));
    });
    assert_eq!(
        drained(&rx),
        vec![("OnX".to_string(), vec!["areka".to_string()])]
    );
    let errors = events.iter().filter(|e| e.level == Level::ERROR).count();
    assert_eq!(errors, 1);
    assert_logged_event(&events, Level::ERROR, TARGET, "property_get_settle_failed");
}

/// 台詞の文字と、担当外の `\!` の引数は、本 crate のどの受け口の記録にも（`trace` まで）出ない。
#[test]
fn words_of_a_talk_never_reach_the_log_of_any_sink() {
    const WORDS: &str = "目印の文";
    let (parts, get, _rx, writes) = rig_with_port(None);
    let (kanade, _kanade_rx) = mpsc::channel();
    let mut sinks: Vec<Box<dyn CueSink>> = vec![
        Box::new(get),
        Box::new(crate::prop_set_script_sink::ScriptPropSetCueSink::new(
            writes,
        )),
        Box::new(crate::prop_sink::PropSetCueSink::new(
            parts.publisher.clone(),
        )),
        Box::new(crate::script_raise_sink::ScriptRaiseCueSink::new(kanade)),
        Box::new(crate::sink::LogSink::new()),
    ];
    let other = carrier("noexistword", &["noexistword", WORDS]);
    let text = TalkCue {
        command: CueCommand::Text(WORDS.into()),
        ..other.clone()
    };
    let events = capture_events(|| {
        for sink in &mut sinks {
            sink.emit(text.clone());
            sink.emit(other.clone());
        }
    });
    let named = events
        .iter()
        .filter(|ev| ev.field_str("command") == Some("Text"))
        .count();
    assert_eq!(named, 4, "{events:?}");
    assert!(!format!("{events:?}").contains(WORDS), "{events:?}");
}
