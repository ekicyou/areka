//! パラレルの流れ用の受け口が文字の線へ送る物（`\s` の合図だけ）と、送らない物。
//!
//! 実 `spawn_ui` の UI ドレイン（本テストスレッド＝pump スレッド）で、届いた伝言の全部を比べる。

use std::cell::RefCell;
use std::rc::Rc;

use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TalkCue, TimePoint};
use dola::cue::{CueProbe, OriginNotice};
use dola::time::testing::at_ms;
use log_capture_kit::count_levels;

use super::{EmoTextSink, TextMsg};
use crate::actor::test_support::{
    balloon, choice, emote, instant, pump_until_idle, spawn_message_drain,
};
use crate::actor::{TextLayerRuntime, spawn_emo_text};
use crate::state::TextLayerConfig;

fn show_surface(id: u32) -> TalkCue {
    instant("0", CueCommand::ShowSurface { id })
}

fn moved() -> OriginNotice {
    OriginNotice {
        effective_at: at_ms(1130),
        origin: at_ms(1200),
        previous: Some(at_ms(1000)),
    }
}

/// `\s` のほかの合図の全種。
fn other_cues() -> Vec<TalkCue> {
    let select = |key: &str| CueCommand::BalloonSurface { key: key.into() };
    let mut cues: Vec<TalkCue> = [
        CueCommand::Text("あ".into()),
        CueCommand::NewLine { ratio: 1.0 },
        CueCommand::Clear,
        CueCommand::ClearAll,
        CueCommand::Cursor {
            x: "10".into(),
            y: "0".into(),
        },
        CueCommand::AnchorBegin {
            id: "a".into(),
            references: Vec::new(),
        },
        CueCommand::AnchorEnd,
        select("2"),
        select("箱"),
        CueCommand::command_carrier("bind", vec!["目".into(), "閉".into(), "1".into()]),
        CueCommand::Wait,
    ]
    .into_iter()
    .map(|command| instant("0", command))
    .collect();
    cues.push(choice("0", "yes"));
    cues
}

/// `drive` で動かした受け口が送った伝言の全部（受け口は落としてから汲み出す）。
fn sent(
    make: impl FnOnce(&EmoTextSink) -> EmoTextSink,
    drive: impl FnOnce(&mut EmoTextSink),
) -> Vec<TextMsg> {
    let (original, records) = spawn_message_drain("emo-text-parallel-test");
    let mut sink = make(&original);
    drive(&mut sink);
    drop(sink);
    pump_until_idle();
    drop(original);
    records.lock().expect("records").clone()
}

fn flow(sink: &EmoTextSink) -> EmoTextSink {
    sink.for_parallel().clone().clone()
}

/// `\s` の 2 つの形は、知らせの口の有無によらず、届いた順に `ParallelSurface` で送る。終わりは送らない。
#[test]
fn a_flow_clone_sends_only_the_surface_cues() {
    let probe = CueProbe::new(|finding| panic!("流れの \\s は知らせない: {finding:?}"));
    let got = sent(flow, |sink| {
        sink.emit(emote("0", "10"));
        sink.emit(show_surface(2));
        sink.emit_with(emote("1", "-1"), &probe);
        for cue in other_cues() {
            sink.emit(cue.clone());
            sink.emit_with(cue, &probe);
        }
    });
    assert_eq!(
        got,
        [
            TextMsg::ParallelSurface(emote("0", "10")),
            TextMsg::ParallelSurface(show_surface(2)),
            TextMsg::ParallelSurface(emote("1", "-1")),
        ]
    );
}

/// 先渡し・選択待ちの 3 つの印・起点の知らせは、主のトークの受け口なら送り、流れ用の受け口は送らない。
#[test]
fn a_flow_clone_sends_no_notice() {
    type Notice = fn(&mut EmoTextSink);
    let notices: [(&str, Notice); 5] = [
        ("先渡し", |s| s.preview(&[emote("0", "10")])),
        ("選択待ちの始まり", EmoTextSink::choice_wait_began),
        ("選択待ちの引き継ぎ", EmoTextSink::choice_wait_kept),
        ("選択待ちの終わり", EmoTextSink::choice_wait_dropped),
        ("起点の置き直し", |s| s.origin_set(moved())),
    ];
    for (name, notice) in notices {
        assert_eq!(sent(Clone::clone, notice).len(), 1, "陽性対照: {name}");
        assert_eq!(sent(flow, notice), [], "{name}");
    }
    assert_eq!(
        sent(flow, |s| s.origin_set(OriginNotice::first(at_ms(1000)))),
        []
    );
}

/// 流れ用の受け口を作っても、元の受け口が送る物は変わらない。
#[test]
fn making_a_flow_sink_leaves_the_talk_sink_as_it_was() {
    let got = sent(
        |original| {
            drop(original.for_parallel());
            original.clone()
        },
        |sink| {
            sink.emit(emote("0", "10"));
            sink.origin_set(moved());
        },
    );
    assert_eq!(
        got,
        [
            TextMsg::Cue(emote("0", "10")),
            TextMsg::Origin(moved()),
            TextMsg::TalkEnded,
        ]
    );
}

/// 送れないとき: `\s` はエラー 1 行、送らない物と落ちるときは何も残さない。
#[test]
fn an_undeliverable_flow_surface_logs_one_error() {
    let (original, _records) = spawn_message_drain("emo-text-parallel-test");
    original.close();
    pump_until_idle();
    let ((), counts) = count_levels(|| {
        let mut sink = flow(&original);
        sink.emit(emote("0", "10"));
        sink.emit(instant("0", CueCommand::ClearAll));
        sink.choice_wait_began();
    });
    assert_eq!((counts.warn, counts.error), (0, 1));
}

/// 選択待ちの間に流れが `\s` を送って終わっても、選択肢は済みにならず、押下の口も開いたまま。
#[test]
fn a_flow_ending_amid_a_choice_wait_leaves_the_wait_open() {
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    let (original, _join) = spawn_emo_text(Rc::clone(&runtime));
    let mut talk = original.clone();
    talk.emit(choice("0", "a"));
    pump_until_idle();
    runtime.borrow_mut().advance(TimePoint::MAX);
    talk.choice_wait_began();

    let mut parallel = original.for_parallel();
    parallel.emit(emote("0", "10"));
    drop(parallel);
    pump_until_idle();
    let mut rt = runtime.borrow_mut();
    rt.advance(TimePoint::MAX);
    let scope = ActorKey::from("0");
    assert!(
        rt.choice_active(&scope),
        "流れの終わりは選択肢を済みにしない"
    );
    rt.settle_choices_at(&balloon("0"));
    assert!(!rt.choice_active(&scope), "押下はまだ効く");
}
