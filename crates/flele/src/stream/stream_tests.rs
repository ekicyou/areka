//! 読み手のスレッドのテスト。

#[path = "music_tests.rs"]
mod music_tests;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::*;
use crate::reader::{ChannelLayout, ReadError};

const ID: SoundId = SoundId(7);
const RATE: u32 = 1000;
const BLOCK: u64 = 50;
/// 壊れたときに止まらないための上限で、通るテストはここまで待たない。
const TIMEOUT: Duration = Duration::from_secs(60);

type Opened = Result<Box<dyn Reader>, OpenError>;

enum Op {
    Read(u64),
    Seek(u64),
}

/// サンプルの値が番号の音声（右は番号に 0.5 を足した値）。
struct Numbers {
    info: SourceInfo,
    total: u64,
    position: u64,
    /// 読む 1 フレームごとと、シークの前に呼ぶ。
    hook: Box<dyn FnMut(Op) -> Result<(), ReadError> + Send>,
    /// 最も先まで読んだ位置。
    decoded_to: Arc<AtomicU64>,
    /// 送らない。手放されたことを受け手が見る。
    _alive: Option<Sender<()>>,
}

impl Reader for Numbers {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn read(&mut self, out: &mut Vec<f32>, max_frames: usize) -> Result<usize, ReadError> {
        // 頼まれた数より少なく返すことがある。
        let frames = (max_frames as u64)
            .min(33)
            .min(self.total.saturating_sub(self.position));
        for _ in 0..frames {
            (self.hook)(Op::Read(self.position))?;
            out.extend([self.position as f32, self.position as f32 + 0.5]);
            self.position += 1;
            self.decoded_to.fetch_max(self.position, Ordering::SeqCst);
        }
        Ok(frames as usize)
    }

    fn seek(&mut self, frame: u64) -> Result<(), ReadError> {
        // 失敗したシークは元の位置を保たない。
        self.position = 3;
        (self.hook)(Op::Seek(frame))?;
        if !self.info.seekable || frame >= self.total {
            return Err(ReadError(format!("cannot seek to {frame}")));
        }
        self.position = frame;
        Ok(())
    }
}

fn numbers(total: u64) -> Numbers {
    Numbers {
        info: SourceInfo {
            sample_rate: RATE,
            channels: ChannelLayout {
                count: 2,
                mask: None,
            },
            length: Some(total),
            seekable: true,
            loop_tags: None,
        },
        total,
        position: 0,
        hook: Box::new(|_| Ok(())),
        decoded_to: Arc::default(),
        _alive: None,
    }
}

impl Numbers {
    fn unknown_length(mut self) -> Self {
        self.info.length = None;
        self
    }

    fn unseekable(mut self) -> Self {
        self.info.seekable = false;
        self
    }

    fn hook(mut self, hook: impl FnMut(Op) -> Result<(), ReadError> + Send + 'static) -> Self {
        self.hook = Box::new(hook);
        self
    }

    fn refusing_seek_to(self, refused: u64) -> Self {
        self.hook(move |op| match op {
            Op::Seek(frame) if frame == refused => Err(ReadError("refused".into())),
            _ => Ok(()),
        })
    }
}

fn request(start: u64, looping: Looping) -> OpenRequest {
    OpenRequest {
        path: "a.wav".into(),
        start: Position::Frame(start),
        looping,
    }
}

/// スレッドで動く読み手と、その知らせ。
struct Playing {
    link: ThreadLink,
    events: Receiver<ReaderEvent>,
    alive: Receiver<()>,
    decoded_to: Arc<AtomicU64>,
}

fn launch(mut numbers: Numbers, start_frame: u64, looping: Looping) -> Playing {
    let (alive_sender, alive) = channel();
    let decoded_to = numbers.decoded_to.clone();
    numbers._alive = Some(alive_sender);
    let (sender, events) = channel();
    let link = start(
        ID,
        request(start_frame, looping),
        Arc::new(move |event| drop(sender.send(event))),
        move |_| Ok(Box::new(numbers)),
    )
    .expect("thread");
    Playing {
        link,
        events,
        alive,
        decoded_to,
    }
}

/// 起こして、開いた知らせまで受け取る。
fn play(numbers: Numbers, start: u64, looping: Looping) -> Playing {
    let playing = launch(numbers, start, looping);
    match playing.next() {
        ReaderEvent::Opened { id: ID, .. } => playing,
        other => panic!("{other:?}"),
    }
}

impl Playing {
    #[track_caller]
    fn next(&self) -> ReaderEvent {
        self.events.recv_timeout(TIMEOUT).expect("an event")
    }

    #[track_caller]
    fn block(&self) -> (u32, Arc<Block>) {
        match self.next() {
            ReaderEvent::Block {
                id: ID,
                generation,
                block,
            } => (generation, block),
            other => panic!("{other:?}"),
        }
    }

    #[track_caller]
    fn seek_done(&self) -> (u32, Result<u64, Error>) {
        match self.next() {
            ReaderEvent::SeekDone {
                id: ID,
                generation,
                result,
            } => (generation, result),
            other => panic!("{other:?}"),
        }
    }

    /// `count` 個を頼んで受け取る。
    #[track_caller]
    fn blocks(&self, count: u32) -> Vec<Arc<Block>> {
        self.link.credit(count);
        (0..count).map(|_| self.block().1).collect()
    }

    /// 断られるシークを 2 回頼み、その返事より前にブロックが来ないことを見る。
    #[track_caller]
    fn assert_no_block(&self) {
        for generation in [900, 901] {
            self.link.seek(u64::MAX, generation);
            let (answered, result) = self.seek_done();
            assert_eq!(answered, generation);
            assert!(result.is_err());
        }
    }

    /// つなぎを手放し、残りの知らせを返す。スレッドが読み手を手放して終わるまで待つ。
    #[track_caller]
    fn stop(self) -> Vec<ReaderEvent> {
        let Self {
            link,
            events,
            alive,
            ..
        } = self;
        drop(link);
        assert_ended(&alive);
        events.iter().collect()
    }
}

#[track_caller]
fn assert_ended(alive: &Receiver<()>) {
    assert_eq!(
        alive.recv_timeout(TIMEOUT),
        Err(RecvTimeoutError::Disconnected)
    );
}

/// 中身がファイルの上の位置と合うことを確かめ、サンプルの番号の並びを返す。
#[track_caller]
fn frames(blocks: &[Arc<Block>]) -> Vec<u64> {
    let mut all = Vec::new();
    for block in blocks {
        let range = block.start_frame..block.start_frame + u64::from(block.frames);
        let pcm: Vec<f32> = range
            .clone()
            .flat_map(|frame| [frame as f32, frame as f32 + 0.5])
            .collect();
        assert_eq!(*block.pcm, *pcm);
        all.extend(range);
    }
    all
}

fn flags(blocks: &[Arc<Block>]) -> Vec<(bool, bool)> {
    blocks.iter().map(|b| (b.last, b.wraps)).collect()
}

#[test]
fn plays_every_sample_once_and_marks_one_last_block() {
    for total in [1, 49, 50, 51, 99, 100, 101, 230] {
        for start in [0, 1, 50, 99, 229] {
            if start >= total {
                continue;
            }
            for source in [numbers(total), numbers(total).unknown_length()] {
                let playing = play(source, start, Looping::Off);
                let count = (total - start).div_ceil(BLOCK);
                let blocks = playing.blocks(count as u32);

                assert_eq!(frames(&blocks), (start..total).collect::<Vec<_>>());
                let seqs: Vec<_> = blocks.iter().map(|b| b.seq).collect();
                assert_eq!(seqs, (0..count).collect::<Vec<_>>());
                let mut expected = vec![(false, false); count as usize];
                expected[count as usize - 1].0 = true;
                assert_eq!(flags(&blocks), expected, "{total} from {start}");

                playing.link.credit(5);
                playing.assert_no_block();
                assert!(playing.stop().is_empty());
            }
        }
    }
}

#[test]
fn loop_joins_the_region_end_to_the_region_start() {
    let range = |start, end| Looping::Range { start, end };
    let known = || numbers(230);
    let unknown = || numbers(230).unknown_length();
    let cases = [
        (known(), 0, range(60, 130), (60, 130)),
        (known(), 100, range(60, 130), (60, 130)),
        (known(), 129, range(60, 130), (60, 130)),
        // 終わりがブロックの切れ目に当たる。
        (known(), 0, range(50, 100), (50, 100)),
        (known(), 0, range(0, 50), (0, 50)),
        // 1 ブロックより短い。
        (known(), 0, range(10, 17), (10, 17)),
        (known(), 0, range(229, 230), (229, 230)),
        (known(), 0, Looping::Whole, (0, 230)),
        (known(), 210, Looping::Whole, (0, 230)),
        (unknown(), 0, range(60, 130), (60, 130)),
        (unknown(), 0, range(60, 230), (60, 230)),
        (unknown(), 0, range(60, u64::MAX), (60, 230)),
        (unknown(), 210, Looping::Whole, (0, 230)),
        (numbers(100).unknown_length(), 0, Looping::Whole, (0, 100)),
        (numbers(1).unknown_length(), 0, Looping::Whole, (0, 1)),
    ];
    for (source, start, looping, (region_start, region_end)) in cases {
        let playing = play(source, start, looping);
        let blocks = playing.blocks(12);

        let played = frames(&blocks);
        let next = |&frame: &u64| {
            Some(if frame + 1 == region_end {
                region_start
            } else {
                frame + 1
            })
        };
        let expected: Vec<u64> = std::iter::successors(Some(start), next)
            .take(played.len())
            .collect();
        assert_eq!(played, expected, "{looping:?} from {start}");
        for block in &blocks {
            let end = block.start_frame + u64::from(block.frames);
            assert_eq!(block.wraps, end == region_end);
            assert!(!block.last);
            assert!(u64::from(block.frames) == BLOCK || block.wraps);
        }
        assert!(blocks.iter().filter(|b| b.wraps).count() >= 2);
        playing.stop();
    }
}

#[test]
fn opened_carries_the_checked_start_and_region() {
    let cases = [
        (numbers(230), Looping::Off, None),
        (numbers(230), Looping::Whole, Some((0, 230))),
        (
            numbers(230).unknown_length(),
            Looping::Whole,
            Some((0, u64::MAX)),
        ),
    ];
    for (source, asked, expected) in cases {
        let expected_info = source.info.clone();
        let playing = launch(source, 20, asked);
        match playing.next() {
            ReaderEvent::Opened {
                id: ID,
                info,
                looping,
                start: 20,
            } => {
                assert_eq!(info, expected_info);
                assert_eq!(looping, expected);
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn empty_audio_is_one_empty_last_block() {
    for source in [numbers(0), numbers(0).unknown_length()] {
        let playing = play(source, 0, Looping::Off);
        let blocks = playing.blocks(1);
        assert_eq!(blocks[0].frames, 0);
        assert_eq!(flags(&blocks), [(true, false)]);
        playing.link.credit(5);
        playing.assert_no_block();
    }
}

#[test]
fn decodes_only_what_credit_allows() {
    // 長さが分からないときだけ、終わりを見分ける 1 フレームを先に読む。
    let sources = [
        (numbers(1_000_000), 0),
        (numbers(1_000_000).unknown_length(), 1),
    ];
    for (source, ahead) in sources {
        let playing = play(source, 0, Looping::Off);
        let decoded_to = || playing.decoded_to.load(Ordering::SeqCst);
        playing.assert_no_block();
        assert_eq!(decoded_to(), 0);

        let mut held = playing.blocks(8);
        for played in 1..=20 {
            playing.assert_no_block();
            let sent = 7 + played;
            assert_eq!(decoded_to(), sent * BLOCK + ahead);
            held.remove(0);
            held.extend(playing.blocks(1));
            assert_eq!(held.len(), 8);
        }
        assert_eq!(frames(&held), (20 * BLOCK..28 * BLOCK).collect::<Vec<_>>());
    }
}

#[test]
fn seek_moves_to_the_exact_frame_and_changes_the_generation() {
    for source in [numbers(230), numbers(230).unknown_length()] {
        let playing = play(source, 0, Looping::Off);
        playing.link.credit(1);
        assert_eq!(playing.block().0, 0);

        playing.link.seek(170, 1);
        assert_eq!(playing.seek_done(), (1, Ok(170)));
        playing.link.credit(2);
        let (first, second) = (playing.block(), playing.block());
        assert_eq!((first.0, second.0), (1, 1));
        let blocks = [first.1, second.1];
        assert_eq!(frames(&blocks), (170..230).collect::<Vec<_>>());
        assert_eq!(flags(&blocks), [(false, false), (true, false)]);
        assert_eq!((blocks[0].seq, blocks[1].seq), (1, 2));

        // 最後のブロックの後でも戻れて、最後のブロックがもう 1 度来る。
        playing.link.credit(1);
        playing.link.seek(200, 2);
        assert_eq!(playing.seek_done(), (2, Ok(200)));
        let (generation, block) = playing.block();
        assert_eq!(generation, 2);
        assert!(block.last);
        assert_eq!(frames(&[block]), (200..230).collect::<Vec<_>>());
    }
}

#[test]
fn seek_inside_a_loop_keeps_looping() {
    let looping = Looping::Range {
        start: 60,
        end: 130,
    };
    let playing = play(numbers(230), 0, looping);
    // 戻りの旗を付けたブロックの直後のシークでも、頼んだ所から続く。
    assert!(playing.blocks(3)[2].wraps);
    playing.link.seek(100, 1);
    assert_eq!(playing.seek_done(), (1, Ok(100)));
    let expected: Vec<u64> = (100..130).chain(60..110).collect();
    assert_eq!(frames(&playing.blocks(2)), expected);

    playing.link.seek(130, 2);
    assert_eq!(playing.seek_done(), (2, Err(Error::OutOfRange)));
    assert_eq!(frames(&playing.blocks(1)), (110..130).collect::<Vec<_>>());
}

#[test]
fn messages_queued_before_opening_are_handled_in_order() {
    let (go, wait) = channel::<()>();
    let (sender, events) = channel();
    let link = start(
        ID,
        request(0, Looping::Off),
        Arc::new(move |event| drop(sender.send(event))),
        move |_| {
            wait.recv_timeout(TIMEOUT).expect("go");
            Ok(Box::new(numbers(230)))
        },
    )
    .expect("thread");
    link.credit(1);
    link.seek(100, 1);
    link.seek(999, 2);
    link.credit(1);
    link.seek(150, 3);
    go.send(()).expect("the thread waits");

    let next = || events.recv_timeout(TIMEOUT).expect("an event");
    assert!(matches!(next(), ReaderEvent::Opened { start: 0, .. }));
    for expected in [(1, Ok(100)), (2, Err(Error::OutOfRange)), (3, Ok(150))] {
        match next() {
            ReaderEvent::SeekDone {
                generation, result, ..
            } => assert_eq!((generation, result), expected),
            other => panic!("{other:?}"),
        }
    }
    for expected in [150, 200] {
        match next() {
            ReaderEvent::Block {
                generation: 3,
                block,
                ..
            } => assert_eq!(block.start_frame, expected),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn failed_seek_continues_without_losing_or_repeating_samples() {
    let refusing = || numbers(230).refusing_seek_to(200);
    let cases = [
        (refusing(), 200, Error::NotSeekable),
        (refusing().unknown_length(), 200, Error::OutOfRange),
        (numbers(230).unknown_length(), 230, Error::OutOfRange),
        (numbers(230), 230, Error::OutOfRange),
        (numbers(230).unseekable(), 100, Error::NotSeekable),
    ];
    for (source, target, error) in cases {
        let playing = play(source, 0, Looping::Off);
        let mut blocks = playing.blocks(2);
        for generation in [1, 2] {
            playing.link.seek(target, generation);
            assert_eq!(playing.seek_done(), (generation, Err(error)));
        }
        playing.link.credit(3);
        for _ in 0..3 {
            let (generation, block) = playing.block();
            assert_eq!(generation, 0);
            blocks.push(block);
        }
        assert_eq!(frames(&blocks), (0..230).collect::<Vec<_>>());
        assert!(blocks[4].last);

        // 最後のブロックの後に失敗しても、ブロックは増えない。
        playing.link.credit(3);
        playing.link.seek(target, 3);
        assert_eq!(playing.seek_done(), (3, Err(error)));
        playing.assert_no_block();
        assert!(playing.stop().is_empty());
    }
}

#[test]
fn failed_seek_at_the_loop_join_continues_from_the_region_start() {
    let looping = Looping::Range { start: 0, end: 60 };
    let playing = play(numbers(230).refusing_seek_to(40), 0, looping);
    let mut blocks = playing.blocks(2);
    playing.link.seek(40, 1);
    assert_eq!(playing.seek_done(), (1, Err(Error::NotSeekable)));
    blocks.extend(playing.blocks(2));
    let expected: Vec<u64> = (0..60).chain(0..60).collect();
    assert_eq!(frames(&blocks), expected);
}

#[test]
fn dropping_the_link_ends_a_waiting_thread() {
    // ブロックを頼まれる前・次の頼みを待つ間・最後のブロックの後。
    for count in [0, 1, 5] {
        let playing = play(numbers(230), 0, Looping::Off);
        playing.blocks(count);
        assert!(playing.stop().is_empty());
    }
}

#[test]
fn dropping_the_link_ends_the_thread_after_the_current_block() {
    let (reached_sender, reached) = channel();
    let (go, wait) = channel::<()>();
    let source = numbers(230).hook(move |op| {
        if matches!(op, Op::Read(60)) {
            reached_sender.send(()).expect("the test waits");
            wait.recv_timeout(TIMEOUT).expect("go");
        }
        Ok(())
    });
    let playing = play(source, 0, Looping::Whole);
    playing.link.credit(u32::MAX);
    playing.link.credit(1);
    assert_eq!(playing.block().1.start_frame, 0);
    reached.recv_timeout(TIMEOUT).expect("reached");
    let Playing {
        link,
        events,
        alive,
        ..
    } = playing;
    link.seek(0, 1);
    drop(link);
    go.send(()).expect("the thread waits");
    assert_ended(&alive);
    let rest: Vec<_> = events.iter().collect();
    match &rest[..] {
        [ReaderEvent::Block { block, .. }] => assert_eq!(block.start_frame, 50),
        other => panic!("{other:?}"),
    }
}

#[test]
fn dropping_the_link_while_opening_ends_the_thread() {
    let (go, wait) = channel::<()>();
    let (alive_sender, alive) = channel();
    let (sender, events) = channel();
    let link = start(
        ID,
        request(0, Looping::Off),
        Arc::new(move |event| drop(sender.send(event))),
        move |_| {
            wait.recv_timeout(TIMEOUT).expect("go");
            let mut source = numbers(230);
            source._alive = Some(alive_sender);
            Ok(Box::new(source))
        },
    )
    .expect("thread");
    link.credit(8);
    drop(link);
    go.send(()).expect("the thread waits");
    assert_ended(&alive);
    let events: Vec<_> = events.iter().collect();
    assert!(
        matches!(events[..], [ReaderEvent::Opened { .. }]),
        "{events:?}"
    );
}

/// 呼んだスレッドで最後まで動かし、知らせと記録を返す。
/// 初めに 8 ブロックを頼み、`seek` が在ればその前に頼む。
fn run_request(
    request: &OpenRequest,
    seek: Option<u64>,
    open: impl FnOnce(&Path) -> Opened,
) -> (Vec<ReaderEvent>, Vec<CapturedEvent>) {
    let (sender, inbox) = channel();
    let link = ThreadLink(sender);
    if let Some(frame) = seek {
        link.seek(frame, 1);
    }
    link.credit(8);
    // 失敗しないときは、8 ブロックか最後のブロックで終わらせる。
    let link = Mutex::new(Some(link));
    let events = Mutex::new(Vec::new());
    let ((), logs) = capture(|| {
        run(ID, request, open, &inbox, &|event| {
            let mut events = events.lock().expect("events");
            let ends = matches!(&event, ReaderEvent::Block { block, .. } if block.last);
            events.push(event);
            if ends || events.len() == 9 {
                link.lock().expect("link").take();
            }
        });
    });
    (events.into_inner().expect("events"), logs)
}

/// `run_request` の知らせと、記録の行（水準と文）を返す。
fn run_here(
    looping: Looping,
    seek: Option<u64>,
    open: impl FnOnce() -> Opened,
) -> (Vec<ReaderEvent>, Vec<(Level, String)>) {
    let (events, logs) = run_request(&request(0, looping), seek, |_| open());
    let logs = logs
        .iter()
        .map(|log| {
            assert!(log.message().starts_with("[reader] "));
            assert_eq!(log.field("sound"), Some("7"));
            assert_eq!(log.field("path"), Some("a.wav"));
            assert!(log.field("error").is_some_and(|error| !error.is_empty()));
            (log.level, log.message().to_owned())
        })
        .collect();
    (events, logs)
}

#[test]
fn every_failure_is_one_event_and_one_log_line() {
    use FailureKind::{Open, OutOfRange, Read, Unsupported};
    fn source(numbers: Numbers) -> Box<dyn FnOnce() -> Opened> {
        Box::new(|| Ok(Box::new(numbers)))
    }
    let refuse = |kind| -> Box<dyn FnOnce() -> Opened> {
        Box::new(move || {
            Err(OpenError {
                kind,
                message: "refused".into(),
            })
        })
    };
    let broken_at_60 = numbers(230).hook(|op| match op {
        Op::Read(60) => Err(ReadError("broken".into())),
        _ => Ok(()),
    });
    let panicking_read = numbers(230).hook(|op| match op {
        Op::Read(60) => panic!("read"),
        _ => Ok(()),
    });
    let panicking_seek = numbers(60).hook(|op| match op {
        Op::Seek(_) => panic!("seek"),
        _ => Ok(()),
    });
    let mut shorter_than_told = numbers(230);
    shorter_than_told.total = 60;
    let range = Looping::Range {
        start: 10,
        end: 200,
    };
    let (off, whole) = (Looping::Off, Looping::Whole);
    let panicking_open: Box<dyn FnOnce() -> Opened> = Box::new(|| panic!("open"));

    // 最後の数は、失敗の前に届く（途中までのブロックを含まない）ブロックの数。
    let cases = [
        ("open", off, refuse(Open), Open, Level::WARN, None),
        (
            "unsupported",
            off,
            refuse(Unsupported),
            Unsupported,
            Level::WARN,
            None,
        ),
        (
            "region",
            range,
            source(numbers(199)),
            OutOfRange,
            Level::WARN,
            None,
        ),
        (
            "read",
            off,
            source(broken_at_60),
            Read,
            Level::WARN,
            Some(1),
        ),
        (
            "early end of the region",
            range,
            source(numbers(120).unknown_length()),
            Read,
            Level::WARN,
            Some(2),
        ),
        (
            "early end of the file",
            off,
            source(shorter_than_told),
            Read,
            Level::WARN,
            Some(1),
        ),
        (
            "refused loop",
            whole,
            source(numbers(60).refusing_seek_to(0)),
            Read,
            Level::WARN,
            Some(2),
        ),
        (
            "unseekable loop",
            whole,
            source(numbers(60).unseekable()),
            Read,
            Level::WARN,
            Some(2),
        ),
        (
            "empty loop",
            whole,
            source(numbers(0).unknown_length()),
            Read,
            Level::WARN,
            Some(0),
        ),
        (
            "panic in open",
            off,
            panicking_open,
            Read,
            Level::ERROR,
            None,
        ),
        (
            "panic in read",
            off,
            source(panicking_read),
            Read,
            Level::ERROR,
            Some(1),
        ),
        (
            "panic in seek",
            whole,
            source(panicking_seek),
            Read,
            Level::ERROR,
            Some(2),
        ),
    ];
    for (name, looping, open, expected, level, blocks) in cases {
        let (mut events, logs) = run_here(looping, None, open);
        match events.pop() {
            Some(ReaderEvent::Failed {
                id: ID,
                kind,
                message,
            }) => {
                assert_eq!(kind, expected, "{name}");
                assert!(!message.is_empty(), "{name}");
            }
            other => panic!("{name}: {other:?}"),
        }
        if let Some(blocks) = blocks {
            assert!(
                matches!(events.remove(0), ReaderEvent::Opened { .. }),
                "{name}"
            );
            assert_eq!(events.len(), blocks, "{name}");
        }
        let only_blocks = |e: &ReaderEvent| matches!(e, ReaderEvent::Block { .. });
        assert!(events.iter().all(only_blocks), "{name}: {events:?}");
        assert_eq!(logs.len(), 1, "{name}: {logs:?}");
        assert_eq!(logs[0].0, level, "{name}");
    }
}

#[test]
fn start_beyond_an_unknown_length_is_out_of_range() {
    let playing = launch(numbers(230).unknown_length(), 230, Looping::Off);
    match playing.next() {
        ReaderEvent::Failed { id: ID, kind, .. } => assert_eq!(kind, FailureKind::OutOfRange),
        other => panic!("{other:?}"),
    }
    assert_ended(&playing.alive);
}

#[test]
fn failed_seek_is_logged_once_and_playback_goes_on() {
    let refused = || -> Opened { Ok(Box::new(numbers(1000).refusing_seek_to(200))) };
    let (events, logs) = run_here(Looping::Off, Some(200), refused);
    assert!(matches!(
        events[1],
        ReaderEvent::SeekDone { result: Err(_), .. }
    ));
    assert_eq!(events.len(), 9);
    assert_eq!(logs.len(), 1, "{logs:?}");
    assert_eq!(logs[0].0, Level::WARN);
}

#[test]
fn failing_to_return_after_a_failed_seek_answers_and_then_fails() {
    let broken = || -> Opened {
        Ok(Box::new(numbers(1000).hook(|op| match op {
            Op::Seek(_) => Err(ReadError("broken".into())),
            Op::Read(_) => Ok(()),
        })))
    };
    let (events, logs) = run_here(Looping::Off, Some(200), broken);
    assert!(
        matches!(
            events[..],
            [
                ReaderEvent::Opened { .. },
                ReaderEvent::SeekDone { result: Err(_), .. },
                ReaderEvent::Failed {
                    kind: FailureKind::Read,
                    ..
                }
            ]
        ),
        "{events:?}"
    );
    // シークの失敗と、続きを読めない失敗の 2 つ。
    assert_eq!(logs.len(), 2, "{logs:?}");
}

#[test]
fn a_failed_thread_ends_and_ignores_later_messages() {
    let source = numbers(230).hook(|_| panic!("broken"));
    let playing = play(source, 0, Looping::Off);
    playing.link.credit(8);
    assert!(matches!(playing.next(), ReaderEvent::Failed { .. }));
    assert_ended(&playing.alive);
    playing.link.credit(1);
    playing.link.seek(0, 1);
    assert_eq!(playing.events.iter().count(), 0);
}

#[test]
fn missing_file_fails_to_open() {
    let (sender, events) = channel();
    let mut request = request(0, Looping::Off);
    request.path = concat!(env!("CARGO_MANIFEST_DIR"), "/no-such-file.wav").into();
    let events_sender: ReaderEventSender = Arc::new(move |event| drop(sender.send(event)));
    let _link = ThreadSpawner
        .spawn(ID, request, events_sender)
        .expect("thread");
    match events.recv_timeout(TIMEOUT).expect("an event") {
        ReaderEvent::Failed { id: ID, kind, .. } => assert_eq!(kind, FailureKind::Open),
        other => panic!("{other:?}"),
    }
}
