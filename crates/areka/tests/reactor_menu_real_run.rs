//! 右クリックメニューの実機の確かめ（WinUI3 の道と、Win32 のメニューへ逃げる道）。
//!
//! 検体 emo2 の子の areka を `real-run-kit` で立て、キャラクターの窓を `SendInput` で右クリックしてメニューを出し、
//! 記録（`menu_shown`・`menu_selected`・`menu_dismissed`・`menu_fallback`・SHIORI へのマウスの知らせ）と
//! 窓の列挙と前面の窓で確かめる。在る道は土台を本物にし、無い道は子の既定の
//! `AREKA_REACTOR_RUNTIME=absent` のまま走る。
//!
//! 押す項目は見出し「位置を戻す」の下の「シェル位置初期化」で、動作の記録は `reset_pos_menu_outcome`。
//! WinUI3 のメニューでは左の列を最後の行までなぞり、開いた見出しの数が検体で決まる数と合うときだけ、
//! 「位置を戻す」の子のメニューの 1 行目を押す。1 段目の項目は押さない。数が違えば何も押さずに落ちる。
//! Win32 のメニューでは `MN_GETHMENU` で読んだ並びから下の矢印の回数を決めて見出しへ動き、右の矢印で
//! 開いた子のメニューの 1 行目を確かめてから Enter で選ぶ。
//!
//! 本物の窓を出し、クリックとキーを送るので、排他テストの机を持って回す。有効にするのは環境変数
//! `AREKA_REACTOR_REAL_RUN`（空でない値）。未設定なら全部の試験が即 return する。
//! 記録の行と画面の写しは `target\reactor-menu\` へ、回の置き場（子の `TEMP`／`TMP`）は
//! `real-run-kit` が `target\` の下に取る。

#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    reason = "テストごとに使う名が違い、束縛を共有するため"
)]
#[path = "support/bindings.rs"]
mod bindings;
#[path = "real_screen/common.rs"]
mod common;
#[path = "reactor_real_run/desktop.rs"]
mod desktop;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bindings::{
    GetClassNameW, GetMenuItemCount, GetMenuStringW, GetSubMenu, GetWindowThreadProcessId, HMENU,
    HWND, MF_BYPOSITION, MN_GETHMENU, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, SendMessageW,
    VK_ESCAPE, VK_RIGHT,
};
use common::{handle_from_raw, lines_with, mouse, wait_new};
use desktop::{
    DESK, HOST_CLASS, NOTIFY_ICON_TITLE, Records, Win, click, foreground, gate_closed, hit_point,
    hwnds, park_cursor, press, submenu_bands, tap, thread_of, trial_point, wait_line, windows_of,
};
use real_run_kit::{Launch, RealRun, Run};
use windows_core::PWSTR;

/// メニューの記録・土台の開閉・SHIORI へ送る要求・入力の門まで開ける。
const RUST_LOG: &str = "info,areka::menu=debug,areka::reactor=debug,areka_reactor=debug,areka_input=trace,kanade=trace";
const SAFETY_EXIT: Duration = Duration::from_secs(240);
const DEADLINE: Duration = Duration::from_secs(120);
const OUT_DIR: &str = "reactor-menu";

const READY: &str = "event=\"reactor_ready\"";
const STEADY: &str = "event=\"steady_talk_done\"";
const SHOWN: &str = "event=\"menu_shown\"";
const SELECTED: &str = "event=\"menu_selected\"";
const DISMISSED: &str = "event=\"menu_dismissed\"";
const FALLBACK: &str = "event=\"menu_fallback\"";
const OPENED: &str = "event=\"reactor_part_opened\"";
const HELD: &str = "event=\"mouse_held_by_menu\"";
const SHIORI_REQUEST: &str = "event=\"shiori_request\"";
const MOUSE_PRESSES: [&str; 3] = ["id=OnMouseDown", "id=OnMouseUp", "id=OnMouseClick"];
/// 検体 emo2 を空の根（`AREKA_ROOT` で渡す）で起こしたときに開く見出しの数（上から順に「シェル」
/// 「バルーン」「位置を戻す」「情報」）。「ゴースト」「他のゴーストを呼ぶ」は一覧が空で、「置き場」は
/// 子が 3 つとも選べないので開かない。
const OPENING_HEADINGS: usize = 4;
/// そのうち「位置を戻す」が上から何番目か（0 から）。
const RESET_HEADING_AT: usize = 2;
const PICKED_HEADING: &str = "位置を戻す";
const PICKED_LABEL: &str = "シェル位置初期化";
const PICKED_FRAME: &str = "frame=ResetPosition";
const PICKED_ACTION: &str = "event=\"reset_pos_menu_outcome\"";
const GUIDE_LABEL: &str = "Windows App Runtime のご案内...";
/// Win32 のメニューの窓のクラス。
const MENU_CLASS: &str = "#32768";

const VK_TAB: i32 = 0x09;
const VK_RETURN: i32 = 0x0D;
const VK_MENU: i32 = 0x12;
const VK_DOWN: i32 = 0x28;

const CHARS_SECS: u64 = 30;
const ANSWER_SECS: u64 = 5;
const SETTLE: Duration = Duration::from_millis(600);
const MENU_GAP: Duration = Duration::from_millis(500);
/// 動作の記録が重ねて出ないかを見るまでの間。
const ONCE_GAP: Duration = Duration::from_secs(2);
/// 根のメニューの高さを割る数（1 行に 4 点ほど乗る細かさ）。
const SCAN_DIVISIONS: i32 = 80;
/// サブメニューが乗せただけで開く・離れて閉じるまでの間（OS の既定の 400ms より長く）。
const HOVER_GAP: Duration = Duration::from_millis(700);

/// 子 1 回（土台のスレッドが在れば、その id）。
struct Child {
    run: Run,
    reactor_tid: Option<u32>,
}

impl Child {
    fn start(present: bool) -> Child {
        let mut spec = RealRun::new(env!("CARGO_BIN_EXE_areka"))
            .launch(Launch::Sample {
                name: "emo2".into(),
                balloon: Some("emo2-kakukaku".into()),
            })
            .rust_log(RUST_LOG)
            .safety_exit(SAFETY_EXIT)
            .deadline(DEADLINE);
        if present {
            spec = spec.real_reactor_runtime();
        }
        let run = spec.spawn();
        let reactor_tid = present.then(|| {
            wait_line(&run, READY, 0);
            windows_of(run.pid())
                .into_iter()
                .find(|w| w.class == HOST_CLASS)
                .unwrap_or_else(|| panic!("土台の窓（{HOST_CLASS}）が無い。\n{}", run.output()))
                .tid
        });
        let _ = wait_new(&run, STEADY, 0, CHARS_SECS);
        Child { run, reactor_tid }
    }

    /// 見えている土台の外の窓（キャラクターとバルーン）を重なりの順に。
    fn others(&self) -> Vec<Win> {
        windows_of(self.run.pid())
            .into_iter()
            .filter(|w| {
                w.visible
                    && Some(w.tid) != self.reactor_tid
                    && w.title != NOTIFY_ICON_TITLE
                    && w.class != MENU_CLASS
            })
            .collect()
    }

    /// 見えている土台のスレッドの窓のうち、土台の窓でないもの（WinUI3 のメニューの窓）。
    fn menus(&self) -> Vec<Win> {
        windows_of(self.run.pid())
            .into_iter()
            .filter(|w| w.visible && Some(w.tid) == self.reactor_tid && w.class != HOST_CLASS)
            .collect()
    }

    /// いちばん大きいキャラクターの窓（持ち主の無い外の窓）が出るまで待つ。
    fn character(&self) -> Win {
        let until = Instant::now() + Duration::from_secs(CHARS_SECS);
        loop {
            let area =
                |w: &Win| i64::from(w.rect[2] - w.rect[0]) * i64::from(w.rect[3] - w.rect[1]);
            if let Some(c) = self
                .others()
                .into_iter()
                .filter(|w| !w.owned)
                .max_by_key(area)
            {
                return c;
            }
            assert!(
                Instant::now() < until,
                "キャラクターの窓が {CHARS_SECS} 秒の内に出ません。\n{}",
                self.run.output()
            );
            sleep(Duration::from_millis(200));
        }
    }

    /// キャラクターの窓を右クリックし、その窓と押した点を返す。
    fn right_click_character(&self) -> (Win, (i32, i32)) {
        let c = self.character();
        let (x, y) = hit_point(c.h, c.rect).unwrap_or_else(|| {
            panic!(
                "キャラクターの窓の上に押せる点が無い: {:?}\n{}",
                c.rect,
                self.run.output()
            )
        });
        mouse(MOUSEEVENTF_RIGHTDOWN, x, y);
        mouse(MOUSEEVENTF_RIGHTUP, x, y);
        (c, (x, y))
    }

    fn mouse_presses(&self) -> usize {
        lines_with(&self.run, SHIORI_REQUEST)
            .iter()
            .filter(|l| MOUSE_PRESSES.iter().any(|m| l.contains(m)))
            .count()
    }

    fn end(mut self, rec: &mut Records) {
        let ended = self.run.close();
        rec.add(format!("# end exit={:?}", ended.status.code()));
    }
}

/// 前面の窓の移り変わりを 5ms ごとに控える見張り（メニューが閉じた時に前面がどこへ移ったかの証）。
struct ForegroundWatch {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Vec<String>>,
}

impl ForegroundWatch {
    fn start() -> ForegroundWatch {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            let (mut seen, mut lines) = (None, Vec::new());
            while !flag.load(Ordering::Relaxed) {
                let fg = foreground();
                if seen != Some(fg) {
                    seen = Some(fg);
                    lines.push(format!("{} fg={}", utc_now(), describe_window(fg)));
                }
                sleep(Duration::from_millis(5));
            }
            lines
        });
        ForegroundWatch { stop, thread }
    }

    fn finish(self, rec: &mut Records) {
        self.stop.store(true, Ordering::Relaxed);
        for line in self.thread.join().unwrap_or_default() {
            rec.add(format!("foreground {line}"));
        }
    }
}

/// 子の記録の時刻と並べられる UTC の時刻（時:分:秒.ミリ秒）。
fn utc_now() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let day = ms % 86_400_000;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        day / 3_600_000,
        day / 60_000 % 60,
        day / 1000 % 60,
        day % 1000
    )
}

/// 窓の番号・プロセスの id・クラスの名。
fn describe_window(h: isize) -> String {
    let mut pid = 0u32;
    // SAFETY: pid はローカルの u32 で、そこへ書くだけ。窓が無効なら 0 を返すだけ。
    unsafe { GetWindowThreadProcessId(h as HWND, &mut pid) };
    let mut class = [0u16; 128];
    // SAFETY: class はローカルの配列で、長さはスライスから渡る。
    let n = unsafe { GetClassNameW(h as HWND, PWSTR(class.as_mut_ptr()), class.len() as i32) }
        .max(0) as usize;
    format!(
        "{h:#x} pid={pid} class={}",
        String::from_utf16_lossy(&class[..n])
    )
}

/// 押した項目の記録と動作の記録が、ちょうど 1 回ずつ出る。
fn assert_picked_once(run: &Run, rec: &mut Records) {
    let selected = wait_line(run, SELECTED, 0);
    assert!(
        selected.contains(PICKED_FRAME),
        "押したのが「シェル位置初期化」でない: {selected}\n{}",
        run.output()
    );
    let action = wait_line(run, PICKED_ACTION, 0);
    sleep(ONCE_GAP);
    let (selections, actions) = (lines_with(run, SELECTED), lines_with(run, PICKED_ACTION));
    assert_eq!(
        selections.len(),
        1,
        "menu_selected が 1 回でない。\n{}",
        run.output()
    );
    assert_eq!(
        actions.len(),
        1,
        "動作の記録が 1 回でない。\n{}",
        run.output()
    );
    assert!(
        lines_with(run, DISMISSED).is_empty(),
        "押したのに menu_dismissed が出た。\n{}",
        run.output()
    );
    rec.add(format!("selected {selected}"));
    rec.add(format!("action {action}"));
}

/// 根をなぞって開いた見出しの帯から、「位置を戻す」に乗せる高さと、そこで開くはずの子のメニューの矩形を
/// 決める。開いた見出しの数が検体で決まる数と違えば、どの行かを決められないので `None`。
fn reset_heading(bands: &[(i32, i32, [i32; 4])]) -> Option<(i32, [i32; 4])> {
    let &(top, bottom, sub) = bands.get(RESET_HEADING_AT)?;
    (bands.len() == OPENING_HEADINGS).then_some(((top + bottom) / 2, sub))
}

/// 2 行の子のメニューの 1 行目に落ちる点（上の余白より下で、2 行の境の中央より上）。
/// 根のメニューに重なる点なら `None`。
fn first_child_point(sub: [i32; 4], root: [i32; 4]) -> Option<(i32, i32)> {
    let (x, y) = ((sub[0] + sub[2]) / 2, sub[1] + (sub[3] - sub[1]) / 3);
    let on_root = (root[0]..root[2]).contains(&x) && (root[1]..root[3]).contains(&y);
    (!on_root).then_some((x, y))
}

/// 名前が `label` の見出しまでの、下の矢印の回数（区切り線は飛ばす）。
fn downs_to(entries: &[(String, bool)], label: &str) -> Option<usize> {
    let separator = |(label, sub): &(String, bool)| label.is_empty() && !sub;
    let at = entries.iter().position(|e| e.0 == label && e.1)?;
    Some(entries[..=at].iter().filter(|e| !separator(e)).count())
}

/// 記録の行の水準（`WARN`・`DEBUG` など）。
fn level_of(line: &str) -> Option<&str> {
    line.split_whitespace()
        .find(|w| ["ERROR", "WARN", "INFO", "DEBUG", "TRACE"].contains(w))
}

/// 出ている Win32 のメニューの 1 段の項目（名前・子の有無）。区切り線は名前が空で子が無い。
fn win32_entries(menu: HMENU) -> Vec<(String, bool)> {
    // SAFETY: 値だけを返す照会。他プロセスの HMENU も同じ desktop の USER の物として読める。
    let count = unsafe { GetMenuItemCount(menu) }.max(0) as u32;
    (0..count)
        .map(|i| {
            let mut buf = [0u16; 256];
            // SAFETY: buf はローカルの配列で、長さはスライスから渡る。
            let n = unsafe {
                GetMenuStringW(
                    menu,
                    i,
                    PWSTR(buf.as_mut_ptr()),
                    buf.len() as i32,
                    MF_BYPOSITION as u32,
                )
            }
            .max(0) as usize;
            // SAFETY: 値だけを返す照会。子が無ければ null の HMENU を返す。
            let sub = !unsafe { GetSubMenu(menu, i as i32) }.is_null();
            (String::from_utf16_lossy(&buf[..n]), sub)
        })
        .collect()
}

/// 出ているメニューの窓（クラス `#32768`）の項目。
fn popup_entries(popup: &Win) -> Vec<(String, bool)> {
    // SAFETY: popup はこの子のメニューの窓で、HMENU を問うだけ。引数は使わない。
    let raw = unsafe { SendMessageW(popup.h, MN_GETHMENU as u32, 0, 0) };
    assert_ne!(raw, 0, "メニューの窓から HMENU を読めない");
    win32_entries(handle_from_raw(raw as *mut std::ffi::c_void))
}

#[test]
fn winui3_menu_opens_on_right_click_and_a_clicked_item_acts_once() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(OUT_DIR, "pick");
    park_cursor(trial_point().1);
    let c = Child::start(true);
    c.right_click_character();
    let shown = wait_line(&c.run, SHOWN, 0);
    assert!(
        shown.contains("via=\"winui3\""),
        "WinUI3 のメニューで出ていない: {shown}\n{}",
        c.run.output()
    );
    let opened = wait_line(&c.run, OPENED, 0);
    sleep(SETTLE);
    // 開いた記録の矩形は WinUI が置き直す前の位置なので、落ち着いた後の窓の矩形をなぞる。
    let settled = c.menus().first().map(|w| (w.h, w.rect));
    let (root, r) = (settled.map(|s| s.0), settled.map_or([0; 4], |s| s.1));
    assert!(
        root.is_some(),
        "開いたメニューの窓が見えない。\n{}",
        c.run.output()
    );
    let submenu = || {
        c.menus()
            .into_iter()
            .find(|w| Some(w.h) != root)
            .map(|w| w.rect)
    };
    rec.add(format!("shown {shown}"));
    rec.add(format!("opened {opened}"));
    rec.add(format!("root={r:?} shot={:?}", rec.shot("root", r)));
    tap(VK_MENU);
    sleep(MENU_GAP);
    rec.add(format!(
        "access_keys=recorded(not_required) shot={:?}",
        rec.shot("alt", r)
    ));
    tap(VK_MENU);
    sleep(MENU_GAP);

    let x = r[0] + (r[2] - r[0]) / 4;
    let step = ((r[3] - r[1]) / SCAN_DIVISIONS).max(1);
    let mut samples: Vec<(i32, Option<[i32; 4]>)> = Vec::new();
    let mut seen: Vec<[i32; 4]> = Vec::new();
    for y in (r[1] + step..r[3]).step_by(step as usize) {
        mouse(0, x, y);
        sleep(HOVER_GAP);
        let sub = submenu();
        if let Some(s) = sub.filter(|s| !seen.contains(s)) {
            seen.push(s);
            let both = [
                r[0].min(s[0]),
                r[1].min(s[1]),
                r[2].max(s[2]),
                r[3].max(s[3]),
            ];
            let shot = rec.shot(&format!("sub{}", seen.len()), both);
            rec.add(format!(
                "submenu y={y} rect={s:?} checks_disabled_separators=visual shot={shot:?}"
            ));
        }
        samples.push((y, sub));
    }
    let bands = submenu_bands(&samples);
    rec.add(format!("x={x} step={step} bands={bands:?}"));
    let (heading_y, sub) = reset_heading(&bands).unwrap_or_else(|| {
        panic!(
            "開いた見出しが {OPENING_HEADINGS} 個でないので、何も押さない: {bands:?}\n{}",
            c.run.output()
        )
    });
    mouse(0, x, heading_y);
    sleep(HOVER_GAP);
    assert_eq!(
        submenu(),
        Some(sub),
        "「{PICKED_HEADING}」に戻っても同じ子のメニューが開かないので、何も押さない。\n{}",
        c.run.output()
    );
    let (x, y) = first_child_point(sub, r)
        .unwrap_or_else(|| panic!("子のメニュー {sub:?} の 1 行目が根 {r:?} に重なる"));
    mouse(0, x, y);
    sleep(HOVER_GAP);
    assert_eq!(
        submenu(),
        Some(sub),
        "1 行目へ動く間に子のメニューが閉じたので、何も押さない。\n{}",
        c.run.output()
    );
    click(x, y);
    rec.add(format!("click=({x},{y})"));
    assert_picked_once(&c.run, &mut rec);
    c.end(&mut rec);
}

#[test]
fn winui3_menu_closes_on_a_character_click_escape_and_alt_tab_without_choosing() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(OUT_DIR, "dismiss");
    park_cursor(trial_point().1);
    let c = Child::start(true);
    let reactor_tid = c.reactor_tid.expect("在る道");
    for (i, way) in ["character", "escape", "alt_tab"].into_iter().enumerate() {
        let fg_pre = foreground();
        let (ch, at) = c.right_click_character();
        let shown = wait_line(&c.run, SHOWN, i);
        assert!(
            shown.contains("via=\"winui3\""),
            "{way}: WinUI3 のメニューで出ていない: {shown}\n{}",
            c.run.output()
        );
        wait_line(&c.run, OPENED, i);
        sleep(SETTLE);
        let order_open = hwnds(&c.others());
        let (presses, held) = (c.mouse_presses(), lines_with(&c.run, HELD).len());
        match way {
            "character" => {
                // 乗せて当たりを探すので、メニューに覆われた点は選ばれない。
                let (x, y) = hit_point(ch.h, ch.rect).unwrap_or_else(|| {
                    panic!(
                        "メニューの外にキャラクターの点が無い: {:?} 右クリック {at:?}",
                        ch.rect
                    )
                });
                click(x, y);
                rec.add(format!("{way} click=({x},{y})"));
            }
            "escape" => tap(VK_ESCAPE),
            _ => press(&[
                (VK_MENU, false),
                (VK_TAB, false),
                (VK_TAB, true),
                (VK_MENU, true),
            ]),
        }
        let dismissed = wait_new(&c.run, DISMISSED, i, ANSWER_SECS).unwrap_or_else(|| {
            panic!(
                "{way}: メニューが閉じない（menu_dismissed が無い）。\n{}",
                c.run.output()
            )
        });
        sleep(MENU_GAP);
        let fg = foreground();
        let order_after = hwnds(&c.others());
        if way == "character" {
            sleep(Duration::from_millis(1500));
            assert_eq!(
                c.mouse_presses(),
                presses,
                "開いている間のキャラクターへの押しが SHIORI へ届いた。\n{}",
                c.run.output()
            );
        }
        if way == "alt_tab" {
            sleep(Duration::from_secs(1));
            assert!(
                fg != 0 && thread_of(fg) != reactor_tid && foreground() == fg,
                "Alt+Tab の後の前面が移った先のままでない（{fg:#x} → {:#x}）。\n{}",
                foreground(),
                c.run.output()
            );
        } else {
            assert!(
                fg == ch.h as isize || fg == fg_pre,
                "{way}: 閉じた後の前面 {fg:#x} が開く前の窓（{:#x} か {fg_pre:#x}）でない。\n{}",
                ch.h as isize,
                c.run.output()
            );
        }
        assert_eq!(
            order_open,
            order_after,
            "{way}: キャラクターとバルーンの重なりの順が変わった。\n{}",
            c.run.output()
        );
        rec.add(format!(
            "{way} fg_pre={fg_pre:#x} fg_after={fg:#x} char={:#x} order_kept=true \
             mouse_held_lines={} {dismissed}",
            ch.h as isize,
            lines_with(&c.run, HELD).len() - held
        ));
    }
    assert!(
        lines_with(&c.run, SELECTED).is_empty(),
        "閉じただけなのに menu_selected が出た。\n{}",
        c.run.output()
    );
    // 押しの数が上がり得ることを確かめ、上の「増えていない」が空振りでないとする。
    // 先頭で押すと台詞のバルーンが出て、各回の前面と重なりの比べを乱すので最後に置く。
    let ch = c.character();
    let (x, y) = hit_point(ch.h, ch.rect)
        .unwrap_or_else(|| panic!("キャラクターの窓の上に押せる点が無い: {:?}", ch.rect));
    let before = c.mouse_presses();
    click(x, y);
    let until = Instant::now() + Duration::from_secs(ANSWER_SECS);
    while c.mouse_presses() <= before && Instant::now() < until {
        sleep(Duration::from_millis(100));
    }
    let after = c.mouse_presses();
    assert!(
        after > before,
        "メニューの無いときのキャラクターへの押しも SHIORI へ届かない（{before} → {after}）。\n{}",
        c.run.output()
    );
    rec.add(format!(
        "calibration click=({x},{y}) mouse_presses {before} -> {after}"
    ));
    c.end(&mut rec);
}

#[test]
fn win32_fallback_puts_the_guide_first_and_a_chosen_item_acts_once() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut rec = Records::new(OUT_DIR, "win32");
    park_cursor(trial_point().1);
    let c = Child::start(false);
    rec.add(format!("child pid={} click_at={}", c.run.pid(), utc_now()));
    let watch = ForegroundWatch::start();
    c.right_click_character();
    let fallback = wait_line(&c.run, FALLBACK, 0);
    assert!(
        level_of(&fallback) == Some("WARN") && fallback.contains("reason="),
        "最初の逃げが理由つきの warn でない: {fallback}\n{}",
        c.run.output()
    );
    let shown = wait_line(&c.run, SHOWN, 0);
    assert!(
        shown.contains("via=\"win32\""),
        "Win32 のメニューで出ていない: {shown}\n{}",
        c.run.output()
    );
    sleep(MENU_GAP);
    watch.finish(&mut rec);
    let popup = windows_of(c.run.pid())
        .into_iter()
        .find(|w| w.visible && w.class == MENU_CLASS)
        .unwrap_or_else(|| {
            panic!(
                "Win32 のメニューの窓（{MENU_CLASS}）が無い。\n{}",
                c.run.output()
            )
        });
    let entries = popup_entries(&popup);
    rec.add(fallback.clone());
    rec.add(format!(
        "entries={entries:?} shot={:?}",
        rec.shot("menu", popup.rect)
    ));
    assert!(
        entries.first().is_some_and(|e| e.0 == GUIDE_LABEL && !e.1)
            && entries.get(1).is_some_and(|e| e.0.is_empty() && !e.1),
        "先頭が案内の項目と区切り線でない: {entries:?}"
    );
    let fg = foreground();
    rec.add(format!(
        "fg={fg:#x} fg_is_menu_thread={}",
        thread_of(fg) == popup.tid
    ));
    let downs = downs_to(&entries, PICKED_HEADING)
        .unwrap_or_else(|| panic!("見出し「{PICKED_HEADING}」が無い: {entries:?}"));
    // メニューは押した点に開くので、カーソルが項目に乗ったままだと下の矢印の数え始めがずれる。
    park_cursor(trial_point().1);
    sleep(MENU_GAP);
    assert!(
        lines_with(&c.run, DISMISSED).is_empty(),
        "キーを送る前にメニューが閉じた。\n{}",
        c.run.output()
    );
    for _ in 0..downs {
        tap(VK_DOWN);
    }
    tap(VK_RIGHT);
    sleep(MENU_GAP);
    let child = windows_of(c.run.pid())
        .into_iter()
        .find(|w| w.visible && w.class == MENU_CLASS && w.h != popup.h)
        .unwrap_or_else(|| {
            panic!(
                "右の矢印で子のメニューが開かないので、何も選ばない。\n{}",
                c.run.output()
            )
        });
    let children = popup_entries(&child);
    rec.add(format!(
        "downs={downs} children={children:?} shot={:?}",
        rec.shot("submenu", child.rect)
    ));
    assert!(
        children
            .first()
            .is_some_and(|e| e.0 == PICKED_LABEL && !e.1),
        "開いた子のメニューの 1 行目が「{PICKED_LABEL}」でないので、何も選ばない: {children:?}"
    );
    tap(VK_RETURN);
    assert_picked_once(&c.run, &mut rec);
    assert!(
        lines_with(&c.run, OPENED).is_empty(),
        "無い道で WinUI3 の部品が開いた。\n{}",
        c.run.output()
    );
    c.end(&mut rec);
}

/// 検体の新しい並びをなぞった形の帯（1 行 4 点・見出しの間に開かない行が挟まる所がある）。
fn swept(headings: &[(usize, i32)]) -> Vec<(i32, i32, [i32; 4])> {
    let samples: Vec<_> = (0..13 * 4)
        .map(|i| {
            let sub = headings.iter().find(|(row, _)| *row == i / 4);
            (
                i as i32 * 10,
                sub.map(|&(_, top)| [400, top, 600, top + 90]),
            )
        })
        .collect();
    submenu_bands(&samples)
}

#[test]
fn the_reset_heading_is_the_third_of_exactly_four_opened_headings() {
    // シェル・バルーン・位置を戻す・情報の行。
    let all = [(3, 120), (4, 160), (5, 200), (10, 400)];
    assert_eq!(
        reset_heading(&swept(&all)),
        Some((215, [400, 200, 600, 290])),
        "位置を戻すの行の中ほどと、そこで開いた子のメニュー"
    );
}

#[test]
fn no_heading_is_chosen_unless_the_count_matches() {
    assert_eq!(reset_heading(&swept(&[])), None);
    assert_eq!(
        reset_heading(&swept(&[(3, 120), (4, 160), (5, 200)])),
        None,
        "1 つ足りない"
    );
    assert_eq!(
        reset_heading(&swept(&[(0, 0), (3, 120), (4, 160), (5, 200), (10, 400)])),
        None,
        "1 つ多い"
    );
    assert_eq!(
        reset_heading(&swept(&[(3, 160), (4, 160), (5, 200), (10, 400)])),
        None,
        "隣り合う 2 つの見出しを見分けられない"
    );
}

#[test]
fn the_first_child_point_is_in_the_upper_row_and_never_on_the_root() {
    let root = [100, 0, 420, 1300];
    // 200% の実測の形（余白 26・1 行 78 の 2 行）と、行を 64 に詰めた形。
    for (height, row) in [(208, 26..104), (180, 26..90)] {
        let (x, y) = first_child_point([400, 1000, 600, 1000 + height], root).expect("押せる");
        assert_eq!(x, 500);
        assert!(row.contains(&(y - 1000)), "高さ {height}: {y}");
    }
    assert_eq!(
        first_child_point([200, 1000, 400, 1208], root),
        None,
        "根のメニューに重なる点は押さない"
    );
}

#[test]
fn downs_count_items_up_to_the_named_heading() {
    let e = |label: &str, sub: bool| (label.to_owned(), sub);
    let menu = [
        e(GUIDE_LABEL, false),
        e("", false),
        e("ゴースト", true),
        e("交代モード", false),
        e("", false),
        e("シェル", true),
        e(PICKED_HEADING, true),
        e("終了", false),
    ];
    assert_eq!(
        downs_to(&menu, PICKED_HEADING),
        Some(5),
        "手前の行は数え、区切り線は数えない"
    );
    assert_eq!(downs_to(&menu, "終了"), None, "項目は選ばない");
    assert_eq!(downs_to(&menu, "置き場"), None);
}

#[test]
fn level_of_reads_the_level_word() {
    assert_eq!(
        level_of(
            "2026-12-11T00:00:00Z  WARN areka::menu::reactor_show: [menu] fallback event=\"menu_fallback\""
        ),
        Some("WARN")
    );
    assert_eq!(level_of("DEBUG areka::menu: x"), Some("DEBUG"));
    assert_eq!(level_of("no level here"), None);
}
