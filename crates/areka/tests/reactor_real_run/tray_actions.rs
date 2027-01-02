//! 本物の道で、通知領域のアイコンの右クリック・キーボード・左クリックと、見えない窓への閉鎖要求を実機で確かめる走り。
//!
//! 根と起こし方は増減の走り（親のファイル）と同じで、emo2 で起こし、MCP の `sakurascript` で emily4 を呼んで 2 体にする。
//! 答えの行の形と語も同じで、`target\reactor-tray\<走り>.txt` へ書き、子の出力の全部を `<走り>-child.log` に残す。
//!
//! - `actions`: emo2 のアイコンをマウスで右クリックして開き、走りが出した別の窓を押して閉じる。キーボード
//!   （Win+B → Enter → 矢印でアイコンまで → Shift+F10）でも同じに開いて閉じる。次に 2 体のアイコンを 1 つずつ
//!   左クリックし、押す前に別の窓を押して手前にしておき、押したゴーストの窓だけが別の窓より手前に出るかを見る。
//!   最後に `real-run-kit` の閉じ方（`/F` を付けない `taskkill`）で閉じ、どの窓に当たったかを残す。
//! - `close-host`・`close-receiver`: 土台の窓・受ける窓へ名指しの `WM_CLOSE` を 1 つ送り、窓が残り、2 体とも別れの
//!   握手をして終了コード 0 で終わり、アイコンが残らないか。
//! - `delay`: 根の emo2 の写しの辞書（`scripts\pasta\shiori\event\boot.lua`）に、項目名 `shellrootbutton.caption` の
//!   答えだけを上限 1 秒の内で遅らせる受け手を足す。返事を待つ間にマウスを動かしても、アイコンの右クリックから
//!   その項目名つきで開き、外を押して閉じるか。元の検体は直さない。
//!
//! 先に要るもの（i686 の仲介）と隠れているインジケーターの開き方は、親のファイルの頭に書いたとおり。

use std::thread::sleep;
use std::time::{Duration, Instant};

use real_run_kit::Run;
use windows_core::BOOL;

use super::{
    CLEAR_FAILURES, ICON_SHOWN, Icons, KEY_B, OUT_DIR, SETTLE, STEADY, STEADY_SECS, UPSTREAM_UID,
    center, contains, event_lines, icon_rect, overflow, quoted, stage_root, uid_of, wait_event,
};
use crate::bindings::{
    EnumWindows, HWND, LPARAM, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, PostMessageW, VK_DOWN,
    VK_ESCAPE, VK_F10, VK_LWIN, VK_RETURN, VK_RIGHT, VK_SHIFT, WM_CLOSE,
};
use crate::common::{lines_with, mouse, per_monitor, wait_new};
use crate::desktop::{
    DESK, HOST_CLASS, KEY_GAP, NOTIFY_ICON_TITLE, Records, Win, click, gate_closed, park_cursor,
    press, rect_of, tap, trial_point, windows_of,
};
use crate::probe::{
    body_bounds, close_window, patch_median, spawn_other_window, to_pixels, to_screen, verdict,
};
use crate::{CLOSED, FAILURES, OPENED, REQUESTED};

/// メニューの記録（`menu_dismissed`・`menu_resource_empty`）まで開ける。
pub(super) const ACTIONS_LOG: &str =
    "info,areka_reactor=debug,areka::reactor=debug,areka::menu=debug";
const ANSWER_SECS: u64 = 5;
const GHOSTS: usize = 2;
const DELAY_MS: u64 = 600;
const DELAYED_CAPTION: &str = "shellrootbutton.caption";
const DELAYED_LABEL: &str = "シェル（遅れて答えた）";
const EMO2_LUA: &str = r"ghost\emo2\ghost\master\scripts\pasta\shiori\event\boot.lua";

const CLICK: &str = "event=\"tray_icon_click\"";
const MENU_ACTION: &str = "action=\"menu\"";
const RAISE_ACTION: &str = "action=\"raise\"";
const SHOWN: &str = "event=\"menu_shown\"";
const DISMISSED: &str = "event=\"menu_dismissed\"";
const TRAY_ORIGIN: &str = "origin=\"tray_icon\"";
const UNANSWERED: &str = "event=\"menu_resource_query_unanswered\"";
const RESOURCE_FAILED: &str = "event=\"menu_resource_failed\"";
const EMPTY: &str = "event=\"menu_resource_empty\"";
const OS_CLOSE: &str = "event=\"os_close_request\"";
/// `close_all_handshake_begin` と `close_handshake_begin`（席ごとに 1 回）。
const HANDSHAKE: &str = "handshake_begin\"";
const FAREWELL: &str = "event=\"close_talk_start\"";
const SILENT: &str = "event=\"close_silent\"";

fn inside(r: [i32; 4], area: [i32; 4]) -> bool {
    r[0] >= area[0] && r[1] >= area[1] && r[2] <= area[2] && r[3] <= area[3]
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

/// アイコンから開いたメニューの答え。届いたクリックが無い・別のゴーストのものなら、押す所を外したので測れない。
fn open_answer(clicked: Option<&str>, ghost: &str, shown: bool, inside: bool) -> &'static str {
    match clicked {
        None => "unmeasured(no_notice)",
        Some(g) if g != ghost => "unmeasured(other_icon)",
        Some(_) => verdict(shown && inside),
    }
}

/// キャラクターとバルーンの窓（見えていて大きさが在り、土台のスレッドの窓・受ける窓でない）。
fn ghost_window(w: &Win, reactor_tid: Option<u32>) -> bool {
    w.visible
        && w.rect[2] > w.rect[0]
        && w.rect[3] > w.rect[1]
        && Some(w.tid) != reactor_tid
        && w.title != NOTIFY_ICON_TITLE
}

fn ghost_windows(pid: u32) -> Vec<isize> {
    let wins = windows_of(pid);
    let reactor = wins.iter().find(|w| w.class == HOST_CLASS).map(|w| w.tid);
    wins.iter()
        .filter(|w| ghost_window(w, reactor))
        .map(|w| w.h as isize)
        .collect()
}

/// 画面の全部の最上位の窓を重なりの順（手前から）に。
pub(super) fn z_order() -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: l は z_order の中で生きる Vec を指し、EnumWindows の間だけ使う。
        unsafe { &mut *(l as *mut Vec<isize>) }.push(h as isize);
        BOOL(1)
    }
    let mut out: Vec<isize> = Vec::new();
    // SAFETY: out は EnumWindows が戻るまで生きる。コールバックはそれを &mut で読む。
    let _ = unsafe { EnumWindows(Some(each), &raw mut out as LPARAM) };
    out
}

/// 重なりの順で `other` より手前に在る `ghosts` の窓。`other` が無ければ空。
fn in_front_of(z: &[isize], ghosts: &[isize], other: isize) -> Vec<isize> {
    let Some(at) = z.iter().position(|&h| h == other) else {
        return Vec::new();
    };
    z[..at]
        .iter()
        .copied()
        .filter(|h| ghosts.contains(h))
        .collect()
}

/// 1 体のアイコンの左クリックの答え。押す前にゴーストの窓が別の窓より手前なら測れない。
fn raise_answer(own_click: bool, before: usize, raised: usize, total: usize) -> &'static str {
    if before > 0 {
        "unmeasured(already_in_front)"
    } else {
        verdict(own_click && raised > 0 && raised < total)
    }
}

/// 2 体の左クリックで手前に出た窓が重ならず、合わせてゴーストの窓の全部か。
fn split_answer(a: &[isize], b: &[isize], all: &[isize]) -> &'static str {
    if a.is_empty() || b.is_empty() {
        return "unmeasured(no_raise)";
    }
    verdict(a.iter().all(|h| !b.contains(h)) && all.iter().all(|h| a.contains(h) || b.contains(h)))
}

/// 閉鎖要求の後に、全部の席が別れの握手をし、台詞を言えた席は言い（言えない席は黙って）、終了コード 0 で終わったか。
fn ended_all(
    ghosts: usize,
    handshakes: usize,
    farewells: usize,
    silent: usize,
    exit: Option<i32>,
) -> bool {
    handshakes == ghosts && farewells + silent == ghosts && exit == Some(0)
}

/// 受け手の表を返す行の前に、`id` の答えを `ms` だけ遅らせてから返す受け手を足した Lua の文。
fn with_delayed_caption(lua: &str, id: &str, ms: u64) -> Option<String> {
    let at = lua.rfind("return REG")?;
    Some(format!(
        "{}REG[\"{id}\"] = function(act)\n    local due = os.clock() + {}\n    while os.clock() < due do end\n    return \"{DELAYED_LABEL}\"\nend\n\n{}",
        &lua[..at],
        ms as f64 / 1000.0,
        &lua[at..]
    ))
}

/// `event` の行のうち `with` を含むものが `count` 本を超えるまで、答えを待つ長さだけ待つ（新しく出た最初の行）。
fn answer_line(run: &Run, event: &str, with: &str, count: usize) -> Option<String> {
    let until = Instant::now() + Duration::from_secs(ANSWER_SECS);
    loop {
        if let Some(line) = event_lines(run, event, with).into_iter().nth(count) {
            return Some(line);
        }
        if Instant::now() >= until {
            return None;
        }
        sleep(Duration::from_millis(50));
    }
}

fn win_b() {
    press(&[
        (VK_LWIN, false),
        (KEY_B, false),
        (KEY_B, true),
        (VK_LWIN, true),
    ]);
}

fn right_click((x, y): (i32, i32)) {
    mouse(0, x, y);
    sleep(KEY_GAP);
    mouse(MOUSEEVENTF_RIGHTDOWN, x, y);
    mouse(MOUSEEVENTF_RIGHTUP, x, y);
}

fn post_close(h: isize) -> bool {
    // SAFETY: h は列挙で得た子の窓のハンドルで、送るだけで中身は読まない。
    unsafe { PostMessageW(h as HWND, WM_CLOSE as u32, 0, 0) }.as_bool()
}

/// アイコンの左クリック 1 回で見たこと。
pub(super) struct LeftClick {
    /// クリックの知らせが届いたゴーストの名。
    pub(super) clicked: Option<String>,
    /// 押す前に別の窓より手前に在ったゴーストの窓の数。
    pub(super) before: usize,
    /// 押した後に別の窓より手前に出たゴーストの窓。
    pub(super) raised: Vec<isize>,
    /// ゴーストの窓の数。
    pub(super) total: usize,
}

impl Icons {
    /// emily4 を呼び、そのアイコンの番号を返す。
    pub(super) fn call_emily(&mut self, emo2: &str, emily: &str) -> u32 {
        let steady = lines_with(&self.run, STEADY).len();
        self.send(emo2, &format!(r"\0\![call,ghost,{emily}]\e"));
        let called = wait_event(&self.run, ICON_SHOWN, &format!("ghost=\"{emily}\""), 0)
            .unwrap_or_else(|| panic!("emily4 のアイコンが出なかった。\n{}", self.run.output()));
        let _ = wait_new(&self.run, STEADY, steady, STEADY_SECS);
        uid_of(&called).unwrap_or_else(|| panic!("番号が無い: {called}"))
    }

    /// インジケーターを開いてアイコンを押す。押せなければ偽。
    pub(super) fn press_icon(&mut self, label: &str, uid: u32, right: bool) -> bool {
        if !self.reveal(label, uid) {
            return false;
        }
        let Some(r) = icon_rect(self.receiver, uid) else {
            return false;
        };
        if right {
            right_click(center(r));
        } else {
            click(center(r).0, center(r).1);
        }
        true
    }

    /// Win+B で通知領域へ移り、Enter で開いたインジケーターの中を矢印でアイコンまで進む。進めなければ偽。
    pub(super) fn select_by_keys(&mut self, label: &str, uid: u32) -> bool {
        if overflow().is_some() {
            tap(VK_ESCAPE);
            sleep(SETTLE);
        }
        win_b();
        tap(VK_RETURN);
        sleep(SETTLE);
        let shown = overflow();
        let rect = icon_rect(self.receiver, uid);
        let steps = shown
            .zip(rect)
            .filter(|&(o, r)| contains(o, center(r)))
            .map(|(o, r)| grid_steps(r, o));
        self.rec.add(format!(
            "# {label}_select overflow={shown:?} rect={rect:?} steps={steps:?}"
        ));
        let Some((down, right)) = steps else {
            return false;
        };
        (0..down).for_each(|_| tap(VK_DOWN));
        (0..right).for_each(|_| tap(VK_RIGHT));
        true
    }

    /// `open` が押した時刻を返したら、`ghost` のメニューが作業域の内に開き、別の窓を押すと閉じるかを残す。
    /// 開いたら、押してから開いた記録を読むまでのミリ秒を返す。
    pub(super) fn menu_from_icon(
        &mut self,
        label: &str,
        ghost: &str,
        work: [i32; 4],
        open: impl FnOnce(&mut Self) -> Option<Instant>,
    ) -> Option<u128> {
        let clicks = event_lines(&self.run, CLICK, MENU_ACTION).len();
        let shown_before = event_lines(&self.run, SHOWN, TRAY_ORIGIN).len();
        let opened_before = lines_with(&self.run, OPENED).len();
        let dismissed_before = event_lines(&self.run, DISMISSED, TRAY_ORIGIN).len();
        let Some(pressed) = open(self) else {
            self.note(format!("{label}_open answer=unmeasured(icon_not_reached)"));
            return None;
        };
        let clicked = answer_line(&self.run, CLICK, MENU_ACTION, clicks);
        let shown = clicked
            .as_ref()
            .and_then(|_| answer_line(&self.run, SHOWN, TRAY_ORIGIN, shown_before));
        let elapsed = pressed.elapsed().as_millis();
        let opened = shown
            .as_ref()
            .and_then(|_| wait_new(&self.run, OPENED, opened_before, ANSWER_SECS));
        let rect = opened.as_deref().and_then(rect_of);
        // The opened rect is taken before WinUI moves the menu; judge where it settled instead.
        let settled = opened.as_ref().and_then(|_| {
            sleep(SETTLE);
            self.menu_rect()
        });
        let visible = settled.and_then(|r| self.visible_body(label, r));
        let ghost_clicked = clicked.as_deref().and_then(|l| quoted(l, "ghost"));
        let answer = open_answer(
            ghost_clicked,
            ghost,
            shown.is_some(),
            settled.is_some_and(|r| inside(r, work)) || visible.is_some_and(|v| inside(v, work)),
        );
        self.note(format!(
            "{label}_open clicked={ghost_clicked:?} shown={} shown_after_ms={elapsed} opened_rect={rect:?} settled={settled:?} visible={visible:?} work={work:?} opened={opened:?} answer={answer}",
            shown.is_some()
        ));
        if clicked.is_none() {
            // The keys may have reached another application's icon, whose menu this closes.
            tap(VK_ESCAPE);
        }
        opened.as_ref()?;
        let (x, y) = center(self.other_rect);
        click(x, y);
        let dismissed = answer_line(&self.run, DISMISSED, TRAY_ORIGIN, dismissed_before);
        let closed = wait_new(&self.run, CLOSED, opened_before, ANSWER_SECS);
        self.note(format!(
            "{label}_outside_click dismissed={} closed={closed:?} answer={}",
            dismissed.is_some(),
            verdict(dismissed.is_some())
        ));
        if overflow().is_some() {
            tap(VK_ESCAPE);
        }
        Some(elapsed)
    }

    /// 開いているメニューの窓（土台のスレッドの見えている窓）を合わせた矩形。
    fn menu_rect(&self) -> Option<[i32; 4]> {
        let wins = windows_of(self.run.pid());
        let reactor = wins.iter().find(|w| w.class == HOST_CLASS)?.tid;
        wins.iter()
            .filter(|w| {
                w.visible
                    && w.tid == reactor
                    && w.class != HOST_CLASS
                    && w.title != NOTIFY_ICON_TITLE
            })
            .map(|w| w.rect)
            .reduce(|a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            })
    }

    /// メニューの窓を写し、地の色の画素だけを囲んだ見える範囲（影の余白を除く）を画面の座標で返す。
    fn visible_body(&mut self, label: &str, r: [i32; 4]) -> Option<[i32; 4]> {
        let path = self.rec.shot(&format!("{label}-menu"), r).ok()?;
        let img = image::open(&path).ok()?.to_rgb8();
        let body = patch_median(
            &img,
            to_pixels([(r[0] + r[2]) / 2, (r[1] + r[3]) / 2], r, img.dimensions()),
        );
        body_bounds(&img, body).map(|b| to_screen(b, r, img.dimensions()))
    }

    /// 別の窓を手前にしてから `uid` のアイコンを左クリックする。押せなければ `None`。
    pub(super) fn left_click(&mut self, label: &str, uid: u32) -> Option<LeftClick> {
        let (x, y) = center(self.other_rect);
        click(x, y);
        sleep(SETTLE);
        let pid = self.run.pid();
        let before = in_front_of(&z_order(), &ghost_windows(pid), self.other).len();
        let clicks = event_lines(&self.run, CLICK, RAISE_ACTION).len();
        if !self.press_icon(label, uid, false) {
            return None;
        }
        let clicked = answer_line(&self.run, CLICK, RAISE_ACTION, clicks);
        sleep(SETTLE);
        let ghosts = ghost_windows(pid);
        let raised = in_front_of(&z_order(), &ghosts, self.other);
        if overflow().is_some() {
            tap(VK_ESCAPE);
        }
        Some(LeftClick {
            clicked: clicked
                .as_deref()
                .and_then(|l| quoted(l, "ghost"))
                .map(str::to_owned),
            before,
            raised,
            total: ghosts.len(),
        })
    }

    /// 2 体が居るときに `uid` のアイコンを左クリックし、押したゴーストの窓だけが手前に出たかを残して、その窓を返す。
    fn raise(&mut self, label: &str, ghost: &str, uid: u32) -> Vec<isize> {
        let Some(LeftClick {
            clicked,
            before,
            raised,
            total,
        }) = self.left_click(label, uid)
        else {
            self.note(format!("{label}_raise answer=unmeasured(icon_not_reached)"));
            return Vec::new();
        };
        self.note(format!(
            "{label}_raise clicked={clicked:?} before_in_front={before} raised={} ghost_windows={total} answer={}",
            raised.len(),
            raise_answer(
                clicked.as_deref() == Some(ghost),
                before,
                raised.len(),
                total
            )
        ));
        raised
    }

    /// 終わった子の記録から、別れの握手・台詞・終了コード・アイコンの残り・失敗を 1 行にする。
    pub(super) fn note_ending(
        &mut self,
        label: &str,
        ghosts: usize,
        uids: &[u32],
        exit: Option<i32>,
        extra: String,
    ) {
        let all = self.run.output();
        let count = |needle: &str| all.lines().filter(|l| l.contains(needle)).count();
        let (handshakes, farewells, silent) = (count(HANDSHAKE), count(FAREWELL), count(SILENT));
        let left = self.present(uids);
        let failures: Vec<&str> = FAILURES
            .iter()
            .chain(&CLEAR_FAILURES)
            .filter(|f| all.contains(**f))
            .copied()
            .collect();
        let ok = ended_all(ghosts, handshakes, farewells, silent, exit)
            && failures.is_empty()
            && left.iter().all(|(_, r)| r.is_none());
        self.note(format!(
            "{label} {extra} handshakes={handshakes} farewells={farewells} silent={silent} exit={exit:?} failures={failures:?} present={left:?} answer={}",
            verdict(ok)
        ));
        self.rec.save("child.log", &all);
    }
}

/// 2 体を出した子へ、`target` が選んだ見えない窓に名指しの `WM_CLOSE` を 1 つ送り、終わり方を残す。
fn close_hidden(name: &'static str, window: &str, target: impl Fn(&Icons) -> isize) {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    per_monitor();
    let (_, work) = trial_point();
    park_cursor(work);
    let (root, emo2, emily) = stage_root(&format!("{name}-root"));
    let rec = Records::new(OUT_DIR, name);
    let (mut t, first, _) = Icons::start(&root, ACTIONS_LOG, rec, 0, [0; 4]);
    let uid_a = uid_of(&first).unwrap_or_else(|| panic!("番号が無い: {first}"));
    let uid_b = t.call_emily(&emo2, &emily);

    let h = target(&t);
    let posted = post_close(h);
    let requested = wait_new(&t.run, REQUESTED, 0, ANSWER_SECS);
    let kept = windows_of(t.run.pid()).iter().any(|w| w.h as isize == h);
    let named = requested.as_deref().and_then(|l| quoted(l, "window"));
    let ended = t.run.wait_exit();
    t.note(format!(
        "{name}_window posted={posted} requested={named:?} kept_after_request={kept} answer={}",
        verdict(posted && named == Some(window) && kept)
    ));
    t.note_ending(
        &format!("{name}_ending"),
        GHOSTS,
        &[uid_a, uid_b, UPSTREAM_UID],
        ended.status.code(),
        format!("by={:?}", ended.by),
    );
    assert!(
        t.not_met.is_empty(),
        "外れた点: {:#?}\n答えは target\\{OUT_DIR}\\{name}.txt",
        t.not_met
    );
}

#[test]
fn right_click_and_keys_open_the_menu_left_click_raises_only_that_ghost_and_taskkill_ends_all() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    per_monitor();
    let (_, work) = trial_point();
    let (root, emo2, emily) = stage_root("actions-root");
    let other_rect = [work[0] + 40, work[1] + 40, work[0] + 400, work[1] + 260];
    // Outside clicks and stray keys land on this window, not on the developer's applications.
    let other = spawn_other_window(other_rect);
    park_cursor(work);
    let rec = Records::new(OUT_DIR, "actions");
    let (mut t, first, _) = Icons::start(&root, ACTIONS_LOG, rec, other, other_rect);
    t.rec.add(format!("# emo2={emo2} emily={emily}"));
    let uid_a = uid_of(&first).unwrap_or_else(|| panic!("番号が無い: {first}"));
    let uid_b = t.call_emily(&emo2, &emily);

    t.menu_from_icon("mouse", &emo2, work, |t| {
        t.press_icon("mouse", uid_a, true).then(Instant::now)
    });
    t.menu_from_icon("keys", &emo2, work, |t| {
        t.select_by_keys("keys", uid_a).then(|| {
            press(&[
                (VK_SHIFT, false),
                (VK_F10, false),
                (VK_F10, true),
                (VK_SHIFT, true),
            ]);
            Instant::now()
        })
    });

    let raised_a = t.raise("raise_emo2", &emo2, uid_a);
    let raised_b = t.raise("raise_emily", &emily, uid_b);
    let all = ghost_windows(t.run.pid());
    t.note(format!(
        "raise_split emo2={} emily={} ghost_windows={} answer={}",
        raised_a.len(),
        raised_b.len(),
        all.len(),
        split_answer(&raised_a, &raised_b, &all)
    ));

    let ended = t.run.close();
    let out = t.run.output();
    let windows: Vec<String> = out
        .lines()
        .filter(|l| l.contains(REQUESTED))
        .filter_map(|l| quoted(l, "window").map(str::to_owned))
        .collect();
    let kinds: Vec<String> = out
        .lines()
        .filter(|l| l.contains(OS_CLOSE))
        .filter_map(|l| quoted(l, "kind").map(str::to_owned))
        .collect();
    t.note_ending(
        "taskkill",
        GHOSTS,
        &[uid_a, uid_b, UPSTREAM_UID],
        ended.status.code(),
        format!(
            "close_requested={windows:?} os_close={kinds:?} by={:?}",
            ended.by
        ),
    );
    close_window(other);
    assert!(
        t.not_met.is_empty(),
        "外れた点: {:#?}\n答えは target\\{OUT_DIR}\\actions.txt",
        t.not_met
    );
}

#[test]
fn a_close_request_to_the_host_window_ends_every_ghost() {
    if gate_closed() {
        return;
    }
    close_hidden("close-host", "host", |t| {
        windows_of(t.run.pid())
            .iter()
            .find(|w| w.class == HOST_CLASS)
            .map(|w| w.h as isize)
            .unwrap_or_else(|| panic!("土台の窓（{HOST_CLASS}）が無い。\n{}", t.run.output()))
    });
}

#[test]
fn a_close_request_to_the_icon_receiver_window_ends_every_ghost() {
    if gate_closed() {
        return;
    }
    close_hidden("close-receiver", "icon_receiver", |t| t.receiver);
}

#[test]
fn a_delayed_caption_still_opens_the_menu_from_the_icon_and_an_outside_click_closes_it() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    per_monitor();
    let (_, work) = trial_point();
    let (root, emo2, _) = stage_root("delay-root");
    let lua = root.join(EMO2_LUA);
    let text = std::fs::read_to_string(&lua)
        .unwrap_or_else(|e| panic!("{} を読めません: {e}", lua.display()));
    let delayed = with_delayed_caption(&text, DELAYED_CAPTION, DELAY_MS).unwrap_or_else(|| {
        panic!(
            "{} に return REG が無い（検体の作りが替わった）",
            lua.display()
        )
    });
    std::fs::write(&lua, delayed).unwrap_or_else(|e| panic!("{} を書けません: {e}", lua.display()));
    let other_rect = [work[0] + 40, work[1] + 40, work[0] + 400, work[1] + 260];
    let other = spawn_other_window(other_rect);
    park_cursor(work);
    let rec = Records::new(OUT_DIR, "delay");
    let (mut t, first, _) = Icons::start(&root, ACTIONS_LOG, rec, other, other_rect);
    let uid = uid_of(&first).unwrap_or_else(|| panic!("番号が無い: {first}"));

    let shown_after = t.menu_from_icon("delay", &emo2, work, |t| {
        if !t.press_icon("delay", uid, true) {
            return None;
        }
        let pressed = Instant::now();
        let (mx, my) = center(work);
        for i in 1..=3 {
            mouse(0, mx + i * 40, my);
            sleep(Duration::from_millis(150));
        }
        Some(pressed)
    });
    let out = t.run.output();
    let caption_empty = out
        .lines()
        .filter(|l| l.contains(EMPTY))
        .any(|l| l.contains(DELAYED_CAPTION));
    let unanswered = out.contains(UNANSWERED);
    let failed = out.contains(RESOURCE_FAILED);
    t.note(format!(
        "delay_caption id={DELAYED_CAPTION} delay_ms={DELAY_MS} shown_after_ms={shown_after:?} unanswered={unanswered} failed={failed} caption_empty={caption_empty} answer={}",
        verdict(
            shown_after.is_some_and(|ms| ms >= u128::from(DELAY_MS)) && !unanswered && !failed && !caption_empty
        )
    ));
    let ended = t.run.close();
    t.note_ending(
        "delay_ending",
        1,
        &[uid, UPSTREAM_UID],
        ended.status.code(),
        format!("by={:?}", ended.by),
    );
    close_window(other);
    assert!(
        t.not_met.is_empty(),
        "外れた点: {:#?}\n答えは target\\{OUT_DIR}\\delay.txt",
        t.not_met
    );
}

#[cfg(test)]
#[path = "tray_actions_tests.rs"]
mod tests;
