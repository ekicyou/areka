//! 文字の線のトークの終わりと選択待ちの印の檻。
//!
//! 実 `spawn_ui` の UI ドレイン（本テストスレッド＝pump スレッド）で固定する:
//! cue を送った複製を落とすと `TalkEnded` が cue の後に 1 回届く／登録の原本と cue を送らなかった複製は
//! 送らない／選択待ちの始まり・引き継ぎ・引き継ぎの終わりが cue と同じ順で届く／`spawn_emo_text` の
//! ドレインが始まりで押下の口を開き、終わりで全部の場所を済みにして口を閉じ、次のトークの先渡しでも
//! 済みにして口を閉じる／トークの印は 3 つの受け口のうち印の受け口へだけ渡る／送れないときの記録は
//! 警告・エラー 1 行ずつ。
//!
//! 選択待ちに入ったかの欄は外から読めないので、公開の押下の口 `settle_choices_at` が効くか
//! （`choice_active` が偽になるか）で観測する。

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;

use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TimePoint};
use log_capture_kit::count_levels;
use tracing::Level;

use super::{EmoTextSink, TextMsg, handle_text_msg_with};
use crate::actor::test_support::{
    balloon, capture_checked, choice, instant, level_count, pump_until_idle, spawn_message_drain,
};
use crate::actor::{TextLayerRuntime, spawn_emo_text};
use crate::state::TextLayerConfig;

/// cue を送った複製を落とすと、トークの終わりがその cue の後に 1 回だけ届く。
#[test]
fn talk_end_arrives_once_after_the_cues_of_the_dropped_clone() {
    let ((), events) = capture_checked(|| {
        let (original, records) = spawn_message_drain("emo-text-talk-end-test");
        let mut talk = original.clone();
        let (c0, c1) = (
            instant("0", CueCommand::Text("アヒル".into())),
            instant("1", CueCommand::Text("や".into())),
        );
        talk.emit(c0.clone());
        talk.emit(c1.clone());
        drop(talk);
        pump_until_idle();
        assert_eq!(
            *records.lock().expect("records"),
            vec![TextMsg::Cue(c0), TextMsg::Cue(c1), TextMsg::TalkEnded],
            "終わりは cue の後に 1 回"
        );
        drop(original);
    });
    // ERROR は `capture_checked` が対照の 1 件だけであることを確かめる。
    assert_eq!(
        level_count(&events, Level::WARN),
        0,
        "正常な終わりは記録を伴わない"
    );
}

/// 登録の原本と cue を送らなかった複製は、落ちても終わりを送らない。複製は印を持ち越さない。
#[test]
fn original_and_silent_clones_send_no_talk_end() {
    let (original, records) = spawn_message_drain("emo-text-talk-end-test");
    let mut talk = original.clone();
    talk.emit(instant("0", CueCommand::Text("前".into())));
    // cue を送った複製からの複製も、自分で送るまでは印が立たない。
    let silent = talk.clone();
    let silent2 = original.clone();
    drop(silent);
    drop(silent2);
    drop(original);
    pump_until_idle();
    assert_eq!(
        *records.lock().expect("records"),
        vec![TextMsg::Cue(instant("0", CueCommand::Text("前".into())))],
        "原本・送らなかった複製は終わりを送らない"
    );
    drop(talk);
}

/// 選択待ちの始まりと引き継ぎは cue と同じ口へ積まれ、積んだ順に（終わりより前に）届く。引き継いだ待ちの
/// 終わりは登録の原本から積まれ、原本はそれでもトークの終わりを送らない。
#[test]
fn choice_wait_marks_arrive_in_the_same_order_as_cues() {
    let (mut original, records) = spawn_message_drain("emo-text-talk-end-test");
    let mut talk = original.clone();
    let (c0, c1) = (choice("0", "a"), choice("0", "b"));
    talk.emit(c0.clone());
    talk.emit(c1.clone());
    talk.choice_wait_began();
    talk.choice_wait_kept();
    drop(talk);
    original.choice_wait_dropped();
    drop(original);
    pump_until_idle();
    assert_eq!(
        *records.lock().expect("records"),
        vec![
            TextMsg::Cue(c0),
            TextMsg::Cue(c1),
            TextMsg::ChoiceWaitBegan,
            TextMsg::ChoiceWaitKept,
            TextMsg::TalkEnded,
            TextMsg::ChoiceWaitDropped,
        ],
        "印は cue と同じ線で、積んだ順に届く"
    );
}

/// トークの印は 3 つ目の受け口（印の受け口）へそのまま渡り、`on_cue`・`on_upcoming` は呼ばれない。
#[test]
fn talk_marks_route_to_the_mark_receiver_only() {
    for msg in [
        TextMsg::TalkEnded,
        TextMsg::ChoiceWaitBegan,
        TextMsg::ChoiceWaitKept,
        TextMsg::ChoiceWaitDropped,
    ] {
        let got = std::cell::RefCell::new(None);
        let result = handle_text_msg_with::<String>(
            msg.clone(),
            |_, _| panic!("on_cue must not be called for marks"),
            |_| panic!("on_upcoming must not be called for marks"),
            |m| {
                *got.borrow_mut() = Some(m);
                Ok(())
            },
        );
        assert_eq!(result, Ok(ControlFlow::Continue(())));
        assert_eq!(got.into_inner(), Some(msg), "印は無変形で渡る");
    }
}

/// 印の受け口の失敗は `Err` で基盤へ返る（基盤が `error!`＋続行）。
#[test]
fn mark_receiver_failure_propagates_as_err() {
    let result = handle_text_msg_with(
        TextMsg::TalkEnded,
        |_, _| -> Result<(), String> { panic!("on_cue must not be called") },
        |_| panic!("on_upcoming must not be called"),
        |_| Err("busy".to_string()),
    );
    assert_eq!(result, Err("busy".to_string()));
}

/// 送れないとき: 終わりは警告 1 行、選択待ちの 3 つの印はエラー 1 行ずつ（どちらも panic しない）。
#[test]
fn undeliverable_marks_log_one_line_each() {
    let (original, _records) = spawn_message_drain("emo-text-talk-end-test");
    original.close();
    pump_until_idle();

    let mut talk = original.clone();
    let ((), emitted) =
        count_levels(|| talk.emit(instant("0", CueCommand::Text("届かない".into()))));
    assert_eq!(emitted.error, 1, "前提: 停止後の emit はエラー 1 行");

    for mark in [
        EmoTextSink::choice_wait_began,
        EmoTextSink::choice_wait_kept,
        EmoTextSink::choice_wait_dropped,
    ] {
        let ((), lost) = count_levels(|| mark(&mut talk));
        assert_eq!(
            (lost.warn, lost.error),
            (0, 1),
            "選択待ちの印を積めなければエラー 1 行"
        );
    }

    let ((), ended) = count_levels(|| drop(talk));
    assert_eq!(
        (ended.warn, ended.error),
        (1, 0),
        "終わりを送れなければ警告 1 行"
    );
}

// ── spawn_emo_text のドレインの結線（ランタイムの済みの口へ） ──

/// 実ドレインを起こし、スコープ 0 と 1 に選択肢を 1 つずつ届けたトークの受け口を返す。
fn drain_with_choices() -> (Rc<RefCell<TextLayerRuntime>>, EmoTextSink, EmoTextSink) {
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    let (original, _join) = spawn_emo_text(Rc::clone(&runtime));
    let mut talk = original.clone();
    talk.emit(choice("0", "a"));
    talk.emit(choice("1", "b"));
    pump_until_idle();
    runtime.borrow_mut().advance(TimePoint::MAX);
    (runtime, original, talk)
}

fn active(runtime: &Rc<RefCell<TextLayerRuntime>>, actor: &str) -> bool {
    runtime.borrow().choice_active(&ActorKey::from(actor))
}

/// 始まりを受けたドレインは押下の口を開く（押下でその場所が済む・ほかの場所は残る）。
#[test]
fn drain_opens_the_press_on_choice_wait_began() {
    let (runtime, original, mut talk) = drain_with_choices();
    runtime.borrow_mut().settle_choices_at(&balloon("0"));
    assert!(active(&runtime, "0"), "前提: 始まりの前の押下は何もしない");

    talk.choice_wait_began();
    pump_until_idle();
    runtime.borrow_mut().settle_choices_at(&balloon("0"));
    assert!(!active(&runtime, "0"), "始まりの後の押下でその場所が済む");
    assert!(active(&runtime, "1"), "ほかの場所は済まない");
    drop((talk, original));
}

/// 終わりを受けたドレインは全部の場所を済みにし、押下の口を閉じる。
#[test]
fn drain_settles_every_place_and_closes_the_press_on_talk_end() {
    // 正常な終わりの適用はエラーを伴わない（`capture_checked` が ERROR を対照の 1 件だけと確かめる）。
    capture_checked(|| {
        let (runtime, original, mut talk) = drain_with_choices();
        talk.choice_wait_began();
        drop(talk);
        pump_until_idle();
        assert!(!active(&runtime, "0"), "終わりでスコープ 0 が済む");
        assert!(!active(&runtime, "1"), "終わりでスコープ 1 も済む");

        // 口が閉じた: 後から足された選択肢は押下では済まない。
        runtime.borrow_mut().apply_cue(&choice("1", "c"));
        runtime.borrow_mut().settle_choices_at(&balloon("1"));
        assert!(active(&runtime, "1"), "終わりの後は押下の口が閉じている");
        drop(original);
    });
}

/// 次のふつうのトークの先渡しを受けたドレインも、全部の場所を済みにして押下の口を閉じる。
#[test]
fn drain_closes_the_press_on_the_next_talk_preview() {
    let (runtime, original, mut talk) = drain_with_choices();
    talk.choice_wait_began();
    talk.preview(&[]);
    pump_until_idle();
    assert!(!active(&runtime, "0"), "先渡しでスコープ 0 が済む");
    assert!(!active(&runtime, "1"), "先渡しでスコープ 1 も済む");
    runtime.borrow_mut().apply_cue(&choice("0", "c"));
    runtime.borrow_mut().settle_choices_at(&balloon("0"));
    assert!(active(&runtime, "0"), "先渡しの後は押下の口が閉じている");
    drop((talk, original));
}
