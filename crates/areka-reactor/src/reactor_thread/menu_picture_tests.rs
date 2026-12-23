use std::cell::RefCell;
use std::fs::File;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;

use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::*;
use crate::reactor_thread::tray_picture::tests::{ani_file, ico_of, write};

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
    let who = reader.replies.recv().unwrap();
    assert_eq!(who.pixels, Err("areka-menu-picture".to_owned()));
    // Turning the icon into pixels needs COM on the reader's thread.
    let icon = reader.replies.recv().unwrap();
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
        assert!(reader.replies.recv().is_err());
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
