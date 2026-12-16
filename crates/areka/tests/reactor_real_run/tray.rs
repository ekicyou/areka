//! 筋書き `tray` で、通知領域のアイコンの右クリックの前面・メニューの開く位置・届く知らせを実機で測る走り。
//!
//! 点ごとの答えを 1 行（`<点の名> <欄>=<値> ... answer=<答え>`）にして `target\reactor-tray\<走り>.txt` へ書く。
//! 答えは `met`・`not_met`・`unmeasured(<理由>)`・`recorded`（数・順・長さ・矩形を残すだけの点）。
//! 新しいアイコンは Windows 11 が隠れているインジケーター（時計の左の `^`）に入れる。開き方は、アイコンの矩形が
//! 開いたインジケーターの中に入るまで、タスクバーの上の矩形（閉じている間は `^` の矩形が返る）を左クリック、
//! 開いているのに外なら Escape、どちらでもなければ Win+B で通知領域へ移って Enter、を数回まで繰り返す。
//! キーボードは、Win+B で通知領域へ移って Enter を送り、インジケーターが開いてアイコンがその中に見えたときだけ、
//! 矢印でアイコンまで進んでから送る（焦点がすでにアイコンに在ると、その Enter がアイコンに当たることがある）。
//! 選んだのが別のアプリのアイコンだと Enter はそれを起こすので、Shift+F10 の知らせで選びを確かめてから Enter を送る。
//! 子の出力の全部は `target\reactor-tray\<走り>-child.log` に残す。
//! 測ることが目的なので答えが外れても落とさず、子が起きない・受ける窓やアイコンが無いときだけ落とす。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant};

use real_run_kit::Run;
use windows_core::{PCWSTR, PWSTR, w};

use super::{
    CLOSED, FAILURES, OPENED, OUTCOME, RUST_LOG, assert_started_present, field_u64, spawn_trial,
};
use crate::bindings::{
    FindWindowW, GetClassNameW, GetMonitorInfoW, GetWindowRect, HWND, IsWindowVisible,
    MONITOR_DEFAULTTONULL, MONITORINFO, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MonitorFromPoint, NOTIFYICONIDENTIFIER, POINT, RECT, Shell_NotifyIconGetRect, VK_DOWN,
    VK_ESCAPE, VK_F10, VK_LWIN, VK_RETURN, VK_RIGHT, VK_SHIFT,
};
use crate::common::{lines_with, mouse, per_monitor, wait_new};
use crate::desktop::{
    DESK, HOST_CLASS, KEY_GAP, NOTIFY_ICON_TITLE, Records, click, field_text, foreground,
    gate_closed, park_cursor, press, rect_of, tap, trial_point, wait_line, windows_of,
};
use crate::probe::{close_window, spawn_other_window, verdict};

const OUT_DIR: &str = "reactor-tray";
const DELAY_MS: u64 = 1500;
const ANSWER_SECS: u64 = 3;
const SETTLE: Duration = Duration::from_millis(600);
const REVEAL_TRIES: usize = 4;

const NOTICE: &str = "event=\"reactor_trial_notice\"";
const MENU_NOTICE: &str = "icon menu notice";
const ACTIVATE_NOTICE: &str = "icon activated notice";
const DUE: &str = "event=\"reactor_trial_tray_due\"";
const ICON_SHOWN: &str = "event=\"tray_icon_shown\"";
const UPSTREAM_HIDDEN: &str = "event=\"tray_upstream_hidden\"";
const RECEIVER_MISSING: &str = "event=\"tray_receiver_missing\"";
const RELEASED: &str = "held foreground released";

/// 上流（`windows-reactor`）のアイコンの番号。
const UPSTREAM_UID: u32 = 1;
const TASKBAR_CLASS: PCWSTR = w!("Shell_TrayWnd");
/// 隠れているインジケーターの窓のクラス（Windows 11 の XAML の窓と、前の版の窓）。
const OVERFLOW_CLASSES: [PCWSTR; 2] = [
    w!("TopLevelWindowForOverflowXamlIsland"),
    w!("NotifyIconOverflowWindow"),
];
const KEY_B: i32 = b'B' as i32;

fn center(r: [i32; 4]) -> (i32, i32) {
    ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)
}

fn contains(area: [i32; 4], (x, y): (i32, i32)) -> bool {
    x >= area[0] && x < area[2] && y >= area[1] && y < area[3]
}

fn inside(r: [i32; 4], area: [i32; 4]) -> bool {
    r[0] >= area[0] && r[1] >= area[1] && r[2] <= area[2] && r[3] <= area[3]
}

/// アイコンの中ほどが開いたインジケーターの中か、タスクバーの上か。どちらでもなければ押せない。
fn placement(
    icon: Option<[i32; 4]>,
    overflow: Option<[i32; 4]>,
    taskbar: Option<[i32; 4]>,
) -> Option<&'static str> {
    let at = center(icon?);
    if overflow.is_some_and(|o| contains(o, at)) {
        Some("overflow")
    } else if taskbar.is_some_and(|t| contains(t, at)) {
        Some("taskbar")
    } else {
        None
    }
}

/// インジケーターを開く次の一手。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reveal {
    Ready,
    LeftClick,
    Escape,
    WinB,
}

/// 閉じたまま押しても開かなかったタスクバーの上の矩形は、`^` でなくアイコンそのもの。
fn reveal_step(place: Option<&str>, overflow_open: bool, clicked_while_closed: bool) -> Reveal {
    match place {
        Some("overflow") => Reveal::Ready,
        Some("taskbar") if !overflow_open && clicked_while_closed => Reveal::Ready,
        Some("taskbar") => Reveal::LeftClick,
        _ if overflow_open => Reveal::Escape,
        _ => Reveal::WinB,
    }
}

/// インジケーターの左上の升からアイコンまでの（下, 右）の矢印の数。
fn grid_steps(icon: [i32; 4], area: [i32; 4]) -> (u32, u32) {
    // The overflow lays icons out in icon-sized cells after a margin narrower than one cell.
    let (w, h) = ((icon[2] - icon[0]).max(1), (icon[3] - icon[1]).max(1));
    (
        ((icon[1] - area[1]).max(0) / h) as u32,
        ((icon[0] - area[0]).max(0) / w) as u32,
    )
}

/// `<name>=` の値を数として読む（前に空白のある欄だけ）。
fn field_i32(line: &str, name: &str) -> Option<i32> {
    field_text(line, &format!(" {name}"))?.parse().ok()
}

/// 筋書きが取り出した知らせの種類を届いた順に。
fn notice_kinds(run: &Run) -> Vec<String> {
    lines_with(run, NOTICE)
        .iter()
        .filter_map(|l| field_text(l, "kind").map(|k| k.trim_matches('"').to_owned()))
        .collect()
}

fn outcome_word(line: Option<&str>) -> String {
    line.and_then(|l| field_text(l, "outcome"))
        .map_or("none".into(), |w| w.trim_matches('"').to_owned())
}

/// 受ける窓とアイコンの番号から位置を問い合わせる（返らない・空の矩形は None）。
fn icon_rect(receiver: isize, uid: u32) -> Option<[i32; 4]> {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: receiver as HWND,
        uID: uid,
        ..Default::default()
    };
    let mut r = RECT::default();
    // SAFETY: id と r はローカルの値で呼び出しのあいだ生きる。窓が無効なら失敗を返すだけ。
    let hr = unsafe { Shell_NotifyIconGetRect(&id, &mut r) };
    (hr.is_ok() && r.right > r.left && r.bottom > r.top)
        .then_some([r.left, r.top, r.right, r.bottom])
}

fn class_of(h: isize) -> String {
    let mut class = [0u16; 256];
    // SAFETY: class はローカルの配列で、長さはスライスから渡る。窓が無効なら 0 を返すだけ。
    let n = unsafe { GetClassNameW(h as HWND, PWSTR(class.as_mut_ptr()), class.len() as i32) }
        .max(0) as usize;
    String::from_utf16_lossy(&class[..n])
}

/// そのクラスの最上位の窓が見えていれば、その矩形。
fn shown_window(class: PCWSTR) -> Option<[i32; 4]> {
    // SAFETY: クラス名は 'static の w! 文字列で、題は渡さない。
    let h = unsafe { FindWindowW(class, PCWSTR::null()) };
    // SAFETY: 値だけを返す照会。
    if h.is_null() || !unsafe { IsWindowVisible(h) }.as_bool() {
        return None;
    }
    let mut r = RECT::default();
    // SAFETY: r はローカルの RECT で、そこへ書くだけ。
    unsafe { GetWindowRect(h, &mut r) }
        .as_bool()
        .then_some([r.left, r.top, r.right, r.bottom])
}

fn overflow() -> Option<[i32; 4]> {
    OVERFLOW_CLASSES.iter().find_map(|&c| shown_window(c))
}

/// 点を含むモニタの作業域。
fn work_area_at((x, y): (i32, i32)) -> Option<[i32; 4]> {
    // SAFETY: POINT を値で渡す照会。
    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL as u32) };
    if monitor.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info はローカルの MONITORINFO で、cbSize を埋めてから渡す。
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .as_bool()
        .then(|| {
            let w = info.rcWork;
            [w.left, w.top, w.right, w.bottom]
        })
}

/// 子を起こしてからの、上流のアイコンの位置が返った回の時刻。
#[derive(Debug, Default)]
struct UpstreamSeen {
    receiver_ms: Option<u128>,
    polls: u32,
    first_ms: Option<u128>,
    last_ms: Option<u128>,
    first_rect: Option<[i32; 4]>,
}

/// 子の受ける窓が出るのを待ち、そこから止めの旗まで上流のアイコンの位置を問い合わせ続ける。
fn watch_upstream(pid: u32, began: Instant, stop: Arc<AtomicBool>) -> JoinHandle<UpstreamSeen> {
    std::thread::spawn(move || {
        per_monitor();
        let mut seen = UpstreamSeen::default();
        let mut receiver = None;
        while !stop.load(Ordering::Relaxed) {
            let Some(h) = receiver else {
                receiver = windows_of(pid)
                    .iter()
                    .find(|w| w.title == NOTIFY_ICON_TITLE)
                    .map(|w| w.h as isize);
                match receiver {
                    Some(_) => seen.receiver_ms = Some(began.elapsed().as_millis()),
                    None => sleep(Duration::from_millis(1)),
                }
                continue;
            };
            seen.polls += 1;
            if let Some(r) = icon_rect(h, UPSTREAM_UID) {
                let at = began.elapsed().as_millis();
                seen.first_ms.get_or_insert(at);
                seen.first_rect.get_or_insert(r);
                seen.last_ms = Some(at);
            }
        }
        seen
    })
}

/// 筋書き `tray` の子 1 回（受ける窓・土台の窓・アイコンの番号）。
struct Tray {
    run: Run,
    receiver: isize,
    host: isize,
    uid: u32,
}

impl Tray {
    /// 子を起こし、起こした直後から上流のアイコンを見張り、受ける窓と上流のアイコンの答えを残す。
    fn start(rec: &mut Records, then: &str) -> Tray {
        let began = Instant::now();
        let run = spawn_trial(&format!("tray:{DELAY_MS},{then}"), true, RUST_LOG);
        let stop = Arc::new(AtomicBool::new(false));
        let watcher = watch_upstream(run.pid(), began, Arc::clone(&stop));
        assert_started_present(&run);
        let shown = wait_line(&run, ICON_SHOWN, 0);
        let hidden = wait_new(&run, UPSTREAM_HIDDEN, 0, ANSWER_SECS);
        sleep(SETTLE);
        stop.store(true, Ordering::Relaxed);
        let seen = watcher.join().expect("上流のアイコンの見張りが落ちた");

        let all = run.output();
        let wins = windows_of(run.pid());
        let receivers: Vec<isize> = wins
            .iter()
            .filter(|w| w.title == NOTIFY_ICON_TITLE)
            .map(|w| w.h as isize)
            .collect();
        let missing = all.contains(RECEIVER_MISSING);
        rec.add(format!(
            "receiver count={} missing_logged={missing} answer={}",
            receivers.len(),
            verdict(receivers.len() == 1 && !missing)
        ));
        let receiver = *receivers
            .first()
            .unwrap_or_else(|| panic!("受ける窓（{NOTIFY_ICON_TITLE}）が無い。\n{all}"));
        let host = wins
            .iter()
            .find(|w| w.class == HOST_CLASS)
            .map(|w| w.h as isize)
            .unwrap_or_else(|| panic!("土台の窓（{HOST_CLASS}）が無い。\n{all}"));
        let uid = field_u64(&shown, "uid").unwrap_or_else(|| panic!("番号が無い: {shown}")) as u32;

        let upstream_now = icon_rect(receiver, UPSTREAM_UID);
        rec.add(format!(
            "upstream_hidden logged={} rect_now={upstream_now:?} answer={}",
            hidden.is_some(),
            verdict(hidden.is_some() && upstream_now.is_none())
        ));
        let visible_ms = seen.first_ms.zip(seen.last_ms).map(|(f, l)| l - f);
        rec.add(format!(
            "upstream_visible receiver_ms={:?} polls={} first_ms={:?} last_ms={:?} first_rect={:?} visible_ms={visible_ms:?} answer=recorded",
            seen.receiver_ms, seen.polls, seen.first_ms, seen.last_ms, seen.first_rect
        ));
        rec.add(format!("# uid={uid} receiver={receiver:#x} host={host:#x}"));
        Tray {
            run,
            receiver,
            host,
            uid,
        }
    }

    /// 隠れているインジケーターを開き、アイコンの矩形と押す点を残す。押せなければ None。
    fn reveal(&self, rec: &mut Records) -> Option<(i32, i32)> {
        let taskbar = shown_window(TASKBAR_CLASS);
        let mut steps = Vec::new();
        let mut clicked_while_closed = false;
        for _ in 0..REVEAL_TRIES {
            let shown = overflow();
            let rect = icon_rect(self.receiver, self.uid);
            let place = placement(rect, shown, taskbar);
            let step = reveal_step(place, shown.is_some(), clicked_while_closed);
            steps.push(format!("{step:?}@{rect:?}"));
            clicked_while_closed = false;
            match step {
                Reveal::Ready => {
                    rec.add(format!(
                        "position taskbar={taskbar:?} overflow={shown:?} rect={rect:?} place={} steps={steps:?} answer=recorded",
                        place.unwrap_or("none")
                    ));
                    return rect.map(center);
                }
                Reveal::LeftClick => {
                    let (x, y) = center(rect.expect("a placed icon has a rect"));
                    click(x, y);
                    clicked_while_closed = shown.is_none();
                }
                Reveal::Escape => tap(VK_ESCAPE),
                Reveal::WinB => {
                    press(&[
                        (VK_LWIN, false),
                        (KEY_B, false),
                        (KEY_B, true),
                        (VK_LWIN, true),
                    ]);
                    tap(VK_RETURN);
                }
            }
            sleep(SETTLE);
        }
        rec.add(format!(
            "position taskbar={taskbar:?} steps={steps:?} answer=unmeasured(icon_not_reachable)"
        ));
        None
    }

    fn right_click(&self, (x, y): (i32, i32)) {
        mouse(0, x, y);
        sleep(KEY_GAP);
        mouse(MOUSEEVENTF_RIGHTDOWN, x, y);
        mouse(MOUSEEVENTF_RIGHTUP, x, y);
    }

    /// `count` 件目の右クリックの知らせを待ち、その時点の前面が土台の窓かを残す。
    fn foreground_at_notice(&self, rec: &mut Records, label: &str, count: usize) -> Option<String> {
        let notice = wait_new(&self.run, MENU_NOTICE, count, ANSWER_SECS);
        let fg = foreground();
        let answer = match &notice {
            Some(_) => verdict(fg == self.host).to_owned(),
            None => "unmeasured(no_notice)".into(),
        };
        rec.add(format!(
            "{label}_foreground_at_notice notice={notice:?} fg_class={} answer={answer}",
            class_of(fg)
        ));
        notice
    }

    /// 開いたメニューの矩形が、知らせの点のモニタの作業域の内かを残す。
    fn record_open(
        &self,
        rec: &mut Records,
        label: &str,
        notice: Option<&str>,
        opened: Option<&str>,
    ) {
        let Some(opened) = opened else {
            rec.add(format!("{label}_open opened=false answer=not_met"));
            return;
        };
        let point = notice.and_then(|n| Some((field_i32(n, "x")?, field_i32(n, "y")?)));
        let rect = rect_of(opened);
        let work = point.and_then(work_area_at);
        let answer = match rect.zip(work) {
            Some((r, w)) => verdict(inside(r, w)).to_owned(),
            None => "unmeasured(no_rect)".into(),
        };
        rec.add(format!(
            "{label}_open point={point:?} rect={rect:?} work={work:?} icon={:?} foreground_taken={:?} answer={answer}",
            icon_rect(self.receiver, self.uid),
            field_text(opened, "foreground_taken"),
        ));
    }

    /// Win+B で通知領域へ移り、Enter で開いたインジケーターの中を矢印でアイコンまで進む。進めなければ偽。
    fn select_by_keys(&self, rec: &mut Records, label: &str) -> bool {
        if overflow().is_some() {
            tap(VK_ESCAPE);
            sleep(SETTLE);
        }
        press(&[
            (VK_LWIN, false),
            (KEY_B, false),
            (KEY_B, true),
            (VK_LWIN, true),
        ]);
        tap(VK_RETURN);
        sleep(SETTLE);
        let shown = overflow();
        let rect = icon_rect(self.receiver, self.uid);
        let steps = shown
            .zip(rect)
            .filter(|&(o, r)| contains(o, center(r)))
            .map(|(o, r)| grid_steps(r, o));
        rec.add(format!(
            "# {label}_select overflow={shown:?} rect={rect:?} steps={steps:?}"
        ));
        let Some((down, right)) = steps else {
            return false;
        };
        (0..down).for_each(|_| tap(VK_DOWN));
        (0..right).for_each(|_| tap(VK_RIGHT));
        true
    }

    /// 矢印で選んで Shift+F10、届いたら選び直して Enter を送り、届く知らせと開いたメニューを残す。`opened` は今までに開いた数。
    fn keyboard(&self, rec: &mut Records, opened: usize) {
        let menus = lines_with(&self.run, MENU_NOTICE).len();
        if !self.select_by_keys(rec, "shift_f10") {
            rec.add("keys_open answer=unmeasured(icon_not_selected)".into());
            rec.add("enter answer=unmeasured(icon_not_selected)".into());
            return;
        }
        press(&[
            (VK_SHIFT, false),
            (VK_F10, false),
            (VK_F10, true),
            (VK_SHIFT, true),
        ]);
        let notice = self.foreground_at_notice(rec, "keys", menus);
        let line = wait_new(&self.run, OPENED, opened, DELAY_MS / 1000 + ANSWER_SECS);
        self.record_open(rec, "keys", notice.as_deref(), line.as_deref());
        if line.is_some() {
            tap(VK_ESCAPE);
            let out = wait_new(&self.run, OUTCOME, opened, ANSWER_SECS);
            let word = outcome_word(out.as_deref());
            rec.add(format!(
                "keys_escape outcome={word} answer={}",
                verdict(word == "dismissed")
            ));
        }
        if notice.is_none() {
            // The keys may have selected another application's icon, which Enter would start.
            tap(VK_ESCAPE);
            rec.add("enter answer=unmeasured(selection_unconfirmed)".into());
            return;
        }

        let activates = lines_with(&self.run, ACTIVATE_NOTICE).len();
        let menus = lines_with(&self.run, MENU_NOTICE).len();
        if !self.select_by_keys(rec, "enter") {
            rec.add("enter answer=unmeasured(icon_not_selected)".into());
            return;
        }
        tap(VK_RETURN);
        sleep(Duration::from_secs(1));
        let enter = lines_with(&self.run, ACTIVATE_NOTICE).len() - activates;
        let menu = lines_with(&self.run, MENU_NOTICE).len() - menus;
        rec.add(format!(
            "enter activate_notices={enter} menu_notices={menu} answer={}",
            if enter > 0 {
                "recorded"
            } else {
                "unmeasured(no_notice)"
            }
        ));
        if overflow().is_some() {
            tap(VK_ESCAPE);
        }
    }

    /// 開いていればインジケーターを閉じ、子を閉じ、止めた後にアイコンが残っていないかと失敗の記録を残す。
    fn end(mut self, rec: &mut Records) {
        rec.add(format!(
            "notices order={:?} answer=recorded",
            notice_kinds(&self.run)
        ));
        if overflow().is_some() {
            tap(VK_ESCAPE);
        }
        let ended = self.run.close();
        let left = (
            icon_rect(self.receiver, self.uid),
            icon_rect(self.receiver, UPSTREAM_UID),
        );
        rec.add(format!(
            "after_stop icon={:?} upstream={:?} answer={}",
            left.0,
            left.1,
            verdict(left == (None, None))
        ));
        let all = self.run.output();
        rec.save("child.log", &all);
        let failures: Vec<&str> = FAILURES
            .iter()
            .filter(|f| all.contains(**f))
            .copied()
            .collect();
        rec.add(format!(
            "# end exit={:?} by={:?} failures={failures:?}",
            ended.status.code(),
            ended.by
        ));
    }
}

#[test]
fn tray_right_click_and_keys_open_the_menu_and_an_outside_click_closes_it() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(OUT_DIR, "open");
    let (_, work) = trial_point();
    let other_rect = [work[0] + 40, work[1] + 40, work[0] + 400, work[1] + 260];
    // Outside clicks and stray keys land on this window, not on the developer's applications.
    let other = spawn_other_window(other_rect);
    park_cursor(work);
    let t = Tray::start(&mut rec, "open");
    let Some(at) = t.reveal(&mut rec) else {
        close_window(other);
        return t.end(&mut rec);
    };

    let menus = lines_with(&t.run, MENU_NOTICE).len();
    t.right_click(at);
    let notice = t.foreground_at_notice(&mut rec, "mouse", menus);
    let (mx, my) = center(work);
    for i in 1..=3 {
        mouse(0, mx + i * 40, my);
        sleep(Duration::from_millis(150));
    }
    rec.add("# moved the mouse 3 times while waiting".into());
    let opened = wait_new(&t.run, OPENED, 0, DELAY_MS / 1000 + ANSWER_SECS);
    t.record_open(&mut rec, "mouse", notice.as_deref(), opened.as_deref());

    if opened.is_some() {
        let (ox, oy) = center(other_rect);
        click(ox, oy);
        let out = wait_new(&t.run, OUTCOME, 0, ANSWER_SECS);
        let closed = wait_new(&t.run, CLOSED, 0, ANSWER_SECS);
        let word = outcome_word(out.as_deref());
        rec.add(format!(
            "outside_click outcome={word} foreground_restored={:?} answer={}",
            closed
                .as_deref()
                .and_then(|l| field_text(l, "foreground_restored")),
            verdict(word == "dismissed")
        ));
    } else {
        rec.add("outside_click answer=unmeasured(not_open)".into());
    }

    t.keyboard(&mut rec, usize::from(opened.is_some()));
    close_window(other);
    t.end(&mut rec);
}

#[test]
fn tray_release_gives_the_foreground_back_without_opening() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(OUT_DIR, "release");
    let (_, work) = trial_point();
    park_cursor(work);
    let t = Tray::start(&mut rec, "release");
    let Some(at) = t.reveal(&mut rec) else {
        return t.end(&mut rec);
    };

    let before = foreground();
    t.right_click(at);
    let notice = t.foreground_at_notice(&mut rec, "release", 0);
    let due = wait_new(&t.run, DUE, 0, DELAY_MS / 1000 + ANSWER_SECS);
    sleep(SETTLE);
    let after = foreground();
    let released = lines_with(&t.run, RELEASED);
    let opened = lines_with(&t.run, OPENED).len();
    let answer = if notice.is_none() {
        "unmeasured(no_notice)".to_owned()
    } else {
        verdict(due.is_some() && opened == 0 && after != t.host).to_owned()
    };
    rec.add(format!(
        "release due={} foreground_restored={:?} before_class={} after_class={} back_to_before={} opened={opened} answer={answer}",
        due.is_some(),
        released
            .first()
            .and_then(|l| field_text(l, "foreground_restored")),
        class_of(before),
        class_of(after),
        after == before
    ));
    t.end(&mut rec);
}

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tests;
