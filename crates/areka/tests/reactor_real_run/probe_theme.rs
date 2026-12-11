//! 既定のアプリモードを暗いへ切り替え、最初に開いたときと走っている途中の切り替えの色を測る走り。
//!
//! 切り替えるのは `AppsUseLightTheme` の値だけで、走りの前の値は破棄でも（落ちた回でも）戻す。

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use super::{
    ANSWER_SECS, CREATE_NO_WINDOW, DESK, OPENED, OUT_DIR, PROBE_LOG, Probe, Records,
    apps_use_light, close_window, gate_closed, lines_with, luma_black, park_cursor,
    parse_apps_light, rect_of, shade, spawn_backdrop, spawn_logged, trial_point, verdict,
    wait_line, wait_new,
};

const PERSONALIZE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const VALUE: &str = "AppsUseLightTheme";
const DARK: u32 = 0;
const LIGHT: u32 = 1;
/// 切り替えの後に `cycle` の開いている間を写しで捕まえる試しの数。
const SWITCH_SHOTS: usize = 4;

fn reg(args: &[&str]) -> bool {
    Command::new("reg")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success())
}

fn write_apps_light(value: u32) -> bool {
    let value = value.to_string();
    reg(&[
        "add",
        PERSONALIZE,
        "/v",
        VALUE,
        "/t",
        "REG_DWORD",
        "/d",
        &value,
        "/f",
    ])
}

/// 走りの前の `AppsUseLightTheme`。
#[derive(Debug, Clone, Copy, PartialEq)]
enum Original {
    Value(u32),
    Absent,
}

/// 鍵ごとの `reg query` の答えから走りの前の値を決める。値が無いと言い切れないときは `None`（読めなかった）。
fn original_from(succeeded: bool, out: &str) -> Option<Original> {
    if !succeeded || out.trim().is_empty() {
        return None;
    }
    match parse_apps_light(out) {
        Some(v) => Some(Original::Value(v)),
        None if out
            .lines()
            .any(|l| l.split_whitespace().next() == Some(VALUE)) =>
        {
            None
        }
        None => Some(Original::Absent),
    }
}

fn read_original() -> Option<Original> {
    let o = Command::new("reg")
        .args(["query", PERSONALIZE])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    original_from(o.status.success(), &String::from_utf8_lossy(&o.stdout))
}

/// 走りの前の値を控え、戻すまで抱える。読めなかったときは設定を変えない。
struct AppsTheme {
    original: Option<Original>,
    restored: bool,
}

impl AppsTheme {
    fn hold() -> Self {
        Self {
            original: read_original(),
            restored: false,
        }
    }

    /// 走りの前の値へ戻し（無かったなら消し）、戻した後に読んだ値を返す。
    fn restore(&mut self) -> Option<u32> {
        if !self.restored {
            self.restored = match self.original {
                Some(Original::Value(v)) => write_apps_light(v),
                Some(Original::Absent) => reg(&["delete", PERSONALIZE, "/v", VALUE, "/f"]),
                None => false,
            };
        }
        apps_use_light()
    }
}

impl Drop for AppsTheme {
    fn drop(&mut self) {
        if !self.restored && self.original.is_some() {
            let now = self.restore();
            eprintln!(
                "[theme] {VALUE} restored={} original={:?} now={now:?}",
                self.restored, self.original
            );
        }
    }
}

/// 写しの中ほどの明るさを読み、`dark`・`light`・`neither` と明るさを返す。
fn shot_shade(rec: &Records, label: &str, rect: [i32; 4]) -> Result<(&'static str, f64), String> {
    let path = rec.shot(label, rect)?;
    let img = image::open(&path).map_err(|e| e.to_string())?;
    let (luma, _) = luma_black(&img.to_rgb8());
    Ok((shade(luma), luma))
}

/// 切り替えの後の写しの答え: 暗いが 1 つでもあり明るいが無ければ満たす。
fn switch_answer(after: &[&str]) -> String {
    if after.contains(&"light") {
        "not_met".into()
    } else if after.contains(&"dark") {
        "met".into()
    } else {
        "unmeasured(menu_not_caught)".into()
    }
}

fn first_open_answer(seen: &str) -> String {
    match seen {
        "dark" => "met".into(),
        "light" => "not_met".into(),
        other => format!("unmeasured({other})"),
    }
}

fn overall(answers: [&str; 2]) -> String {
    if answers.contains(&"not_met") {
        "not_met".into()
    } else if answers.iter().all(|a| *a == "met") {
        verdict(true).into()
    } else {
        "unmeasured(partial)".into()
    }
}

#[test]
fn probe_theme_follows_the_dark_setting_and_a_switch_while_running() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(OUT_DIR, "theme");
    let (point, work) = trial_point();
    let mut theme = AppsTheme::hold();
    rec.add(format!("# point={point:?} original={:?}", theme.original));
    if theme.original.is_none() {
        rec.add("theme answer=unmeasured(setting_not_read)".into());
        return;
    }
    let backdrop = spawn_backdrop([point.0 - 60, point.1 - 60, point.0 + 900, point.1 + 900]);

    park_cursor(work);
    let first = if write_apps_light(DARK) {
        let p = Probe::start(point);
        let seen = if p.closed_early {
            Err("closed_before_input".to_owned())
        } else {
            shot_shade(&rec, "dark-first", p.rect)
        };
        p.end(&mut rec);
        let answer = match &seen {
            Ok((s, _)) => first_open_answer(s),
            Err(e) => format!("unmeasured(shot:{e})"),
        };
        rec.add(format!(
            "theme case=first_open_dark seen={seen:?} answer={answer}"
        ));
        answer
    } else {
        rec.add("theme case=first_open_dark answer=unmeasured(setting_not_written)".into());
        "unmeasured(setting_not_written)".into()
    };

    park_cursor(work);
    let switched = if write_apps_light(LIGHT) {
        let mut run = spawn_logged("cycle", point, true, PROBE_LOG);
        let opened = wait_line(&run, OPENED, 0);
        let rect = rect_of(&opened).unwrap_or_else(|| panic!("出た矩形が無い: {opened}"));
        let wrote = write_apps_light(DARK);
        let opens_at_switch = lines_with(&run, OPENED).len();
        let mut after = Vec::new();
        if wrote && wait_new(&run, OPENED, opens_at_switch + 1, ANSWER_SECS).is_some() {
            for i in 0..SWITCH_SHOTS {
                let seen = shot_shade(&rec, &format!("switch-after-{i}"), rect);
                let caught = matches!(seen, Ok((s, _)) if s != "neither");
                after.push(seen);
                if caught {
                    break;
                }
            }
        }
        let opens_total = lines_with(&run, OPENED).len();
        let ended = run.close();
        let shades: Vec<&str> = after
            .iter()
            .filter_map(|s| s.as_ref().ok().map(|(s, _)| *s))
            .collect();
        let answer = if wrote {
            switch_answer(&shades)
        } else {
            "unmeasured(setting_not_written)".into()
        };
        rec.add(format!(
            "theme case=mid_run_switch started=light switched_to=dark opens_at_switch={opens_at_switch} \
             opens_total={opens_total} after={after:?} exit={:?} answer={answer}",
            ended.status.code()
        ));
        answer
    } else {
        rec.add("theme case=mid_run_switch answer=unmeasured(setting_not_written)".into());
        "unmeasured(setting_not_written)".into()
    };

    let now = theme.restore();
    rec.add(format!(
        "theme restored={} original={:?} now={now:?} answer={}",
        theme.restored,
        theme.original,
        overall([&first, &switched])
    ));
    close_window(backdrop);
}

#[cfg(test)]
#[path = "probe_theme_tests.rs"]
mod tests;
