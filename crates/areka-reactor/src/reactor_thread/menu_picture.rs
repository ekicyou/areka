//! 一覧の絵の控えと、読み手のスレッドと、画素作り。

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::SystemTime;

use tracing::{debug, error, warn};
use windows_core::{GUID, Interface};

use crate::api::{IconPixels, MenuPicture, PictureSource, UnusablePicture};
use crate::bindings::{
    CLSCTX_INPROC_SERVER, CLSID_WICImagingFactory, COINIT_MULTITHREADED, CoCreateInstance,
    CoInitializeEx, CoUninitialize, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA,
    IBufferByteAccess, IWICImagingFactory, ImageIcon, ImageSource, WriteableBitmap,
};
use crate::reactor_thread::Waker;
use crate::reactor_thread::tray_picture::{FilePicture, OwnedIcon, read_file};

/// 絵を待つメニューの行。
pub(super) struct WaitingRow<E = ImageIcon> {
    pub(super) picture: MenuPicture,
    pub(super) label: String,
    pub(super) element: E,
}

/// 見たファイルの様子と、その結果。使えない絵は `bitmap` が無い。
struct Known<B> {
    seen: Seen,
    bitmap: Option<B>,
}

/// 一覧の絵の控えと、読み手のスレッド。落とすと読み手を止めて待つ。
///
/// 絵の部品の型は、XAML の動かない試験で差し替える。
pub(super) struct MenuPictures<E = ImageIcon, B = WriteableBitmap> {
    source: PictureSource,
    waker: Arc<OnceLock<Waker>>,
    make: fn(&[u8], u32) -> Result<B, String>,
    put: fn(&E, Option<&B>) -> Result<(), String>,
    reader: Option<Reader>,
    /// 開いたメニューの番号。
    menu: u64,
    rows: Vec<WaitingRow<E>>,
    known: HashMap<Key, Known<B>>,
}

impl MenuPictures {
    pub(super) fn new(source: PictureSource, waker: Arc<OnceLock<Waker>>) -> Self {
        Self::with_parts(source, waker, bitmap_of, put_bitmap)
    }
}

impl<E, B> MenuPictures<E, B> {
    fn with_parts(
        source: PictureSource,
        waker: Arc<OnceLock<Waker>>,
        make: fn(&[u8], u32) -> Result<B, String>,
        put: fn(&E, Option<&B>) -> Result<(), String>,
    ) -> Self {
        Self {
            source,
            waker,
            make,
            put,
            reader: None,
            menu: 0,
            rows: Vec::new(),
            known: HashMap::new(),
        }
    }

    /// 前のメニューの行を手放し、控えの絵を入れ、全部の鍵を読み手に頼む。ファイルには触らない。
    ///
    /// 絵の行が無いメニューでも、開くたびに呼ぶ。
    pub(super) fn begin(&mut self, rows: Vec<WaitingRow<E>>, side: u32) {
        self.menu += 1;
        let mut wanted = HashSet::new();
        let mut requests = Vec::new();
        let mut cached = 0;
        for row in &rows {
            let key = Key {
                picture: row.picture.clone(),
                side,
            };
            let known = self.known.get(&key);
            if let Some(bitmap) = known.and_then(|known| known.bitmap.as_ref())
                && put_on(self.put, row, Some(bitmap))
            {
                cached += 1;
            }
            if wanted.insert(key.clone()) {
                requests.push(Request {
                    menu: self.menu,
                    known: known.map(|known| known.seen.clone()),
                    key,
                });
            }
        }
        self.known.retain(|key, _| wanted.contains(key));
        self.rows = rows;
        let requested = self.ask(requests);
        debug!(
            event = "menu_pictures_begun",
            rows = self.rows.len(),
            cached,
            requested,
            "[MenuPictures::begin] menu opens with the pictures read so far"
        );
    }

    /// 届いた結果を控えに入れ、開いているメニューの行へ入れる。
    pub(super) fn deliver(&mut self) {
        let Some(reader) = &self.reader else {
            return;
        };
        for reply in reader.replies.try_iter() {
            if reply.menu != self.menu {
                continue;
            }
            let Reply {
                key, seen, pixels, ..
            } = reply;
            let rows: Vec<_> = self
                .rows
                .iter()
                .filter(|row| row.picture == key.picture)
                .collect();
            let label = rows.first().map_or("", |row| row.label.as_str());
            let made = match pixels {
                Ok(pixels) => (self.make)(&pixels, key.side).map(Some),
                Err(reason) => {
                    let (Seen::File { path: file, .. } | Seen::Unusable { file, .. }) = &seen;
                    warn!(
                        event = "menu_picture_unusable",
                        label,
                        file = %file.display(),
                        reason = %reason,
                        "[MenuPictures::deliver] menu row shown without its picture"
                    );
                    Ok(None)
                }
            };
            let bitmap = made.as_ref().ok().and_then(Option::as_ref);
            for row in &rows {
                put_on(self.put, row, bitmap);
            }
            match made {
                Ok(bitmap) => {
                    self.known.insert(key, Known { seen, bitmap });
                }
                Err(detail) => {
                    warn_failed("menu_icon_failed", label, Err(detail));
                    self.known.remove(&key);
                }
            }
        }
    }

    /// 頼みを送り、送れた数を返す。読み手は、最初の頼みで起こし、落ちていれば起こし直す。
    fn ask(&mut self, requests: Vec<Request>) -> usize {
        let Some(first) = requests.first() else {
            return 0;
        };
        let first_sent = self
            .reader
            .as_ref()
            .is_some_and(|reader| reader.request(first.clone()));
        if !first_sent {
            // Dropping the dead reader records why it died.
            self.reader = None;
            self.reader = Reader::start(self.source, Arc::clone(&self.waker));
        }
        let Some(reader) = &self.reader else {
            return 0;
        };
        let left = requests.into_iter().skip(usize::from(first_sent));
        usize::from(first_sent) + left.filter(|r| reader.request(r.clone())).count()
    }
}

fn put_on<E, B>(
    put: fn(&E, Option<&B>) -> Result<(), String>,
    row: &WaitingRow<E>,
    bitmap: Option<&B>,
) -> bool {
    let done = put(&row.element, bitmap);
    let shown = done.is_ok();
    warn_failed("menu_icon_failed", &row.label, done);
    shown
}

fn bitmap_of(pixels: &[u8], side: u32) -> Result<WriteableBitmap, String> {
    if pixels.len() != side as usize * side as usize * 4 {
        return Err(format!("{} bytes for a side of {side}", pixels.len()));
    }
    let bitmap = WriteableBitmap::CreateInstanceWithDimensions(side as i32, side as i32)
        .map_err(call("WriteableBitmap::CreateInstanceWithDimensions"))?;
    let access = bitmap
        .PixelBuffer()
        .and_then(|buffer| buffer.cast::<IBufferByteAccess>())
        .map_err(call("PixelBuffer"))?;
    let mut to = null_mut();
    // SAFETY: the argument is a writable local.
    unsafe { access.Buffer(&mut to) }
        .ok()
        .map_err(call("Buffer"))?;
    // SAFETY: a `side`x`side` WriteableBitmap owns `side * side * 4` bytes at `to`, the length just
    // checked on `pixels`; `bitmap` keeps them alive and nobody else has seen it yet.
    unsafe { to.copy_from_nonoverlapping(pixels.as_ptr(), pixels.len()) };
    Ok(bitmap)
}

fn put_bitmap(icon: &ImageIcon, bitmap: Option<&WriteableBitmap>) -> Result<(), String> {
    let source = bitmap
        .map(WriteableBitmap::cast::<ImageSource>)
        .transpose()
        .map_err(call("cast ImageSource"))?;
    icon.SetSource(source.as_ref()).map_err(call("SetSource"))
}

pub(super) fn call(name: &'static str) -> impl Fn(windows_core::Error) -> String {
    move |e| format!("{name}: {e}")
}

pub(super) fn warn_failed(event: &'static str, label: &str, done: Result<(), String>) {
    if let Err(detail) = done {
        warn!(event, label, detail = %detail, "[menu_picture::warn_failed] menu row shown without this part");
    }
}

/// 絵の鍵。同じ絵でも拡大率が違えば別に持つ。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    picture: MenuPicture,
    side: u32,
}

/// 見たファイルの様子。同じなら読み直しも記録もしない。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seen {
    /// ファイルが在った（読めたとは限らない）。
    File {
        path: PathBuf,
        modified: SystemTime,
        len: u64,
    },
    /// ファイルに解けなかった・様子を見られなかった。
    Unusable { file: PathBuf, reason: String },
}

/// 読み手への頼み。`menu` は開くたびに増える番号、`known` は前に見た様子。
#[derive(Debug, Clone)]
struct Request {
    menu: u64,
    key: Key,
    known: Option<Seen>,
}

/// 読み手からの返事。様子が `known` と同じなら送らない。
#[derive(Debug)]
struct Reply {
    menu: u64,
    key: Key,
    seen: Seen,
    pixels: Result<Vec<u8>, String>,
}

/// 読み手のスレッドの持ち手。落とすと、残りの頼みを読ませずに終わりを待つ。
struct Reader {
    requests: Option<Sender<Request>>,
    replies: Receiver<Reply>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Reader {
    /// 読み手を起こす。起こせなければ記録して `None`。
    fn start(source: PictureSource, waker: Arc<OnceLock<Waker>>) -> Option<Self> {
        Self::start_on(thread::Builder::new(), source, waker)
    }

    fn start_on(
        builder: thread::Builder,
        source: PictureSource,
        waker: Arc<OnceLock<Waker>>,
    ) -> Option<Self> {
        let (requests, inbox) = mpsc::channel();
        let (outbox, replies) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let reader_stop = Arc::clone(&stop);
        let spawned = builder
            .name("areka-menu-picture".to_owned())
            .spawn(move || serve(source, &waker, &reader_stop, outbox, inbox));
        match spawned {
            Ok(thread) => Some(Self {
                requests: Some(requests),
                replies,
                stop,
                thread: Some(thread),
            }),
            Err(e) => {
                record_failure("spawn", &e.to_string());
                None
            }
        }
    }

    /// 頼みを送る。読み手が落ちていれば `false`。
    fn request(&self, request: Request) -> bool {
        self.requests
            .as_ref()
            .is_some_and(|requests| requests.send(request).is_ok())
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.requests = None;
        let Some(Err(payload)) = self.thread.take().map(JoinHandle::join) else {
            return;
        };
        let error = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or("panicked");
        record_failure("run", error);
    }
}

fn record_failure(stage: &str, error: &str) {
    error!(
        event = "menu_picture_reader_failed",
        stage, error, "[menu_picture::Reader] the pictures not read yet will not be shown"
    );
}

/// 読み手のスレッドの本体。届いた順に 1 枚ずつ片付け、新しいメニューの頼みが届いたら古い残りは読まない。
fn serve(
    source: PictureSource,
    waker: &OnceLock<Waker>,
    stop: &AtomicBool,
    replies: Sender<Reply>,
    requests: Receiver<Request>,
) {
    let _com = match Com::start() {
        Ok(com) => com,
        Err(e) => return record_failure("com", &e.to_string()),
    };
    let mut waiting = VecDeque::new();
    while let Some(request) = waiting.pop_front().or_else(|| requests.recv().ok()) {
        waiting.extend(requests.try_iter());
        if stop.load(Ordering::SeqCst) {
            return;
        }
        if waiting
            .back()
            .is_some_and(|newest| newest.menu != request.menu)
        {
            continue;
        }
        let Some(reply) = answer(source, request) else {
            continue;
        };
        if replies.send(reply).is_err() {
            return;
        }
        if let Some(wake) = waker.get() {
            wake();
        }
    }
}

fn answer(source: PictureSource, request: Request) -> Option<Reply> {
    let Request { menu, key, known } = request;
    let seen = look(source, &key.picture);
    if known.as_ref() == Some(&seen) {
        return None;
    }
    let pixels = match &seen {
        Seen::File { path, .. } => read_pixels(path, source.decode, key.side),
        Seen::Unusable { reason, .. } => Err(reason.clone()),
    };
    Some(Reply {
        menu,
        key,
        seen,
        pixels,
    })
}

fn look(source: PictureSource, picture: &MenuPicture) -> Seen {
    let path = match (source.resolve)(&picture.dir, &picture.file) {
        Ok(path) => path,
        Err(UnusablePicture { file, reason }) => return Seen::Unusable { file, reason },
    };
    match path.metadata().and_then(|m| Ok((m.modified()?, m.len()))) {
        Ok((modified, len)) => Seen::File {
            path,
            modified,
            len,
        },
        Err(e) => Seen::Unusable {
            file: path,
            reason: e.to_string(),
        },
    }
}

/// このスレッドで始めた COM。落とすと終える。
struct Com;

impl Com {
    fn start() -> windows_core::Result<Self> {
        // SAFETY: the reserved pointer is null; Drop balances the call on this same thread.
        unsafe { CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: balances the successful CoInitializeEx of `start` on this thread.
        unsafe { CoUninitialize() };
    }
}

/// ファイルの絵を、α を掛けた BGRA8 の一辺 `side` の正方形にする（呼ぶスレッドの COM は初期化済み）。
fn read_pixels(
    path: &Path,
    decode: fn(&Path) -> Result<IconPixels, String>,
    side: u32,
) -> Result<Vec<u8>, String> {
    match read_file(path, decode, side)? {
        FilePicture::Icon(icon) => icon_pixels(&icon, side),
        FilePicture::Pixels(mut pixels) => {
            premultiply(&mut pixels);
            Ok(pixels)
        }
    }
}

/// アイコンの取っ手を、α を掛けた BGRA8 に直す。α の無い古い形のアイコンの透明は WIC が抜きの面から作る。
fn icon_pixels(icon: &OwnedIcon, side: u32) -> Result<Vec<u8>, String> {
    let mut factory: Option<IWICImagingFactory> = None;
    // SAFETY: the out slot is an `Option` of the interface whose IID is passed; on success COM
    // writes one owned pointer there and the `Option` releases it.
    unsafe {
        CoCreateInstance(
            &CLSID_WICImagingFactory,
            null_mut(),
            CLSCTX_INPROC_SERVER as u32,
            &IWICImagingFactory::IID,
            (&raw mut factory).cast(),
        )
    }
    .ok()
    .map_err(call("CoCreateInstance"))?;
    let factory = factory.ok_or("CoCreateInstance: no factory")?;
    // SAFETY: the handle is a live icon that `icon` owns for the whole call.
    let bitmap = unsafe { factory.CreateBitmapFromHICON(icon.handle()) }
        .map_err(call("CreateBitmapFromHICON"))?;

    let (mut width, mut height) = (0, 0);
    // SAFETY: both arguments are writable locals.
    unsafe { bitmap.GetSize(&mut width, &mut height) }
        .ok()
        .map_err(call("GetSize"))?;
    if (width, height) != (side, side) {
        return Err(format!("icon is {width}x{height}, expected {side}x{side}"));
    }
    let mut format = GUID::zeroed();
    // SAFETY: the argument is a writable local GUID.
    unsafe { bitmap.GetPixelFormat(&mut format) }
        .ok()
        .map_err(call("GetPixelFormat"))?;
    let straight = format == GUID_WICPixelFormat32bppBGRA;
    if !straight && format != GUID_WICPixelFormat32bppPBGRA {
        return Err(format!("unexpected icon pixel format {format:?}"));
    }

    let stride = side * 4;
    let mut pixels = vec![0u8; stride as usize * side as usize];
    // SAFETY: the buffer holds `side` rows of `stride` bytes, the size just checked against the
    // bitmap; a null rectangle copies the whole bitmap.
    unsafe { bitmap.CopyPixels(None, stride, pixels.len() as u32, pixels.as_mut_ptr()) }
        .ok()
        .map_err(call("CopyPixels"))?;
    if straight {
        premultiply(&mut pixels);
    }
    Ok(pixels)
}

fn premultiply(bgra: &mut [u8]) {
    for [b, g, r, a] in bgra.as_chunks_mut::<4>().0 {
        for c in [b, g, r] {
            *c = ((u32::from(*c) * u32::from(*a) + 127) / 255) as u8;
        }
    }
}

#[cfg(test)]
#[path = "menu_picture_tests.rs"]
mod tests;
