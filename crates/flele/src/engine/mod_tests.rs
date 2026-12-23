//! エンジンのスレッドのループを、渡した時計で動かすテスト。

use std::cell::Cell;
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, TryRecvError, channel};
use std::time::{Duration, Instant};

use log_capture_kit::capture;
use tracing::Level;

use super::core_test_support::{MS, T0, ended};
use super::thread_test_support::{BROKEN, Devices, LOADING, SHORT, Tones};
use super::*;
use crate::output::OutputEvent;
use crate::output::silent::Op;
use crate::types::EndReason;

thread_local! {
    static NOW: Cell<i64> = const { Cell::new(T0) };
    static STEP: Cell<i64> = const { Cell::new(0) };
    static READS: Cell<u32> = const { Cell::new(0) };
}

/// 読んだ回数を数える。休まずに回り続けるループは、ここで止める。
fn count_read() {
    READS.set(READS.get() + 1);
    assert!(READS.get() < 100_000, "the engine spins");
}

/// 読むたびに `STEP` だけ進む時計。
fn stepping() -> i64 {
    count_read();
    NOW.set(NOW.get() + STEP.get());
    NOW.get()
}

/// 本物の時計。
fn counted() -> i64 {
    count_read();
    crate::now()
}

const A: SoundId = SoundId(1);
const B: SoundId = SoundId(2);

fn play(id: SoundId, path: &str) -> Msg {
    let request = PlayRequest::new(path, Bus::Bgm);
    Msg::Command(Command::Play { id, request })
}

fn fade_out(id: SoundId, at: i64, duration: i64) -> Msg {
    let fade = Fade {
        target: 0.0,
        duration,
        at,
        stop_at_end: true,
    };
    let reply = ReplySender(channel().0);
    Msg::Command(Command::Fade { id, fade, reply })
}

/// 呼んだスレッドの上で、閉じ終わるまで動かす。
fn run_here(
    messages: impl IntoIterator<Item = Msg>,
    devices: &Devices,
    clock: fn() -> i64,
    sink: impl FnOnce(Sender<Msg>) -> Box<dyn FnMut(Notice)>,
) {
    let (sender, inbox) = channel();
    for msg in messages {
        sender.send(msg).unwrap();
    }
    let sink = sink(sender.clone());
    let late = sender.clone();
    let core = Core::new(Box::new(devices.clone()), Box::new(Tones), sender);
    let (finished, waiting) = channel::<()>();
    // いつまでも閉じなければ、閉じさせてからテストを落とす。それでも閉じなければ、待ち続けずにプロセスごと落とす。
    thread::spawn(move || {
        let limit = Duration::from_secs(20);
        if waiting.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
            let _ = late.send(Msg::Close(None));
            if waiting.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
                eprintln!("the engine cannot close");
                std::process::abort();
            }
        }
    });
    run(core, inbox, clock, sink);
    assert!(finished.send(()).is_ok(), "the engine never closed");
}

#[test]
fn a_pile_of_messages_does_not_hold_back_the_notices() {
    STEP.set(MS);
    let (reply, answers) = channel();
    let status = (0..1_000).map(|_| {
        let reply = ReplySender(reply.clone());
        Msg::Command(Command::Status { reply })
    });
    let messages = [play(A, "long"), fade_out(A, T0, 50 * MS)]
        .into_iter()
        .chain(status)
        .chain([Msg::Close(None)]);
    let (seen, notices) = channel();
    run_here(messages, &Devices::default(), stepping, |_| {
        Box::new(move |notice| {
            seen.send((notice, answers.try_iter().count())).unwrap();
        })
    });
    let (notice, answered) = notices.try_recv().unwrap();
    assert_eq!(notice, ended(A, T0 + 50 * MS, EndReason::Stopped));
    assert!(answered < 100, "{answered}");
    assert_eq!(notices.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn an_end_that_came_before_the_end_of_a_fade_is_seen_first() {
    let devices = Devices {
        stalled: true,
        ..Devices::default()
    };
    let attached = Arc::clone(&devices.attached);
    let (seen, notices) = channel();
    let messages = [play(A, SHORT), fade_out(A, T0, 50 * MS), play(B, BROKEN)];
    let time = T0 + 40 * MS;
    run_here(messages, &devices, stepping, |engine| {
        Box::new(move |notice| {
            let Notice::Ended { id, .. } = notice else {
                panic!("nothing loops");
            };
            if id == B {
                // フェードの終わりを過ぎてから起きると、その前に鳴り終えた合図が受け口に在る。
                let (probe, events) = attached.lock().unwrap()[0].clone();
                let voice = probe.lock().unwrap().ops.iter().find_map(|op| match op {
                    Op::Start(voice) => Some(*voice),
                    _ => None,
                });
                let voice = voice.expect("the sound has started");
                for seq in 0..2 {
                    events(OutputEvent::BlockEnded { voice, seq, time });
                }
                NOW.set(T0 + 60 * MS);
                STEP.set(MS);
            } else {
                engine.send(Msg::Close(None)).unwrap();
            }
            seen.send(notice).unwrap();
        })
    });
    let notices: Vec<_> = notices.iter().collect();
    assert_eq!(notices[1..], [ended(A, time, EndReason::Completed)]);
}

#[test]
fn an_end_found_while_the_output_is_being_rebuilt_is_told_at_once() {
    let devices = Devices {
        fails_after: Some(500 * MS),
        ..Devices::default()
    };
    let end = 2_900 * MS;
    let messages = [play(A, LOADING), fade_out(A, T0, end), play(B, BROKEN)];
    let (seen, notices) = channel();
    run_here(messages, &devices, stepping, |engine| {
        Box::new(move |notice| {
            if matches!(notice, Notice::Ended { id, .. } if id == B) {
                // 次の組み立ての試しの間に A が終わる。その後は、起きる用が何も無い。
                NOW.set(T0 + 2_600 * MS);
            } else {
                engine.send(Msg::Close(None)).unwrap();
            }
            seen.send(notice).unwrap();
        })
    });
    let notices: Vec<_> = notices.iter().collect();
    assert_eq!(notices[1..], [ended(A, T0 + end, EndReason::Stopped)]);
}

#[test]
fn the_engine_wakes_only_when_something_is_due() {
    let (seen, notices) = channel();
    let started = Instant::now();
    run_here([play(A, SHORT)], &Devices::default(), counted, |engine| {
        Box::new(move |notice| {
            // 鳴り終わった後は、出力を止める 5 秒後まで用が無い。
            let engine = engine.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(50));
                engine.send(Msg::Close(None)).unwrap();
            });
            seen.send(notice).unwrap();
        })
    });
    assert_eq!(notices.iter().count(), 1);
    // 20 ミリ秒を鳴らして 50 ミリ秒待った。
    assert!(started.elapsed() >= Duration::from_millis(60));
    assert!(READS.get() < 100, "{}", READS.get());
}

#[test]
fn an_engine_with_nothing_to_do_sleeps_until_a_message() {
    run_here([], &Devices::default(), counted, |engine| {
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            engine.send(Msg::Close(None)).unwrap();
        });
        Box::new(|_| {})
    });
    assert!(READS.get() < 10, "{}", READS.get());
}

#[test]
fn a_panic_of_the_sink_is_logged_and_closes_the_pending_answers() {
    let (reply, answer) = channel();
    let (closed, closing) = channel();
    let messages = [
        play(A, BROKEN),
        play(B, "long"),
        Msg::Close(Some(ReplySender(closed))),
    ];
    let ((), logs) = capture(|| {
        run_here(messages, &Devices::default(), stepping, |engine| {
            let mut reply = Some(ReplySender(reply));
            Box::new(move |_| {
                let reply = reply.take().expect("called again after the panic");
                engine
                    .send(Msg::Command(Command::Status { reply }))
                    .unwrap();
                panic!("the sink fails");
            })
        });
    });
    assert!(matches!(answer.try_recv(), Err(TryRecvError::Disconnected)));
    assert_eq!(closing.try_recv(), Err(TryRecvError::Disconnected));
    let errors: Vec<_> = logs
        .iter()
        .filter(|log| log.level == Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message().starts_with("[mixer] "));
}
