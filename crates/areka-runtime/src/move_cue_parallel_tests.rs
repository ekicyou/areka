//! パラレルの流れの複製が付ける印と札、指令の後に送る流れの終わりの知らせの檻。

use std::sync::mpsc::{Receiver, channel};

use areka_ghost::sink::BootCueSink;
use areka_kanade::talk::{ReleaseLine, StartTalk, TalkDone};
use areka_sakura::contract::ChoiceWaiting;
use areka_sakura::{MainStart, ParallelStart, Playback};
use dola::cue::{ActorKey, CueSink};
use dola::time::testing::at_ms;

use super::*;
use crate::frame::test_support::zero_clock;

const SCRIPT: ParallelId = ParallelId::Script(TalkId(7));
const SECTION: ParallelId = ParallelId::Section {
    talk: TalkId(7),
    index: 1,
};

fn registered() -> (MoveCueSink, Receiver<PositionCue>) {
    let (tx, rx) = channel();
    let mut sink = MoveCueSink::new(tx, zero_clock());
    sink.bind_release_line(&ReleaseLine::new(|_, _| true));
    (sink, rx)
}

fn flow_copy(sink: &MoveCueSink, id: ParallelId) -> Box<dyn BootCueSink> {
    let mut copy = sink.clone_box();
    copy.begin_flow(id, ScriptOrigin::GHOST, &TalkMeta::default());
    copy
}

fn carrier(name: &str, tokens: &[&str]) -> TalkCue {
    TalkCue::scheduled(
        at_ms(0),
        TimeSpan::ZERO,
        ActorKey::from("0"),
        CueCommand::command_carrier(name, tokens.iter().map(|s| s.to_string()).collect()),
        TimeSpan::ZERO,
    )
}

/// 届いた物の並び。指令は運んだ流れ、終わりの知らせは終わった流れで書く。
fn seen(rx: &Receiver<PositionCue>) -> Vec<String> {
    rx.try_iter()
        .map(|cue| match cue {
            PositionCue::ParallelEnded(id) => format!("end {id:?}"),
            cue => format!("cue {:?}", cue.carrier()),
        })
        .collect()
}

fn cue_of(flow: FlowId) -> String {
    format!("cue {:?}", Some(flow))
}

fn end_of(id: ParallelId) -> String {
    format!("end {id:?}")
}

#[test]
fn a_flow_copy_stamps_every_stamped_cue_and_the_reset_with_its_own_flow() {
    for id in [SCRIPT, SECTION] {
        let (sink, rx) = registered();
        let mut flow = flow_copy(&sink, id);
        flow.emit(carrier("move", &["--X=1"]));
        flow.emit(carrier("moveasync", &["cancel"]));
        flow.emit(carrier("set", &["scaling", "50"]));
        flow.emit(carrier("set", &["alpha", "50"]));
        flow.emit(carrier("execute", &["resetwindowpos"]));
        assert_eq!(seen(&rx), vec![cue_of(FlowId::Parallel(id)); 5]);
    }
}

#[test]
fn the_release_token_names_the_flow_that_wrote_the_move() {
    let (sink, rx) = registered();
    let mut main = sink.clone_box();
    main.begin_talk(TalkId(7), ScriptOrigin::GHOST, &TalkMeta::default());
    let copies = [
        (main, FlowId::Main(TalkId(7))),
        (flow_copy(&sink, SCRIPT), FlowId::Parallel(SCRIPT)),
        (flow_copy(&sink, SECTION), FlowId::Parallel(SECTION)),
    ];
    for (mut copy, flow) in copies {
        seen(&rx);
        copy.emit(carrier("move", &["--X=1", "--event=OnDone"]));
        let Ok(PositionCue::Move {
            release: Some(token),
            ..
        }) = rx.try_recv()
        else {
            panic!("札つきの移動のはず");
        };
        assert_eq!(token.hand_over().flow(), flow);
    }
}

#[test]
fn a_dropped_flow_copy_sends_its_end_once_after_its_cues() {
    let (sink, rx) = registered();
    let mut flow = flow_copy(&sink, SECTION);
    flow.emit(carrier("move", &["--X=1"]));
    flow.emit(carrier("lock", &["balloonmove"]));
    drop(flow);
    assert_eq!(
        seen(&rx),
        [
            cue_of(FlowId::Parallel(SECTION)),
            cue_of(FlowId::Parallel(SECTION)),
            end_of(SECTION)
        ]
    );
}

/// 指令を送っていない流れ・主のトーク・登録した元・流れの写しは、落ちても終わりを送らない。
#[test]
fn only_a_flow_copy_that_sent_a_cue_announces_an_end() {
    let (sink, rx) = registered();
    let mut silent = flow_copy(&sink, SCRIPT);
    silent.emit(carrier("change", &["ghost", "x"]));
    drop(silent);

    let mut main = sink.clone_box();
    main.begin_talk(TalkId(7), ScriptOrigin::GHOST, &TalkMeta::default());
    main.emit(carrier("move", &["--X=1"]));
    drop(main);
    assert_eq!(seen(&rx), [cue_of(FlowId::Main(TalkId(7)))]);

    let mut flow = flow_copy(&sink, SCRIPT);
    flow.emit(carrier("move", &["--X=1"]));
    seen(&rx);
    drop(flow.clone_box());
    assert_eq!(seen(&rx), Vec::<String>::new(), "写しは終わりを送らない");
}

/// 降ろす時は受信端が先に落ちるので、送れなかった終わりは `debug!` 1 行だけで残す。
#[test]
fn an_end_after_the_receiver_is_gone_is_recorded_at_debug() {
    let (sink, rx) = registered();
    let mut flow = flow_copy(&sink, SCRIPT);
    flow.emit(carrier("move", &["--X=1"]));
    drop(rx);
    let ((), events) = log_capture_kit::capture(|| drop(flow));
    let seen: Vec<_> = events
        .iter()
        .map(|e| (e.level, e.field_str("event")))
        .collect();
    assert_eq!(
        seen,
        [(tracing::Level::DEBUG, Some("move_cue_flow_end_unsent"))]
    );
}

/// 主のトークの指令の記録は、流れの欄を出さない。
#[test]
fn main_talk_cues_print_the_talk_and_flows_print_the_flow() {
    let stamp = |flow| CueStamp {
        fire_time: TimePoint::ZERO,
        flow,
    };
    let time = format!("{:?}", TimePoint::ZERO);
    let print = |flow| format!("{:?}", stamp(flow));
    assert_eq!(
        print(Some(FlowId::Main(TalkId(7)))),
        format!("CueStamp {{ fire_time: {time}, talk: Some(TalkId(7)) }}")
    );
    assert_eq!(
        print(None),
        format!("CueStamp {{ fire_time: {time}, talk: None }}")
    );
    assert_eq!(
        print(Some(FlowId::Parallel(SCRIPT))),
        format!("CueStamp {{ fire_time: {time}, flow: Script(TalkId(7)) }}")
    );
    let line = ReleaseLine::new(|_, _| true);
    let token = |flow| ReleaseToken::for_test(flow, line.clone(), zero_clock());
    assert_eq!(
        format!("{:?}", token(FlowId::Main(TalkId(7)))),
        "ReleaseToken { talk: TalkId(7), used: false, .. }"
    );
    assert_eq!(
        format!("{:?}", token(FlowId::Parallel(SCRIPT))),
        "ReleaseToken { flow: Script(TalkId(7)), used: false, .. }"
    );
}

enum Done {
    Talk,
    Choice,
}

impl From<TalkDone> for Done {
    fn from(_: TalkDone) -> Self {
        Done::Talk
    }
}

impl From<ChoiceWaiting> for Done {
    fn from(_: ChoiceWaiting) -> Self {
        Done::Choice
    }
}

/// 位置の指令の受け口だけを受け手に持つ、本物の再生の置き場。
struct Stage {
    playback: Playback<Done>,
    sink: MoveCueSink,
    rx: Receiver<PositionCue>,
    _done: Receiver<Done>,
}

impl Stage {
    fn new() -> Self {
        let (sink, rx) = registered();
        let (done_tx, done) = channel();
        Self {
            playback: Playback::new(done_tx, Box::new(|_| {})),
            sink,
            rx,
            _done: done,
        }
    }

    fn main(&mut self, id: u64, script: &str) {
        let mut main = self.sink.clone_box();
        main.begin_talk(TalkId(id), ScriptOrigin::GHOST, &TalkMeta::default());
        let original = self.sink.clone_box();
        self.playback.start_main(MainStart {
            start: StartTalk::new(TalkId(id), script),
            sinks: vec![main as Box<dyn CueSink + Send>],
            section_sinks: Box::new(move |id| {
                let mut copy = original.clone_box();
                copy.begin_flow(id, ScriptOrigin::GHOST, &TalkMeta::default());
                vec![copy as Box<dyn CueSink + Send>]
            }),
            system_vars: Default::default(),
            strict: None,
        });
    }

    fn parallel(&mut self, id: u64, script: &str) {
        let copy = flow_copy(&self.sink, ParallelId::Script(TalkId(id)));
        self.playback.start_parallel(ParallelStart {
            start: StartTalk::new(TalkId(id), script),
            sinks: vec![copy as Box<dyn CueSink + Send>],
            strict: None,
        });
    }
}

const LONG_SCRIPT: &str = r"\![parallel]\![moveasync,--X=1]\_w[9000]\s[1]";

#[test]
fn a_flow_played_to_its_end_announces_it_after_its_cues() {
    let mut stage = Stage::new();
    stage.parallel(
        7,
        r"\![parallel]\![moveasync,--X=1]\_w[100]\![moveasync,--X=2]",
    );
    stage.playback.tick(at_ms(0));
    assert_eq!(seen(&stage.rx), [cue_of(FlowId::Parallel(SCRIPT))]);
    stage.playback.tick(at_ms(1000));
    assert_eq!(
        seen(&stage.rx),
        [cue_of(FlowId::Parallel(SCRIPT)), end_of(SCRIPT)]
    );
}

#[test]
fn a_stopped_flow_and_a_dropped_stage_announce_the_end() {
    let ends: [fn(&mut Stage); 2] = [
        |stage| stage.playback.stop_parallel(),
        |stage| {
            let (tx, _rx) = channel();
            stage.playback = Playback::new(tx, Box::new(|_| {}));
        },
    ];
    for end in ends {
        let mut stage = Stage::new();
        stage.parallel(7, LONG_SCRIPT);
        stage.playback.tick(at_ms(0));
        assert_eq!(seen(&stage.rx), [cue_of(FlowId::Parallel(SCRIPT))]);
        end(&mut stage);
        assert_eq!(seen(&stage.rx), [end_of(SCRIPT)]);
    }
}

/// 主のトークが替わっても区間の流れは続き、その流れが終わった時にだけ区間の終わりを送る。
#[test]
fn a_section_outlives_a_replaced_talk_and_announces_its_own_end() {
    let mut stage = Stage::new();
    stage.main(
        7,
        r"\![parallel,1]\![moveasync,--X=1]\_w[500]\s[1]\![parallel,0]\![moveasync,--X=2]\_w[9000]",
    );
    stage.playback.tick(at_ms(0));
    let mut first = seen(&stage.rx);
    first.sort();
    assert_eq!(
        first,
        [
            cue_of(FlowId::Main(TalkId(7))),
            cue_of(FlowId::Parallel(SECTION))
        ]
    );
    stage.playback.close_main();
    stage.main(8, r"\_w[9000]");
    stage.playback.tick(at_ms(100));
    assert_eq!(seen(&stage.rx), Vec::<String>::new());
    stage.playback.tick(at_ms(600));
    assert_eq!(seen(&stage.rx), [end_of(SECTION)]);
}
