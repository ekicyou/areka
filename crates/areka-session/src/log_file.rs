//! ログのファイル。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::ops::{Deref, DerefMut};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tracing_subscriber::field::RecordFields;
use tracing_subscriber::fmt::FormatFields;
use tracing_subscriber::fmt::format::{DefaultFields, Writer};

use crate::bindings::SYSTEMTIME;
use crate::log_history::{InsideMark, local_time};
use retention::{Day, file_name};

/// ログのファイルの日付と残す日数の判断と、古いログのファイルを消すこと。
pub mod retention;

/// 記憶の置き場の中の、ログのフォルダの名前。
const LOGS_DIR: &str = "logs";
/// 書けなかった後、開き直すまでに空ける間。
const RETRY_AFTER: Duration = Duration::from_secs(10);

/// プロセスに 1 つの書き先。錠は [`lock_dest`] だけを通して取る。
static DEST: Mutex<Dest> = Mutex::new(Dest::Off);

/// 書き先の状態。
enum Dest {
    Off,
    Pending(Vec<Vec<u8>>),
    Writing(DayFile),
}

impl Dest {
    fn write(&mut self, record: &[u8], today: Day, now: Instant) {
        match self {
            Dest::Off => {}
            Dest::Pending(records) => records.push(record.to_vec()),
            Dest::Writing(file) => file.append(record, today, now),
        }
    }

    /// 錠を放した後にする用を取り出す。
    fn take_job(&mut self) -> Option<Job> {
        let Dest::Writing(file) = self else {
            return None;
        };
        let due = std::mem::take(&mut file.due);
        (due.prune || due.notice.is_some()).then(|| Job {
            profile: file.profile.clone(),
            today: file.day,
            due,
        })
    }

    /// 渡せなかった用を戻す。その間に新しく記した知らせがあれば、そちらを残す。
    fn put_back(&mut self, job: Job) {
        if let Dest::Writing(file) = self {
            file.due.prune |= job.due.prune;
            file.due.notice = file.due.notice.take().or(job.due.notice);
        }
    }
}

/// 錠と、錠を持つ間の層の中の印。
///
/// 欄は宣言の順に落ちる。印を先に下ろすと、錠を放す前の panic で受け手がログを出し、
/// 同じスレッドが同じ錠を待って固まる。
struct Locked<'a> {
    dest: MutexGuard<'a, Dest>,
    _mark: InsideMark,
}

impl Deref for Locked<'_> {
    type Target = Dest;

    fn deref(&self) -> &Dest {
        &self.dest
    }
}

impl DerefMut for Locked<'_> {
    fn deref_mut(&mut self) -> &mut Dest {
        &mut self.dest
    }
}

fn lock_dest(dest: &Mutex<Dest>) -> Locked<'_> {
    let mark = InsideMark::enter();
    Locked {
        dest: dest.lock().unwrap_or_else(PoisonError::into_inner),
        _mark: mark,
    }
}

/// 溜め始める。[`log_history::init`](crate::log_history::init) だけが、層を据える前に呼ぶ。
pub(crate) fn begin_pending() {
    let mut dest = lock_dest(&DEST);
    if matches!(*dest, Dest::Off) {
        *dest = Dest::Pending(Vec::new());
    }
}

/// 読み取りだけの起動なら、溜めた記録を捨てる。そうでなければ、記憶の置き場を決めて溜めた記録を
/// ログのファイルへ書き、古いログのファイルを消す。
///
/// `readonly::engage` の後に `main` から 1 回だけ呼ぶ。溜めていなければ何もしない。
pub fn start() {
    start_on(
        &DEST,
        crate::readonly::is_on(),
        crate::boot_config::default_app_profile_dir,
        clock,
        upkeep,
    );
}

fn start_on(
    dest: &Mutex<Dest>,
    readonly: bool,
    decide_profile: impl FnOnce() -> PathBuf,
    clock: impl FnOnce() -> (Day, Instant),
    run: impl FnOnce(Job),
) {
    if readonly {
        discard_on(dest);
        return;
    }
    if !matches!(*lock_dest(dest), Dest::Pending(_)) {
        return;
    }
    let profile = decide_profile();
    let mut held = lock_dest(dest);
    let Dest::Pending(records) = &mut *held else {
        return;
    };
    let records = std::mem::take(records);
    let (today, now) = clock();
    let mut file = DayFile::new(profile, today);
    file.due.prune = true;
    // 書く前に替える。溜めたまま panic すると、後の記録が書かれずに溜まり続ける。
    *held = Dest::Writing(file);
    for record in &records {
        held.write(record, today, now);
    }
    let job = held.take_job();
    drop(held);
    if let Some(job) = job {
        run(job);
    }
}

/// 溜めた記録を捨て、書かない状態に戻す。
pub fn discard() {
    discard_on(&DEST);
}

fn discard_on(dest: &Mutex<Dest>) {
    *lock_dest(dest) = Dest::Off;
}

/// ログの層の書き先。
pub(crate) fn writer() -> FileOut {
    FileOut
}

/// 1 件の記録を今の書き先へ渡す。
pub(crate) struct FileOut;

impl Write for FileOut {
    /// 失敗を返しても `fmt::Layer` は捨てるだけなので、いつも全部を受けたと答える。
    fn write(&mut self, record: &[u8]) -> io::Result<usize> {
        write_on(&DEST, record, clock, spawn_upkeep);
        Ok(record.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write_on<T>(
    dest: &Mutex<Dest>,
    record: &[u8],
    clock: impl FnOnce() -> (Day, Instant),
    spawn: impl FnOnce(Job) -> io::Result<T>,
) {
    let mut held = lock_dest(dest);
    // 錠より先に時計を読むと、日付の変わり目に、待たされたスレッドが書き先を前の日へ戻しうる。
    let (today, now) = clock();
    held.write(record, today, now);
    let job = held.take_job();
    drop(held);
    if let Some(job) = job
        && spawn(job.clone()).is_err()
    {
        lock_dest(dest).put_back(job);
    }
}

fn clock() -> (Day, Instant) {
    let t = local_time();
    let today = Day {
        year: t.wYear,
        month: t.wMonth,
        day: t.wDay,
    };
    (today, Instant::now())
}

/// 錠を放した後にする用と、その相手。
#[derive(Clone)]
struct Job {
    profile: PathBuf,
    today: Day,
    due: Due,
}

fn spawn_upkeep(job: Job) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("areka-log-upkeep".to_owned())
        .spawn(move || upkeep(job))
}

/// 書けない知らせを出し、古いログのファイルを消す。ログを出すので、錠を持たずに呼ぶ。
fn upkeep(job: Job) {
    if let Some(reason) = &job.due.notice {
        tracing::warn!(
            event = "log_file_unwritable",
            path = %job.profile.join(LOGS_DIR).join(file_name(job.today)).display(),
            reason = reason.as_str(),
            "[log_file] ログのファイルに書けません（間を空けて試み、書けるようになった後の記録から残します）"
        );
    }
    if job.due.prune {
        retention::prune(&job.profile, job.today);
    }
}

/// 記録の頭に、現地の時刻とプロセスの番号を書く。
pub(crate) fn write_stamp(w: &mut Writer<'_>) -> std::fmt::Result {
    write_stamp_of(w, &local_time(), std::process::id())
}

fn write_stamp_of(w: &mut Writer<'_>, t: &SYSTEMTIME, pid: u32) -> std::fmt::Result {
    write!(
        w,
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} [{pid}]",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}

/// span の欄を標準出力の層と別に作らせる型。整えた欄は型ごとに使い回されるので、同じ型だと
/// 標準出力の色の制御文字がファイルに入る。
#[derive(Default)]
pub(crate) struct FileFields(DefaultFields);

impl<'w> FormatFields<'w> for FileFields {
    fn format_fields<R: RecordFields>(&self, writer: Writer<'w>, fields: R) -> std::fmt::Result {
        self.0.format_fields(writer, fields)
    }
}

/// 1 日分のログのファイルへの書き手。
struct DayFile {
    profile: PathBuf,
    day: Day,
    file: Option<File>,
    retry_at: Option<Instant>,
    failing: bool,
    torn: bool,
    due: Due,
}

/// 錠を放した後にする用。
#[derive(Clone, Default)]
struct Due {
    prune: bool,
    notice: Option<String>,
}

impl DayFile {
    fn new(profile: PathBuf, day: Day) -> Self {
        Self {
            profile,
            day,
            file: None,
            retry_at: None,
            failing: false,
            torn: false,
            due: Due::default(),
        }
    }

    /// 1 件を書く。今日と今の時点は呼び手が渡す。
    fn append(&mut self, record: &[u8], today: Day, now: Instant) {
        self.append_with(record, today, now, |file, bytes| {
            #[cfg(test)]
            child_tests::panic_on_trigger(bytes);
            file.write_all(bytes)
        });
    }

    fn append_with(
        &mut self,
        record: &[u8],
        today: Day,
        now: Instant,
        write: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    ) {
        if today != self.day {
            self.file = None;
            self.day = today;
            self.torn = false;
            self.retry_at = None;
            self.due.prune = true;
        }
        if self.retry_at.is_some_and(|at| now < at) {
            return;
        }
        match self.try_write(record, write) {
            Ok(()) => self.failing = false,
            Err(e) => {
                self.file = None;
                self.retry_at = Some(now + RETRY_AFTER);
                if !self.failing {
                    self.failing = true;
                    self.due.notice = Some(e.to_string());
                }
            }
        }
    }

    fn try_write(
        &mut self,
        record: &[u8],
        write: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        let file = match &mut self.file {
            Some(file) => file,
            None => self.file.insert(open(&self.profile, self.day)?),
        };
        let written = if self.torn {
            write(file, &[b"\n", record].concat())
        } else {
            write(file, record)
        };
        self.torn = written.is_err();
        written
    }
}

/// その日のログのファイルを書き足しで開く。フォルダが無ければ作る。
fn open(profile: &Path, day: Day) -> io::Result<File> {
    /// `FILE_SHARE_READ | FILE_SHARE_WRITE`。削除も許すと、開いている間に消されても書き込みは
    /// 成功し、中身が残らない。
    const SHARE_READ_WRITE: u32 = 0x1 | 0x2;
    let folder = profile.join(LOGS_DIR);
    fs::create_dir_all(&folder)?;
    OpenOptions::new()
        .append(true)
        .create(true)
        .share_mode(SHARE_READ_WRITE)
        .open(folder.join(file_name(day)))
}

#[cfg(test)]
#[path = "log_file_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "log_file_child_tests.rs"]
mod child_tests;
