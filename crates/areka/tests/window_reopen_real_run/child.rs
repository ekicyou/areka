//! 走りが起こす子（標準入力で頼み、標準出力の行で答えを受ける）と、その子の数の読み取り。

use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::growth::Sample;

/// 窓の開閉と子の答えを待つ上限。
pub const WAIT: Duration = Duration::from_secs(10);
/// 標準入力を閉じてから子が終わるまでの上限。土台が止まるのを待つ上限の 10 秒より長くする。
const END_WAIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(20);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// `ready` が値か失敗を返すまで待つ。
pub fn wait_until<T>(
    what: &str,
    mut ready: impl FnMut() -> Result<Option<T>, String>,
) -> Result<T, String> {
    let until = Instant::now() + WAIT;
    loop {
        if let Some(value) = ready()? {
            return Ok(value);
        }
        if Instant::now() >= until {
            return Err(format!("{what} took more than {} s", WAIT.as_secs()));
        }
        sleep(POLL);
    }
}

/// 起こした子。破棄で、残っていれば止める。
pub struct Child {
    name: &'static str,
    process: std::process::Child,
    lines: Receiver<String>,
}

impl Child {
    pub fn spawn(name: &'static str, command: &mut Command) -> Result<Self, String> {
        let mut process = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("{name} did not start ({:?})", e.kind()))?;
        let output = BufReader::new(process.stdout.take().expect("標準出力はパイプ"));
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        Ok(Self {
            name,
            process,
            lines,
        })
    }

    pub fn pid(&self) -> u32 {
        self.process.id()
    }

    pub fn send(&mut self, line: &str) -> Result<(), String> {
        let input = self.process.stdin.as_mut().expect("標準入力はパイプ");
        writeln!(input, "{line}")
            .map_err(|e| format!("{} did not take \"{line}\" ({:?})", self.name, e.kind()))
    }

    pub fn next_line(&self) -> Result<String, String> {
        self.lines.recv_timeout(WAIT).map_err(|e| match e {
            RecvTimeoutError::Timeout => {
                format!("{} did not answer in {} s", self.name, WAIT.as_secs())
            }
            RecvTimeoutError::Disconnected => format!("{} closed its output", self.name),
        })
    }

    pub fn expect_line(&self, expected: &str) -> Result<(), String> {
        match self.next_line()? {
            line if line == expected => Ok(()),
            line => Err(format!(
                "{} said \"{line}\" instead of \"{expected}\"",
                self.name
            )),
        }
    }

    /// 頼んでいない行が届いていれば失敗にする。
    pub fn expect_silence(&self) -> Result<(), String> {
        match self.lines.try_recv() {
            Ok(line) => Err(format!("{} said \"{line}\" unasked", self.name)),
            Err(_) => Ok(()),
        }
    }

    pub fn alive(&mut self) -> Result<(), String> {
        match self.process.try_wait() {
            Ok(None) => Ok(()),
            Ok(Some(status)) => Err(format!("{} ended ({status})", self.name)),
            Err(e) => Err(format!("{} cannot be watched ({:?})", self.name, e.kind())),
        }
    }

    /// `ready` が値を返すまで待つ。
    pub fn wait_for<T>(
        &mut self,
        what: &str,
        mut ready: impl FnMut() -> Option<T>,
    ) -> Result<T, String> {
        wait_until(what, || match ready() {
            None => self.alive().map(|()| None),
            found => Ok(found),
        })
    }

    /// 標準入力を閉じ、終了コード 0 で終わるのを待って、読んでいない行を返す。
    pub fn end(mut self) -> Result<Vec<String>, String> {
        drop(self.process.stdin.take());
        let until = Instant::now() + END_WAIT;
        loop {
            match self.process.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(self.lines.iter().collect()),
                Ok(None) if Instant::now() < until => sleep(POLL),
                Ok(None) => {
                    return Err(format!(
                        "{} did not end in {} s",
                        self.name,
                        END_WAIT.as_secs()
                    ));
                }
                _ => self.alive()?,
            }
        }
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// プロセス 1 つの private とハンドルの数を読む、起こしたままの `pwsh`。
pub struct Meter(Child);

impl Meter {
    pub fn start(pid: u32) -> Result<Self, String> {
        let script = format!(
            "while ($null -ne [Console]::In.ReadLine()) {{ \
             $p = Get-Process -Id {pid} -ErrorAction SilentlyContinue; \
             \"$($p.PrivateMemorySize64) $($p.HandleCount)\" }}"
        );
        let mut command = Command::new("pwsh");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        Child::spawn("pwsh", &mut command).map(Self)
    }

    pub fn read(&mut self) -> Result<Sample, String> {
        self.0.send("")?;
        parse_sample(&self.0.next_line()?).ok_or_else(|| "the measured process is gone".to_owned())
    }
}

/// 終わったプロセスは、空か 0 で返る。
fn parse_sample(line: &str) -> Option<Sample> {
    let (bytes, handles) = line.split_once(' ')?;
    let bytes = bytes.parse::<u64>().ok().filter(|bytes| *bytes > 0)?;
    Some(Sample {
        private_mb: bytes as f64 / 1_048_576.0,
        handles: handles.parse().ok()?,
    })
}

#[test]
fn a_process_that_is_gone_gives_no_sample() {
    let sample = parse_sample("3145728 57").unwrap();
    assert_eq!((sample.private_mb, sample.handles), (3.0, 57));
    for gone in [" ", "0 0", ""] {
        assert!(parse_sample(gone).is_none(), "{gone:?}");
    }
}
