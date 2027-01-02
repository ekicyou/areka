use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use log_capture_kit::{CapturedEvent, capture, events_named, levels_of, warn_or_worse};
use tracing::Level;

use super::*;
use crate::boot_guard::wire::{
    AnswerWord, BootAsk, GhostPoint, HEAD_LEN, KIND_REQUEST, RequestId, VERSION, encode, read_head,
};

/// UI の代わりのスレッドを回す上限。赤になったテストを終わらせるため。
const UI_LIMIT: Duration = Duration::from_secs(10);

/// 送る中身を台本で決める相手。
struct FakePeer {
    sent: Vec<u8>,
    /// `sent` を読み切った後の読みの答え。
    then: ConnError,
    connected: bool,
    write_error: Option<ConnError>,
    /// 答えた後の待ちが終わる理由。
    close: ConnError,
    written: Vec<u8>,
    /// 答えを書いた後に閉じるのを待ったか。
    waited_close: bool,
    deadlines: Vec<Instant>,
}

impl FakePeer {
    fn new(sent: Vec<u8>) -> Self {
        Self {
            sent,
            then: ConnError::TimedOut,
            connected: true,
            write_error: None,
            close: ConnError::Broken(109),
            written: Vec::new(),
            waited_close: false,
            deadlines: Vec::new(),
        }
    }

    fn cut(sent: Vec<u8>, then: ConnError) -> Self {
        Self {
            then,
            ..Self::new(sent)
        }
    }

    fn answer(&self) -> Option<AnswerWord> {
        let head = read_head(self.written.as_slice().try_into().ok()?)?;
        assert_eq!((head.version, head.body_len), (VERSION, 0));
        head.answer()
    }
}

impl Connection for FakePeer {
    fn read_exact(&mut self, buf: &mut [u8], deadline: Instant) -> Result<(), ConnError> {
        self.deadlines.push(deadline);
        if self.sent.len() < buf.len() {
            self.sent.clear();
            return Err(self.then);
        }
        let rest = self.sent.split_off(buf.len());
        buf.copy_from_slice(&self.sent);
        self.sent = rest;
        Ok(())
    }

    fn write_all(&mut self, bytes: &[u8], deadline: Instant) -> Result<(), ConnError> {
        self.deadlines.push(deadline);
        if let Some(error) = self.write_error {
            return Err(error);
        }
        self.written.extend(bytes);
        Ok(())
    }

    fn peer_connected(&mut self) -> bool {
        assert!(self.sent.is_empty(), "読み残しがある間は見分けられない");
        self.connected
    }

    fn wait_peer_close(&mut self, deadline: Instant) -> ConnError {
        self.deadlines.push(deadline);
        self.waited_close = !self.written.is_empty();
        self.close
    }
}

/// 1 つの受け口。接続をまたぐ記録の数えを持つ。
#[derive(Default)]
struct Door {
    inbox: Arc<Inbox>,
    log: DoorLog,
}

impl Door {
    /// UI が 1 度取り出しに来た後の受け口。
    fn started() -> Self {
        let door = Self::default();
        assert!(door.inbox.take_all().is_empty());
        door
    }

    fn serve(&mut self, peer: &mut FakePeer) -> Vec<CapturedEvent> {
        self.serve_from(peer, Instant::now())
    }

    fn serve_from(&mut self, peer: &mut FakePeer, now: Instant) -> Vec<CapturedEvent> {
        let ((), events) = capture(|| serve_connection(peer, &self.inbox, &mut self.log, now));
        assert!(
            peer.deadlines
                .iter()
                .all(|deadline| *deadline == now + Duration::from_secs(2)),
            "どの読み書きも、つながってから 2 秒が期限"
        );
        assert_eq!(
            peer.waited_close,
            !peer.written.is_empty(),
            "答えたら、相手が閉じるのを必ず待つ"
        );
        events
    }

    /// 取り出しを待つ時間が残っていない接続として扱う。
    fn serve_late(&mut self, peer: &mut FakePeer) -> Vec<CapturedEvent> {
        self.serve_from(peer, Instant::now() - Duration::from_millis(1900))
    }

    /// UI の代わりに取り出し続けるスレッドを横に置いて扱い、取り出した頼みも返す。
    fn serve_beside_ui(&mut self, peer: &mut FakePeer) -> (Vec<CapturedEvent>, Vec<BootAsk>) {
        let inbox = self.inbox.clone();
        let stop = AtomicBool::new(false);
        let give_up = Instant::now() + UI_LIMIT;
        thread::scope(|scope| {
            let ui = scope.spawn(|| {
                let mut taken = Vec::new();
                while !stop.load(Ordering::Acquire) && Instant::now() < give_up {
                    taken.extend(inbox.take_all());
                    thread::sleep(Duration::from_millis(1));
                }
                taken
            });
            let events = self.serve(peer);
            stop.store(true, Ordering::Release);
            (events, ui.join().unwrap())
        })
    }

    /// 次の接続で、ふつうの頼みを受けられる。
    fn assert_serves_next(&mut self) {
        let mut peer = FakePeer::new(frame(&ask(99)));
        let (events, taken) = self.serve_beside_ui(&mut peer);
        assert_eq!(peer.answer(), Some(AnswerWord::Accepted));
        assert_eq!(taken, [ask(99)]);
        assert!(warn_or_worse(&events).is_empty());
    }
}

fn ask(n: u32) -> BootAsk {
    BootAsk {
        id: RequestId::new(n, Duration::ZERO),
        ghost: Some(GhostPoint::Name(format!("ghost-{n}"))),
        archives: vec![PathBuf::from("C:/nar/a.nar")],
        call_ghost: true,
        delete_source: false,
    }
}

fn frame(ask: &BootAsk) -> Vec<u8> {
    encode(ask).unwrap()
}

/// 頭と、`sent_body` バイトの 0 だけを送る。
fn raw(version: u16, kind: u16, body_len: u32, sent_body: usize) -> Vec<u8> {
    let mut bytes = b"ARKB".to_vec();
    bytes.extend(version.to_le_bytes());
    bytes.extend(kind.to_le_bytes());
    bytes.extend(body_len.to_le_bytes());
    bytes.resize(HEAD_LEN + sent_body, 0);
    bytes
}

/// 版の違う areka が送る頼み。
fn other_version() -> Vec<u8> {
    raw(VERSION + 1, KIND_REQUEST, 8, 8)
}

fn refused(events: &[CapturedEvent]) -> &CapturedEvent {
    let [event] = events_named(events, "boot_request_refused")[..] else {
        panic!("断りの記録は 1 件: {events:?}");
    };
    assert_eq!(event.level, Level::WARN);
    assert!(event.field_str("reason").is_some());
    assert_eq!(warn_or_worse(events).len(), 1);
    event
}

fn abandoned(events: &[CapturedEvent]) -> &CapturedEvent {
    let [event] = events_named(events, "boot_request_abandoned")[..] else {
        panic!("相手が居なくなった記録は 1 件: {events:?}");
    };
    assert_eq!(event.level, Level::WARN);
    assert!(event.field_str("reason").is_some());
    event
}

#[test]
fn ask_before_the_ui_starts_is_accepted_without_waiting() {
    let mut door = Door::default();
    let mut peer = FakePeer::new(frame(&ask(1)));
    let events = door.serve(&mut peer);

    assert_eq!(peer.answer(), Some(AnswerWord::Accepted));
    assert!(peer.sent.is_empty());
    assert_eq!(door.inbox.take_all(), [ask(1)]);
    assert_eq!(
        levels_of(&events, "boot_request_received"),
        [Level::INFO],
        "{events:?}"
    );
    let content = events_named(&events, "boot_request_received")[0]
        .field("ask")
        .unwrap();
    assert_eq!(content, format!("{:?}", ask(1)));
    assert!(warn_or_worse(&events).is_empty());
}

#[test]
fn picked_ask_is_accepted() {
    let mut door = Door::started();
    door.assert_serves_next();
}

#[test]
fn resent_ask_is_accepted_again_but_recorded_once() {
    let mut door = Door::default();
    let mut lost = FakePeer::new(frame(&ask(1)));
    lost.write_error = Some(ConnError::Broken(232));
    let events = door.serve(&mut lost);
    assert_eq!(levels_of(&events, "boot_request_received").len(), 1);
    assert_eq!(abandoned(&events).field("error"), Some("Broken(232)"));

    let mut again = FakePeer::new(frame(&ask(1)));
    let events = door.serve(&mut again);
    assert_eq!(again.answer(), Some(AnswerWord::Accepted));
    assert!(events_named(&events, "boot_request_received").is_empty());
    assert_eq!(door.inbox.take_all(), [ask(1)]);
}

#[test]
fn unpicked_ask_leaves_the_queue_and_warns_once_per_id() {
    let mut door = Door::started();
    for (n, level) in [
        (1, Level::WARN),
        (1, Level::DEBUG),
        (2, Level::WARN),
        (1, Level::DEBUG),
    ] {
        let mut peer = FakePeer::new(frame(&ask(n)));
        let events = door.serve_late(&mut peer);
        assert_eq!(peer.answer(), Some(AnswerWord::NotPicked));
        assert_eq!(levels_of(&events, "boot_request_not_picked"), [level]);
        let event = events_named(&events, "boot_request_not_picked")[0];
        assert_eq!(event.field("ask"), Some(&*format!("{:?}", ask(n))));
        assert!(event.field("ms").is_some());
        assert!(events_named(&events, "boot_request_received").is_empty());
    }
    assert!(door.inbox.take_all().is_empty());
}

#[test]
fn pickup_wait_leaves_time_to_answer() {
    let ms = Duration::from_millis;
    assert_eq!(pickup_wait(ms(2000)), ms(1500));
    assert_eq!(pickup_wait(ms(1600)), ms(1500));
    assert_eq!(pickup_wait(ms(1000)), ms(900));
    assert_eq!(pickup_wait(ms(50)), Duration::ZERO);

    let mut door = Door::started();
    let mut peer = FakePeer::new(frame(&ask(1)));
    let events = door.serve_from(&mut peer, Instant::now() - ms(1700));
    assert_eq!(peer.answer(), Some(AnswerWord::NotPicked));
    let waited = events_named(&events, "boot_request_not_picked")[0];
    let waited: u64 = waited.field("ms").unwrap().parse().unwrap();
    assert!(waited < 1500, "残りの短い接続で 1.5 秒待った: {waited}");
}

#[test]
fn farewell_during_the_wait_answers_closing() {
    let mut door = Door::started();
    let inbox = door.inbox.clone();
    let mut peer = FakePeer::new(frame(&ask(1)));
    let give_up = Instant::now() + UI_LIMIT;
    let (events, dropped) = thread::scope(|scope| {
        // 頼みが列に入ったのを見て閉じる（入る前なら開け直す）。
        let ui = scope.spawn(|| {
            loop {
                let dropped = inbox.set_closing(true);
                if !dropped.is_empty() || Instant::now() >= give_up {
                    return dropped;
                }
                let _ = inbox.set_closing(false);
                thread::sleep(Duration::from_millis(1));
            }
        });
        let events = loop {
            let events = door.serve(&mut peer);
            assert_eq!(peer.answer(), Some(AnswerWord::Closing));
            if ui.is_finished() {
                break events;
            }
            peer = FakePeer::new(frame(&ask(1)));
        };
        (events, ui.join().unwrap())
    });
    assert_eq!(dropped, [ask(1)]);
    assert!(events_named(&events, "boot_request_received").is_empty());

    let mut again = FakePeer::new(frame(&ask(1)));
    door.serve(&mut again);
    assert_eq!(
        again.answer(),
        Some(AnswerWord::Closing),
        "捨てた頼みの送り直し"
    );
}

#[test]
fn closed_inbox_answers_closing_to_any_version() {
    for shut in [false, true] {
        let mut door = Door::started();
        let _ = if shut {
            door.inbox.shut()
        } else {
            door.inbox.set_closing(true)
        };
        for (sent, level, id) in [
            (other_version(), Level::INFO, None),
            (frame(&ask(1)), Level::DEBUG, Some(ask(1).id)),
            (other_version(), Level::DEBUG, None),
        ] {
            let mut peer = FakePeer::new(sent);
            let events = door.serve(&mut peer);
            assert_eq!(peer.answer(), Some(AnswerWord::Closing));
            assert!(peer.sent.is_empty(), "本文を読み切ってから答える");
            assert_eq!(levels_of(&events, "boot_request_closing"), [level]);
            assert_eq!(
                events_named(&events, "boot_request_closing")[0].field("id"),
                id.map(|id| format!("{id:?}")).as_deref()
            );
            assert!(warn_or_worse(&events).is_empty());
        }
    }
}

#[test]
fn other_version_is_refused_after_reading_the_body() {
    let mut door = Door::started();
    let mut peer = FakePeer::new(other_version());
    let events = door.serve(&mut peer);
    assert_eq!(peer.answer(), Some(AnswerWord::VersionMismatch));
    assert!(peer.sent.is_empty());
    let event = refused(&events);
    assert_eq!(event.field("version"), Some("2"));
    assert_eq!(event.field("bytes"), Some("8"));
    door.assert_serves_next();
}

#[test]
fn too_long_ask_is_refused_without_reading_the_body() {
    const LIMIT: u32 = 1_048_576;
    let mut door = Door::started();
    for body_len in [LIMIT + 1, u32::MAX] {
        let mut peer = FakePeer::new(raw(VERSION, KIND_REQUEST, body_len, 64));
        let events = door.serve(&mut peer);
        assert_eq!(peer.answer(), Some(AnswerWord::TooLong));
        assert_eq!(peer.sent.len(), 64);
        assert_eq!(
            refused(&events).field("bytes"),
            Some(&*body_len.to_string())
        );
    }

    let mut peer = FakePeer::new(raw(VERSION, KIND_REQUEST, LIMIT, LIMIT as usize));
    door.serve(&mut peer);
    assert!(peer.sent.is_empty());
    assert_eq!(
        peer.answer(),
        Some(AnswerWord::Malformed),
        "上限ちょうどは読む"
    );
    door.assert_serves_next();
}

#[test]
fn unreadable_ask_is_refused() {
    let mut wrong_mark = frame(&ask(1));
    wrong_mark[0] = b'X';
    let mut wrong_kind = frame(&ask(1));
    wrong_kind[6..8].copy_from_slice(&(AnswerWord::Accepted as u16).to_le_bytes());
    for sent in [wrong_mark, wrong_kind, raw(VERSION, KIND_REQUEST, 3, 3)] {
        let mut door = Door::started();
        let mut peer = FakePeer::new(sent);
        let events = door.serve(&mut peer);
        assert_eq!(peer.answer(), Some(AnswerWord::Malformed));
        refused(&events);
        assert!(door.inbox.take_all().is_empty());
        door.assert_serves_next();
    }
}

#[test]
fn ask_of_a_peer_that_left_is_not_queued() {
    let mut door = Door::default();
    let mut peer = FakePeer::new(frame(&ask(1)));
    peer.connected = false;
    let events = door.serve(&mut peer);
    assert!(peer.written.is_empty());
    abandoned(&events);
    assert!(door.inbox.take_all().is_empty());
    door.assert_serves_next();
}

#[test]
fn cut_or_stalled_peer_is_dropped_and_the_next_is_served() {
    let whole = frame(&ask(1));
    for sent in [0, 5, HEAD_LEN, whole.len() - 1] {
        for then in [ConnError::Broken(109), ConnError::TimedOut] {
            let mut door = Door::started();
            let mut peer = FakePeer::cut(whole[..sent].to_vec(), then);
            let events = door.serve(&mut peer);
            assert!(peer.written.is_empty());
            let event = abandoned(&events);
            assert_eq!(event.field("error"), Some(&*format!("{then:?}")));
            assert_eq!(event.field("version").is_some(), sent >= HEAD_LEN);
            assert!(door.inbox.take_all().is_empty());
            door.assert_serves_next();
        }
    }
}

#[test]
fn stopping_the_door_leaves_no_warning() {
    let whole = frame(&ask(1));
    for sent in [0, HEAD_LEN] {
        let mut door = Door::started();
        let mut peer = FakePeer::cut(whole[..sent].to_vec(), ConnError::Stopped);
        assert!(door.serve(&mut peer).is_empty());
        assert!(peer.written.is_empty());
    }

    let mut door = Door::default();
    let mut peer = FakePeer::new(whole);
    peer.write_error = Some(ConnError::Stopped);
    assert!(warn_or_worse(&door.serve(&mut peer)).is_empty());
}

#[test]
fn peer_that_never_closes_is_recorded_even_if_the_wait_ends_early() {
    let mut door = Door::default();
    let mut peer = FakePeer::new(frame(&ask(1)));
    peer.close = ConnError::TimedOut;
    let events = door.serve(&mut peer);
    assert_eq!(peer.answer(), Some(AnswerWord::Accepted));
    assert_eq!(abandoned(&events).field("error"), Some("TimedOut"));
    assert_eq!(door.inbox.take_all(), [ask(1)]);
    door.assert_serves_next();
}

#[test]
fn close_or_stop_after_the_answer_leaves_no_warning_even_past_the_limit() {
    for close in [ConnError::Broken(109), ConnError::Stopped] {
        let mut door = Door::default();
        let mut peer = FakePeer::new(frame(&ask(1)));
        peer.close = close;
        let events = door.serve_from(&mut peer, Instant::now() - Duration::from_secs(2));
        assert_eq!(peer.answer(), Some(AnswerWord::Accepted));
        assert!(warn_or_worse(&events).is_empty(), "{close:?}: {events:?}");
    }
}

/// 1 つの相手を受けた答えと、切った答え。
type Turn = (Result<FakePeer, ConnError>, Result<(), ConnError>);

/// 台本どおりに相手を受ける口。台本が尽きたら止まる。
#[derive(Default)]
struct FakeListener {
    turns: VecDeque<Turn>,
    peer: Option<FakePeer>,
    served: Vec<FakePeer>,
}

impl FakeListener {
    fn new(turns: impl IntoIterator<Item = Turn>) -> Self {
        Self {
            turns: turns.into_iter().collect(),
            ..Self::default()
        }
    }

    /// 台本の残りの数と、扱った相手と、残した記録を返す。
    fn run(mut self, inbox: &Inbox) -> (usize, Vec<FakePeer>, Vec<CapturedEvent>) {
        let ((), events) = capture(|| serve_clients(&mut self, inbox));
        (self.turns.len(), self.served, events)
    }

    fn peer(&mut self) -> &mut FakePeer {
        self.peer.as_mut().unwrap()
    }
}

impl Connection for FakeListener {
    fn read_exact(&mut self, buf: &mut [u8], deadline: Instant) -> Result<(), ConnError> {
        self.peer().read_exact(buf, deadline)
    }

    fn write_all(&mut self, bytes: &[u8], deadline: Instant) -> Result<(), ConnError> {
        self.peer().write_all(bytes, deadline)
    }

    fn peer_connected(&mut self) -> bool {
        self.peer().peer_connected()
    }

    fn wait_peer_close(&mut self, deadline: Instant) -> ConnError {
        self.peer().wait_peer_close(deadline)
    }
}

impl Listener for FakeListener {
    fn next_client(&mut self) -> Result<(), ConnError> {
        assert!(self.peer.is_none(), "前の相手を切る前に、次を待った");
        match self.turns.front_mut() {
            None => Err(ConnError::Stopped),
            Some((Ok(peer), _)) => {
                self.peer = Some(std::mem::replace(peer, FakePeer::new(Vec::new())));
                Ok(())
            }
            Some((Err(error), _)) => Err(*error),
        }
    }

    fn cut(&mut self) -> Result<(), ConnError> {
        self.served.extend(self.peer.take());
        self.turns.pop_front().unwrap().1
    }
}

const LOST: ConnError = ConnError::Broken(6);

fn served(n: u32) -> Turn {
    (Ok(FakePeer::new(frame(&ask(n)))), Ok(()))
}

fn not_waited() -> Turn {
    (Err(LOST), Ok(()))
}

fn not_cut() -> Turn {
    (Ok(FakePeer::cut(Vec::new(), LOST)), Err(LOST))
}

#[test]
fn the_door_serves_until_it_is_stopped() {
    let inbox = Inbox::default();
    let left = (Ok(FakePeer::cut(Vec::new(), LOST)), Ok(()));
    let (rest, peers, events) = FakeListener::new([served(1), left, served(2)]).run(&inbox);

    assert_eq!(rest, 0);
    assert_eq!(
        peers.iter().map(FakePeer::answer).collect::<Vec<_>>(),
        [Some(AnswerWord::Accepted), None, Some(AnswerWord::Accepted)]
    );
    assert_eq!(inbox.take_all(), [ask(1), ask(2)]);
    abandoned(&events);
}

#[test]
fn the_door_remembers_its_records_across_clients() {
    let inbox = Inbox::default();
    let (_, _, events) = FakeListener::new([served(1), served(1)]).run(&inbox);
    assert_eq!(levels_of(&events, "boot_request_received"), [Level::INFO]);

    let _ = inbox.set_closing(true);
    let (_, _, events) = FakeListener::new([served(2), served(2)]).run(&inbox);
    assert_eq!(
        levels_of(&events, "boot_request_closing"),
        [Level::INFO, Level::DEBUG]
    );
}

#[test]
fn five_failures_in_a_row_end_the_door_with_one_error() {
    for failing in [not_waited, not_cut] {
        let turns = (0..5).map(|_| failing()).chain([served(1)]);
        let inbox = Inbox::default();
        let (rest, _, events) = FakeListener::new(turns).run(&inbox);

        assert_eq!(rest, 1, "5 回目で終える");
        assert!(inbox.take_all().is_empty());
        assert_eq!(levels_of(&events, "boot_door_stopped"), [Level::ERROR]);
        assert_eq!(
            levels_of(&events, "boot_door_wait_failed"),
            [Level::WARN; 5]
        );
    }
}

#[test]
fn a_served_client_clears_the_failures_before_it() {
    let four = || (0..4).map(|_| not_waited());
    let turns = four().chain([served(1)]).chain(four()).chain([served(2)]);
    let inbox = Inbox::default();
    let (rest, _, events) = FakeListener::new(turns).run(&inbox);

    assert_eq!(rest, 0);
    assert_eq!(inbox.take_all(), [ask(1), ask(2)]);
    assert!(events_named(&events, "boot_door_stopped").is_empty());
}
