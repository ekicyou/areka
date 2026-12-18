//! トークの合図は inbox のトークの列を通り、その容量はトークの終わりに返ること・定常の列の容量は
//! トークで伸びないこと・トークの合図から出る指令はトークの道へ出ること。

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};

use areka_parsers::shell::Interval;
use dola::TimePoint;
use dola::cue::{CueSink, OriginNotice};
use dola::time::testing::{at_ms, ms};

use super::test_support::{emote_cue, fired};
use super::{SerikoMsg, SerikoSink, run_inbox, spawn_seriko};
use crate::looper::tests::{always_fire, cfg, table_single};
use crate::output::{DisplayCommand, SurfaceOutput};
use crate::{BindResolver, DefaultBinds, SurfaceResolver};

fn sink_and_inbox() -> (SerikoSink, areka_actor::RetainedReceiver<SerikoMsg>) {
    let (tx, rx) = areka_actor::retained_channel::<SerikoMsg>();
    (SerikoSink::new(tx, Default::default()), rx)
}

fn label(msg: &SerikoMsg) -> &'static str {
    match msg {
        SerikoMsg::Tick { .. } => "tick",
        SerikoMsg::Cue(_) => "cue",
        SerikoMsg::OriginSet(_) => "origin",
        SerikoMsg::TalkEnded => "end",
        _ => "other",
    }
}

#[test]
fn a_long_talk_leaves_the_steady_lane_at_its_idle_capacity_and_frees_the_talk_lane_at_its_end() {
    let (sink, rx) = sink_and_inbox();
    sink.send_tick(TimePoint::ZERO);
    let idle = rx.capacity();
    assert_eq!(rx.burst_capacity(), 0, "刻みはトークの列に積まない");

    let mut talk = sink.clone();
    for n in 0..500 {
        talk.emit(emote_cue(ms(n), "0", "0"));
    }
    drop(talk);
    sink.send_tick(TimePoint::ZERO);
    drop(sink);
    assert_eq!(rx.capacity(), idle, "トークの山は定常の列を伸ばさない");
    assert!(rx.burst_capacity() >= 501, "{}", rx.burst_capacity());

    let mut seen = Vec::new();
    run_inbox(&rx, |msg| {
        if !matches!(msg, SerikoMsg::Cue(_)) {
            seen.push((label(&msg), rx.burst_capacity() > 0));
        }
        ControlFlow::Continue(())
    });
    assert_eq!(seen, [("tick", true), ("end", false), ("tick", false)]);
    assert_eq!(rx.capacity(), idle);
    assert_eq!(
        rx.burst_taken(),
        501,
        "合図とトークの終わりはトークの列を通る"
    );
}

#[test]
fn a_talk_end_does_not_free_the_talk_lane_while_another_talk_has_cues_queued() {
    let (sink, rx) = sink_and_inbox();
    let mut first = sink.clone();
    let mut second = sink.clone();
    first.emit(emote_cue(ms(0), "0", "0"));
    second.emit(emote_cue(ms(1), "1", "0"));
    drop(first);
    second.emit(emote_cue(ms(2), "1", "0"));
    sink.send_tick(TimePoint::ZERO);
    drop(second);
    drop(sink);

    let mut seen = Vec::new();
    run_inbox(&rx, |msg| {
        let at = match &msg {
            SerikoMsg::Cue(cue) => Some(cue.at),
            _ => None,
        };
        seen.push((label(&msg), at, rx.burst_capacity() > 0));
        ControlFlow::Continue(())
    });
    assert_eq!(
        seen,
        [
            ("cue", Some(ms(0)), true),
            ("cue", Some(ms(1)), true),
            ("end", None, true),
            ("cue", Some(ms(2)), true),
            ("tick", None, true),
            ("end", None, false),
        ]
    );
}

#[test]
fn a_talk_that_goes_on_after_another_talk_ended_still_frees_the_talk_lane_at_its_own_end() {
    let (sink, rx) = sink_and_inbox();
    let mut first = sink.clone();
    let mut second = sink.clone();
    first.emit(emote_cue(ms(0), "0", "0"));
    second.emit(emote_cue(ms(1), "1", "0"));
    drop(first);
    drop(sink);

    let mut second = Some(second);
    let mut seen = Vec::new();
    run_inbox(&rx, |msg| {
        seen.push((label(&msg), rx.burst_capacity() > 0));
        if matches!(msg, SerikoMsg::TalkEnded)
            && let Some(mut talk) = second.take()
        {
            talk.emit(emote_cue(ms(2), "1", "0"));
        }
        ControlFlow::Continue(())
    });
    assert_eq!(
        seen,
        [
            ("cue", true),
            ("cue", true),
            ("end", false),
            ("cue", true),
            ("end", false),
        ]
    );
}

#[test]
fn a_clone_that_sent_a_cue_tells_the_talk_end_once_when_dropped() {
    let (sink, rx) = sink_and_inbox();
    let mut talk = sink.clone();
    talk.emit(emote_cue(ms(0), "0", "0"));
    drop(talk);
    drop(sink.clone());
    drop(sink);
    let got: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(
        matches!(got.as_slice(), [SerikoMsg::Cue(_), SerikoMsg::TalkEnded]),
        "{got:?}"
    );
}

#[test]
fn a_clone_that_only_sent_an_origin_notice_tells_the_talk_end_through_the_talk_lane() {
    let (sink, rx) = sink_and_inbox();
    let mut talk = sink.clone();
    talk.origin_set(OriginNotice::first(at_ms(1000)));
    talk.origin_set(OriginNotice {
        effective_at: at_ms(1130),
        origin: at_ms(1200),
        previous: Some(at_ms(1000)),
    });
    drop(talk);
    let mut unsent = sink.clone();
    unsent.origin_set(OriginNotice::first(at_ms(1000)));
    drop(unsent);
    drop(sink);
    let got: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(
        matches!(
            got.as_slice(),
            [SerikoMsg::OriginSet(_), SerikoMsg::TalkEnded]
        ),
        "{got:?}"
    );
    assert_eq!(rx.burst_taken(), 2);
}

#[derive(Clone, Default)]
struct LaneLog(Arc<Mutex<Vec<(&'static str, u32)>>>);

impl LaneLog {
    fn push(&self, lane: &'static str, command: DisplayCommand) {
        let DisplayCommand::Show { surface_id, .. } = command else {
            panic!("面を出す指令だけが出る: {command:?}");
        };
        self.0.lock().unwrap().push((lane, surface_id));
    }
}

impl SurfaceOutput for LaneLog {
    fn send(&mut self, command: DisplayCommand) {
        self.push("steady", command);
    }

    fn send_talk(&mut self, command: DisplayCommand) {
        self.push("talk", command);
    }
}

#[test]
fn commands_from_a_cue_leave_through_the_talk_lane_and_commands_from_a_tick_through_the_steady_one()
{
    let log = LaneLog::default();
    let table = table_single(10, 0, Interval::Random { k: 4 }, &[(2106, 0)]);
    let (sink, handle) = spawn_seriko(
        SurfaceResolver::new(Default::default()),
        DefaultBinds::uniform(Default::default()),
        BindResolver::empty(),
        cfg(table, always_fire()),
        log.clone(),
    );
    sink.send_tick(at_ms(0));
    let mut talk = sink.clone();
    talk.emit(fired(at_ms(0), emote_cue(ms(0), "0", "10")));
    drop(talk);
    sink.send_tick(at_ms(1000));
    sink.close().expect("アクターは生きている");
    handle.join().expect("Close で終わる");

    assert_eq!(*log.0.lock().unwrap(), [("talk", 10), ("steady", 10)]);
}
