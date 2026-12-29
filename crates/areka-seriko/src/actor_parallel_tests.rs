//! パラレルの流れの合図: 流れ用の受け口が送る物と、受け口 `handle_message` に届いた流れの合図の当て方。
//!
//! シェルは面 0 が箱なし、面 10 に箱 `fuda` と `kami`。どちらの面も一番上に `talk,3` の口（601 → 40ms で
//! 602 → 40ms で `-1`）を持つ。文字は 1 字 50 ms。

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};

use areka_sakura::contract::APPEND_TAG_CARRIER;
use dola::cue::{CueSink, OriginNotice};
use dola::time::testing::{at_ms, ms};

use super::test_support::*;
use super::*;
use crate::looper::talk_route_tests::{SURFACES, routing, shell_text};
use crate::looper::tests::{always_fire, cfg};
use crate::test_support::table_of;
use areka_emo_compose::BindSet;

const MOUTH: u32 = 0;

fn config() -> SerikoLoopConfig {
    let mut config = cfg(table_of(&shell_text(SURFACES)), always_fire());
    config.text_routing = routing();
    config.naming_defaults = NamingDefaults {
        written: BTreeMap::new(),
        others: vec![10],
    };
    config
}

fn rig() -> ActorRig {
    ActorRig::configured(config(), eye_resolver(), BindSet::from_ids([]))
}

/// 合図を inbox へ運ぶ包み（主のトークの [`SerikoMsg::Cue`]・流れの [`SerikoMsg::ParallelCue`]）。
type Wrap = fn(TalkCue) -> SerikoMsg;

/// 刻みの時刻（ミリ秒）と、その刻みまでに出た指令。
type Timed = Vec<(i64, Vec<DisplayCommand>)>;

fn surface(key: &str) -> TalkCue {
    emote_cue(ms(0), "0", key)
}

fn moved(effective_ms: i64, previous_ms: i64, origin_ms: i64) -> OriginNotice {
    OriginNotice {
        effective_at: at_ms(effective_ms),
        origin: at_ms(origin_ms),
        previous: Some(at_ms(previous_ms)),
    }
}

fn sink_and_inbox() -> (SerikoSink, areka_actor::RetainedReceiver<SerikoMsg>) {
    let (tx, rx) = areka_actor::retained_channel();
    (SerikoSink::new(tx, Default::default()), rx)
}

fn drain(rx: &areka_actor::RetainedReceiver<SerikoMsg>) -> Vec<SerikoMsg> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

#[test]
fn a_flow_clone_sends_parallel_cues_and_the_end_but_no_origin_notice() {
    let (sink, rx) = sink_and_inbox();
    let registered = sink.for_parallel();
    let mut flow = registered.clone().clone();
    flow.origin_set(OriginNotice::first(at_ms(1000)));
    flow.emit(surface("10"));
    flow.origin_set(moved(1130, 1000, 1200));
    flow.emit(surface("0"));
    drop(flow);
    drop(registered);

    let got = drain(&rx);
    assert!(
        matches!(
            got.as_slice(),
            [
                SerikoMsg::ParallelCue(first),
                SerikoMsg::ParallelCue(second),
                SerikoMsg::TalkEnded,
            ] if *first == surface("10") && *second == surface("0")
        ),
        "{got:?}"
    );
    assert_eq!(rx.burst_taken(), 3, "どれもトークの列を通る");
}

#[test]
fn a_flow_clone_that_sent_nothing_tells_no_end() {
    let (sink, rx) = sink_and_inbox();
    let mut flow = sink.for_parallel();
    flow.origin_set(moved(1130, 1000, 1200));
    drop(flow);
    let got = drain(&rx);
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn making_a_flow_sink_leaves_the_talk_sink_as_it_was() {
    let (sink, rx) = sink_and_inbox();
    drop(sink.for_parallel());
    let mut talk = sink.clone();
    talk.emit(surface("0"));
    talk.origin_set(moved(1130, 1000, 1200));
    drop(talk);
    let got = drain(&rx);
    assert!(
        matches!(
            got.as_slice(),
            [
                SerikoMsg::Cue(_),
                SerikoMsg::OriginSet(_),
                SerikoMsg::TalkEnded
            ]
        ),
        "{got:?}"
    );
}

#[test]
fn a_flow_cue_after_the_actor_stopped_is_logged_as_an_error() {
    let (sink, rx) = sink_and_inbox();
    drop(rx);
    let logs = capture_text(|| sink.for_parallel().emit(surface("10")));
    let errors: Vec<_> = logs
        .lines()
        .filter(|l| l.contains("level=ERROR") && l.contains("surface 発火を配送できず"))
        .collect();
    assert_eq!(errors.len(), 1, "{logs}");
}

#[test]
fn a_talk_cue_after_the_actor_stopped_is_logged_without_its_words() {
    let (mut sink, rx) = sink_and_inbox();
    drop(rx);
    let text = cue(ms(0), "0", CueCommand::Text("目印の文".into()), ms(0));
    let logs = capture_text(|| sink.emit(text));
    assert!(logs.contains("surface 発火を配送できず"), "{logs}");
    assert!(!logs.contains("目印の文"), "{logs}");
}

/// 面・着せ替え・名指し・非表示を、主のトークの合図と流れの合図で当てた結果が等しい。
#[test]
fn flow_cues_change_surface_and_dressing_as_talk_cues_do() {
    let run = |wrap: Wrap| {
        let mut rig = rig();
        rig.tick(at_ms(1000));
        let counts: Vec<usize> = [
            surface("10"),
            carrier_cue("0", BIND_COMMAND, &["目", "閉", "1"]),
            carrier_cue("0", BIND_NOEVENT_COMMAND, &["目", "閉", "0"]),
            carrier_cue("1", SCOPE_TAG_CARRIER, &[]),
            cue(ms(0), "0", CueCommand::ShowSurface { id: 0 }, ms(0)),
            surface("-1"),
        ]
        .into_iter()
        .map(|cue| rig.send(wrap(fired(at_ms(1000), cue))).len())
        .collect();
        (counts, rig.all())
    };
    let flow = run(SerikoMsg::ParallelCue);
    assert_eq!(flow.0, [1; 6], "どの合図も指令を 1 件出す: {:?}", flow.1);
    assert_eq!(flow, run(SerikoMsg::Cue));
}

/// 本物のアクターでも、流れの合図から出る指令はトークの道へ出る。
#[test]
fn commands_from_a_flow_cue_leave_through_the_talk_lane() {
    #[derive(Clone, Default)]
    struct Lanes(Arc<Mutex<Vec<&'static str>>>);
    impl SurfaceOutput for Lanes {
        fn send(&mut self, _command: DisplayCommand) {
            self.0.lock().unwrap().push("steady");
        }
        fn send_talk(&mut self, _command: DisplayCommand) {
            self.0.lock().unwrap().push("talk");
        }
    }
    let lanes = Lanes::default();
    let (sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        crate::DefaultBinds::uniform(BindSet::from_ids([])),
        BindResolver::empty(),
        config(),
        lanes.clone(),
    );
    let mut flow = sink.for_parallel();
    flow.emit(fired(at_ms(1000), surface("10")));
    drop(flow);
    sink.close().expect("アクターは生きている");
    handle.join().expect("Close で終わる");
    assert_eq!(*lanes.0.lock().unwrap(), ["talk"]);
}

/// 流れだけが走った後も、流れの終わりで受け箱のトークの列の容量が返る。
#[test]
fn the_end_of_a_flow_frees_the_talk_lane() {
    let (sink, rx) = sink_and_inbox();
    let mut flow = sink.for_parallel();
    for _ in 0..100 {
        flow.emit(surface("0"));
    }
    drop(flow);
    drop(sink);
    assert!(rx.burst_capacity() >= 101);
    run_inbox(&rx, |_| ControlFlow::Continue(()));
    assert_eq!(rx.burst_capacity(), 0);
}

/// 流れの `\s[0]` は字の行き先を箱 `fuda` から普通のバルーンへ替える: 「あい」（1000・1050）の後の
/// 「うえお」は塊の頭から 1060・1110・1160。1060 の切り替えで数えた「い」の次から 3 字目は 1160。行き先が
/// 替わらなければ「うえお」は「い」に続いて 1100 から並び、口は 1200 まで動かない。
#[test]
fn a_flow_surface_moves_the_text_destination_as_a_talk_surface_does() {
    let run = |wrap: Wrap, back: CueCommand| {
        let mut rig = rig();
        rig.tick(at_ms(1000));
        rig.hear_fired(at_ms(1000), surface("10"));
        rig.hear_fired(at_ms(1000), clear_all());
        rig.hear_fired(at_ms(1000), text(ms(0), "0", "あい"));
        rig.tick(at_ms(1050));
        rig.send(wrap(fired(at_ms(1060), cue(ms(0), "0", back, ms(0)))));
        rig.hear_fired(at_ms(1060), text(ms(0), "0", "うえお"));
        assert_eq!(frames(&rig.tick(at_ms(1150)), MOUTH), []);
        assert_eq!(frames(&rig.tick(at_ms(1160)), MOUTH), [("0", Some(601))]);
        (1170..1500)
            .step_by(10)
            .map(|now| (now, rig.tick(at_ms(now))))
            .collect::<Timed>()
    };
    for back in [
        CueCommand::Emote { key: "0".into() },
        CueCommand::ShowSurface { id: 0 },
    ] {
        assert_eq!(
            run(SerikoMsg::ParallelCue, back.clone()),
            run(SerikoMsg::Cue, back)
        );
    }
}

/// 主のトークが先に送った字の途中（1150）に着いた流れの `\s` は、出た指令の全部が、同じ所に `\s` を書いた主の
/// トークと同じになる: まだ現れていない「えおかきくけ」は箱へ移るので、1250 の `\c` は「きくけ」を捨てる。
/// 流れが先に終わっても変わらない。
#[test]
fn a_flow_surface_amid_the_talk_text_acts_as_a_talk_surface_written_there() {
    let run = |flow: bool, end: bool| {
        let mut rig = rig();
        rig.tick(at_ms(990));
        rig.hear_fired(at_ms(1000), surface("0"));
        rig.hear_fired(at_ms(1000), clear_all());
        let (head, rest) = ("あいう", "えおかきくけ");
        let first = if flow {
            format!("{head}{rest}")
        } else {
            head.to_owned()
        };
        rig.hear_fired(at_ms(1000), text(ms(0), "0", &first));
        let mut timed = Timed::new();
        for now in (1010..2200).step_by(10) {
            let mut out = match now {
                1150 if flow => rig.send(SerikoMsg::ParallelCue(fired(at_ms(1150), surface("10")))),
                1150 => {
                    let mut out = rig.hear_fired(at_ms(1150), surface("10"));
                    out.extend(rig.hear_fired(at_ms(1150), text(ms(0), "0", rest)));
                    out
                }
                1200 if end => rig.send(SerikoMsg::TalkEnded),
                1250 => {
                    let mut out =
                        rig.hear_fired(at_ms(1250), cue(ms(0), "0", CueCommand::Clear, ms(0)));
                    out.extend(rig.hear_fired(at_ms(1370), text(ms(0), "0", "さしすせそた")));
                    out
                }
                _ => Vec::new(),
            };
            out.extend(rig.tick(at_ms(now)));
            timed.push((now, out));
        }
        timed
    };
    let talk = run(false, false);
    let starts: Vec<i64> = talk
        .iter()
        .filter(|(_, out)| frames(out, MOUTH).contains(&("0", Some(601))))
        .map(|(now, _)| *now)
        .collect();
    assert_eq!(
        starts,
        [1100, 1250, 1470, 1620],
        "「きくけ」を捨てなければ 1400 でも動く"
    );
    assert_eq!(run(true, false), talk);
    assert_eq!(run(true, true), talk);
}

/// 主のトークなら字の列を動かす合図も、流れから届いたときは字の時刻と行き先を動かさない。
#[test]
fn no_other_flow_cue_moves_the_glyph_times() {
    let run = |injected: Option<SerikoMsg>| {
        let mut rig = rig();
        rig.tick(at_ms(990));
        rig.hear_fired(at_ms(1000), surface("10"));
        rig.hear_fired(at_ms(1000), clear_all());
        rig.hear_fired(at_ms(1000), text(ms(0), "0", "あいうえおかきくけ"));
        rig.tick(at_ms(1110));
        if let Some(msg) = injected {
            assert!(rig.send(msg).is_empty());
        }
        rig.hear_fired(at_ms(1420), text(ms(0), "0", "さしすせそた"));
        (1120..2200)
            .step_by(10)
            .map(|now| (now, rig.tick(at_ms(now))))
            .collect::<Timed>()
    };
    let choice = CueCommand::Choice {
        id: "yes".into(),
        text: "いいえ".into(),
        references: Vec::new(),
    };
    let carrier = |name: &str| CueCommand::command_carrier(name, Vec::new());
    let untouched = run(None);
    for (command, duration) in [
        (CueCommand::Text("んんん".into()), 150),
        (choice, 150),
        (CueCommand::Clear, 0),
        (CueCommand::ClearAll, 0),
        (carrier("*"), 400),
        (carrier(APPEND_TAG_CARRIER), 0),
        (CueCommand::BalloonSurface { key: "kami".into() }, 0),
    ] {
        let injected = fired(at_ms(1110), cue(ms(0), "0", command, ms(duration)));
        assert_ne!(
            run(Some(SerikoMsg::Cue(injected.clone()))),
            untouched,
            "陽性対照: 主のトークなら動く {injected:?}"
        );
        assert_eq!(
            run(Some(SerikoMsg::ParallelCue(injected.clone()))),
            untouched,
            "{injected:?}"
        );
    }
}
