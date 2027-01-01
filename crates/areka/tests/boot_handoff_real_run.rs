//! 二重起動の実機の確かめ: 本物の areka を同じ記憶の置き場で 2 つ起こし、2 つ目が 1 つ目に頼んで終わることを見る。
//!
//! 検体 emo2 の根に `konnoyayame` を足して 1 つ目を起こし、試験のプロセスの最大化した窓を前へ出して、
//! ゴーストの窓が全部その奥に在ることを確かめる。次に、別の空の根で `--ghost` を付けて 2 つ目を起こす。
//! - 2 つ目: 窓も MCP の待受も出さず、引き渡しの記録を 1 件残し、終了コード 0 で終わる。
//! - 1 つ目: さっき奥に在った窓が全部、最大化した窓より手前に出る。MCP のゴーストの一覧に 2 体目が並ぶ。
//!
//! 話し始めても窓は手前に出るので、その設定を切ってから測る。重なりは OS の窓の順で読む。最大化した窓は
//! 入力先でもあるので、裏のプロセスの窓がその手前へ出たことまでは言える。言えないのは、利用者が
//! エクスプローラーから起こしたときの入力先の移り方と、2 体目の窓がほかのアプリの手前に出るか。
//!
//! 本物の窓を出し、マウスを `SendInput` で 1 回クリックするので、排他テストの机を持ち、画面のロックが無いときだけ
//! 回す。有効にするのは環境変数 `AREKA_BOOT_HANDOFF_REAL_RUN`（空でない値）。根・記憶の置き場・記録は、
//! どれも窓口 `real-run-kit` の回の置き場と検体の写し（`target\` の下）で、落ちた回だけが残る。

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

use std::thread::sleep;
use std::time::{Duration, Instant};

use bindings::{
    GW_HWNDPREV, GetWindow, HWND, HWND_NOTOPMOST, HWND_TOPMOST, POINT, WS_MAXIMIZE,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE, WindowFromPoint,
};
use common::{copy_dir, lines_with, place, screen_unavailable, spawn_other_window};
use desktop::{Child, click, foreground, hwnds, trial_point, wait_line};
use real_run_kit::{EndedBy, Launch, RealRun};
use sample_ghost_kit::SampleRoot;

const REAL_RUN_ENV: &str = "AREKA_BOOT_HANDOFF_REAL_RUN";
/// 2 体目の検体（フォルダ名）と、その descript の `name`。
const SECOND: &str = "konnoyayame";
const SECOND_NAME: &str = "はろーYAYAわーるど";
const WINDOWS_OPENED: &str = "本物のゴースト窓を開きました";
const MCP_STARTED: &str = "MCP: 待受を始めた";
const HANDED_OVER: &str = "event=\"boot_request_handed_over\"";
/// 窓の重なりが変わるのを待つ上限。
const ORDER_LIMIT: Duration = Duration::from_secs(10);

/// `window` より手前に在る最上位の窓。
fn in_front_of(window: isize) -> Vec<isize> {
    let mut front = Vec::new();
    let mut at = window as HWND;
    // 辿る間に並びが変わると同じ窓へ戻りうるので、枚数で止める。
    while front.len() < 4096 {
        // SAFETY: 値だけを返す照会でポインタを渡さない。前が無ければ null を返すだけ。
        at = unsafe { GetWindow(at, GW_HWNDPREV as u32) };
        if at.is_null() {
            break;
        }
        front.push(at as isize);
    }
    front
}

/// `done` が真になるまで待つ（上限で偽）。
fn wait_order(done: impl Fn() -> bool) -> bool {
    let until = Instant::now() + ORDER_LIMIT;
    while !done() {
        if Instant::now() >= until {
            return false;
        }
        sleep(Duration::from_millis(100));
    }
    true
}

/// 主のモニタに最大化した他のアプリの窓を出し、利用者と同じくクリックで入力先にする。
fn cover_screen() -> isize {
    let (_, work) = trial_point();
    let style = (WS_OVERLAPPEDWINDOW | WS_MAXIMIZE | WS_VISIBLE) as u32;
    let cover = spawn_other_window(work, style);
    // 裏のプロセスの窓は `HWND_TOP` では入力先の窓の手前へ出られないので、帯に入れてから戻す。
    for after in [HWND_TOPMOST, HWND_NOTOPMOST] {
        place(cover, after).unwrap_or_else(|e| panic!("最大化した窓を前へ出せません: {e}"));
    }
    // 左の縁の中ほど。窓の中なので、押しても入力先になるほかは何も起きない。
    let (x, y) = (work[0] + 20, (work[1] + work[3]) / 2);
    // SAFETY: POINT を値で渡す照会でポインタを渡さない。
    let under = || unsafe { WindowFromPoint(POINT { x, y }) } as isize;
    assert!(
        wait_order(|| under() == cover),
        "無効な走り: 点 ({x},{y}) の下が最大化した窓にならない（{:#x}）",
        under()
    );
    click(x, y);
    cover
}

#[test]
#[ignore = "GUI: 本物の areka を起こして窓を出し、マウスを送る（排他テストの机で --ignored gui_）"]
fn gui_second_areka_hands_over_and_first_comes_to_front() {
    if std::env::var(REAL_RUN_ENV).map_or(true, |v| v.trim().is_empty()) {
        eprintln!("skip: {REAL_RUN_ENV} が無いので実機の確かめを飛ばす");
        return;
    }
    if let Some(why) = screen_unavailable() {
        panic!("無効な走り: {why}。画面のロックとスクリーンセーバーが無い間に回す");
    }

    let run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::SampleRoot {
            name: "emo2".into(),
        })
        .rust_log("info,areka_session::other_ghost_notice=debug")
        .safety_exit(Duration::from_secs(180))
        .before_spawn(|s| {
            let second = SampleRoot::acquire(SECOND).expect("konnoyayame は登記済みの検体");
            copy_dir(second.folder(), &s.root().join("ghost").join(SECOND));
        })
        .spawn();
    let mut first = Child {
        run,
        reactor_tid: None,
    };
    wait_line(&first.run, "event=\"steady_talk_done\"", 0);
    first
        .run
        .call_until(
            "set_property",
            r#"{"property_name":"areka.window.raiseontalk","value":"false"}"#,
            "OK",
        )
        .unwrap_or_else(|e| panic!("「話すときに手前に出る」を切れません: {e}"));

    let cover = cover_screen();
    // タスクバーのボタンを持つ 0×0 の窓は、手前に出す窓ではない。
    let mut ghost_windows = first.others();
    ghost_windows.retain(|w| w.rect[2] > w.rect[0] && w.rect[3] > w.rect[1]);
    let ghost_windows = hwnds(&ghost_windows);
    assert!(!ghost_windows.is_empty(), "ゴーストの窓が見つからない");
    let covered = || {
        let front = in_front_of(cover);
        foreground() == cover && !ghost_windows.iter().any(|h| front.contains(h))
    };
    assert!(
        wait_order(covered),
        "無効な走り: ゴーストの窓が最大化した窓に隠れない。窓 {cover:#x}・入力先 {:#x}・ゴースト {ghost_windows:x?}・手前 {:x?}",
        foreground(),
        in_front_of(cover)
    );

    let mut second = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .profile_dir(first.run.run_dir().join("profile"))
        .arg("--ghost")
        .arg(SECOND_NAME)
        .spawn();
    let ended = second.wait_exit();
    assert_eq!(ended.status.code(), Some(0), "{}", second.output());
    assert_eq!(
        lines_with(&second, HANDED_OVER).len(),
        1,
        "{}",
        second.output()
    );
    for mark in [WINDOWS_OPENED, MCP_STARTED] {
        // 1 つ目に在ることも見て、記録の文が変わったときに素通りさせない。
        assert!(!lines_with(&first.run, mark).is_empty(), "{mark}");
        assert!(lines_with(&second, mark).is_empty(), "{}", second.output());
    }

    let raised = || {
        let front = in_front_of(cover);
        ghost_windows.iter().all(|h| front.contains(h))
    };
    assert!(
        wait_order(raised),
        "ゴーストの窓が最大化した窓の手前に出ない。窓 {cover:#x}・ゴースト {ghost_windows:x?}・手前 {:x?}\n{}",
        in_front_of(cover),
        first.run.output()
    );
    let list = first
        .run
        .call_until("get_active_ghost_list", "{}", SECOND_NAME)
        .unwrap_or_else(|e| panic!("2 体目が並びません: {e}\n{}", first.run.output()));
    assert_eq!(list.text.lines().count(), 2, "{}", list.text);

    // 閉じる知らせ 1 回で降りるのは 1 席だけなので、2 体目を、起動の台詞の後に `\-` で先に降ろす。
    wait_line(&first.run, "notice=\"OnGhostCallComplete\"", 0);
    first
        .run
        .call_until(
            "sakurascript",
            &format!(r#"{{"script":"\\-","ghost_name":"{SECOND_NAME}"}}"#),
            "OK",
        )
        .unwrap_or_else(|e| panic!("2 体目へ \\- を流せません: {e}\n{}", first.run.output()));
    wait_line(&first.run, "event=\"seat_unseated\"", 0);
    let ended = first.run.close();
    assert_eq!(ended.by, EndedBy::UserClose, "{}", first.run.output());
}
