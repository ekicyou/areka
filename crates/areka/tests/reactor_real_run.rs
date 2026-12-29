//! WinUI3 の土台（reactor）の実機の確かめ。
//!
//! 検体 emo2 の子の areka を `real-run-kit` で立て、最小の消費者の筋書き（`AREKA_REACTOR_TRIAL`）を
//! 走らせ、記録と窓の列挙と `SendInput` で土台の働きを確かめる。子は有界の自動終了で終わる
//! （`cycle` だけは、土台の窓へ送った外からの `WM_CLOSE` を閉鎖要求として受け、タスクバーのボタンの
//! 「ウィンドウを閉じる」と同じ道で終わる）。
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
#[path = "reactor_real_run/desktop.rs"]
mod desktop;
#[path = "reactor_real_run/menu_look.rs"]
mod menu_look;
#[path = "reactor_real_run/probe.rs"]
mod probe;
#[path = "reactor_real_run/screens.rs"]
mod screens;
#[path = "reactor_real_run/tooltip.rs"]
mod tooltip;
#[path = "reactor_real_run/tray.rs"]
mod tray;

use std::thread::sleep;
use std::time::{Duration, Instant};

use bindings::{HWND, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, PostMessageW, WM_CLOSE};
use common::{lines_with, mouse, wait_new};
use desktop::{
    DESK, HOST_CLASS, NOTIFY_ICON_TITLE, WAIT_SECS, foreground, gate_closed, rect_of, trial_point,
    wait_line, windows_of,
};
use real_run_kit::{Ended, EndedBy, Launch, RealRun, Run};

const TRIAL_ENV: &str = "AREKA_REACTOR_TRIAL";
/// 部品の開閉（`debug!`）まで開ける。
const RUST_LOG: &str = "info,areka_reactor=debug,areka::reactor=debug";
const SAFETY_EXIT: Duration = Duration::from_secs(60);
const DEADLINE: Duration = Duration::from_secs(120);

const RUNTIME_CHECK: &str = "event=\"reactor_runtime_check\"";
const READY: &str = "event=\"reactor_ready\"";
const OPENED: &str = "event=\"reactor_part_opened\"";
const CLOSED: &str = "event=\"reactor_part_closed\"";
const OUTCOME: &str = "event=\"reactor_trial_outcome\"";
const NOT_OPENED: &str = "event=\"reactor_trial_not_opened\"";
const BLOCK_BEGIN: &str = "event=\"reactor_trial_block_begin\"";
const BLOCK_END: &str = "event=\"reactor_trial_block_end\"";
const STOP: &str = "event=\"reactor_stop\"";
const REQUESTED: &str = "event=\"reactor_close_requested\"";
const TEXT_OPENED: &str = "event=\"reactor_text_window_opened\"";
const TEXT_RAISED: &str = "event=\"reactor_text_window_raised\"";
const TEXT_CLOSED: &str = "event=\"reactor_text_window_closed\"";
const APP_EXIT: &str = "event=\"app_exit\"";
const SETTINGS_OPENED: &str = "event=\"reactor_settings_window_opened\"";
const SETTINGS_RAISED: &str = "event=\"reactor_settings_window_raised\"";
const SETTINGS_CLOSED: &str = "event=\"reactor_settings_window_closed\"";
/// 設定の窓の題（本体の `settings::model` の題）。
const SETTINGS_TITLE: &str = "設定";
/// バージョン情報の窓の題（本体の `version_info::TITLE`）。
const INFO_TITLE: &str = "areka のバージョン情報";
/// 説明書の窓の題の末尾（本体の `readme_window::title`）。
const README_TITLE_SUFFIX: &str = " の説明書";
const README_LOADED: &str = "event=\"readme_window_loaded\"";
const README_REQUESTED: &str = "event=\"readme_window_requested\"";
/// 1 秒の窓ごとの tick の行（`wintf::tick=debug`）。
const TICK: &str = "[tick] kind=window";
/// 主スレッドが止まっていないと見る tick の窓の実長の上限。
const TICK_WINDOW_LIMIT_MS: u64 = 2_000;
const README_RUST_LOG: &str = "info,areka_reactor=debug,areka::reactor=debug,\
                               areka::menu::readme_load=debug,wintf::tick=debug";
const VERSION_INFO_WINDOW: u64 = 0;
const README_WINDOW: u64 = 1;
/// 試験で置く大きな説明書の大きさ。
const BIG_README_BYTES: usize = 1 << 20;
/// 在る机の走りで出てはならない記録。
const FAILURES: [&str; 6] = [
    "event=\"reactor_start_failed\"",
    "event=\"reactor_ended_unexpectedly\"",
    "event=\"reactor_job_failed\"",
    "event=\"reactor_notify_icon_unavailable\"",
    "event=\"reactor_stop_timeout\"",
    "[host::HostWindow]",
];

/// `MessageBoxW` のダイアログの窓のクラス。
const DIALOG_CLASS: &str = "#32770";
const TRIAL_ITEM_ID: &str = "id=1";
/// 出た矩形を座標の近くと見る余白（物理の画素）。
const NEAR_PX: i32 = 64;
/// 終了の道で止めるときの上限（本体の `STOP_LIMIT`）。
const STOP_LIMIT_MS: u64 = 3_000;
const CYCLE_ROUNDS: usize = 20;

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

/// 走っている土台の窓へ外から `WM_CLOSE` を送り、窓が残り、閉鎖要求が終了の道へ渡されることを見る。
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
    // 閉鎖要求の記録は、窓が WM_CLOSE で壊されなかった証になる。
    let requested = wait_line(run, REQUESTED, 0);
    assert!(
        requested.contains("window=\"host\""),
        "閉鎖要求が土台の窓のものでない: {requested}"
    );
    // 終了の道でアプリが台詞なしに閉じると reactor が止まって窓が消えうる。消えてよいのはその止まりの後だけ。
    if host_windows(pid) != hosts {
        let stop = wait_line(run, STOP, 0);
        evidence("cycle", &[stop]);
    }
    evidence("cycle", &[requested]);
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

/// 子が終わるのを待ち、終わり方・終了コード 0・止める上限の内・失敗の記録が無いことを見る。
fn finish_present(run: &mut Run, tag: &str, by: EndedBy) -> Ended {
    let ended = run.wait_exit();
    assert_ended_present(run, ended, tag, by)
}

/// 終わった子の終わり方・終了コード 0・止める上限の内・失敗の記録が無いことを見る。
fn assert_ended_present(run: &Run, ended: Ended, tag: &str, by: EndedBy) -> Ended {
    let all = run.output();
    assert_exit_zero(&ended, &all, by);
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

fn assert_exit_zero(ended: &Ended, all: &str, by: EndedBy) {
    assert_eq!(ended.by, by, "終わり方が違う。\n{all}");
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
    assert_eq!(
        closed.len(),
        CYCLE_ROUNDS,
        "閉じるが 20 件のはず。\n{}",
        run.output()
    );
    for l in &closed {
        assert!(
            l.contains("foreground_restored="),
            "閉じて前面を戻したかの欄が無い: {l}"
        );
    }
    let not_opened = lines_with(&run, NOT_OPENED);
    assert_eq!(
        not_opened.len(),
        0,
        "開いた知らせが届かなかった回があります。\n{}",
        run.output()
    );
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
    let ended = finish_present(&mut run, "cycle", EndedBy::UserClose);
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
    finish_present(&mut run, "pick", EndedBy::SafetyExit);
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
    finish_present(&mut run, "block", EndedBy::SafetyExit);
    evidence(
        "block",
        &[begin, opened, closed, end, outcome].map(|i| lines[i].to_owned()),
    );
}

fn info_windows(pid: u32) -> Vec<HWND> {
    windows_of(pid)
        .into_iter()
        .filter(|w| w.title == INFO_TITLE)
        .map(|w| w.h)
        .collect()
}

#[test]
fn present_info_opens_raises_and_closes_only_the_window_on_close_request() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut run = spawn("info", (0, 0), true);
    assert_started_present(&run);

    let opened = wait_line(&run, TEXT_OPENED, 0);
    assert!(
        field_u64(&opened, "open_ms").is_some(),
        "開くまでの時間の欄が無い: {opened}"
    );
    let raised = wait_line(&run, TEXT_RAISED, 0);
    let pid = run.pid();
    let infos = info_windows(pid);
    assert_eq!(
        infos.len(),
        1,
        "前へ出した後も題「{INFO_TITLE}」の窓が 1 つのはず。\n{}",
        run.output()
    );
    let hosts = host_windows(pid);
    // SAFETY: infos[0] は列挙で得た子の窓のハンドルで、送るだけで中身は読まない。
    let posted = unsafe { PostMessageW(infos[0], WM_CLOSE as u32, 0, 0) }.as_bool();
    assert!(posted, "バージョン情報の窓へ WM_CLOSE を送れません");

    let closed = wait_line(&run, TEXT_CLOSED, 0);
    sleep(Duration::from_millis(500));
    let all = run.output();
    assert!(
        info_windows(pid).is_empty(),
        "閉鎖要求の後に題「{INFO_TITLE}」の窓が残った。\n{all}"
    );
    assert_eq!(hosts.len(), 1, "土台の窓が 1 つのはず。\n{all}");
    assert_eq!(
        host_windows(pid),
        hosts,
        "窓の閉鎖要求で土台の窓が消えた。\n{all}"
    );
    assert!(
        !all.contains(APP_EXIT) && !all.contains(STOP),
        "窓の閉鎖要求で areka か土台が終わった。\n{all}"
    );

    let ended = run.close();
    assert_ended_present(&run, ended, "info", EndedBy::UserClose);
    evidence("info", &[opened, raised, closed]);
}

#[test]
fn present_info_closes_with_areka_while_the_window_is_open() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut run = spawn("info", (0, 0), true);
    assert_started_present(&run);

    let opened = wait_line(&run, TEXT_OPENED, 0);
    let pid = run.pid();
    assert_eq!(
        info_windows(pid).len(),
        1,
        "題「{INFO_TITLE}」の窓が 1 つのはず。\n{}",
        run.output()
    );

    let ended = run.close();
    let ended = assert_ended_present(&run, ended, "info-exit", EndedBy::UserClose);
    let closed = lines_with(&run, TEXT_CLOSED);
    evidence("info-exit", &[opened]);
    evidence("info-exit", &closed);
    eprintln!("[info-exit] ended={ended:?}");
}

fn settings_windows(pid: u32) -> Vec<HWND> {
    windows_of(pid)
        .into_iter()
        .filter(|w| w.title == SETTINGS_TITLE)
        .map(|w| w.h)
        .collect()
}

#[test]
fn present_settings_opens_raises_and_closes_only_the_window_on_close_request() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut run = spawn("settings", (0, 0), true);
    assert_started_present(&run);

    let opened = wait_line(&run, SETTINGS_OPENED, 0);
    assert!(
        field_u64(&opened, "open_ms").is_some(),
        "開くまでの時間の欄が無い: {opened}"
    );
    let raised = wait_line(&run, SETTINGS_RAISED, 0);
    let pid = run.pid();
    let settings = settings_windows(pid);
    assert_eq!(
        settings.len(),
        1,
        "前へ出した後も題「{SETTINGS_TITLE}」の窓が 1 つのはず。\n{}",
        run.output()
    );
    let hosts = host_windows(pid);
    // SAFETY: settings[0] は列挙で得た子の窓のハンドルで、送るだけで中身は読まない。
    let posted = unsafe { PostMessageW(settings[0], WM_CLOSE as u32, 0, 0) }.as_bool();
    assert!(posted, "設定の窓へ WM_CLOSE を送れません");

    let closed = wait_line(&run, SETTINGS_CLOSED, 0);
    sleep(Duration::from_millis(500));
    let all = run.output();
    assert!(
        settings_windows(pid).is_empty(),
        "閉鎖要求の後に題「{SETTINGS_TITLE}」の窓が残った。\n{all}"
    );
    assert_eq!(hosts.len(), 1, "土台の窓が 1 つのはず。\n{all}");
    assert_eq!(
        host_windows(pid),
        hosts,
        "窓の閉鎖要求で土台の窓が消えた。\n{all}"
    );
    assert!(
        !all.contains(APP_EXIT) && !all.contains(STOP),
        "窓の閉鎖要求で areka か土台が終わった。\n{all}"
    );

    let ended = run.close();
    assert_ended_present(&run, ended, "settings", EndedBy::UserClose);
    evidence("settings", &[opened, raised, closed]);
}

#[test]
fn present_settings_closes_with_areka_while_the_window_is_open() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut run = spawn("settings", (0, 0), true);
    assert_started_present(&run);

    let opened = wait_line(&run, SETTINGS_OPENED, 0);
    let pid = run.pid();
    assert_eq!(
        settings_windows(pid).len(),
        1,
        "題「{SETTINGS_TITLE}」の窓が 1 つのはず。\n{}",
        run.output()
    );

    let ended = run.close();
    let ended = assert_ended_present(&run, ended, "settings-exit", EndedBy::UserClose);
    let closed = lines_with(&run, SETTINGS_CLOSED);
    assert!(
        !closed.is_empty(),
        "areka を終えたときに設定の窓の閉じた記録が無い"
    );
    evidence("settings-exit", &[opened]);
    evidence("settings-exit", &closed);
    eprintln!("[settings-exit] ended={ended:?}");
}

/// 筋書き `readme` で起こす。`big` なら起こす前に写しのゴーストへ約 1MB の `readme.txt` を置く。
fn spawn_readme(big: bool) -> Run {
    let mut spec = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::Sample {
            name: "emo2".into(),
            balloon: Some("emo2-kakukaku".into()),
        })
        .rust_log(README_RUST_LOG)
        .safety_exit(SAFETY_EXIT)
        .deadline(DEADLINE)
        .env(TRIAL_ENV, "readme:0,0")
        .real_reactor_runtime();
    if big {
        spec = spec.before_spawn(|staged| {
            let ghost = staged
                .ghost_folder()
                .expect("検体の写しのゴーストのフォルダが無い");
            std::fs::write(ghost.join("readme.txt"), big_readme())
                .unwrap_or_else(|e| panic!("大きな説明書を置けない: {} ({e})", ghost.display()));
            // 説明書の名前を探す順がどちらでも readme.txt が開くようにする。
            if let Err(e) = std::fs::remove_file(ghost.join("readme.md"))
                && e.kind() != std::io::ErrorKind::NotFound
            {
                panic!("readme.md を消せない: {} ({e})", ghost.display());
            }
        });
    }
    spec.spawn()
}

fn big_readme() -> String {
    let mut text = String::with_capacity(BIG_README_BYTES + 128);
    let mut n = 0;
    while text.len() < BIG_README_BYTES {
        n += 1;
        text.push_str(&format!(
            "{n:06} areka readme real-run line, long enough to wrap in a narrow window.\r\n"
        ));
    }
    text
}

fn readme_windows(pid: u32) -> Vec<HWND> {
    windows_of(pid)
        .into_iter()
        .filter(|w| w.title.ends_with(README_TITLE_SUFFIX))
        .map(|w| w.h)
        .collect()
}

fn is_window(line: &str, window: u64) -> bool {
    field_u64(line, "window") == Some(window)
}

/// `event` の行のうち窓 `window` のものが出るまで待つ。
fn wait_window_line(run: &Run, event: &str, window: u64) -> String {
    let until = Instant::now() + Duration::from_secs(WAIT_SECS);
    while Instant::now() < until {
        if let Some(l) = lines_with(run, event)
            .into_iter()
            .find(|l| is_window(l, window))
        {
            return l;
        }
        sleep(Duration::from_millis(100));
    }
    panic!(
        "窓 {window} の「{event}」が {WAIT_SECS} 秒の内に出ませんでした。\n{}",
        run.output()
    )
}

#[test]
fn present_readme_close_request_closes_only_the_readme_window() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut run = spawn_readme(false);
    assert_started_present(&run);

    let info_opened = wait_window_line(&run, TEXT_OPENED, VERSION_INFO_WINDOW);
    let readme_opened = wait_window_line(&run, TEXT_OPENED, README_WINDOW);
    let raised = wait_window_line(&run, TEXT_RAISED, README_WINDOW);
    let pid = run.pid();
    let readmes = readme_windows(pid);
    assert_eq!(
        readmes.len(),
        1,
        "前へ出した後も題「…{README_TITLE_SUFFIX}」の窓が 1 つのはず。\n{}",
        run.output()
    );
    assert_eq!(
        info_windows(pid).len(),
        1,
        "バージョン情報の窓が 1 つのはず。\n{}",
        run.output()
    );
    let hosts = host_windows(pid);
    // SAFETY: readmes[0] は列挙で得た子の窓のハンドルで、送るだけで中身は読まない。
    let posted = unsafe { PostMessageW(readmes[0], WM_CLOSE as u32, 0, 0) }.as_bool();
    assert!(posted, "説明書の窓へ WM_CLOSE を送れません");

    let closed = wait_window_line(&run, TEXT_CLOSED, README_WINDOW);
    sleep(Duration::from_millis(500));
    let all = run.output();
    assert!(
        readme_windows(pid).is_empty(),
        "閉鎖要求の後に説明書の窓が残った。\n{all}"
    );
    assert_eq!(
        lines_with(&run, TEXT_CLOSED),
        std::slice::from_ref(&closed),
        "説明書の窓の閉じだけが出るはず。\n{all}"
    );
    assert_eq!(
        info_windows(pid).len(),
        1,
        "説明書の窓の閉鎖要求でバージョン情報の窓が消えた。\n{all}"
    );
    assert_eq!(hosts.len(), 1, "土台の窓が 1 つのはず。\n{all}");
    assert_eq!(
        host_windows(pid),
        hosts,
        "窓の閉鎖要求で土台の窓が消えた。\n{all}"
    );
    assert!(
        !all.contains(APP_EXIT) && !all.contains(STOP),
        "窓の閉鎖要求で areka か土台が終わった。\n{all}"
    );

    let ended = run.close();
    assert_ended_present(&run, ended, "readme", EndedBy::UserClose);
    evidence("readme", &[info_opened, readme_opened, raised, closed]);
}

#[test]
fn present_readme_opens_a_one_megabyte_readme_while_the_character_keeps_drawing() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let mut run = spawn_readme(true);
    assert_started_present(&run);

    let loaded = wait_line(&run, README_LOADED, 0);
    let opened = wait_window_line(&run, TEXT_OPENED, README_WINDOW);
    let bytes = field_u64(&loaded, "bytes").unwrap_or(0);
    assert!(
        bytes >= BIG_README_BYTES as u64,
        "読んだ大きさが約 1MB でない（{bytes}）: {loaded}"
    );
    assert!(
        field_u64(&loaded, "elapsed_ms").is_some(),
        "読み終わりまでの時間の欄が無い: {loaded}"
    );
    assert!(
        field_u64(&opened, "open_ms").is_some(),
        "開くまでの時間の欄が無い: {opened}"
    );

    // 開いた後の tick の行が 1 本出るまで待ち、頼んでからその行までの tick の窓を見る。
    let all = run.output();
    let lines: Vec<&str> = all.lines().collect();
    let requested = index_of(&lines, README_REQUESTED)
        .unwrap_or_else(|| panic!("説明書の頼みの記録が無い。\n{all}"));
    let opened_at = lines
        .iter()
        .position(|l| l.contains(TEXT_OPENED) && is_window(l, README_WINDOW))
        .unwrap_or_else(|| panic!("説明書の窓の開きの記録が無い。\n{all}"));
    let ticks_before_open = lines[..opened_at]
        .iter()
        .filter(|l| l.contains(TICK))
        .count();
    wait_line(&run, TICK, ticks_before_open);
    let all = run.output();
    let lines: Vec<&str> = all.lines().collect();
    let first_after_open = opened_at
        + lines[opened_at..]
            .iter()
            .position(|l| l.contains(TICK))
            .unwrap_or_else(|| panic!("開いた後の tick の行が無い。\n{all}"));
    let ticks: Vec<&str> = lines[requested..=first_after_open]
        .iter()
        .copied()
        .filter(|l| l.contains(TICK))
        .collect();
    for t in &ticks {
        let t_ms = field_u64(t, "t_ms").unwrap_or(u64::MAX);
        let count = field_u64(t, "ticks").unwrap_or(0);
        assert!(
            t_ms <= TICK_WINDOW_LIMIT_MS && count > 0,
            "説明書を読み開くあいだにキャラクターの描画の tick が途切れた: {t}\n{all}"
        );
    }

    let ended = run.close();
    assert_ended_present(&run, ended, "readme-1mb", EndedBy::UserClose);
    evidence("readme-1mb", &[loaded, opened]);
    evidence(
        "readme-1mb",
        &ticks.iter().map(|t| t.to_string()).collect::<Vec<_>>(),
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
    assert_exit_zero(&ended, &all, EndedBy::SafetyExit);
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
    let raised = "INFO areka_reactor::reactor_thread::app: [app::ReactorApp::update] the open text \
                  window is brought to the front event=\"reactor_text_window_raised\" window=1";
    assert!(is_window(raised, README_WINDOW));
    assert!(!is_window(raised, VERSION_INFO_WINDOW));
    assert!(big_readme().len() >= BIG_README_BYTES);
}
