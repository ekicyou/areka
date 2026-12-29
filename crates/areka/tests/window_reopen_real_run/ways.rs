//! 説明書の窓を「×」・Alt+F4・Esc・タスクバーの「閉じる」で閉じ、記述を手放すかを見る走り。
//!
//! `WM_CLOSE` は送らない。どの閉じ方も、本物のマウスかキーの入力で行う。

use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use real_run_kit::Run;
use sample_ghost_kit::ascii;

use crate::areka::{README, play, record, titled, wait_boot_talk, with_areka};
use crate::bindings::{
    FindWindowW, GA_ROOT, GetAncestor, GetClassNameW, GetDpiForWindow, GetWindowThreadProcessId,
    HWND, HWND_TOP, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, POINT, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos, VK_ESCAPE,
    WindowFromPoint,
};
use crate::child::wait_until;
use crate::common::{lines_with, mouse, per_monitor, wait_new};
use crate::desktop::{
    KEY_GAP, MENU_CLASS, Records, Win, foreground, park_cursor, press, tap, trial_point, windows_of,
};
use crate::races::{RELEASED, SENT_US, TEXT_WINDOW, event_names, log, now_us, us_after};
use crate::{FOLDER, OPEN_FOR, PACE, gate, picture};

const VK_MENU: i32 = 18;
const VK_F4: i32 = 115;
const SWP_NOZORDER: i32 = 4;
/// タスクバーのメニューの項目の名の頭。
const CLOSE_ITEM: &str = "閉じる";
const GLIDE_STEPS: i32 = 20;
const GLIDE_GAP: Duration = Duration::from_millis(15);

/// 窓の閉じ方。
#[derive(Debug, Clone, Copy)]
enum Way {
    TitleBar,
    AltF4,
    Esc,
    Taskbar,
}

/// タスクバーは、ほかの 3 つの結果を失わないように最後に試す。
const WAYS: [Way; 4] = [Way::TitleBar, Way::AltF4, Way::Esc, Way::Taskbar];

/// 閉じる入力から、閉じた記録と手放した記録までの時間（マイクロ秒）。
#[derive(Debug, PartialEq, Eq)]
struct Closed {
    closed_us: i64,
    released_us: i64,
}

/// 1 回の開閉の間に出た文章の窓の記録が、開いて、入力の後に閉じて、手放した物か。
fn judge_close(lines: &[String], sent_us: i64) -> Result<Closed, String> {
    let names = event_names(lines);
    if names != ["requested", "opened", "closed", "released"] {
        return Err(format!("records out of order: {}", names.join(" ")));
    }
    let closed = Closed {
        closed_us: us_after(&lines[2], sent_us)?,
        released_us: us_after(&lines[3], sent_us)?,
    };
    if closed.closed_us < 0 {
        return Err("the window closed before the input".into());
    }
    Ok(closed)
}

/// 4 つの閉じ方を順に、頼まれた回数ずつ行い、結果を残す。
pub fn ways_run(name: &'static str) {
    let Some((rounds, _lock)) = gate(name) else {
        return;
    };
    // 窓の矩形と画面の写しの座標を、どちらも物理の画素にそろえる。
    per_monitor();
    let mut rec = Records::new(FOLDER, name);
    let does = "close the text window in four ways";
    let run = with_areka(&mut rec, does, rounds, |rec, child, _| {
        wait_boot_talk(&child.run)?;
        for round in 1..=rounds {
            for way in WAYS {
                let closed = close_once(rec, &mut child.run, way)
                    .map_err(|reason| format!("round {round}: {way:?}: {reason}"))?;
                rec.add(format!(
                    "round {round}: way={way:?} closed_ms={:.1} released_ms={:.1}",
                    closed.closed_us as f64 / 1000.0,
                    closed.released_us as f64 / 1000.0
                ));
            }
        }
        Ok(())
    });
    match run {
        Ok(()) => rec.add(format!("result: passed, released after all of {WAYS:?}")),
        Err(reason) => {
            rec.add(format!("result: failed: {reason}"));
            panic!("{name}: {reason}");
        }
    }
}

fn close_once(rec: &mut Records, run: &mut Run, way: Way) -> Result<Closed, String> {
    let before = lines_with(run, TEXT_WINDOW).len();
    let released = lines_with(run, RELEASED).len();
    let window = open_readme(run, Place::UpperRight)?;
    bring_front(&window)?;
    let sent_us = match way {
        Way::TitleBar => {
            let at = caption_point(&window, 30);
            mouse(0, at.0, at.1);
            sleep(KEY_GAP);
            picture(rec, "title-bar", window.rect);
            in_front(&window)?;
            click(window.h, at, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)?
        }
        Way::AltF4 => {
            in_front(&window)?;
            let sent_us = now_us();
            press(&[
                (VK_MENU, false),
                (VK_F4, false),
                (VK_F4, true),
                (VK_MENU, true),
            ]);
            sent_us
        }
        Way::Esc => {
            in_front(&window)?;
            let sent_us = now_us();
            tap(VK_ESCAPE);
            sent_us
        }
        Way::Taskbar => {
            in_front(&window)?;
            let sent = by_taskbar(rec, &window);
            // 開いたままのメニューは、この窓のプロセスの物である。
            if sent.is_err() && owner(foreground() as HWND) == owner(window.h) {
                tap(VK_ESCAPE);
            }
            park_cursor(trial_point().1);
            sent?
        }
    };
    wait_released(run, released)?;
    judge_close(&lines_with(run, TEXT_WINDOW).split_off(before), sent_us)
}

/// 主の画面で、開いた窓を寄せる所。
#[derive(Clone, Copy)]
pub enum Place {
    UpperRight,
    /// 左の端。右に立つキャラクターとバルーン、左上に出る帯のどちらにも重ならない。
    Left,
}

/// 説明書の窓を開き、`place` へ寄せる。
pub fn open_readme(run: &mut Run, place: Place) -> Result<Win, String> {
    let pid = run.pid();
    let shown = || titled(pid, &README).filter(|w| w.visible);
    let opened = lines_with(run, README.opened).len();
    park_cursor(trial_point().1);
    play(run, README.script)?;
    record(run, README.opened, opened)?;
    wait_until("showing the window", || Ok(shown()))?;
    sleep(OPEN_FOR);
    let window = shown().ok_or("the window closed by itself")?;
    move_to(&window, place)?;
    shown().ok_or_else(|| "the window closed by itself".into())
}

/// 手放した記録が `released` 件を超え、窓が消えるまで待つ。
pub fn wait_released(run: &Run, released: usize) -> Result<(), String> {
    let secs = PACE.after_close.as_secs();
    wait_new(run, RELEASED, released, secs)
        .ok_or_else(|| format!("no new record {RELEASED} in {secs} s"))?;
    wait_until("closing the window", || {
        Ok(titled(run.pid(), &README).is_none().then_some(()))
    })
}

/// タスクバーのボタンに乗せて窓ごとの見本を出し、この窓の見本を右クリックして「閉じる」を選ぶ。
///
/// ボタンは実行ファイルの場所で選ぶので、見本に出るのは、この走りの areka の窓だけである。
fn by_taskbar(rec: &mut Records, window: &Win) -> Result<i64, String> {
    let px = |dip: i32| px(window, dip);
    let (bar, [left, top, right, bottom]) = taskbar()?;
    let id = format!("Appid: {}", env!("CARGO_BIN_EXE_areka"));
    let row = (top + bottom) / 2;
    let button = find(rec, "button", &id, [left, row, right, row + 1])?;
    top_at(bar, button)?;
    glide((button.0, button.1 - px(100)), button);
    let above = button.1 - px(70);
    let above = [button.0 - px(400), above, button.0 + px(400), above + 1];
    let preview = find(rec, "preview", &window.title, above)?;
    glide(button, preview);
    picture(rec, "taskbar-preview", around(preview, px(350)));
    let flyout = window_at(preview, owner(bar), may_be_preview)?;
    click(flyout, preview, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)?;
    // メニューは右クリックした点に角を付けて開くので、その左右の列だけを見れば足りる。
    let (x, y) = preview;
    let columns = [x - 40, y - px(190), x + 41, y + px(190)];
    let item = find(rec, "item", CLOSE_ITEM, columns)?;
    mouse(0, item.0, item.1);
    sleep(KEY_GAP);
    picture(rec, "taskbar-menu", around(item, px(350)));
    // 見本の右クリックで出るのは、説明書の窓が自分で出すシステムメニューである。
    let menu = window_at(item, owner(window.h), |class| class == MENU_CLASS)?;
    click(menu, item, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
}

fn around((x, y): (i32, i32), reach: i32) -> [i32; 4] {
    [x - reach, y - reach, x + reach, y + reach]
}

/// カーソルを、手で動かしたときのように少しずつ動かす。
fn glide(from: (i32, i32), to: (i32, i32)) {
    for step in 0..=GLIDE_STEPS {
        let on_way = |from: i32, to: i32| from + (to - from) * step / GLIDE_STEPS;
        mouse(0, on_way(from.0, to.0), on_way(from.1, to.1));
        sleep(GLIDE_GAP);
    }
}

/// `rect` の中で、名の合う部品がいちばん手前に見えている点。無ければ、そこに在った物の一覧を残す。
fn find(rec: &mut Records, what: &str, name: &str, rect: [i32; 4]) -> Result<(i32, i32), String> {
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(r"tests\window_reopen_real_run\shell_find.ps1");
    let begun = Instant::now();
    let out = Command::new("pwsh")
        .args(["-NoProfile", "-File"])
        .arg(script)
        .args([what, name])
        .args(rect.map(|v| v.to_string()))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("pwsh: {:?}", e.kind()))?;
    let took = begun.elapsed().as_millis();
    let answer = String::from_utf8_lossy(&out.stdout);
    let first = answer.lines().next().unwrap_or_default();
    if let Some(at) = found(first) {
        rec.add(format!("taskbar {what}: {},{} in {took} ms", at.0, at.1));
        return Ok(at);
    }
    rec.save(&format!("{what}.txt"), &answer);
    let error = String::from_utf8_lossy(&out.stderr);
    Err(ascii(&format!(
        "taskbar {what}: {first} in {took} ms {}",
        error.trim()
    )))
}

/// `ok <x> <y>` を読む。
fn found(line: &str) -> Option<(i32, i32)> {
    let (x, y) = line.strip_prefix("ok ")?.split_once(' ')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

/// 題名の帯の、右の端から `from_right`（拡大率 100% の画素）の点。
fn caption_point(window: &Win, from_right: i32) -> (i32, i32) {
    (
        window.rect[2] - px(window, from_right),
        window.rect[1] + px(window, 16),
    )
}

/// 拡大率 100% の画素の数を、窓の画面の画素の数にする。
pub fn px(window: &Win, dip: i32) -> i32 {
    // SAFETY: 値だけを返す照会。窓が無効なら 0 を返すだけ。
    dip * unsafe { GetDpiForWindow(window.h) } as i32 / 96
}

/// 窓を `place` へ寄せる。開く場所は毎回ずれ、題名の帯がほかの窓の下に隠れることがある。
fn move_to(window: &Win, place: Place) -> Result<(), String> {
    let work = trial_point().1;
    let (x, y) = match place {
        Place::UpperRight => (work[2] - (window.rect[2] - window.rect[0]), work[1] + 20),
        // 窓の矩形の左の端は、見えない枠である。
        Place::Left => (work[0] - px(window, 6), work[1] + px(window, 40)),
    };
    let flags = (SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) as u32;
    // SAFETY: 列挙した窓へ値だけを渡す。窓が消えていれば失敗が返るだけ。
    let moved = unsafe { SetWindowPos(window.h, HWND_TOP, x, y, 0, 0, flags) };
    if !moved.as_bool() {
        return Err("the window was not moved".into());
    }
    sleep(OPEN_FOR);
    Ok(())
}

/// 前面でなければ、題名の帯の何も無い所を押して前へ出す。
pub fn bring_front(window: &Win) -> Result<(), String> {
    if in_front(window).is_err() {
        // 手前に出たままの、ほかの窓が帯の一部を隠すことがある。左の題と右の 3 つのボタンは避ける。
        let at = (160..=520)
            .step_by(30)
            .map(|x| caption_point(window, x))
            .find(|at| top_window(*at) == window.h)
            .unwrap_or(caption_point(window, 160));
        click(window.h, at, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)?;
        sleep(OPEN_FOR);
    }
    in_front(window)
}

pub fn in_front(window: &Win) -> Result<(), String> {
    if foreground() == window.h as isize {
        Ok(())
    } else {
        Err("another window is in front".into())
    }
}

/// その点の最上位の窓。無ければ null。
fn top_window((x, y): (i32, i32)) -> HWND {
    // SAFETY: POINT を値で渡す照会と、値だけを返す照会。窓が無ければ null を返すだけ。
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT as u32) }
}

/// その点の最上位の窓が `window` か。違えば、押すと別の窓に当たる。
fn top_at(window: HWND, at: (i32, i32)) -> Result<(), String> {
    let top = top_window(at);
    if top == window {
        Ok(())
    } else {
        Err(format!(
            "another window ({top:?} {}) is at {},{}",
            class_of(top),
            at.0,
            at.1
        ))
    }
}

/// その点の最上位の窓が、`process` の窓で、クラスが `wanted` に合えば、その窓。
///
/// 窓そのものに聞く。見本の窓は、窓の列挙（`EnumWindows`）には出ない。
fn window_at(at: (i32, i32), process: u32, wanted: impl Fn(&str) -> bool) -> Result<HWND, String> {
    let top = top_window(at);
    let (found, class) = (owner(top), class_of(top));
    if found == process && wanted(&class) {
        Ok(top)
    } else {
        Err(format!(
            "the window at {},{} is {top:?} {class} of process {found}, not of {process}",
            at.0, at.1
        ))
    }
}

/// タスクバーのプロセスは、タスクバー・デスクトップ・フォルダーの窓も持つ。
fn may_be_preview(class: &str) -> bool {
    !["", "Shell_TrayWnd", "Progman", "WorkerW", "CabinetWClass"].contains(&class)
}

/// 窓のクラス（窓が無効なら空）。
pub fn class_of(h: HWND) -> String {
    let mut class = [0u16; 256];
    // SAFETY: class はローカルの配列で、長さも渡す。窓が無効なら 0 を返すだけ。
    let n = unsafe {
        GetClassNameW(
            h,
            windows_core::PWSTR(class.as_mut_ptr()),
            class.len() as i32,
        )
    };
    String::from_utf16_lossy(&class[..n.max(0) as usize])
}

/// 点が `window` に当たることを確かめて押す。押す直前の時刻を返す。
pub fn click(window: HWND, (x, y): (i32, i32), down: i32, up: i32) -> Result<i64, String> {
    mouse(0, x, y);
    sleep(KEY_GAP);
    top_at(window, (x, y))?;
    let sent_us = now_us();
    if mouse(down, x, y) + mouse(up, x, y) == 2 {
        Ok(sent_us)
    } else {
        Err("the click was not sent".into())
    }
}

/// 主の画面のタスクバーの窓と、その矩形。
fn taskbar() -> Result<(HWND, [i32; 4]), String> {
    // SAFETY: 定数の文字列を渡す照会。無ければ null を返すだけ。
    let bar = unsafe {
        FindWindowW(
            windows_core::w!("Shell_TrayWnd"),
            windows_core::PCWSTR::null(),
        )
    };
    windows_of(owner(bar))
        .into_iter()
        .find(|w| w.h == bar)
        .map(|w| (bar, w.rect))
        .ok_or_else(|| "no taskbar".into())
}

/// 窓を持つプロセスの id（窓が無効なら 0）。
fn owner(h: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: pid はローカルの u32 で、そこへ書くだけ。窓が無効なら 0 のまま。
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    pid
}

#[test]
fn a_window_closed_by_the_input_and_released_passes() {
    let judged = judge_close(
        &log("requested@-600 opened@-500 closed@30 released@31"),
        SENT_US,
    );
    assert_eq!(
        judged,
        Ok(Closed {
            closed_us: 30_000,
            released_us: 31_000
        })
    );
}

#[test]
fn a_close_that_keeps_the_description_or_comes_before_the_input_fails() {
    for events in [
        "requested@-600 opened@-500 closed@30",
        "requested@-600 opened@-500 closed@30 requested@31 opened@60",
        "requested@-600 opened@-500 closed@-30 released@-29",
    ] {
        assert!(judge_close(&log(events), SENT_US).is_err(), "{events}");
    }
}

#[test]
fn only_a_full_answer_gives_a_point_to_click() {
    assert_eq!(found("ok 2061 1752"), Some((2061, 1752)));
    for bad in ["", "ok 2061", "error no item", "ok 1 2 3"] {
        assert_eq!(found(bad), None, "{bad}");
    }
}

#[test]
fn the_taskbar_the_desktop_and_folder_windows_are_no_previews() {
    assert!(may_be_preview("XamlExplorerHostIslandWindow"));
    for class in ["", "Shell_TrayWnd", "Progman", "WorkerW", "CabinetWClass"] {
        assert!(!may_be_preview(class), "{class}");
    }
}
