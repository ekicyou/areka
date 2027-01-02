//! 見張りと受け口を実機で測る道具の中身（`examples/guard_facts.rs` が呼ぶ）。

use std::io::Write;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::door::{ConnError, Connection};
use super::enter::{Exchange, Take};
use super::name::{GuardNames, guard_names, settle};
use super::win32::{GuardMutex, Identity, PipeEnd, StopSignal, exchange, identity};
use super::wire::{
    AnswerWord, BootAsk, HEAD_LEN, MAX_BODY, RequestId, answer_head, decode, encode, read_head,
};

const LIMIT: Duration = Duration::from_secs(2);
/// 閉じてすぐの相手を見る前に、受け口が待つ時間。
const CLOSE_PROBE_PAUSE: Duration = Duration::from_millis(200);

/// ASCII だけの 1 行を出して流す。ほかの字は `\u{..}` にする。
fn say(line: &str) {
    let ascii: String = line
        .chars()
        .map(|c| match c {
            ' '..='~' => c.to_string(),
            _ => c.escape_unicode().to_string(),
        })
        .collect();
    let mut out = std::io::stdout().lock();
    // 出力先が閉じていても、測りは続ける。
    let _ = writeln!(out, "{ascii}").and_then(|()| out.flush());
}

fn who(profile: &Path) -> Option<(Identity, GuardNames)> {
    let me = match identity() {
        Ok(me) => me,
        Err(failure) => {
            say(&format!("identity=failed {failure:?}"));
            return None;
        }
    };
    let settled = settle(profile);
    let names = guard_names(&me.sid, me.session_id, &settled);
    say(&format!("settled={}", settled.display()));
    say(&format!("mutex={}", names.mutex));
    say(&format!("pipe={}", names.pipe));
    say(&format!("elevated={}", me.elevated));
    Some((me, names))
}

/// 見張りを 1 回だけ取りにいき、取れたら受け口を開ける。
fn take_and_open(profile: &Path) -> Option<(GuardMutex, PipeEnd)> {
    let (me, names) = who(profile)?;
    let mut mutex = GuardMutex::new(&names.mutex);
    let take = mutex.try_take(Duration::ZERO);
    say(&format!("take={take:?}"));
    if take != Take::Taken {
        return None;
    }
    let stop = match StopSignal::new() {
        Ok(stop) => stop,
        Err(failure) => {
            say(&format!("door=failed {failure:?}"));
            return None;
        }
    };
    let started = Instant::now();
    loop {
        match PipeEnd::open_door(&names.pipe, &me, stop.clone()) {
            Ok(door) => {
                say(&format!("door=open ms={:.3}", millis(started.elapsed())));
                return Some((mutex, door));
            }
            Err(failure) if started.elapsed() >= LIMIT => {
                say(&format!(
                    "door=failed ms={:.3} {failure:?}",
                    millis(started.elapsed())
                ));
                return None;
            }
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn millis(elapsed: Duration) -> f64 {
    elapsed.as_secs_f64() * 1000.0
}

/// 見張りを取り、受け口で頼みに答え続ける（Ctrl+C で終える）。
pub fn hold(profile: &Path) -> bool {
    let Some((_mutex, mut door)) = take_and_open(profile) else {
        return false;
    };
    let mut failures = 0;
    while failures < 5 {
        match door.wait_client(None) {
            Ok(()) => {
                failures = 0;
                if let Err(error) = serve(&mut door) {
                    say(&format!("serve=failed {error:?}"));
                }
            }
            Err(error) => {
                failures += 1;
                say(&format!("wait_client=failed {error:?}"));
                thread::sleep(Duration::from_millis(100));
            }
        }
        if let Err(failure) = door.disconnect() {
            failures += 1;
            say(&format!("disconnect=failed {failure:?}"));
        }
    }
    false
}

fn serve(door: &mut PipeEnd) -> Result<(), ConnError> {
    let deadline = Instant::now() + LIMIT;
    let mut head = [0; HEAD_LEN];
    door.read_exact(&mut head, deadline)?;
    let Some(head) = read_head(head).filter(|head| head.body_len as usize <= MAX_BODY) else {
        say("request=bad_head");
        return Ok(());
    };
    let mut body = vec![0; head.body_len as usize];
    door.read_exact(&mut body, deadline)?;
    let ask = decode(&body);
    say(&format!(
        "request=read version={} bytes={} archives={:?}",
        head.version,
        body.len(),
        ask.as_ref().map(|ask| ask.archives.len())
    ));
    // `ask --close` は callghost の旗で名乗る。相手が閉じ終わってから見る。
    if ask.is_ok_and(|ask| ask.call_ghost) {
        say(&format!(
            "close_probe pause_ms={}",
            CLOSE_PROBE_PAUSE.as_millis()
        ));
        thread::sleep(CLOSE_PROBE_PAUSE);
    }
    let peer = if door.peer_connected() {
        "connected"
    } else {
        "gone"
    };
    say(&format!("peer={peer}"));
    door.write_all(&answer_head(AnswerWord::Accepted), deadline)?;
    say("answer=Accepted");
    door.wait_peer_close(deadline);
    Ok(())
}

/// 頼みを送り、答えの語とかかった時間を出す。`close` は、送ってすぐ閉じて答えを読まない。
pub fn ask(profile: &Path, close: bool, count: u32, archive: bool) -> bool {
    let Some((_, names)) = who(profile) else {
        return false;
    };
    let mut times = Vec::new();
    for turn in 0..count {
        if turn > 0 {
            // 受け口が前の接続を切って、次を待ち始めるまで。
            thread::sleep(Duration::from_millis(50));
        }
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let ask = BootAsk {
            id: RequestId::new(std::process::id(), since_epoch),
            ghost: None,
            archives: archive
                .then(|| settle(profile).join("probe.nar"))
                .into_iter()
                .collect(),
            call_ghost: close,
            delete_source: false,
        };
        let frame = match encode(&ask) {
            Ok(frame) => frame,
            Err(bytes) => {
                say(&format!("encode=too_long bytes={bytes}"));
                return false;
            }
        };
        if close {
            return send_and_close(&names.pipe, &frame);
        }
        let started = Instant::now();
        let answer = exchange(&names.pipe, &frame, archive, started + LIMIT);
        let ms = millis(started.elapsed());
        say(&format!("result={answer:?} ms={ms:.3}"));
        if answer == Exchange::Accepted {
            times.push(ms);
        }
    }
    times.sort_by(f64::total_cmp);
    if count > 1
        && let (Some(min), Some(max)) = (times.first(), times.last())
    {
        let median = (times[(times.len() - 1) / 2] + times[times.len() / 2]) / 2.0;
        say(&format!(
            "accepted={}/{count} min_ms={min:.3} median_ms={median:.3} max_ms={max:.3}",
            times.len()
        ));
    }
    times.len() == count as usize
}

fn send_and_close(pipe: &str, frame: &[u8]) -> bool {
    let mut door = match PipeEnd::connect(pipe) {
        Ok(door) => door,
        Err(why) => {
            say(&format!("connect=failed {why:?}"));
            return false;
        }
    };
    let sent = door.write_all(frame, Instant::now() + LIMIT);
    drop(door);
    say(&format!("sent={sent:?} closed"));
    sent.is_ok()
}

/// 見張りを取って受け口を開け、放さずにすぐ落ちる。
pub fn crash(profile: &Path) -> bool {
    match take_and_open(profile) {
        Some(_held) => {
            say("abort");
            std::process::abort()
        }
        None => false,
    }
}

/// 揃えたパスと、見張りと受け口の名前を出す。
pub fn name(path: &Path) -> bool {
    who(path).is_some()
}
