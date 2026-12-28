//! 解きを待つ区切りの檻: 止まる・解いた時刻から続きを配る・先に届いた解きを覚える・区切りより前の解きは起点を動かさない。

use super::{BarrierKind, CueCommand, CuePlayer, CuePlayerState, CueSink, TalkCue, at_ms};
use crate::test_support::{barrier, ms, text};
use dola::cue::{CueSheet, OriginNotice};
use dola::time::TimePoint;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, PartialEq)]
enum Event {
    Origin(OriginNotice),
    Cue(TimePoint, String),
}

type EventLog = Rc<RefCell<Vec<Event>>>;

struct EventSink(EventLog);

impl CueSink for EventSink {
    fn emit(&mut self, cue: TalkCue) {
        if let CueCommand::Text(s) = cue.command {
            self.0.borrow_mut().push(Event::Cue(cue.fire_time, s));
        }
    }

    fn origin_set(&mut self, notice: OriginNotice) {
        self.0.borrow_mut().push(Event::Origin(notice));
    }
}

fn cue(millis: i64, s: &str) -> Event {
    Event::Cue(at_ms(millis), s.into())
}

/// a(0) → 解きを待つ区切り(100) → b(100) → c(200)。起点 0。
fn player_with(extra: Vec<dola::cue::Cue>) -> (CuePlayer, EventLog) {
    let mut cues = vec![
        text(ms(0), "a", ms(0)),
        barrier(ms(100), BarrierKind::WaitForRelease),
        text(ms(100), "b", ms(0)),
        text(ms(200), "c", ms(0)),
    ];
    cues.extend(extra);
    let sheet = CueSheet::new(cues).with_absolute_start_time(TimePoint::ZERO);
    let mut player = CuePlayer::from_sheet(&sheet).unwrap();
    let log: EventLog = Rc::default();
    player.register_sink(Box::new(EventSink(log.clone())));
    log.borrow_mut().clear();
    (player, log)
}

#[test]
fn release_barrier_stops_playback_until_resolved() {
    let (mut player, log) = player_with(vec![]);

    player.tick(at_ms(10_000));

    assert_eq!(player.state(), &CuePlayerState::WaitingForRelease);
    assert_eq!(player.current_barrier(), Some(&BarrierKind::WaitForRelease));
    assert_eq!(*log.borrow(), [cue(0, "a")]);
}

#[test]
fn late_release_moves_origin_and_the_rest_fires_from_the_release_time() {
    let (mut player, log) = player_with(vec![]);
    player.tick(at_ms(150));
    log.borrow_mut().clear();

    let notice = player.resolve_release(at_ms(400));

    let expected = OriginNotice {
        effective_at: at_ms(400),
        origin: at_ms(300),
        previous: Some(at_ms(0)),
    };
    assert_eq!(notice, Some(expected));
    assert_eq!(player.state(), &CuePlayerState::Playing);
    player.tick(at_ms(499));
    player.tick(at_ms(500));
    assert_eq!(
        *log.borrow(),
        [Event::Origin(expected), cue(400, "b"), cue(500, "c")]
    );
}

#[test]
fn release_arriving_before_the_barrier_is_remembered_once() {
    let (mut player, log) = player_with(vec![
        barrier(ms(300), BarrierKind::WaitForRelease),
        text(ms(300), "d", ms(0)),
    ]);

    assert_eq!(player.resolve_release(at_ms(50)), None);
    player.tick(at_ms(10_000));

    assert_eq!(
        *log.borrow(),
        [cue(0, "a"), cue(100, "b"), cue(200, "c")],
        "the remembered release passes the first barrier without moving the origin"
    );
    assert_eq!(
        player.state(),
        &CuePlayerState::WaitingForRelease,
        "one remembered release resolves one barrier"
    );
}

#[test]
fn remembered_release_later_than_the_barrier_moves_the_origin() {
    let (mut player, log) = player_with(vec![]);
    player.tick(at_ms(50));
    log.borrow_mut().clear();

    player.resolve_release(at_ms(120));
    player.tick(at_ms(130));

    let expected = OriginNotice {
        effective_at: at_ms(130),
        origin: at_ms(20),
        previous: Some(at_ms(0)),
    };
    assert_eq!(*log.borrow(), [Event::Origin(expected), cue(120, "b")]);
    assert_eq!(player.state(), &CuePlayerState::Playing);
}

#[test]
fn release_not_after_the_barrier_time_keeps_the_origin() {
    for released in [80, 100] {
        let (mut player, log) = player_with(vec![]);
        player.tick(at_ms(150));
        log.borrow_mut().clear();

        assert_eq!(player.resolve_release(at_ms(released)), None);

        assert_eq!(player.state(), &CuePlayerState::Playing);
        assert_eq!(player.origin(), at_ms(0));
        player.tick(at_ms(200));
        assert_eq!(*log.borrow(), [cue(100, "b"), cue(200, "c")]);
    }
}

#[test]
fn release_after_completion_is_ignored() {
    let sheet =
        CueSheet::new(vec![text(ms(0), "a", ms(0))]).with_absolute_start_time(TimePoint::ZERO);
    let mut player = CuePlayer::from_sheet(&sheet).unwrap();
    player.tick(at_ms(10));
    assert!(player.is_completed());

    assert_eq!(player.resolve_release(at_ms(20)), None);
    assert!(player.is_completed());
}

#[test]
fn unfinished_items_counts_the_stopped_barrier_until_released() {
    let (mut player, _log) = player_with(vec![]);
    assert_eq!(player.unfinished_items(), 4);
    player.tick(at_ms(50));
    assert_eq!(player.unfinished_items(), 3);

    player.tick(at_ms(150));
    assert_eq!(player.state(), &CuePlayerState::WaitingForRelease);
    assert_eq!(player.unfinished_items(), 3);

    player.resolve_release(at_ms(150));
    assert_eq!(player.unfinished_items(), 2);
    player.tick(at_ms(10_000));
    assert_eq!(player.unfinished_items(), 0);
}
