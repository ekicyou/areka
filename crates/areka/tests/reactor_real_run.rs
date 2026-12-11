//! WinUI3 の土台（reactor）の実機の確かめ。
//!
//! 検体 emo2 の子の areka を `real-run-kit` で立て、最小の消費者の筋書き（`AREKA_REACTOR_TRIAL`）を
//! 走らせ、記録と窓の列挙と `SendInput` で土台の働きを確かめる。子は有界の自動終了で終わる。
//! 在る机の走り（`cycle`・`pick`・`block`）だけが子の既定の `AREKA_REACTOR_RUNTIME=absent` を外し、
//! 無い道の走りは既定のまま `cycle` を回す。
//!
//! 本物の窓を出し、クリックを送るので、排他テストの机を持って回す。有効にするのは環境変数
//! `AREKA_REACTOR_REAL_RUN`（空でない値）。未設定なら全部の試験が即 return する。
//! 回の置き場（子の `TEMP`／`TMP` と通知領域の絵の一時ファイルを含む）は `real-run-kit` が `target\` の下に取る。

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
#[path = "reactor_real_run/probe.rs"]
mod probe;

use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;

use bindings::{
    EnumWindows, GW_OWNER, GetClassNameW, GetForegroundWindow, GetMonitorInfoW, GetWindow,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, HWND, IsWindowVisible, LPARAM,
    MONITOR_DEFAULTTONULL, MONITORINFO, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MonitorFromPoint,
    POINT, PostMessageW, RECT, WM_CLOSE,
};
use common::{lines_with, mouse, per_monitor, wait_new};
use real_run_kit::{Ended, EndedBy, Launch, RealRun, Run};
use windows_core::{BOOL, PWSTR};

const REAL_RUN_ENV: &str = "AREKA_REACTOR_REAL_RUN";
const TRIAL_ENV: &str = "AREKA_REACTOR_TRIAL";
/// 部品の開閉（`debug!`）まで開ける。
const RUST_LOG: &str = "info,areka_reactor=debug,areka::reactor=debug";
const SAFETY_EXIT: Duration = Duration::from_secs(60);
const DEADLINE: Duration = Duration::from_secs(120);
const WAIT_SECS: u64 = 90;

const RUNTIME_CHECK: &str = "event=\"reactor_runtime_check\"";
const READY: &str = "event=\"reactor_ready\"";
const OPENED: &str = "event=\"reactor_part_opened\"";
const CLOSED: &str = "event=\"reactor_part_closed\"";
const OUTCOME: &str = "event=\"reactor_trial_outcome\"";
const BLOCK_BEGIN: &str = "event=\"reactor_trial_block_begin\"";
const BLOCK_END: &str = "event=\"reactor_trial_block_end\"";
const STOP: &str = "event=\"reactor_stop\"";
/// 在る机の走りで出てはならない記録。
const FAILURES: [&str; 6] = [
    "event=\"reactor_start_failed\"",
    "event=\"reactor_ended_unexpectedly\"",
    "event=\"reactor_job_failed\"",
    "event=\"reactor_notify_icon_unavailable\"",
    "event=\"reactor_stop_timeout\"",
    "[host::HostWindow]",
];

/// 通知領域のアイコンの受け口の窓の題（`windows-reactor` 0.101.0 が `windows-window` の窓に付ける名）。
const NOTIFY_ICON_TITLE: &str = "windows-notifyicon";
/// XAML の土台の窓のクラス（`areka-reactor` の `CLASS_NAME`）。
const HOST_CLASS: &str = "areka-reactor-host";
/// `MessageBoxW` のダイアログの窓のクラス。
const DIALOG_CLASS: &str = "#32770";
const TRIAL_ITEM_ID: &str = "id=1";
/// 出た矩形を座標の近くと見る余白（物理の画素）。
const NEAR_PX: i32 = 64;
/// 終了の道で止めるときの上限（本体の `STOP_LIMIT`）。
const STOP_LIMIT_MS: u64 = 3_000;
const CYCLE_ROUNDS: usize = 20;

/// 子の窓・前面の窓・マウスを読む走りを 1 本ずつにする。
static DESK: Mutex<()> = Mutex::new(());

fn gate_closed() -> bool {
    let closed = std::env::var(REAL_RUN_ENV)
        .map(|v| v.trim().is_empty())
        .unwrap_or(true);
    if closed {
        eprintln!("skip: {REAL_RUN_ENV} が無いので実機の確かめを飛ばす");
    }
    closed
}

/// 主のモニタ（原点を含む）の作業域の左上から 3 分の 1 の点と、その作業域。
fn trial_point() -> ((i32, i32), [i32; 4]) {
    per_monitor();
    // SAFETY: POINT を値で渡す照会。
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTONULL as u32) };
    assert!(!monitor.is_null(), "原点を含むモニタがありません");
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info はローカルの MONITORINFO で、cbSize を埋めてから渡す。
    let ok = unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool();
    assert!(ok, "主のモニタの作業域を読めません");
    let w = info.rcWork;
    (
        (
            w.left + (w.right - w.left) / 3,
            w.top + (w.bottom - w.top) / 3,
        ),
        [w.left, w.top, w.right, w.bottom],
    )
}

fn spawn(scenario: &str, point: (i32, i32), real_runtime: bool) -> Run {
    spawn_logged(scenario, point, real_runtime, RUST_LOG)
}

fn spawn_logged(scenario: &str, point: (i32, i32), real_runtime: bool, rust_log: &str) -> Run {
    let mut spec = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::Sample {
            name: "emo2".into(),
            balloon: Some("emo2-kakukaku".into()),
        })
        .rust_log(rust_log)
        .safety_exit(SAFETY_EXIT)
        .deadline(DEADLINE)
        .env(TRIAL_ENV, format!("{scenario}:{},{}", point.0, point.1));
    if real_runtime {
        spec = spec.real_reactor_runtime();
    }
    spec.spawn()
}

/// 子のプロセスの最上位の窓 1 つ（隠れた窓も含む）。
struct Win {
    h: HWND,
    tid: u32,
    title: String,
    class: String,
    visible: bool,
    owned: bool,
    rect: [i32; 4],
}

/// 子のプロセスの最上位の窓（隠れた窓も含む）を重なりの順（手前から）に。
fn windows_of(pid: u32) -> Vec<Win> {
    struct Ctx {
        pid: u32,
        out: Vec<Win>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: l は windows_of の中で生きる Ctx を指し、EnumWindows の間だけ使う。
        let ctx = unsafe { &mut *(l as *mut Ctx) };
        let mut pid = 0u32;
        // SAFETY: pid はローカルの u32 で、そこへ書くだけ。
        let tid = unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if pid != ctx.pid {
            return BOOL(1);
        }
        let mut title = [0u16; 256];
        // SAFETY: title はローカルの配列で、長さはスライスから渡る。
        let n = unsafe { GetWindowTextW(h, PWSTR(title.as_mut_ptr()), title.len() as i32) }.max(0)
            as usize;
        let mut class = [0u16; 256];
        // SAFETY: class はローカルの配列で、長さはスライスから渡る。
        let c = unsafe { GetClassNameW(h, PWSTR(class.as_mut_ptr()), class.len() as i32) }.max(0)
            as usize;
        // SAFETY: 値だけを返す照会。
        let visible = unsafe { IsWindowVisible(h) }.as_bool();
        // SAFETY: 値だけを返す照会。持ち主が無ければ null を返すだけ。
        let owned = !unsafe { GetWindow(h, GW_OWNER as u32) }.is_null();
        let mut r = RECT::default();
        // SAFETY: r はローカルの RECT で、そこへ書くだけ。
        let _ = unsafe { GetWindowRect(h, &mut r) };
        ctx.out.push(Win {
            h,
            tid,
            title: String::from_utf16_lossy(&title[..n]),
            class: String::from_utf16_lossy(&class[..c]),
            visible,
            owned,
            rect: [r.left, r.top, r.right, r.bottom],
        });
        BOOL(1)
    }
    let mut ctx = Ctx {
        pid,
        out: Vec::new(),
    };
    // SAFETY: ctx は EnumWindows が戻るまで生きる。コールバックはそれを &mut で読む。
    let _ = unsafe { EnumWindows(Some(each), &raw mut ctx as LPARAM) };
    ctx.out
}

fn notify_icon_windows(pid: u32) -> usize {
    windows_of(pid)
        .iter()
        .filter(|w| w.title == NOTIFY_ICON_TITLE)
        .count()
}

fn visible_dialogs(pid: u32) -> usize {
    windows_of(pid)
        .iter()
        .filter(|w| w.visible && w.class == DIALOG_CLASS)
        .count()
}

fn host_windows(pid: u32) -> Vec<HWND> {
    windows_of(pid)
        .into_iter()
        .filter(|w| w.class == HOST_CLASS)
        .map(|w| w.h)
        .collect()
}

/// 走っている土台の窓へ外から `WM_CLOSE` を送り、窓が残ることを見る。
fn assert_host_survives_outside_close(run: &Run) {
    let pid = run.pid();
    let hosts = host_windows(pid);
    assert_eq!(
        hosts.len(),
        1,
        "走っているあいだ土台の窓（{HOST_CLASS}）が 1 つのはず。\n{}",
        run.output()
    );
    // SAFETY: hosts[0] は列挙で得た子の窓のハンドルで、送るだけで中身は読まない。
    let posted = unsafe { PostMessageW(hosts[0], WM_CLOSE as u32, 0, 0) }.as_bool();
    assert!(posted, "土台の窓へ WM_CLOSE を送れません");
    sleep(Duration::from_millis(500));
    assert_eq!(
        host_windows(pid),
        hosts,
        "外からの WM_CLOSE で土台の窓が消えた。\n{}",
        run.output()
    );
}

fn foreground() -> isize {
    // SAFETY: 引数もポインタも無い照会。
    unsafe { GetForegroundWindow() as isize }
}

/// `rect=Some([left, top, right, bottom])` を読む。
fn rect_of(line: &str) -> Option<[i32; 4]> {
    let inner = line.split_once("rect=Some([")?.1.split_once("])")?.0;
    let v: Vec<i32> = inner
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    v.try_into().ok()
}

/// 点が矩形を余白で広げた中に在り、矩形が作業域の幅・高さの半分を越えない（全面の矩形を近くと見ない）。
fn near(rect: [i32; 4], (x, y): (i32, i32), work: [i32; 4]) -> bool {
    rect[2] - rect[0] <= (work[2] - work[0]) / 2
        && rect[3] - rect[1] <= (work[3] - work[1]) / 2
        && x >= rect[0] - NEAR_PX
        && x <= rect[2] + NEAR_PX
        && y >= rect[1] - NEAR_PX
        && y <= rect[3] + NEAR_PX
}

fn field_u64(line: &str, name: &str) -> Option<u64> {
    let rest = line.split_once(&format!("{name}="))?.1;
    rest.split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

/// 全文の中で `needle` を含む最初の行の位置。
fn index_of(all: &[&str], needle: &str) -> Option<usize> {
    all.iter().position(|l| l.contains(needle))
}

fn evidence(tag: &str, lines: &[String]) {
    for l in lines {
        eprintln!("[{tag}] {l}");
    }
}

fn wait_line(run: &Run, needle: &str, count: usize) -> String {
    wait_new(run, needle, count, WAIT_SECS).unwrap_or_else(|| {
        panic!(
            "「{needle}」の {} 件目が {WAIT_SECS} 秒の内に出ませんでした。\n{}",
            count + 1,
            run.output()
        )
    })
}

/// 在る机の起動: 在るの確かめ・`Ready`・失敗の記録が無い。
fn assert_started_present(run: &Run) {
    let check = wait_line(run, RUNTIME_CHECK, 0);
    assert!(
        check.contains("outcome=\"present\"") && check.contains("pretended=false"),
        "在否の確かめが「在る」でない: {check}\n{}",
        run.output()
    );
    let ready = wait_line(run, READY, 0);
    evidence("start", &[check, ready]);
}

/// 有界の自動終了で終わるのを待ち、終了コード 0・止める上限の内・失敗の記録が無いことを見る。
fn finish_present(run: &mut Run, tag: &str) -> Ended {
    let ended = run.wait_exit();
    let all = run.output();
    assert_exit_zero(&ended, &all);
    let stopped: Vec<String> = lines_with(run, STOP)
        .into_iter()
        .filter(|l| l.contains("waited_ms="))
        .collect();
    assert_eq!(
        stopped.len(),
        1,
        "待った長さつきの reactor_stop がちょうど 1 件のはず。\n{all}"
    );
    let waited = field_u64(&stopped[0], "waited_ms").unwrap_or(u64::MAX);
    assert!(
        waited <= STOP_LIMIT_MS,
        "止めるのに上限 {STOP_LIMIT_MS} ms を越えた（{waited} ms）。\n{all}"
    );
    for f in FAILURES {
        assert!(!all.contains(f), "在る机の走りに {f} が出た。\n{all}");
    }
    evidence(tag, &stopped);
    ended
}

fn assert_exit_zero(ended: &Ended, all: &str) {
    assert_eq!(
        ended.by,
        EndedBy::SafetyExit,
        "有界の自動終了で終わるはず。\n{all}"
    );
    assert_eq!(
        ended.status.code(),
        Some(0),
        "終了コード 0 のはず（{:?}）。\n{all}",
        ended.status
    );
}

#[test]
fn present_cycle_opens_twenty_times_near_the_point_and_stops_cleanly() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let (point, work) = trial_point();
    let mut run = spawn("cycle", point, true);
    assert_started_present(&run);

    wait_line(&run, OUTCOME, CYCLE_ROUNDS - 1);
    let pid = run.pid();
    let receivers = notify_icon_windows(pid);
    assert_eq!(
        receivers,
        1,
        "走っているあいだ通知領域のアイコンの受け口の窓が 1 つのはず。\n{}",
        run.output()
    );
    assert_host_survives_outside_close(&run);

    let opened = lines_with(&run, OPENED);
    assert_eq!(
        opened.len(),
        CYCLE_ROUNDS,
        "開くが 20 件のはず。\n{}",
        run.output()
    );
    for l in &opened {
        let rect = rect_of(l).unwrap_or_else(|| panic!("出た矩形が無い: {l}"));
        assert!(
            near(rect, point, work),
            "出た矩形が座標 {point:?} の近くの部品の大きさでない（作業域 {work:?}）: {l}"
        );
        assert!(
            l.contains("foreground_taken="),
            "開いて前面を取ったかの欄が無い: {l}"
        );
    }
    let closed = lines_with(&run, CLOSED);
    for l in &closed {
        assert!(
            l.contains("foreground_restored="),
            "閉じて前面を戻したかの欄が無い: {l}"
        );
    }
    let outcomes = lines_with(&run, OUTCOME);
    assert_eq!(
        outcomes.len(),
        CYCLE_ROUNDS,
        "結果が 20 件のはず。\n{}",
        run.output()
    );
    for l in &outcomes {
        assert!(
            l.contains("outcome=\"dismissed\"") || l.contains("outcome=\"selected\""),
            "部品が開いて閉じた結果でない: {l}"
        );
    }

    let stop_line = wait_new(&run, STOP, 0, SAFETY_EXIT.as_secs() + 30);
    let after_stop = notify_icon_windows(pid);
    let ended = finish_present(&mut run, "cycle");
    assert!(
        stop_line.is_some(),
        "reactor_stop が出ませんでした。\n{}",
        run.output()
    );
    assert_eq!(
        after_stop,
        0,
        "止めた後に通知領域のアイコンの受け口の窓が残った。\n{}",
        run.output()
    );
    evidence(
        "cycle",
        &[opened[0].clone(), opened[CYCLE_ROUNDS - 1].clone()],
    );
    evidence("cycle", &[outcomes[CYCLE_ROUNDS - 1].clone()]);
    eprintln!("[cycle] receivers running={receivers} after_stop={after_stop} ended={ended:?}");
}

#[test]
fn present_pick_click_inside_the_shown_rect_selects_the_item_and_returns_foreground() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let before = foreground();
    assert_ne!(before, 0, "前面の窓が無い（画面が使えない）");
    let (point, work) = trial_point();
    let mut run = spawn("pick", point, true);
    assert_started_present(&run);

    let opened = wait_line(&run, OPENED, 0);
    let rect = rect_of(&opened).unwrap_or_else(|| panic!("出た矩形が無い: {opened}"));
    assert!(
        near(rect, point, work),
        "出た矩形が座標 {point:?} の近くの部品の大きさでない（作業域 {work:?}）: {opened}"
    );
    sleep(Duration::from_millis(500));
    let (cx, cy) = ((rect[0] + rect[2]) / 2, (rect[1] + rect[3]) / 2);
    mouse(0, cx, cy);
    sleep(Duration::from_millis(300));
    assert_eq!(
        mouse(MOUSEEVENTF_LEFTDOWN, cx, cy),
        1,
        "押す入力を送れません"
    );
    assert_eq!(mouse(MOUSEEVENTF_LEFTUP, cx, cy), 1, "離す入力を送れません");

    let outcome = wait_line(&run, OUTCOME, 0);
    assert!(
        outcome.contains("outcome=\"selected\"") && outcome.contains(TRIAL_ITEM_ID),
        "押した項目が選ばれていない: {outcome}\n{}",
        run.output()
    );
    let closed = wait_line(&run, CLOSED, 0);
    let after = foreground();
    assert_eq!(
        before,
        after,
        "閉じた後の前面の窓が開く前の窓に戻っていない: {closed}\n{}",
        run.output()
    );
    finish_present(&mut run, "pick");
    evidence("pick", &[opened, closed, outcome]);
    eprintln!("[pick] clicked=({cx},{cy}) foreground before={before:#x} after={after:#x}");
}

#[test]
fn present_block_opens_and_closes_while_the_main_thread_is_blocked() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut run = spawn("block", trial_point().0, true);
    assert_started_present(&run);

    wait_line(&run, OUTCOME, 0);
    let all = run.output();
    let lines: Vec<&str> = all.lines().collect();
    let at = |needle: &str| {
        index_of(&lines, needle).unwrap_or_else(|| panic!("「{needle}」が無い。\n{all}"))
    };
    let (begin, opened, closed, end, outcome) = (
        at(BLOCK_BEGIN),
        at(OPENED),
        at(CLOSED),
        at(BLOCK_END),
        at(OUTCOME),
    );
    assert!(
        begin < opened && opened < closed && closed < end && end < outcome,
        "塞ぎの始まり < 開く < 閉じる < 塞ぎの終わり < 結果 の順でない\
         （{begin} {opened} {closed} {end} {outcome}）。\n{all}"
    );
    finish_present(&mut run, "block");
    evidence(
        "block",
        &[begin, opened, closed, end, outcome].map(|i| lines[i].to_owned()),
    );
}

#[test]
fn absent_cycle_answers_unavailable_once_without_any_window() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut run = spawn("cycle", trial_point().0, false);

    let check = wait_line(&run, RUNTIME_CHECK, 0);
    assert!(
        check.contains("outcome=\"missing\"") && check.contains("pretended=true"),
        "在否の確かめが「無い」でない: {check}\n{}",
        run.output()
    );
    let outcome = wait_line(&run, OUTCOME, 0);
    let pid = run.pid();
    let (dialogs, receivers) = (visible_dialogs(pid), notify_icon_windows(pid));

    let ended = run.wait_exit();
    let all = run.output();
    assert_exit_zero(&ended, &all);
    assert!(
        !all.contains(READY),
        "無い道で reactor_ready が出た。\n{all}"
    );
    assert_eq!(dialogs, 0, "無い道でダイアログの窓が出た。\n{all}");
    assert_eq!(
        receivers, 0,
        "無い道で通知領域のアイコンの受け口の窓が出た。\n{all}"
    );
    let outcomes = lines_with(&run, OUTCOME);
    assert_eq!(outcomes.len(), 1, "結果がちょうど 1 件のはず。\n{all}");
    assert!(
        outcome.contains("outcome=\"unavailable\"") && outcome.contains("reason="),
        "「使えない」と理由でない: {outcome}\n{all}"
    );
    assert!(!all.contains(OPENED), "無い道で部品が開いた。\n{all}");
    evidence("absent", &[check, outcome]);
    eprintln!("[absent] dialogs={dialogs} receivers={receivers} ended={ended:?}");
}

#[test]
fn rect_and_field_readers_read_the_log_shapes() {
    let line = "DEBUG areka_reactor::reactor_thread::menu: [menu::on_opened] menu opened \
                event=\"reactor_part_opened\" ticket=3 x=640 y=360 rect=Some([630, 350, 830, 410]) \
                windows=1 open_ms=12 foreground_taken=true";
    assert_eq!(rect_of(line), Some([630, 350, 830, 410]));
    assert_eq!(rect_of("rect=None"), None);
    let work = [0, 0, 1920, 1040];
    assert!(near([630, 350, 830, 410], (640, 360), work));
    assert!(!near([630, 350, 830, 410], (0, 0), work));
    assert!(!near(work, (640, 360), work), "全面の矩形は近くと見ない");
    assert!(
        !near([600, 300, 1700, 400], (640, 360), work),
        "幅が作業域の半分を越える"
    );
    assert!(
        !near([600, 300, 700, 900], (640, 360), work),
        "高さが作業域の半分を越える"
    );
    assert_eq!(
        field_u64("event=\"reactor_stop\" waited_ms=42 x", "waited_ms"),
        Some(42)
    );
}
