//! 説明書の窓が閉じる前後に、もう一度説明書を頼む走りと、その記録の判定。

use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use real_run_kit::Run;

use crate::areka::{README, SETTINGS, play, record, titled, wait_boot_talk, with_areka};
use crate::child::{WAIT, wait_until};
use crate::common::{lines_with, per_monitor, wait_new};
use crate::desktop::{Records, field_text};
use crate::{FOLDER, OPEN_FOR, PACE, gate, post_close, press_close};

/// 頼みが土台に届く数ミリ秒前に出る記録。
const LOADED: &str = "event=\"readme_window_loaded\"";
pub const TEXT_WINDOW: &str = "event=\"reactor_text_window_";
pub const RELEASED: &str = "event=\"reactor_text_window_released\"";
const LOADED_POLL: Duration = Duration::from_millis(1);
/// 最初の回で、`LOADED` を見てから `WM_CLOSE` を送るまでの間。
const FIRST_DELAY_MS: u64 = 5;
/// 開いている窓が頼みを受けたと認める、`WM_CLOSE` を送ってからの上限。送った窓は、すぐ後に閉じ始めているはずなので。
const RAISED_LIMIT_US: i64 = 5_000;
const DAY_US: i64 = 86_400_000_000;

/// 2 度目の頼みが届いたときの、窓の様子。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Before,
    During,
    After,
}

/// 1 回の判定。時間は `WM_CLOSE` を送った時から数える。
#[derive(Debug, PartialEq, Eq)]
struct Race {
    asked: Asked,
    asked_us: i64,
    closed_us: i64,
}

/// 1 回の間に出た文章の窓の記録から、頼みがいつ届いたかを決める。決まりから外れていれば理由を返す。
///
/// `sent_us` は、`WM_CLOSE` を送った時刻（1 日の始まりからのマイクロ秒・UTC）。
fn judge_race(lines: &[String], sent_us: i64) -> Result<Race, String> {
    let names = event_names(lines);
    let (asked, asked_at) = match names[..] {
        ["requested", "opened", "raised", "closed", "released"] => (Asked::Before, 2),
        [
            "requested",
            "opened",
            "requested",
            "closed",
            "opened",
            "closed",
            "released",
        ] => (Asked::During, 2),
        [
            "requested",
            "opened",
            "closed",
            "requested",
            "opened",
            "closed",
            "released",
        ] => (Asked::After, 3),
        [
            "requested",
            "opened",
            "closed",
            "released",
            "requested",
            "opened",
            "closed",
            "released",
        ] => (Asked::After, 4),
        _ => return Err(format!("records out of order: {}", names.join(" "))),
    };
    let bytes: Vec<Option<usize>> = lines
        .iter()
        .zip(&names)
        .filter(|(_, name)| **name == "opened")
        .map(|(line, _)| field_text(line, "body_bytes")?.parse().ok())
        .collect();
    if bytes
        .iter()
        .any(|b| matches!(b, None | Some(0)) || *b != bytes[0])
    {
        return Err(format!("body_bytes of the opened windows: {bytes:?}"));
    }
    let closed_at = names.iter().position(|name| *name == "closed").unwrap_or(0);
    let race = Race {
        asked,
        asked_us: us_after(&lines[asked_at], sent_us)?,
        closed_us: us_after(&lines[closed_at], sent_us)?,
    };
    if asked == Asked::During && race.asked_us < 0 {
        return Err("the open window did not take the request".into());
    }
    if asked == Asked::Before && race.asked_us > RAISED_LIMIT_US {
        return Err("the closing window was raised".into());
    }
    Ok(race)
}

/// 文章の窓の記録の名（`opened` など）を、出た順に並べる。
pub fn event_names(lines: &[String]) -> Vec<&str> {
    lines
        .iter()
        .filter_map(|line| line.split_once(TEXT_WINDOW)?.1.split('"').next())
        .collect()
}

/// 記録の行が、`sent_us`（1 日の始まりからのマイクロ秒・UTC）の何マイクロ秒後に出たか。
pub fn us_after(line: &str, sent_us: i64) -> Result<i64, String> {
    let us = clock_us(line).ok_or("a record has no time")?;
    // 日をまたいでも、近い方の差にする。
    Ok((us - sent_us + DAY_US / 2).rem_euclid(DAY_US) - DAY_US / 2)
}

/// 記録の行の頭の時刻（`2026-12-28T09:09:34.761977Z`）を、1 日の始まりからのマイクロ秒にする。
fn clock_us(line: &str) -> Option<i64> {
    let clock = line.split_once('T')?.1.split_once('Z')?.0;
    let (time, fraction) = clock.split_once('.')?;
    let seconds = time
        .split(':')
        .try_fold(0, |sum, part| Some(sum * 60 + part.parse::<i64>().ok()?))?;
    (fraction.len() == 6).then_some(seconds * 1_000_000 + fraction.parse::<i64>().ok()?)
}

/// 全部の回が決まりどおりだったときの結果の行。当たらなかった順が在れば、名を挙げる。
fn summary(asked: &[Asked]) -> String {
    let counts = [
        ("before", Asked::Before),
        ("during", Asked::During),
        ("after", Asked::After),
    ]
    .map(|(name, moment)| (name, asked.iter().filter(|a| **a == moment).count()));
    let shown = counts.map(|(name, count)| format!("{name}={count}"));
    let missed: Vec<&str> = counts.iter().filter(|c| c.1 == 0).map(|c| c.0).collect();
    let mut line = format!("result: passed, asked again {}", shown.join(" "));
    if !missed.is_empty() {
        line += &format!(", not covered: {}", missed.join(", "));
    }
    line
}

/// 設定の窓を開いたまま、説明書の窓を閉じる前後に説明書を頼み、結果を残す。
pub fn race_run(name: &'static str) {
    let Some((rounds, _lock)) = gate(name) else {
        return;
    };
    // 窓の矩形と画面の写しの座標を、どちらも物理の画素にそろえる。
    per_monitor();
    let mut rec = Records::new(FOLDER, name);
    let does = "ask for the text window again around its close";
    let run = with_areka(&mut rec, does, rounds, |rec, child, started| {
        race_all(rec, &mut child.run, started, rounds)
    });
    match run {
        Ok(asked) => rec.add(summary(&asked)),
        Err(reason) => {
            rec.add(format!("result: failed: {reason}"));
            panic!("{name}: {reason}");
        }
    }
}

fn race_all(
    rec: &mut Records,
    run: &mut Run,
    started: Instant,
    rounds: usize,
) -> Result<Vec<Asked>, String> {
    wait_boot_talk(run)?;
    play(run, SETTINGS.script)?;
    record(run, SETTINGS.opened, 0)?;
    let pid = run.pid();
    let settings = || titled(pid, &SETTINGS).filter(|w| w.visible);
    let kept = wait_until("showing the settings window", || Ok(settings()))?;
    rec.add(format!("settings window: {:?} {:?}", kept.h, kept.rect));

    let mut delay_ms = FIRST_DELAY_MS;
    let mut asked: Vec<Asked> = Vec::with_capacity(rounds);
    for round in 1..=rounds {
        let stopped = |reason| format!("round {round}: {reason}");
        let reopened = asked.iter().filter(|a| **a != Asked::Before).count() + 1;
        let race = race_once(rec, run, delay_ms, reopened).map_err(stopped)?;
        rec.add(format!(
            "round {round}: delay_ms={delay_ms} asked={:?} asked_ms={:.1} closed_ms={:.1}",
            race.asked,
            race.asked_us as f64 / 1000.0,
            race.closed_us as f64 / 1000.0
        ));
        if settings().is_none_or(|w| (w.h, w.rect) != (kept.h, kept.rect)) {
            return Err(stopped("the settings window moved or closed".into()));
        }
        if started.elapsed() > PACE.limit {
            return Err(stopped("over the limit of the run".into()));
        }
        // 届くまでの時間は回ごとに揺れるので、閉じる時刻を頼みの届く時刻へ少しずつ寄せ続ける。
        delay_ms = match race.asked {
            Asked::Before => delay_ms.saturating_sub(1),
            Asked::During => delay_ms,
            Asked::After => delay_ms + 1,
        };
        asked.push(race.asked);
    }
    Ok(asked)
}

/// 説明書を開き、もう一度頼んで、その頼みが届くころに閉じる。開き直した窓も閉じる。
fn race_once(
    rec: &mut Records,
    run: &mut Run,
    delay_ms: u64,
    reopened: usize,
) -> Result<Race, String> {
    let pid = run.pid();
    let shown = || titled(pid, &README).filter(|w| w.visible);
    let before = lines_with(run, TEXT_WINDOW).len();
    let lines = |run: &Run| lines_with(run, TEXT_WINDOW).split_off(before);
    let has = |lines: &[String], name: &str| {
        let event = format!("{TEXT_WINDOW}{name}\"");
        lines.iter().filter(|line| line.contains(&event)).count()
    };
    let opened = lines_with(run, README.opened).len();
    let released = lines_with(run, RELEASED).len();

    play(run, README.script)?;
    record(run, README.opened, opened)?;
    let window = wait_until("showing the window", || Ok(shown()))?;
    sleep(OPEN_FOR);

    let loaded = lines_with(run, LOADED).len();
    play(run, README.script)?;
    let until = Instant::now() + WAIT;
    while lines_with(run, LOADED).len() == loaded {
        if Instant::now() > until {
            return Err(format!("no record {LOADED} in {} s", WAIT.as_secs()));
        }
        sleep(LOADED_POLL);
    }
    sleep(Duration::from_millis(delay_ms));
    let sent_us = now_us();
    post_close(&window)?;

    let raised = wait_until("taking the second request", || {
        let lines = lines(run);
        let raised = has(&lines, "raised") > 0;
        Ok((raised || has(&lines, "requested") > 1).then_some(raised))
    })?;
    let mut releases = released;
    if !raised {
        record(run, README.opened, opened + 1)?;
        wait_until("showing the window again", || Ok(shown()))?;
        // 閉じた後に届いた頼みなら、1 つ目の窓の分の手放しも出ている。
        releases = lines_with(run, RELEASED).len();
        press_close(rec, reopened, shown)?;
    }
    let secs = PACE.after_close.as_secs();
    wait_new(run, RELEASED, releases, secs)
        .ok_or_else(|| format!("no new record {RELEASED} in {secs} s"))?;
    judge_race(&lines(run), sent_us)
}

pub fn now_us() -> i64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("1970 年より後の時計");
    (now.as_micros() % DAY_US as u128) as i64
}

pub const SENT_US: i64 = 36_000_000_000;

/// 作った記録。各行は `名前@WM_CLOSE からのミリ秒`。
pub fn log(events: &str) -> Vec<String> {
    let line = |event: &str| {
        let (name, ms) = event.split_once('@').unwrap();
        let us = SENT_US + ms.parse::<i64>().unwrap() * 1000;
        let s = us / 1_000_000;
        let bytes = match name {
            "opened" => " open_ms=5 body_bytes=4942",
            _ => "",
        };
        format!(
            "2026-12-28T{:02}:{:02}:{:02}.{:06}Z  INFO x event=\"reactor_text_window_{name}\" window=1{bytes}",
            s / 3600,
            s / 60 % 60,
            s % 60,
            us % 1_000_000
        )
    };
    events.split_whitespace().map(line).collect()
}

fn race(asked: Asked, asked_us: i64, closed_us: i64) -> Result<Race, String> {
    Ok(Race {
        asked,
        asked_us,
        closed_us,
    })
}

const BEFORE: &str = "requested@-600 opened@-500 raised@-1 closed@9 released@10";
const DURING: &str =
    "requested@-600 opened@-500 requested@3 closed@9 opened@60 closed@600 released@601";
const AFTER: &str = "requested@-600 opened@-500 closed@9 released@10 requested@12 opened@60 closed@600 released@601";
/// 頼みが、閉じた知らせより先に同じ巡で届いた。
const AFTER_HELD: &str =
    "requested@-600 opened@-500 closed@9 requested@10 opened@60 closed@600 released@601";

#[test]
fn each_moment_of_the_second_request_is_told_from_the_log() {
    let judged = |events| judge_race(&log(events), SENT_US);
    assert_eq!(judged(BEFORE), race(Asked::Before, -1000, 9000));
    assert_eq!(judged(DURING), race(Asked::During, 3000, 9000));
    assert_eq!(judged(AFTER), race(Asked::After, 12_000, 9000));
    assert_eq!(judged(AFTER_HELD), race(Asked::After, 10_000, 9000));
}

#[test]
fn a_lost_request_fails_the_round() {
    for lost in [
        "requested@-600 opened@-500 requested@3 closed@9 released@10",
        "requested@-600 opened@-500 closed@9 released@10 requested@12",
        "requested@-600 opened@-500 closed@9 requested@10 released@11 opened@60 closed@600 released@601",
    ] {
        assert!(judge_race(&log(lost), SENT_US).is_err(), "{lost}");
    }
}

#[test]
fn a_description_that_stays_fails_the_round() {
    for kept in [BEFORE, DURING, AFTER, AFTER_HELD] {
        let mut lines = log(kept);
        lines.pop();
        assert!(judge_race(&lines, SENT_US).is_err(), "{kept}");
    }
}

#[test]
fn an_empty_or_different_content_fails_the_round() {
    for bytes in ["0", "12"] {
        let mut lines = log(DURING);
        lines[4] = lines[4].replace("4942", bytes);
        assert!(judge_race(&lines, SENT_US).is_err(), "{bytes}");
    }
    let empty: Vec<String> = log(BEFORE)
        .iter()
        .map(|line| line.replace("4942", "0"))
        .collect();
    assert!(judge_race(&empty, SENT_US).is_err());
}

#[test]
fn a_window_taken_as_closing_before_it_was_asked_to_close_fails_the_round() {
    let events = DURING.replace("requested@3", "requested@-3");
    assert!(judge_race(&log(&events), SENT_US).is_err());
}

#[test]
fn a_window_raised_well_after_it_was_asked_to_close_fails_the_round() {
    let judged = |ms| {
        let events = BEFORE.replace("raised@-1", &format!("raised@{ms}"));
        judge_race(&log(&events), SENT_US)
    };
    assert_eq!(judged(5), race(Asked::Before, 5000, 9000));
    assert!(judged(6).is_err());
}

#[test]
fn the_time_of_the_close_is_counted_over_midnight() {
    let midnight: Vec<String> = log(DURING)
        .iter()
        .map(|line| line.replace("T10:00:", "T00:00:"))
        .collect();
    let judged = judge_race(&midnight, DAY_US - 1000);
    assert_eq!(judged, race(Asked::During, 4000, 10_000));
}

#[test]
fn a_run_that_never_hit_the_close_says_so() {
    use Asked::{After, Before, During};
    assert_eq!(
        summary(&[Before, After, During, After]),
        "result: passed, asked again before=1 during=1 after=2"
    );
    assert_eq!(
        summary(&[Before, After, After]),
        "result: passed, asked again before=1 during=0 after=2, not covered: during"
    );
}
