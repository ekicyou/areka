//! ログのファイル。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use retention::{Day, file_name};

/// ログのファイルの日付と残す日数の判断と、古いログのファイルを消すこと。
pub mod retention;

/// 記憶の置き場の中の、ログのフォルダの名前。
const LOGS_DIR: &str = "logs";
/// 書けなかった後、開き直すまでに空ける間。
const RETRY_AFTER: Duration = Duration::from_secs(10);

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
#[derive(Default)]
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
        self.append_with(record, today, now, |file, bytes| file.write_all(bytes));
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
