use std::cell::RefCell;
use std::fs::File;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::*;
use crate::reactor_thread::tray_picture::tests::{ani_file, ico_of, write};

const WAIT: Duration = Duration::from_secs(5);
const SIDE: u32 = 16;
const CLEAR: [u8; 4] = [0, 0, 0, 0];
const RED: [u8; 4] = [0, 0, 255, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];
const HALF_GREEN: [u8; 4] = [0, 128, 0, 128];

fn refuses(_: &Path) -> Result<IconPixels, String> {
    Err("reader refused".to_owned())
}

/// 1 画素 `bits` ビットの色の面（下の行から並び、行は 4 バイトの境に揃う）。
///
/// `at` は、8 ビットまでは色表の番号、24・32 ビットは BGRA の値を返す。
fn plane(bits: u16, at: impl Fn(u32, u32) -> u32) -> Vec<u8> {
    let mut out = Vec::new();
    for y in (0..SIDE).rev() {
        if bits <= 8 {
            let per_byte = u32::from(8 / bits);
            for first in (0..SIDE).step_by(per_byte as usize) {
                let byte = (first..first + per_byte).fold(0, |b, x| b << bits | at(x, y));
                out.push(byte as u8);
            }
        } else {
            for x in 0..SIDE {
                out.extend_from_slice(&at(x, y).to_le_bytes()[..usize::from(bits / 8)]);
            }
        }
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// 左半分を抜きの面で透明にし、右上に `upper`・右下に `lower` を置いたアイコンのファイル。
fn half_clear_ico(bits: u16, palette: &[[u8; 4]], upper: u32, lower: u32) -> Vec<u8> {
    let colour = plane(bits, |x, y| match (x < SIDE / 2, y < SIDE / 2) {
        (true, _) => 0,
        (false, true) => upper,
        (false, false) => lower,
    });
    let mask = plane(1, |x, _| u32::from(x < SIDE / 2));
    ico_of(&[(SIDE, body(bits, palette, &colour, &mask))])
}

fn body(bits: u16, palette: &[[u8; 4]], colour: &[u8], mask: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [40, SIDE, SIDE * 2] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    out.extend_from_slice(&palette.concat());
    out.extend_from_slice(colour);
    out.extend_from_slice(mask);
    out
}

fn expect_quarters(got: &[u8], upper_right: [u8; 4], lower_right: [u8; 4], what: &str) {
    assert_eq!(got.len(), (SIDE * SIDE * 4) as usize, "{what}");
    for (i, px) in got.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i as u32 % SIDE, i as u32 / SIDE);
        let want = match (x < SIDE / 2, y < SIDE / 2) {
            (true, _) => CLEAR,
            (false, true) => upper_right,
            (false, false) => lower_right,
        };
        assert_eq!(*px, want, "{what} ({x},{y})");
    }
}

fn read_ico(label: &str, bytes: &[u8], side: u32) -> Vec<u8> {
    let _com = Com::start().unwrap();
    let dir = TempPath::under_target(label);
    let path = write(&dir, "ghost.ico", bytes);
    read_pixels(&path, refuses, side).unwrap()
}

#[test]
fn an_old_icon_is_clear_where_its_mask_says_so() {
    let (red, blue) = (0x00ff_0000, 0x0000_00ff);
    for bits in [24, 32] {
        let got = read_ico(
            "menu-picture-old-ico",
            &half_clear_ico(bits, &[], red, blue),
            SIDE,
        );
        expect_quarters(&got, RED, BLUE, &format!("{bits} bits"));
    }
    for bits in [4, 8] {
        let mut palette = vec![[0; 4]; 1 << bits];
        palette[1] = [0, 0, 255, 0];
        palette[2] = [255, 0, 0, 0];
        let got = read_ico(
            "menu-picture-old-ico",
            &half_clear_ico(bits, &palette, 1, 2),
            SIDE,
        );
        expect_quarters(&got, RED, BLUE, &format!("{bits} bits"));
    }
}

#[test]
fn an_old_icon_stays_clear_when_windows_resizes_it() {
    let side = 24;
    let file = half_clear_ico(24, &[], 0x00ff_0000, 0x0000_00ff);
    let got = read_ico("menu-picture-resized-ico", &file, side);
    let at = |x, y| got.as_chunks::<4>().0[(y * side + x) as usize];
    assert_eq!([at(5, 5), at(5, 18)], [CLEAR; 2]);
    assert_eq!([at(18, 5), at(18, 18)], [RED, BLUE]);
}

#[test]
fn a_two_colour_icon_is_clear_where_its_mask_says_so() {
    let black = [0, 0, 0, 255];
    for last in [RED, [255; 4]] {
        let palette = [[0; 4], [last[0], last[1], last[2], 0]];
        let got = read_ico(
            "menu-picture-1bit-ico",
            &half_clear_ico(1, &palette, 1, 0),
            SIDE,
        );
        expect_quarters(&got, last, black, &format!("{palette:?}"));
    }
}

#[test]
fn an_icon_with_alpha_is_premultiplied_exactly_once() {
    let half_green = 0x8000_ff00;
    let red = 0xffff_0000;
    let got = read_ico(
        "menu-picture-alpha-ico",
        &half_clear_ico(32, &[], half_green, red),
        SIDE,
    );
    expect_quarters(&got, HALF_GREEN, RED, "alpha");
}

#[test]
fn an_animated_icon_gives_its_first_frame() {
    let frame = |bgra| ico_of(&[(SIDE, body(32, &[], &plane(32, |_, _| bgra), &[0; 64]))]);
    let got = read_ico(
        "menu-picture-ani",
        &ani_file(&[&frame(0xffff_0000), &frame(0xff00_00ff)]),
        SIDE,
    );
    assert_eq!(got, RED.repeat((SIDE * SIDE) as usize));
}

#[test]
fn a_picture_file_keeps_its_half_transparent_pixels_premultiplied() {
    // The picture reader hands over premultiplied pixels.
    fn decode(_: &Path) -> Result<IconPixels, String> {
        Ok(IconPixels {
            width: 2,
            height: 2,
            bgra: [HALF_GREEN, RED, CLEAR, BLUE].concat(),
        })
    }
    let dir = TempPath::under_target("menu-picture-png");
    let path = write(&dir, "ghost.png", b"\x89PNG");
    assert_eq!(
        read_pixels(&path, decode, 2).unwrap(),
        [HALF_GREEN, RED, CLEAR, BLUE].concat()
    );
}

#[test]
fn a_tall_picture_keeps_its_ratio_between_clear_columns() {
    fn decode(_: &Path) -> Result<IconPixels, String> {
        Ok(IconPixels {
            width: 1,
            height: 2,
            bgra: [RED, HALF_GREEN].concat(),
        })
    }
    let dir = TempPath::under_target("menu-picture-tall");
    let path = write(&dir, "ghost.png", b"\x89PNG");
    let row = |colour| [CLEAR, colour, colour, CLEAR].concat();
    assert_eq!(
        read_pixels(&path, decode, 4).unwrap(),
        [row(RED), row(RED), row(HALF_GREEN), row(HALF_GREEN)].concat()
    );
}

#[test]
fn a_file_neither_reader_takes_returns_a_reason() {
    let dir = TempPath::under_target("menu-picture-broken");
    let path = write(&dir, "ghost.ico", b"not a picture");
    let err = read_pixels(&path, refuses, SIDE).unwrap_err();
    assert!(err.contains("reader refused"), "{err}");
}

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static ON_RESOLVE: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

/// 呼ばれたことを控える読み手。`ON_RESOLVE` は、最初の 1 枚に取り掛かったところで 1 回だけ走る。
const COUNTING: PictureSource = PictureSource {
    resolve: |dir, file| {
        CALLS.with_borrow_mut(|calls| calls.push(format!("resolve {file}")));
        if let Some(hook) = ON_RESOLVE.take() {
            hook();
        }
        Ok(dir.join(file))
    },
    decode: |path| {
        let file = path.file_name().unwrap().display();
        CALLS.with_borrow_mut(|calls| calls.push(format!("decode {file}")));
        Ok(IconPixels {
            width: 1,
            height: 1,
            bgra: RED.to_vec(),
        })
    },
};

/// 線に在る頼みを、このスレッドの上で片付ける。返事は、起こされるたびに 1 件ずつ取る。
fn serve_here(source: PictureSource, stop: &AtomicBool, requests: Receiver<Request>) -> Vec<Reply> {
    let (outbox, replies) = mpsc::channel();
    let got = Arc::new(Mutex::new(Vec::new()));
    let waker: OnceLock<Waker> = OnceLock::new();
    let (woken, replies) = (Arc::clone(&got), Mutex::new(replies));
    let _ = waker.set(Box::new(move || {
        let reply = replies.lock().unwrap().try_recv();
        woken.lock().unwrap().push(reply.expect("a reply waits"));
    }));
    serve(source, &waker, stop, outbox, requests);
    drop(waker);
    Arc::into_inner(got).unwrap().into_inner().unwrap()
}

fn serve_all(source: PictureSource, asked: Vec<Request>) -> Vec<Reply> {
    let (tx, rx) = mpsc::channel();
    for request in asked {
        tx.send(request).unwrap();
    }
    drop(tx);
    serve_here(source, &AtomicBool::new(false), rx)
}

fn ask(menu: u64, dir: &Path, file: &str, known: Option<Seen>) -> Request {
    Request {
        menu,
        key: Key {
            picture: MenuPicture {
                dir: dir.to_path_buf(),
                file: file.to_owned(),
            },
            side: 1,
        },
        known,
    }
}

fn write_at(dir: &TempPath, file: &str, bytes: &[u8], seconds: u64) {
    File::options()
        .write(true)
        .open(write(dir, file, bytes))
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
        .unwrap();
}

fn answered(replies: &[Reply]) -> Vec<(u64, &str)> {
    replies
        .iter()
        .map(|r| (r.menu, r.key.picture.file.as_str()))
        .collect()
}

fn failures(events: &[CapturedEvent]) -> Vec<(&str, &str)> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("menu_picture_reader_failed"))
        .inspect(|e| assert_eq!(e.level, tracing::Level::ERROR))
        .map(|e| {
            (
                e.field_str("stage").unwrap(),
                e.field_str("error").expect("the failure says why"),
            )
        })
        .collect()
}

#[test]
fn an_unchanged_picture_is_neither_read_nor_answered_again() {
    let dir = TempPath::under_target("menu-picture-same");
    write_at(&dir, "a.png", b"\x89PNG", 1000);
    let first = serve_all(COUNTING, vec![ask(1, dir.path(), "a.png", None)]);
    assert_eq!(answered(&first), [(1, "a.png")]);
    assert_eq!(first[0].pixels, Ok(RED.to_vec()));
    assert_eq!(CALLS.take(), ["resolve a.png", "decode a.png"]);

    let known = Some(first[0].seen.clone());
    let second = serve_all(COUNTING, vec![ask(2, dir.path(), "a.png", known)]);
    assert!(second.is_empty(), "{second:?}");
    assert_eq!(CALLS.take(), ["resolve a.png"]);
}

#[test]
fn a_changed_time_or_size_reads_the_picture_again() {
    let dir = TempPath::under_target("menu-picture-changed");
    let mut known = None;
    for (bytes, seconds) in [
        (&b"\x89PNG"[..], 1000),
        (b"\x89PNG", 1001),
        (b"\x89PNG+", 1001),
    ] {
        write_at(&dir, "a.png", bytes, seconds);
        let replies = serve_all(COUNTING, vec![ask(1, dir.path(), "a.png", known)]);
        assert_eq!(CALLS.take(), ["resolve a.png", "decode a.png"]);
        let want = Seen::File {
            path: dir.path().join("a.png"),
            modified: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
            len: bytes.len() as u64,
        };
        assert_eq!(replies[0].seen, want);
        known = Some(want);
    }
}

#[test]
fn a_file_that_cannot_be_decoded_is_answered_once_with_its_stamp() {
    const REFUSING: PictureSource = PictureSource {
        resolve: COUNTING.resolve,
        decode: refuses,
    };
    let dir = TempPath::under_target("menu-picture-refused");
    write_at(&dir, "a.png", b"broken", 1000);
    let first = serve_all(REFUSING, vec![ask(1, dir.path(), "a.png", None)]);
    assert!(matches!(first[0].seen, Seen::File { len: 6, .. }));
    assert!(first[0].pixels.as_ref().unwrap_err().contains("refused"));

    let known = Some(first[0].seen.clone());
    assert!(serve_all(REFUSING, vec![ask(2, dir.path(), "a.png", known)]).is_empty());
}

#[test]
fn a_picture_with_no_file_is_answered_once_until_the_file_appears() {
    const NOWHERE: PictureSource = PictureSource {
        resolve: |dir, _| {
            Err(UnusablePicture {
                file: dir.join("last-tried"),
                reason: "outside".to_owned(),
            })
        },
        decode: COUNTING.decode,
    };
    let dir = TempPath::under_target("menu-picture-missing");
    let unresolved = serve_all(NOWHERE, vec![ask(1, dir.path(), "a.png", None)]);
    let want = Seen::Unusable {
        file: dir.path().join("last-tried"),
        reason: "outside".to_owned(),
    };
    assert_eq!(unresolved[0].seen, want);
    assert_eq!(unresolved[0].pixels, Err("outside".to_owned()));
    assert!(serve_all(NOWHERE, vec![ask(2, dir.path(), "a.png", Some(want))]).is_empty());

    let missing = serve_all(COUNTING, vec![ask(3, dir.path(), "a.png", None)]);
    let Seen::Unusable { file, reason } = &missing[0].seen else {
        panic!("{missing:?}");
    };
    assert_eq!(*file, dir.path().join("a.png"));
    assert_eq!(missing[0].pixels.as_ref(), Err(reason));
    let known = || Some(missing[0].seen.clone());
    assert!(serve_all(COUNTING, vec![ask(4, dir.path(), "a.png", known())]).is_empty());
    assert!(CALLS.take().iter().all(|call| call == "resolve a.png"));

    write_at(&dir, "a.png", b"\x89PNG", 1000);
    let back = serve_all(COUNTING, vec![ask(5, dir.path(), "a.png", known())]);
    assert_eq!(back[0].pixels, Ok(RED.to_vec()));
}

#[test]
fn a_newer_menu_skips_what_is_left_of_the_older_ones() {
    let dir = TempPath::under_target("menu-picture-newer");
    for file in ["a.png", "b.png", "c.png", "d.png"] {
        write_at(&dir, file, b"\x89PNG", 1000);
    }
    let (tx, rx) = mpsc::channel();
    for file in ["a.png", "b.png", "c.png"] {
        tx.send(ask(1, dir.path(), file, None)).unwrap();
    }
    let newer: Vec<_> = [(2, "b.png"), (3, "d.png"), (3, "a.png")]
        .map(|(menu, file)| ask(menu, dir.path(), file, None))
        .into();
    ON_RESOLVE.set(Some(Box::new(move || {
        for request in newer {
            tx.send(request).unwrap();
        }
    })));
    let replies = serve_here(COUNTING, &AtomicBool::new(false), rx);
    assert_eq!(
        answered(&replies),
        [(1, "a.png"), (3, "d.png"), (3, "a.png")]
    );
    assert_eq!(
        CALLS.take(),
        [
            "resolve a.png",
            "decode a.png",
            "resolve d.png",
            "decode d.png",
            "resolve a.png",
            "decode a.png",
        ]
    );
}

#[test]
fn a_stopped_reader_leaves_the_rest_unread() {
    let dir = TempPath::under_target("menu-picture-stop");
    for file in ["a.png", "b.png", "c.png"] {
        write_at(&dir, file, b"\x89PNG", 1000);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let hook_stop = Arc::clone(&stop);
    ON_RESOLVE.set(Some(Box::new(move || {
        hook_stop.store(true, Ordering::SeqCst);
    })));
    for expected in [&["resolve a.png", "decode a.png"][..], &[]] {
        let (tx, rx) = mpsc::channel();
        for file in ["a.png", "b.png", "c.png"] {
            tx.send(ask(1, dir.path(), file, None)).unwrap();
        }
        drop(tx);
        serve_here(COUNTING, &stop, rx);
        assert_eq!(CALLS.take(), expected);
    }
}

#[test]
fn the_reader_thread_answers_wakes_and_ends_when_dropped() {
    const NAMING: PictureSource = PictureSource {
        resolve: |dir, file| match file {
            "who" => Err(UnusablePicture {
                file: dir.to_path_buf(),
                reason: thread::current().name().unwrap_or_default().to_owned(),
            }),
            _ => Ok(dir.join(file)),
        },
        decode: refuses,
    };
    let dir = TempPath::under_target("menu-picture-thread");
    write(
        &dir,
        "ghost.ico",
        &half_clear_ico(24, &[], 0x00ff_0000, 0x0000_00ff),
    );
    let waker: Arc<OnceLock<Waker>> = Arc::default();
    let wakes = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&wakes);
    let _ = waker.set(Box::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    let reader = Reader::start(NAMING, waker).unwrap();
    assert!(reader.request(ask(1, dir.path(), "who", None)));
    let mut icon = ask(1, dir.path(), "ghost.ico", None);
    icon.key.side = SIDE;
    assert!(reader.request(icon));
    let who = reader.replies.recv_timeout(WAIT).unwrap();
    assert_eq!(who.pixels, Err("areka-menu-picture".to_owned()));
    // Turning the icon into pixels needs COM on the reader's thread.
    let icon = reader.replies.recv_timeout(WAIT).unwrap();
    expect_quarters(&icon.pixels.unwrap(), RED, BLUE, "on the thread");

    let stop = Arc::clone(&reader.stop);
    let ((), events) = capture(|| drop(reader));
    assert!(stop.load(Ordering::SeqCst));
    assert_eq!(Arc::strong_count(&stop), 1, "the thread is gone");
    assert_eq!(wakes.load(Ordering::SeqCst), 2);
    assert!(failures(&events).is_empty());
}

#[test]
fn a_reader_that_dies_is_noticed_and_recorded_when_dropped() {
    const DYING: PictureSource = PictureSource {
        resolve: |_, _| panic!("resolver broke"),
        decode: refuses,
    };
    let ((), events) = capture(|| {
        let reader = Reader::start(DYING, Arc::default()).unwrap();
        assert!(reader.request(ask(1, Path::new("x"), "a.png", None)));
        let ended = reader.replies.recv_timeout(WAIT).unwrap_err();
        assert_eq!(ended, mpsc::RecvTimeoutError::Disconnected);
        // `serve` drops its request line before its reply line, so this one cannot slip in.
        assert!(!reader.request(ask(2, Path::new("x"), "a.png", None)));
    });
    assert_eq!(failures(&events), [("run", "resolver broke")]);
}

#[test]
fn a_thread_that_cannot_start_is_recorded_without_a_panic() {
    // No address space holds a stack this large.
    let builder = thread::Builder::new().stack_size(1 << 60);
    let (reader, events) = capture(|| Reader::start_on(builder, COUNTING, Arc::default()));
    assert!(reader.is_none());
    let [("spawn", reason)] = failures(&events)[..] else {
        panic!("{events:?}");
    };
    assert!(!reason.is_empty());
}

#[test]
fn com_that_cannot_start_ends_the_reader_and_leaves_the_apartment_alone() {
    const COINIT_APARTMENTTHREADED: u32 = 2;
    // SAFETY: the reserved pointer is null; `_com` balances the call on this same thread.
    unsafe { CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED) }
        .ok()
        .unwrap();
    let _com = Com;
    // An unbalanced CoUninitialize in the first round would let the second one start COM.
    for _ in 0..2 {
        let asked = vec![ask(1, Path::new("x"), "a.png", None)];
        let (replies, events) = capture(|| serve_all(COUNTING, asked));
        assert!(replies.is_empty());
        assert_eq!(CALLS.take(), [""; 0]);
        let [("com", reason)] = failures(&events)[..] else {
            panic!("{events:?}");
        };
        assert!(reason.contains("0x80010106"), "{reason}");
    }
}

/// 行の絵の部品の代わり。入っている絵の画素を持つ。
type Slot = Rc<RefCell<Option<Vec<u8>>>>;

/// `make` がこの画素を絵の部品にできない。
const UNMAKEABLE: [u8; 4] = [1, 1, 1, 1];
/// `put` がこの絵を行に付けられない。
const UNPUTTABLE: [u8; 4] = [2, 2, 2, 2];

fn fake_pictures(source: PictureSource, waker: Waker) -> MenuPictures<Slot, Vec<u8>> {
    let cell: Arc<OnceLock<Waker>> = Arc::default();
    let _ = cell.set(waker);
    MenuPictures::with_parts(
        source,
        cell,
        |pixels, side| {
            assert_eq!(pixels.len() as u32, side * side * 4);
            if pixels == UNMAKEABLE {
                return Err("no bitmap".to_owned());
            }
            Ok(pixels.to_vec())
        },
        |slot, bitmap| {
            if bitmap.is_some_and(|b| *b == UNPUTTABLE) {
                return Err("no source".to_owned());
            }
            *slot.borrow_mut() = bitmap.cloned();
            Ok(())
        },
    )
}

/// 読み手の代わりに、頼みを受け取って返事を書く側。
struct Desk {
    pictures: MenuPictures<Slot, Vec<u8>>,
    asked: Receiver<Request>,
    replies: Sender<Reply>,
}

impl Desk {
    fn new() -> Self {
        let mut pictures = fake_pictures(COUNTING, Box::new(|| {}));
        let (requests, asked) = mpsc::channel();
        let (replies, inbox) = mpsc::channel();
        pictures.reader = Some(Reader {
            requests: Some(requests),
            replies: inbox,
            stop: Arc::default(),
            thread: None,
        });
        Self {
            pictures,
            asked,
            replies,
        }
    }

    /// メニューを開き、行の絵の部品と、読み手への頼みを返す。
    fn open(&mut self, files: &[&str]) -> (Vec<Slot>, Vec<Request>) {
        self.open_at(files, 1)
    }

    fn open_at(&mut self, files: &[&str], side: u32) -> (Vec<Slot>, Vec<Request>) {
        let (slots, rows) = rows_of(files);
        self.pictures.begin(rows, side);
        (slots, self.asked.try_iter().collect())
    }

    fn reply(&mut self, to: &Request, seen: Seen, pixels: Result<[u8; 4], &str>) {
        self.replies
            .send(Reply {
                menu: to.menu,
                key: to.key.clone(),
                seen,
                pixels: pixels.map(Vec::from).map_err(str::to_owned),
            })
            .unwrap();
        self.pictures.deliver();
    }
}

/// 同じ指定の行も別々の部品を持つ。項目名は並びの番号と指定。
fn rows_of(files: &[&str]) -> (Vec<Slot>, Vec<WaitingRow<Slot>>) {
    let slots: Vec<Slot> = files.iter().map(|_| Slot::default()).collect();
    let rows = files
        .iter()
        .zip(&slots)
        .enumerate()
        .map(|(i, (file, slot))| WaitingRow {
            picture: ask(0, Path::new("ghost"), file, None).key.picture,
            label: format!("{i} {file}"),
            element: Rc::clone(slot),
        })
        .collect();
    (slots, rows)
}

fn file_seen(seconds: u64) -> Seen {
    Seen::File {
        path: "ghost/seen.png".into(),
        modified: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
        len: 4,
    }
}

fn shown(slots: &[Slot]) -> Vec<Option<Vec<u8>>> {
    slots.iter().map(|slot| slot.borrow().clone()).collect()
}

fn asked_files(requests: &[Request]) -> Vec<(&str, Option<&Seen>)> {
    requests
        .iter()
        .map(|r| (r.key.picture.file.as_str(), r.known.as_ref()))
        .collect()
}

/// 警告の `event`・`label`・理由。
fn warnings(events: &[CapturedEvent]) -> Vec<(&str, &str, &str)> {
    events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .map(|e| {
            (
                e.field_str("event").unwrap(),
                e.field_str("label").unwrap(),
                e.field("detail")
                    .or_else(|| e.field("reason"))
                    .expect("the warning says why"),
            )
        })
        .collect()
}

fn begun(events: &[CapturedEvent]) -> Vec<[&str; 3]> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("menu_pictures_begun"))
        .inspect(|e| assert_eq!(e.level, tracing::Level::DEBUG))
        .map(|e| ["rows", "cached", "requested"].map(|name| e.field(name).unwrap()))
        .collect()
}

#[test]
fn a_read_picture_is_reused_and_still_asked_about() {
    let mut desk = Desk::new();
    let (slots, asked) = desk.open(&["a.png", "b.png"]);
    assert_eq!(asked_files(&asked), [("a.png", None), ("b.png", None)]);
    assert_eq!(shown(&slots), [None, None]);
    desk.reply(&asked[0], file_seen(1), Ok(RED));
    assert_eq!(shown(&slots), [Some(RED.to_vec()), None]);

    let ((again, asked), events) = capture(|| desk.open(&["a.png", "b.png"]));
    assert_eq!(shown(&again), [Some(RED.to_vec()), None]);
    assert_eq!(
        asked_files(&asked),
        [("a.png", Some(&file_seen(1))), ("b.png", None)]
    );
    assert_eq!(begun(&events), [["2", "1", "2"]]);
    assert!(
        slots.iter().all(|slot| Rc::strong_count(slot) == 1),
        "the rows of the menu before are let go"
    );
}

#[test]
fn a_changed_picture_stays_until_the_new_one_arrives() {
    let mut desk = Desk::new();
    let (_, asked) = desk.open(&["a.png"]);
    desk.reply(&asked[0], file_seen(1), Ok(RED));
    let (slots, asked) = desk.open(&["a.png"]);
    assert_eq!(shown(&slots), [Some(RED.to_vec())]);
    desk.reply(&asked[0], file_seen(2), Ok(BLUE));
    assert_eq!(shown(&slots), [Some(BLUE.to_vec())]);
    let (slots, asked) = desk.open(&["a.png"]);
    assert_eq!(shown(&slots), [Some(BLUE.to_vec())]);
    assert_eq!(asked_files(&asked), [("a.png", Some(&file_seen(2)))]);
}

#[test]
fn another_side_is_another_picture() {
    let mut desk = Desk::new();
    let (_, asked) = desk.open(&["a.png"]);
    desk.reply(&asked[0], file_seen(1), Ok(RED));
    let (slots, asked) = desk.open_at(&["a.png"], 2);
    assert_eq!(shown(&slots), [None]);
    assert_eq!(asked_files(&asked), [("a.png", None)]);
    assert_eq!(asked[0].key.side, 2);
}

#[test]
fn a_menu_without_picture_rows_lets_go_of_rows_and_pictures() {
    let mut desk = Desk::new();
    let (slots, first) = desk.open(&["a.png"]);
    desk.reply(&first[0], file_seen(1), Ok(RED));

    let ((_, asked), events) = capture(|| desk.open(&[]));
    assert!(asked.is_empty());
    assert_eq!(begun(&events), [["0", "0", "0"]]);
    assert_eq!(Rc::strong_count(&slots[0]), 1);
    assert!(desk.pictures.known.is_empty());
    desk.reply(&first[0], file_seen(1), Ok(RED));
    assert!(desk.pictures.known.is_empty(), "the menu number moved on");

    let (slots, asked) = desk.open(&["a.png"]);
    assert_eq!(asked_files(&asked), [("a.png", None)]);
    desk.reply(&asked[0], file_seen(1), Ok(RED));
    assert_eq!(shown(&slots), [Some(RED.to_vec())]);
}

#[test]
fn only_the_pictures_of_the_menu_are_kept() {
    let mut desk = Desk::new();
    let (_, asked) = desk.open(&["a.png", "b.png"]);
    desk.reply(&asked[0], file_seen(1), Ok(RED));
    desk.reply(&asked[1], file_seen(1), Ok(BLUE));
    desk.open(&["b.png"]);
    let (slots, asked) = desk.open(&["a.png", "b.png"]);
    assert_eq!(shown(&slots), [None, Some(BLUE.to_vec())]);
    assert_eq!(
        asked_files(&asked),
        [("a.png", None), ("b.png", Some(&file_seen(1)))]
    );
}

#[test]
fn a_reply_to_the_menu_before_is_thrown_away() {
    let mut desk = Desk::new();
    let (_, old) = desk.open(&["a.png"]);
    let (slots, new) = desk.open(&["a.png"]);
    let ((), events) = capture(|| {
        desk.reply(&old[0], file_seen(1), Ok(RED));
        desk.reply(&old[0], file_seen(1), Err("broken"));
    });
    assert_eq!(shown(&slots), [None]);
    assert!(desk.pictures.known.is_empty());
    assert!(warnings(&events).is_empty());
    desk.reply(&new[0], file_seen(2), Ok(BLUE));
    assert_eq!(shown(&slots), [Some(BLUE.to_vec())]);
}

#[test]
fn two_rows_with_one_picture_ask_once_and_both_get_it() {
    let mut desk = Desk::new();
    let files = ["a.png", "b.png", "a.png"];
    let (slots, asked) = desk.open(&files);
    assert_eq!(asked_files(&asked), [("a.png", None), ("b.png", None)]);
    desk.reply(&asked[0], file_seen(1), Ok(RED));
    let red_ends = [Some(RED.to_vec()), None, Some(RED.to_vec())];
    assert_eq!(shown(&slots), red_ends);

    let ((slots, asked), events) = capture(|| desk.open(&files));
    assert_eq!(shown(&slots), red_ends);
    assert_eq!(begun(&events), [["3", "2", "2"]]);
    let ((), events) = capture(|| desk.reply(&asked[0], file_seen(2), Err("broken")));
    assert_eq!(shown(&slots), [None, None, None]);
    assert_eq!(
        warnings(&events),
        [("menu_picture_unusable", "0 a.png", "broken")]
    );
}

#[test]
fn an_unusable_picture_is_recorded_once_and_comes_back_when_it_changes() {
    let mut desk = Desk::new();
    let (_, asked) = desk.open(&["a.png"]);
    let ((), events) = capture(|| desk.reply(&asked[0], file_seen(1), Err("broken")));
    assert_eq!(
        warnings(&events),
        [("menu_picture_unusable", "0 a.png", "broken")]
    );
    let file = |events: &[CapturedEvent]| {
        let unusable = events.iter().find(|e| e.level == tracing::Level::WARN);
        unusable.and_then(|e| e.field("file").map(str::to_owned))
    };
    assert_eq!(file(&events).as_deref(), Some("ghost/seen.png"));

    // The reader stays silent while it sees the same file.
    let ((_, asked), events) = capture(|| {
        let opened = desk.open(&["a.png"]);
        desk.pictures.deliver();
        opened
    });
    assert_eq!(asked_files(&asked), [("a.png", Some(&file_seen(1)))]);
    assert_eq!(begun(&events), [["1", "0", "1"]]);
    assert!(warnings(&events).is_empty());

    let gone = Seen::Unusable {
        file: "ghost/gone.png".into(),
        reason: "missing".to_owned(),
    };
    let ((), events) = capture(|| desk.reply(&asked[0], gone.clone(), Err("missing")));
    assert_eq!(
        warnings(&events),
        [("menu_picture_unusable", "0 a.png", "missing")]
    );
    assert_eq!(file(&events).as_deref(), Some("ghost/gone.png"));

    let (slots, asked) = desk.open(&["a.png"]);
    assert_eq!(asked_files(&asked), [("a.png", Some(&gone))]);
    desk.reply(&asked[0], file_seen(2), Ok(RED));
    assert_eq!(shown(&slots), [Some(RED.to_vec())]);
}

#[test]
fn a_picture_that_cannot_be_made_is_recorded_and_read_again_next_time() {
    let mut desk = Desk::new();
    let (_, asked) = desk.open(&["a.png"]);
    desk.reply(&asked[0], file_seen(1), Ok(RED));
    let (slots, asked) = desk.open(&["a.png"]);
    let ((), events) = capture(|| desk.reply(&asked[0], file_seen(2), Ok(UNMAKEABLE)));
    assert_eq!(
        warnings(&events),
        [("menu_icon_failed", "0 a.png", "no bitmap")]
    );
    assert_eq!(shown(&slots), [None]);

    let (slots, asked) = desk.open(&["a.png"]);
    assert_eq!(asked_files(&asked), [("a.png", None)]);
    desk.reply(&asked[0], file_seen(2), Ok(BLUE));
    assert_eq!(shown(&slots), [Some(BLUE.to_vec())]);
}

#[test]
fn a_row_that_refuses_its_picture_is_recorded_and_not_counted() {
    let mut desk = Desk::new();
    let (_, asked) = desk.open(&["a.png"]);
    let refused = [("menu_icon_failed", "0 a.png", "no source")];
    let ((), events) = capture(|| desk.reply(&asked[0], file_seen(1), Ok(UNPUTTABLE)));
    assert_eq!(warnings(&events), refused);
    let (_, events) = capture(|| desk.open(&["a.png"]));
    assert_eq!(warnings(&events), refused);
    assert_eq!(begun(&events), [["1", "0", "1"]]);
}

#[test]
fn pixels_of_another_size_never_reach_a_bitmap() {
    let err = bitmap_of(&[0; 12], 2).unwrap_err();
    assert!(err.contains("12 bytes"), "{err}");
}

#[test]
fn the_reader_waits_for_the_first_picture_row() {
    let mut pictures = MenuPictures::new(COUNTING, Arc::default());
    pictures.begin(Vec::new(), 1);
    pictures.deliver();
    assert!(pictures.reader.is_none());
}

#[test]
fn a_dead_reader_is_recorded_and_replaced_at_the_next_open() {
    const FRAGILE: PictureSource = PictureSource {
        resolve: |dir, file| match file {
            "bad" => panic!("resolver broke"),
            _ => Err(UnusablePicture {
                file: dir.join(file),
                reason: "alive".to_owned(),
            }),
        },
        decode: refuses,
    };
    let (wake, woken) = mpsc::channel();
    let mut pictures = fake_pictures(FRAGILE, Box::new(move || wake.send(()).unwrap()));
    let ((), events) = capture(|| pictures.begin(rows_of(&["bad"]).1, 1));
    assert!(failures(&events).is_empty());
    let first = pictures.reader.as_ref().expect("a picture row starts it");
    let ended = first.replies.recv_timeout(WAIT).unwrap_err();
    assert_eq!(ended, RecvTimeoutError::Disconnected, "the reader died");

    let ((), events) = capture(|| {
        pictures.begin(rows_of(&["a.png", "b.png"]).1, 1);
        for _ in 0..2 {
            woken.recv_timeout(WAIT).unwrap();
        }
        pictures.deliver();
        drop(pictures);
    });
    assert_eq!(failures(&events), [("run", "resolver broke")]);
    assert_eq!(begun(&events), [["2", "0", "2"]]);
    assert_eq!(
        warnings(&events),
        [
            ("menu_picture_unusable", "0 a.png", "alive"),
            ("menu_picture_unusable", "1 b.png", "alive"),
        ]
    );
}
