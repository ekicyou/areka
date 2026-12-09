//! 他のゴーストの呼び出しの実機の確かめ。
//!
//! 検体 emo2 の根に写し `ghost\emo2b`（名 `emo2b`）と `ghost\emo2c`（名 `emo2c`）を足して emo2 だけを起こし、
//! MCP の `sakurascript` で emo2 に `\![call,ghost,emo2b,--option=raise-event]` を流す。記録で
//! 受け付け（`ghost_call_requested`）→ `OnGhostCalling` → 起動（`ghost_call_booted`）→ 呼んだ側への
//! `OnGhostCallComplete` → 周りへの `OnOtherGhostBooted`（2 体なので受け手なし）の順を確かめる。
//! 次にキャラクターの窓を `SendInput` で右クリックしてメニューを出し、出ている popup の `HMENU` を
//! `MN_GETHMENU` で取り、「他のゴーストを呼ぶ」の子の印と灰色を `GetMenuState` で読む（Esc で閉じる）。
//! 最後に `emo2c` を同じく呼び、`OnOtherGhostBooted` が emo2b へ届くことを確かめる。
//!
//! 本物の窓を出しマウスとキーを `SendInput` で送るので、排他テストの机を持ち、画面のロックが無いときだけ回す。
//! 有効にするのは環境変数 `AREKA_GHOST_CALL_REAL_RUN`（空でない値）。未設定なら即 return する。
//! 先に要るもの: 32bit の仲介 `cargo build --manifest-path <絶対パス>\Cargo.toml -p areka-shiori-host --target i686-pc-windows-msvc`。
//!
//! 根・記憶の置き場・記録はすべて `target\gc-signoff\` の下。判定は `judgments.txt`、手順は `steps.txt`、
//! 走りの記録は `run.log`。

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

use common::{Notes, copy_dir, json, lines_with, mouse, per_monitor, wait_new};
use real_run_kit::{Launch, RealRun, Run};
use sample_ghost_kit::SampleRoot;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;
use windows_core::{BOOL, PCWSTR, PWSTR, w};

use bindings::{
    EnumWindows, FindWindowW, GW_OWNER, GetForegroundWindow, GetMenuItemCount, GetMenuState,
    GetMenuStringW, GetSubMenu, GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    HMENU, HWND, INPUT, INPUT_0, INPUT_KEYBOARD, IsWindowVisible, KEYBDINPUT, KEYEVENTF_KEYUP,
    LPARAM, MF_BYPOSITION, MF_CHECKED, MF_DISABLED, MF_GRAYED, MN_GETHMENU, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, POINT, RECT, SPI_GETSCREENSAVERRUNNING, SendInput, SendMessageW,
    SystemParametersInfoW, VK_ESCAPE, WindowFromPoint,
};
use common::handle_from_raw;

const REAL_RUN_ENV: &str = "AREKA_GHOST_CALL_REAL_RUN";
/// 呼び出しの判定の分岐（受け付け・断り・起動・知らせ・受け口）と SHIORI へ送る要求を開ける。
const RUST_LOG: &str = "info,kanade=trace,areka_session::ghost_call=debug,\
areka_session::ghost_call_progress=debug,areka_session::other_ghost_notice=debug,\
areka_session::seat_arrival=debug,areka_runtime::call_cue=debug,areka::menu=debug";
const SAKURA: &str = "むらさき";
const STEADY: &str = "event=\"steady_talk_done\"";
const COMPLETE: &str = "notice=\"OnGhostCallComplete\"";
const OTHER_BOOTED: &str = "notice=\"OnOtherGhostBooted\"";

/// `descript.txt`（UTF-8）の `name,` の値。
fn ghost_name(descript: &Path) -> String {
    std::fs::read_to_string(descript)
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("name,").map(str::to_owned))
        .expect("descript.txt に name が無い")
}

/// `descript.txt`（UTF-8）の `name,` の行を差し替える。
fn rename_ghost(descript: &Path, name: &str) {
    let text = std::fs::read_to_string(descript).unwrap();
    let out: Vec<String> = text
        .lines()
        .map(|l| {
            if l.starts_with("name,") {
                format!("name,{name}")
            } else {
                l.to_string()
            }
        })
        .collect();
    std::fs::write(descript, out.join("\r\n") + "\r\n").unwrap();
}

/// shortcut: 入力の desktop の名は読まない。ロック中は入力先の窓が無いので、今はそれで拾う。
fn screen_unavailable() -> Option<String> {
    let mut running = BOOL(0);
    // SAFETY: running は呼び出しのあいだ生きる BOOL で、SPI_GETSCREENSAVERRUNNING はそれへ書く。
    let r = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENSAVERRUNNING as u32,
            0,
            (&raw mut running).cast(),
            0,
        )
    };
    if !r.as_bool() || running.as_bool() {
        return Some(format!(
            "スクリーンセーバーが動いている（読みの返り {r:?}）"
        ));
    }
    // SAFETY: 引数もポインタも無い照会。
    if unsafe { GetForegroundWindow() }.is_null() {
        return Some("入力先の窓が無い（画面のロックなど）".into());
    }
    None
}

/// 台本を `ghost` へ流す（再生中で断られたら 1 秒おきに 30 回まで送り直す）。
fn send(run: &mut Run, n: &mut Notes, ghost: &str, script: &str) {
    for attempt in 0..30 {
        let reply = run.call(
            "sakurascript",
            &format!(
                "{{\"script\":{},\"ghost_name\":{}}}",
                json(script),
                json(ghost)
            ),
        );
        n.note(format!("send {script} attempt={attempt} reply={reply:?}"));
        let refused = reply
            .as_ref()
            .is_ok_and(|r| r.text.contains("cannot accept a script now"));
        if !refused {
            return;
        }
        sleep(Duration::from_secs(1));
    }
}

/// `start` 以降で `needles` をすべて含む最初の行の番号。
fn find_from(lines: &[&str], start: usize, needles: &[&str]) -> Option<usize> {
    (start..lines.len()).find(|&i| needles.iter().all(|s| lines[i].contains(s)))
}

/// 段を順に探し、見つかった行の番号を返す（見つからない段で止める）。
fn in_order(lines: &[&str], steps: &[(&str, Vec<String>)]) -> Result<Vec<usize>, String> {
    let mut at = 0;
    let mut found = Vec::new();
    for (label, needles) in steps {
        let needles: Vec<&str> = needles.iter().map(String::as_str).collect();
        match find_from(lines, at, &needles) {
            Some(i) => {
                found.push(i);
                at = i + 1;
            }
            None => return Err(format!("{label}（{needles:?}）が行 {at} 以降に無い")),
        }
    }
    Ok(found)
}

/// 呼び出し 1 回の段（受け付け → OnGhostCalling → 起動 → OnGhostCallComplete → 周り）。
fn call_steps(to: &str, caller: &str, others: &str) -> Vec<(&'static str, Vec<String>)> {
    vec![
        (
            "受け付け",
            vec![
                "event=\"ghost_call_requested\"".into(),
                format!("to={to}"),
                "raise_event=true".into(),
                "origin=\"automatic\"".into(),
            ],
        ),
        (
            "OnGhostCalling",
            vec![
                "event=\"shiori_request\"".into(),
                "id=OnGhostCalling".into(),
                to.into(),
            ],
        ),
        (
            "起動",
            vec!["event=\"ghost_call_booted\"".into(), format!("to={to}")],
        ),
        (
            "OnGhostCallComplete",
            vec![
                "event=\"other_ghost_notice_sent\"".into(),
                COMPLETE.into(),
                format!("ghost={caller}"),
            ],
        ),
        (
            "OnOtherGhostBooted",
            vec![OTHER_BOOTED.into(), others.into()],
        ),
    ]
}

/// プロセス `pid` の見えている `title` の窓。
fn windows_of(pid: u32, title: &str) -> Vec<(HWND, [i32; 4])> {
    struct Ctx<'a> {
        pid: u32,
        title: &'a str,
        out: Vec<(HWND, [i32; 4])>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: l は windows_of の中で生きる Ctx を指し、EnumWindows の間だけ使う。
        let ctx = unsafe { &mut *(l as *mut Ctx) };
        let mut pid = 0u32;
        // SAFETY: pid はローカルの u32 で、そこへ書くだけ。
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        let mut buf = [0u16; 256];
        // SAFETY: buf はローカルの配列で、長さはスライスから渡る。
        let n =
            unsafe { GetWindowTextW(h, PWSTR(buf.as_mut_ptr()), buf.len() as i32) }.max(0) as usize;
        // SAFETY: 値だけを返す照会。
        let visible = unsafe { IsWindowVisible(h) }.as_bool();
        // バルーンの窓も同じ題を持つが、キャラクターの窓に持たれるので持ち主の有無で外す。
        // SAFETY: 値だけを返す照会。持ち主が無ければ null を返すだけ。
        let owned = !unsafe { GetWindow(h, GW_OWNER as u32) }.is_null();
        if pid == ctx.pid && visible && !owned && String::from_utf16_lossy(&buf[..n]) == ctx.title {
            let mut r = RECT::default();
            // SAFETY: r はローカルの RECT で、そこへ書くだけ。
            let _ = unsafe { GetWindowRect(h, &mut r) };
            ctx.out.push((h, [r.left, r.top, r.right, r.bottom]));
        }
        BOOL(1)
    }
    per_monitor();
    let mut ctx = Ctx {
        pid,
        title,
        out: Vec::new(),
    };
    // SAFETY: ctx は EnumWindows が戻るまで生きる。コールバックはそれを &mut で読む。
    let _ = unsafe { EnumWindows(Some(each), &raw mut ctx as LPARAM) };
    ctx.out
}

/// 窓の上で、点の下がその窓になる点（中心に近い順に 9×9 の格子から・カーソルを乗せて 300 ms 待つ）。
fn hit_point(h: HWND, rect: [i32; 4]) -> Option<(i32, i32)> {
    let (w, ht) = (rect[2] - rect[0], rect[3] - rect[1]);
    let mut pts: Vec<(i32, i32)> = (1..10)
        .flat_map(|i| (1..10).map(move |j| (rect[0] + w * i / 10, rect[1] + ht * j / 10)))
        .collect();
    let (cx, cy) = (rect[0] + w / 2, rect[1] + ht / 2);
    pts.sort_by_key(|(x, y)| (x - cx).pow(2) + (y - cy).pow(2));
    pts.into_iter().find(|(x, y)| {
        mouse(0, *x, *y);
        sleep(Duration::from_millis(300));
        // SAFETY: POINT を値で渡す照会。
        let under = unsafe { WindowFromPoint(POINT { x: *x, y: *y }) };
        under == h
    })
}

fn key(vk: i32, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD as u32,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk as u16,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP as u32 } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// メニューの 1 項目（名前・印・灰色・子）。
#[derive(Debug)]
struct Item {
    label: String,
    checked: bool,
    grayed: bool,
    children: Vec<Item>,
}

fn read_menu(menu: HMENU, depth: u32) -> Vec<Item> {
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
            .max(0);
            // SAFETY: 値だけを返す照会。
            let state = unsafe { GetMenuState(menu, i, MF_BYPOSITION as u32) };
            // SAFETY: 値だけを返す照会。子が無ければ null の HMENU を返す。
            let sub = unsafe { GetSubMenu(menu, i as i32) };
            Item {
                label: String::from_utf16_lossy(&buf[..n as usize]),
                checked: state & MF_CHECKED as u32 != 0,
                grayed: state & (MF_GRAYED | MF_DISABLED) as u32 != 0,
                children: if sub.is_null() || depth > 0 {
                    Vec::new()
                } else {
                    read_menu(sub, depth + 1)
                },
            }
        })
        .collect()
}

/// 出ている popup のメニュー（クラス `#32768`）を読む。
fn shown_menu() -> Option<Vec<Item>> {
    // SAFETY: 定数のクラス名で探す照会。
    let popup = unsafe { FindWindowW(w!("#32768"), PCWSTR::null()) };
    if popup.is_null() {
        return None;
    }
    // SAFETY: popup の窓へ HMENU を問う。引数は使わない。
    let menu = unsafe { SendMessageW(popup, MN_GETHMENU as u32, 0, 0) };
    (menu != 0).then(|| read_menu(handle_from_raw(menu as *mut std::ffi::c_void), 0))
}

#[test]
fn ghost_call_from_script_and_menu_marks_on_emo2() {
    if std::env::var(REAL_RUN_ENV)
        .map(|v| v.trim().is_empty())
        .unwrap_or(true)
    {
        return;
    }
    if let Some(why) = screen_unavailable() {
        panic!("無効な走り: {why}。画面のロックとスクリーンセーバーが無い間に回す");
    }
    let target =
        std::path::absolute(Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\target")).unwrap();
    assert!(!target.to_string_lossy().starts_with(r"\\?\"));
    let base = target.join("gc-signoff");
    if base.exists() {
        std::fs::remove_dir_all(&base).unwrap();
    }
    let root = base.join("root");
    let profile = base.join("profile");
    {
        let sample = SampleRoot::acquire("emo2").expect("検体 emo2");
        copy_dir(sample.root(), &root);
    }
    for name in ["emo2b", "emo2c"] {
        copy_dir(&root.join(r"ghost\emo2"), &root.join("ghost").join(name));
        rename_ghost(
            &root
                .join("ghost")
                .join(name)
                .join(r"ghost\master\descript.txt"),
            name,
        );
    }
    let caller = ghost_name(&root.join(r"ghost\emo2\ghost\master\descript.txt"));
    std::fs::create_dir_all(&profile).unwrap();
    let _ = std::fs::remove_dir_all(root.join(".nar-work"));

    let mut n = Notes::new("gc", base.clone());
    n.note(format!(
        "root={} profile={} caller={caller} rust_log={RUST_LOG}",
        root.display(),
        profile.display()
    ));
    let mut run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
        .launch(Launch::Root(root.clone()))
        .profile_dir(&profile)
        .rust_log(RUST_LOG)
        .safety_exit(Duration::from_secs(300))
        .deadline(Duration::from_secs(120))
        .spawn();
    n.note(format!("pid={} port={}", run.pid(), run.mcp_port()));
    let steady = wait_new(&run, STEADY, 0, 90);
    n.note(format!("boot steady_talk_done={steady:?}"));

    // ---- 1 回目: emo2 → emo2b（周りは居ない） ----
    send(
        &mut run,
        &mut n,
        &caller,
        r"\0\![call,ghost,emo2b,--option=raise-event]\e",
    );
    let first = wait_new(&run, COMPLETE, 0, 120);
    let _ = wait_new(&run, OTHER_BOOTED, 0, 10);
    n.note(format!("call1 complete={first:?}"));

    // ---- メニュー: emo2・emo2b に印と灰色、emo2c は無印で選べる ----
    let chars = windows_of(run.pid(), SAKURA);
    n.note(format!("char windows {SAKURA}: {chars:?}"));
    let hit = chars
        .iter()
        .find_map(|&(h, r)| hit_point(h, r).map(|p| (h, p)));
    let shown0 = lines_with(&run, "event=\"menu_shown\"").len();
    let mut menu = None;
    if let Some((h, (x, y))) = hit {
        mouse(MOUSEEVENTF_RIGHTDOWN, x, y);
        mouse(MOUSEEVENTF_RIGHTUP, x, y);
        let shown = wait_new(&run, "event=\"menu_shown\"", shown0, 10);
        n.note(format!(
            "right click hwnd={h:?} at=({x},{y}) shown={shown:?}"
        ));
        sleep(Duration::from_millis(500));
        menu = shown_menu();
        n.note(format!("menu={menu:#?}"));
        let dismissed0 = lines_with(&run, "event=\"menu_dismissed\"").len();
        // SAFETY: 初期化済みの INPUT の配列と INPUT の大きさを渡す。
        unsafe {
            let mut keys = [key(VK_ESCAPE, false), key(VK_ESCAPE, true)];
            SendInput(
                keys.len() as u32,
                keys.as_mut_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        let dismissed = wait_new(&run, "event=\"menu_dismissed\"", dismissed0, 10);
        n.note(format!("escape dismissed={dismissed:?}"));
    } else {
        n.note("キャラクターの窓の上に右クリックできる点が無い");
    }
    let frame = menu
        .as_ref()
        .and_then(|m| m.iter().find(|i| i.label.contains("他のゴーストを呼ぶ")));
    let state = |label: &str| {
        frame
            .and_then(|f| f.children.iter().find(|c| c.label == label))
            .map(|c| (c.checked, c.grayed))
    };
    let (s_caller, s_b, s_c) = (state(&caller), state("emo2b"), state("emo2c"));
    n.judge(
        "メニューの「他のゴーストを呼ぶ」で動いているゴーストに印と灰色・動いていないゴーストは無印で選べる",
        s_caller == Some((true, true)) && s_b == Some((true, true)) && s_c == Some((false, false)),
        format!("{caller}={s_caller:?} emo2b={s_b:?} emo2c={s_c:?} frame={frame:?}"),
    );

    // ---- 2 回目: emo2 → emo2c（周りは emo2b） ----
    let complete1 = lines_with(&run, COMPLETE).len();
    let others1 = lines_with(&run, OTHER_BOOTED).len();
    send(
        &mut run,
        &mut n,
        &caller,
        r"\0\![call,ghost,emo2c,--option=raise-event]\e",
    );
    let second = wait_new(&run, COMPLETE, complete1, 120);
    let _ = wait_new(&run, OTHER_BOOTED, others1, 10);
    n.note(format!("call2 complete={second:?}"));

    // 閉じる知らせ 1 回で降りるのは 1 席だけなので、呼んだ 2 体を `\-` で先に降ろし、残った emo2 を閉じる。
    for name in ["emo2c", "emo2b"] {
        let unseated = format!("ghost={name} how=");
        let before = lines_with(&run, &unseated).len();
        send(&mut run, &mut n, name, r"\-");
        let line = wait_new(&run, &unseated, before, 60);
        n.note(format!("step down {name}: {line:?}"));
    }

    let ended = run.close();
    let out = run.stdout();
    let _ = std::fs::write(base.join("run.log"), run.output());
    n.note(format!("ended={ended:?}"));
    let lines: Vec<&str> = out.lines().collect();
    let first_none = "event=\"other_ghost_notice_none\"";
    for (label, to, others) in [
        ("1 回目 emo2→emo2b", "emo2b", first_none.to_owned()),
        (
            "2 回目 emo2→emo2c",
            "emo2c",
            "event=\"other_ghost_notice_sent\"".to_owned(),
        ),
    ] {
        let mut steps = call_steps(to, &caller, &others);
        if to == "emo2c" {
            steps.last_mut().unwrap().1.push("ghost=emo2b".into());
        }
        // 1 回目の段は 1 回目の受け付けから、2 回目は 2 回目の受け付けから探す。
        let start = find_from(
            &lines,
            0,
            &["event=\"ghost_call_requested\"", &format!("to={to}")],
        )
        .unwrap_or(lines.len());
        let found = in_order(&lines[start..], &steps);
        let detail = match &found {
            Ok(at) => at
                .iter()
                .map(|i| lines[start + i].trim_end().to_owned())
                .collect::<Vec<_>>()
                .join("\n  "),
            Err(e) => e.clone(),
        };
        n.judge(
            &format!("{label}: 受け付け → OnGhostCalling → 起動 → OnGhostCallComplete → OnOtherGhostBooted の順"),
            found.is_ok(),
            detail,
        );
    }
    n.save();
    let failed: Vec<_> = n.judgments.iter().filter(|j| !j.1).collect();
    assert!(
        failed.is_empty(),
        "落ちた判定: {failed:#?}\n記録: {}",
        base.display()
    );
}
