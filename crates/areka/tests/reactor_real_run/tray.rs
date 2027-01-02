//! 本物の道で、ゴーストの増減・切り替え・終了に合わせて通知領域のアイコンが増え・替わり・消えることを実機で確かめる走り。
//!
//! 根は検体 emo2 の写しに、`icon` を持つ検体 emily4（`ghost\emily4`）と、自前の 2 コマの ANI（1 コマ目が赤・
//! 2 コマ目が青）を `icon` に持つ emo2 の写し（`ghost\emo2ani`・名 `emo2&ani`）を足したもの。emo2 で起こし、
//! MCP の `sakurascript` で、emily4 を呼ぶ → emo2 を emo2ani へ切り替える → emily4 を `\-` で降ろす →
//! 閉じる、の順に進める。段ごとに、受ける窓とアイコンの番号から位置を問い合わせ（`Shell_NotifyIconGetRect`）、
//! 子の記録（`tray_icon_shown`・`tray_icon_updated`・`tray_icon_removed`）と合わせて答えを出す。
//! 前面の窓は、走りが出した別の窓を押して前面にしてから段を進め、段の後に同じ窓が前面かで見る。
//! 切り替えの後は、アイコンにマウスを重ねて、次に Win+B と矢印でアイコンを選んで、ツールチップを写す
//! （名の `&` がそのまま出るかを写しで読む）。
//! emily4 を呼んだ後は、長い初回の挨拶が済むのを待ち、インジケーターに重なるキャラクターとバルーンを隠してから写す。
//!
//! 点ごとの答えを 1 行（`<点の名> <欄>=<値> ... answer=<答え>`）にして `target\reactor-tray\icons.txt` へ書く。
//! 答えは `met`・`not_met`・`unmeasured(<理由>)`・`recorded`。子の出力の全部は `icons-child.log`、
//! アイコンの写しは `icons-<段>-uid<番号>-<回>.png`。絵が正しいか（emily4 の絵・emo2 の標準のアイコン・
//! ANI が 1 コマ目の赤で止まっているか）は写しを目で見る。`not_met` が 1 つでもあれば最後に落とす。
//!
//! 先に要るもの: emily4 の SHIORI（yaya.dll）は 32 bit なので、i686 の仲介を先に建てる。
//! `cargo build -p areka-shiori-host --target i686-pc-windows-msvc`
//!
//! 隠れているインジケーターの開き方: Windows 11 は新しいアイコンを、時計の左の `^` を押すと開く
//! 「隠れているインジケーター」に入れる。走りは、アイコンの矩形が開いたインジケーターの中に入るまで、
//! タスクバーの上の矩形（閉じている間は `^` の矩形が返る）を左クリック、開いているのに外なら Escape、
//! どちらでもなければ Win+B で通知領域へ移って Enter、を数回まで繰り返す。手で開くときも `^` を押す。

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use real_run_kit::{Launch, RealRun, Run};
use sample_ghost_kit::SampleRoot;
use windows_core::{PCWSTR, PWSTR, w};

use super::{FAILURES, RUST_LOG, assert_started_present, field_u64};
use crate::bindings::{
    FindWindowW, GetClassNameW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, HWND,
    IsWindowVisible, NOTIFYICONIDENTIFIER, RECT, Shell_NotifyIconGetRect, VK_ESCAPE, VK_LWIN,
    VK_RETURN,
};
use crate::common::{copy_dir, json, lines_with, mouse, per_monitor, wait_new};
use crate::desktop::{
    DESK, HOST_CLASS, NOTIFY_ICON_TITLE, Records, click, foreground, gate_closed, park_cursor,
    press, tap, trial_point, wait_line, windows_of,
};
use crate::probe::{close_window, spawn_other_window, verdict};

const OUT_DIR: &str = "reactor-tray";
const SAFETY_EXIT: Duration = Duration::from_secs(240);
const DEADLINE: Duration = Duration::from_secs(120);
const STEP_SECS: u64 = 45;
/// 台本を送る前に、前の段の話が済むのを待つ上限（済まなくても送り直しで進む）。
const STEADY_SECS: u64 = 20;
const SETTLE: Duration = Duration::from_millis(600);
const REVEAL_TRIES: usize = 4;
const SHOT_PAD: i32 = 4;
/// 続けて写すときの間。試験の ANI（1 コマ 0.5 秒・2 コマで 1 周 1 秒）の半周。
const SHOT_GAP: Duration = Duration::from_millis(500);
/// ツールチップが出るまで待つ長さと、写す範囲（アイコンの中ほどからの物理の画素）。
const TIP_WAIT: Duration = Duration::from_millis(1_500);
const TIP_TRIES: usize = 3;
/// マウスを左から小刻みにアイコンの中ほどへ寄せる（一度に飛ばすとツールチップが出ないことがある）。
const TIP_APPROACH: [i32; 4] = [12, 8, 4, 0];
const TIP_STEP: Duration = Duration::from_millis(60);
const TIP_AROUND: [i32; 4] = [-500, -300, 500, 200];

const STEADY: &str = "event=\"steady_talk_done\"";
const BOOT_TALK_ENDED: &str = "event=\"boot_talk_ended\"";
/// emily4 の初回の挨拶（`\w` の待ちが多く 45 秒ほど）が済むのを待つ上限。
const BOOT_TALK_SECS: u64 = 90;
/// emily4 の全部のスコープのキャラクターとバルーンを隠す（インジケーターに重なって写しを隠すため）。
const HIDE_EMILY: &str =
    r"\0\s[-1]\b[-1]\1\s[-1]\b[-1]\p[2]\s[-1]\b[-1]\p[3]\s[-1]\b[-1]\p[4]\s[-1]\b[-1]\e";
const SWITCHED: &str = "ghost_switch_done";
const ICON_SHOWN: &str = "event=\"tray_icon_shown\"";
const ICON_UPDATED: &str = "event=\"tray_icon_updated\"";
const ICON_REMOVED: &str = "event=\"tray_icon_removed\"";
const CLEAR_FAILURES: [&str; 2] = [
    "event=\"tray_icon_remove_failed\"",
    "event=\"tray_icons_clear_stopped\"",
];

const EMILY_FOLDER: &str = "emily4";
const ANI_GHOST: &str = "emo2ani";
const ANI_NAME: &str = "emo2&ani";
const ANI_FILE: &str = "tray.ani";
/// ANI の 2 コマの色（BGRA）。1 コマ目が赤。
const ANI_FRAMES: [[u8; 4]; 2] = [[0, 0, 255, 255], [255, 0, 0, 255]];
const ANI_SIDE: u32 = 32;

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

/// アイコンの中ほどが開いたインジケーターの中か、タスクバーの上か。どちらでもなければ見えない。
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

/// 段の後の前面の答え。前面が子の窓に移ったとき、土台か受ける窓なら外れ、キャラクターの窓なら測れない
/// （ゴーストの窓が出入りしたため）。`child_reactor` は、後の前面が子の窓なら土台か受ける窓か。
fn foreground_answer(same: bool, child_reactor: Option<bool>) -> &'static str {
    match (same, child_reactor) {
        (true, _) => "met",
        (false, Some(false)) => "unmeasured(character_window)",
        _ => "not_met",
    }
}

/// 記録の行の文字列の欄（`ghost="…"`）の中身。
pub(crate) fn quoted<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let rest = line.split_once(&format!(" {name}=\""))?.1;
    rest.split_once('"').map(|(v, _)| v)
}

fn uid_of(line: &str) -> Option<u32> {
    field_u64(line, " uid").map(|v| v as u32)
}

/// `descript.txt`（UTF-8）の `name` を替え、`icon` を 1 行だけにした文。
pub(crate) fn with_icon(descript: &str, name: &str, icon: &str) -> String {
    let mut out: Vec<String> = descript
        .lines()
        .filter(|l| !l.starts_with("icon,"))
        .map(|l| {
            if l.starts_with("name,") {
                format!("name,{name}")
            } else {
                l.to_owned()
            }
        })
        .collect();
    out.push(format!("icon,{icon}"));
    out.join("\r\n") + "\r\n"
}

pub(crate) fn descript_name(descript: &str) -> Option<&str> {
    descript.lines().find_map(|l| l.strip_prefix("name,"))
}

fn riff_chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    out
}

/// 一色で塗った正方形 1 枚の `.ico`（32 ビット・下から上の行・AND マスクは全部 0）。
pub(crate) fn ico_bytes(side: u32, bgra: [u8; 4]) -> Vec<u8> {
    let mut image = Vec::new();
    for v in [40u32, side, side * 2] {
        image.extend_from_slice(&v.to_le_bytes());
    }
    image.extend_from_slice(&1u16.to_le_bytes());
    image.extend_from_slice(&32u16.to_le_bytes());
    image.extend_from_slice(&[0; 24]);
    image.extend(bgra.repeat((side * side) as usize));
    let mask_row = side.div_ceil(32) * 4;
    image.extend(std::iter::repeat_n(0u8, (mask_row * side) as usize));
    let mut out = Vec::new();
    for v in [0u16, 1, 1] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&[side as u8, side as u8, 0, 0]);
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&(image.len() as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend(image);
    out
}

/// コマごとに 1 色の `.ico` を並べた ANI（1 コマ 0.5 秒）。
fn ani_bytes(side: u32, frames: &[[u8; 4]]) -> Vec<u8> {
    let n = frames.len() as u32;
    let header: Vec<u8> = [36u32, n, n, 0, 0, 0, 0, 30, 1]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut list = b"fram".to_vec();
    for &bgra in frames {
        list.extend(riff_chunk(b"icon", &ico_bytes(side, bgra)));
    }
    let mut body = b"ACON".to_vec();
    body.extend(riff_chunk(b"anih", &header));
    body.extend(riff_chunk(b"LIST", &list));
    riff_chunk(b"RIFF", &body)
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

/// 窓のクラス・題名・持ち主のプロセスを 1 つの文に。
fn describe(h: isize) -> String {
    let mut title = [0u16; 256];
    // SAFETY: title はローカルの配列で、長さはスライスから渡る。窓が無効なら 0 を返すだけ。
    let n = unsafe { GetWindowTextW(h as HWND, PWSTR(title.as_mut_ptr()), title.len() as i32) }
        .max(0) as usize;
    let mut pid = 0u32;
    // SAFETY: pid はローカルの u32 で、そこへ書くだけ。窓が無効なら 0 を返すだけ。
    unsafe { GetWindowThreadProcessId(h as HWND, &mut pid) };
    format!(
        "class={} title={:?} pid={pid}",
        class_of(h),
        String::from_utf16_lossy(&title[..n])
    )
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

/// `event` の行のうち `with` を含むもの。
fn event_lines(run: &Run, event: &str, with: &str) -> Vec<String> {
    lines_with(run, event)
        .into_iter()
        .filter(|l| l.contains(with))
        .collect()
}

/// `event` の行のうち `with` を含むものが `count` 本を超えるまで待つ（新しく出た最初の行）。
fn wait_event(run: &Run, event: &str, with: &str, count: usize) -> Option<String> {
    let until = Instant::now() + Duration::from_secs(STEP_SECS);
    loop {
        if let Some(line) = event_lines(run, event, with).into_iter().nth(count) {
            return Some(line);
        }
        if Instant::now() >= until {
            return None;
        }
        sleep(Duration::from_millis(100));
    }
}

/// 根を `target\reactor-tray\<dir>` に作り直す（emo2・emily4・emo2ani）。emo2 と emily4 の名を返す。
fn stage_root(dir: &str) -> (PathBuf, String, String) {
    let target =
        std::path::absolute(Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\target")).unwrap();
    let root = target.join(OUT_DIR).join(dir);
    if root.exists() {
        std::fs::remove_dir_all(&root)
            .unwrap_or_else(|e| panic!("{} を消せません: {e}", root.display()));
    }
    {
        let emo2 = SampleRoot::acquire("emo2").expect("検体 emo2");
        copy_dir(emo2.root(), &root);
    }
    {
        let emily = SampleRoot::acquire(EMILY_FOLDER).expect("検体 emily4");
        copy_dir(emily.folder(), &root.join("ghost").join(EMILY_FOLDER));
    }
    let _ = std::fs::remove_dir_all(root.join(".nar-work"));
    let ghost = root.join("ghost");
    copy_dir(&ghost.join("emo2"), &ghost.join(ANI_GHOST));
    let master = ghost.join(ANI_GHOST).join(r"ghost\master");
    let descript = master.join("descript.txt");
    let text = std::fs::read_to_string(&descript).expect("emo2 の descript.txt（UTF-8）");
    let emo2 = descript_name(&text)
        .expect("emo2 の descript.txt に name が無い")
        .to_owned();
    std::fs::write(&descript, with_icon(&text, ANI_NAME, ANI_FILE)).unwrap();
    std::fs::write(master.join(ANI_FILE), ani_bytes(ANI_SIDE, &ANI_FRAMES)).unwrap();
    // emily4 の descript は Shift_JIS だが name の行は ASCII。
    let emily_descript =
        std::fs::read(ghost.join(EMILY_FOLDER).join(r"ghost\master\descript.txt")).unwrap();
    let emily = descript_name(&String::from_utf8_lossy(&emily_descript))
        .expect("emily4 の descript.txt に name が無い")
        .trim()
        .to_owned();
    (root, emo2, emily)
}

/// 走りの子 1 回と、前面を見るための別の窓。
struct Icons {
    run: Run,
    rec: Records,
    receiver: isize,
    other: isize,
    other_rect: [i32; 4],
    not_met: Vec<String>,
}

impl Icons {
    /// 根で子を起こし、最初のアイコンと受ける窓を待つ。最初のアイコンの行と受ける窓の数を返す。
    fn start(
        root: &Path,
        rust_log: &str,
        rec: Records,
        other: isize,
        other_rect: [i32; 4],
    ) -> (Icons, String, usize) {
        Self::start_for(
            root,
            rust_log,
            rec,
            other,
            other_rect,
            SAFETY_EXIT,
            DEADLINE,
        )
    }

    /// `start` に、保険の自動終了と締切を渡す形。
    fn start_for(
        root: &Path,
        rust_log: &str,
        rec: Records,
        other: isize,
        other_rect: [i32; 4],
        safety_exit: Duration,
        deadline: Duration,
    ) -> (Icons, String, usize) {
        let run = RealRun::new(env!("CARGO_BIN_EXE_areka"))
            .launch(Launch::Root(root.to_path_buf()))
            .rust_log(rust_log)
            .safety_exit(safety_exit)
            .deadline(deadline)
            .real_reactor_runtime()
            .spawn();
        let mut t = Icons {
            run,
            rec,
            receiver: 0,
            other,
            other_rect,
            not_met: Vec::new(),
        };
        t.rec
            .add(format!("# root={} pid={}", root.display(), t.run.pid()));
        assert_started_present(&t.run);
        let first = wait_line(&t.run, ICON_SHOWN, 0);
        let _ = wait_new(&t.run, STEADY, 0, STEADY_SECS);
        let receivers: Vec<isize> = windows_of(t.run.pid())
            .iter()
            .filter(|w| w.title == NOTIFY_ICON_TITLE)
            .map(|w| w.h as isize)
            .collect();
        t.receiver = *receivers.first().unwrap_or_else(|| {
            panic!(
                "受ける窓（{NOTIFY_ICON_TITLE}）が無い。\n{}",
                t.run.output()
            )
        });
        (t, first, receivers.len())
    }

    fn note(&mut self, line: String) {
        if line.contains("answer=not_met") {
            self.not_met.push(line.clone());
        }
        self.rec.add(line);
    }

    /// 台本を `ghost` へ流す（再生中で断られたら 1 秒おきに 30 回まで送り直す）。
    fn send(&mut self, ghost: &str, script: &str) {
        for attempt in 0..30 {
            let reply = self.run.call(
                "sakurascript",
                &format!(
                    "{{\"script\":{},\"ghost_name\":{}}}",
                    json(script),
                    json(ghost)
                ),
            );
            self.rec.add(format!(
                "# send {script} to {ghost} attempt={attempt} reply={reply:?}"
            ));
            let refused = reply
                .as_ref()
                .is_ok_and(|r| r.text.contains("cannot accept a script now"));
            if !refused {
                return;
            }
            sleep(Duration::from_secs(1));
        }
    }

    /// 別の窓を押して前面にし、`step` の後に同じ窓が前面かを残す。
    fn keeping_foreground<T>(&mut self, label: &str, step: impl FnOnce(&mut Self) -> T) -> T {
        let (x, y) = center(self.other_rect);
        click(x, y);
        sleep(SETTLE);
        let before = foreground();
        let out = step(self);
        sleep(SETTLE);
        let after = foreground();
        let child_reactor = windows_of(self.run.pid())
            .iter()
            .find(|w| w.h as isize == after)
            .map(|w| w.class == HOST_CLASS || w.title == NOTIFY_ICON_TITLE);
        let answer = foreground_answer(before == after, child_reactor);
        self.note(format!(
            "{label}_foreground before_is_other={} after_class={} after=({}) child_pid={} answer={answer}",
            before == self.other,
            class_of(after),
            describe(after),
            self.run.pid()
        ));
        out
    }

    /// 番号ごとに、今アイコンの位置が返るかを並べる。
    fn present(&self, uids: &[u32]) -> Vec<(u32, Option<[i32; 4]>)> {
        uids.iter()
            .map(|&u| (u, icon_rect(self.receiver, u)))
            .collect()
    }

    /// 隠れているインジケーターを `uid` が見えるまで開く。見えなければ偽。
    fn reveal(&mut self, label: &str, uid: u32) -> bool {
        let taskbar = shown_window(TASKBAR_CLASS);
        let mut steps = Vec::new();
        let mut clicked_while_closed = false;
        for _ in 0..REVEAL_TRIES {
            let shown = overflow();
            let rect = icon_rect(self.receiver, uid);
            let place = placement(rect, shown, taskbar);
            let step = reveal_step(place, shown.is_some(), clicked_while_closed);
            steps.push(format!("{step:?}@{rect:?}"));
            clicked_while_closed = false;
            match step {
                Reveal::Ready => {
                    self.rec.add(format!(
                        "# {label}_reveal uid={uid} overflow={shown:?} place={} steps={steps:?}",
                        place.unwrap_or("none")
                    ));
                    return true;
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
        self.rec.add(format!(
            "# {label}_reveal uid={uid} steps={steps:?} reached=false"
        ));
        false
    }

    /// `uid` のアイコンにマウスを重ねて、次にキーボードで選んで、出たツールチップのまわりを写す。文言は写しを目で読む。
    fn tip_shot(&mut self, label: &str, uid: u32, sent: &str) {
        let mut files = Vec::new();
        for i in 0..TIP_TRIES {
            // Reopens the overflow when the previous try closed it.
            let Some(r) = self
                .reveal(label, uid)
                .then(|| icon_rect(self.receiver, uid))
                .flatten()
            else {
                self.rec
                    .add(format!("# {label}_tip_mouse try={i} reached=false"));
                continue;
            };
            let (x, y) = center(r);
            for d in TIP_APPROACH {
                mouse(0, x - d, y);
                sleep(TIP_STEP);
            }
            sleep(TIP_WAIT);
            let open = overflow().is_some();
            let shot = self.tip_around(&format!("{label}-tip-mouse-{i}"), (x, y));
            self.rec.add(format!(
                "# {label}_tip_mouse try={i} overflow_open={open} file={shot:?}"
            ));
            files.extend(shot.ok());
        }
        if self.select_by_keys(&format!("{label}_tip_keys"), uid) {
            sleep(TIP_WAIT);
            let open = overflow().is_some();
            let at = icon_rect(self.receiver, uid).map(center);
            let shot = at
                .ok_or_else(|| "no_rect".to_owned())
                .and_then(|p| self.tip_around(&format!("{label}-tip-keys"), p));
            self.rec.add(format!(
                "# {label}_tip_keys overflow_open={open} file={shot:?}"
            ));
            files.extend(shot.ok());
        }
        let answer = if files.is_empty() {
            "unmeasured(icon_not_reachable)"
        } else {
            "recorded"
        };
        self.note(format!(
            "{label}_tip uid={uid} sent={sent:?} files={files:?} answer={answer}"
        ));
        if overflow().is_some() {
            tap(VK_ESCAPE);
        }
    }

    fn tip_around(&self, name: &str, (x, y): (i32, i32)) -> Result<String, String> {
        let [l, t, r, b] = TIP_AROUND;
        self.rec
            .shot(name, [x + l, y + t, x + r, y + b])
            .map(|p| p.display().to_string())
    }

    /// インジケーターを開いてアイコンを `times` 回（`SHOT_GAP` おき）写し、閉じる。
    fn shoot(&mut self, label: &str, uids: &[u32], times: usize) {
        let reachable = uids.first().is_some_and(|&u| self.reveal(label, u));
        for i in 0..times {
            if i > 0 {
                sleep(SHOT_GAP);
            }
            for &uid in uids {
                let shot = match (reachable, icon_rect(self.receiver, uid)) {
                    (true, Some(r)) => self
                        .rec
                        .shot(
                            &format!("{label}-uid{uid}-{i}"),
                            [
                                r[0] - SHOT_PAD,
                                r[1] - SHOT_PAD,
                                r[2] + SHOT_PAD,
                                r[3] + SHOT_PAD,
                            ],
                        )
                        .map(|p| p.display().to_string()),
                    (false, _) => Err("icon_not_reachable".into()),
                    (_, None) => Err("no_rect".into()),
                };
                let answer = match &shot {
                    Ok(_) => "recorded".to_owned(),
                    Err(why) => format!("unmeasured({why})"),
                };
                self.note(format!(
                    "{label}_shot uid={uid} file={shot:?} answer={answer}"
                ));
            }
        }
        if overflow().is_some() {
            tap(VK_ESCAPE);
        }
    }
}

#[test]
fn icons_follow_two_ghosts_across_a_switch_and_are_gone_after_exit() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    per_monitor();
    let (_, work) = trial_point();
    let (root, emo2, emily) = stage_root("icons-root");
    let other_rect = [work[0] + 40, work[1] + 40, work[0] + 400, work[1] + 260];
    // Foreground checks and stray keys land on this window, not on the developer's applications.
    let other = spawn_other_window(other_rect);
    park_cursor(work);

    // ---- 起動: emo2 の 1 つ（標準のアイコン） ----
    let rec = Records::new(OUT_DIR, "icons");
    let (mut t, first, receivers) = Icons::start(&root, RUST_LOG, rec, other, other_rect);
    t.rec.add(format!("# emo2={emo2} emily={emily}"));
    let uid_a = uid_of(&first).unwrap_or_else(|| panic!("番号が無い: {first}"));
    let boot = t.present(&[uid_a, UPSTREAM_UID]);
    t.note(format!(
        "boot receivers={receivers} ghost={:?} picture={:?} present={boot:?} answer={}",
        quoted(&first, "ghost"),
        quoted(&first, "picture"),
        verdict(
            receivers == 1
                && quoted(&first, "ghost") == Some(emo2.as_str())
                && quoted(&first, "picture") == Some("standard")
                && boot[0].1.is_some()
                && boot[1].1.is_none()
        )
    ));
    t.shoot("boot", &[uid_a], 1);

    // ---- 呼ぶ: emily4 のアイコンが 1 つ増えて 2 つ（emily4 の絵） ----
    let a_with = format!(" uid={uid_a} ");
    let removed_before = lines_with(&t.run, ICON_REMOVED).len();
    let a_shown_before = event_lines(&t.run, ICON_SHOWN, &a_with).len();
    let boot_talks = lines_with(&t.run, BOOT_TALK_ENDED).len();
    let called = t.keeping_foreground("call", |t| {
        t.send(&emo2, &format!(r"\0\![call,ghost,{emily}]\e"));
        wait_event(&t.run, ICON_SHOWN, &format!("ghost=\"{emily}\""), 0)
    });
    let Some(called) = called else {
        panic!("emily4 のアイコンが出なかった。\n{}", t.run.output());
    };
    let uid_b = uid_of(&called).unwrap_or_else(|| panic!("番号が無い: {called}"));
    let two = t.present(&[uid_a, uid_b]);
    let a_reshown = event_lines(&t.run, ICON_SHOWN, &a_with).len() - a_shown_before;
    t.note(format!(
        "call uid={uid_b} ghost={:?} picture={:?} present={two:?} removed={} first_reshown={a_reshown} answer={}",
        quoted(&called, "ghost"),
        quoted(&called, "picture"),
        lines_with(&t.run, ICON_REMOVED).len() - removed_before,
        verdict(
            uid_b != uid_a
                && quoted(&called, "ghost") == Some(emily.as_str())
                && quoted(&called, "picture") == Some("ghost")
                && two.iter().all(|(_, r)| r.is_some())
                && lines_with(&t.run, ICON_REMOVED).len() == removed_before
                && a_reshown == 0
        )
    ));
    // The next step and the shot both need emily4's long first greeting to be over.
    let talked = wait_new(&t.run, BOOT_TALK_ENDED, boot_talks, BOOT_TALK_SECS).is_some();
    sleep(SETTLE);
    t.rec.add(format!(
        "# call_boot_talk_ended={talked} foreground=({})",
        describe(foreground())
    ));
    t.send(&emily, HIDE_EMILY);
    sleep(SETTLE);
    t.shoot("call", &[uid_a, uid_b], 1);

    // ---- 切り替え: emo2 → emo2&ani で同じ番号のまま、文言と絵（ANI）が替わる ----
    let shown_before = lines_with(&t.run, ICON_SHOWN).len();
    let switched_before = lines_with(&t.run, SWITCHED).len();
    let steady = lines_with(&t.run, STEADY).len();
    let updated = t.keeping_foreground("switch", |t| {
        t.send(&emo2, &format!(r"\0\![change,ghost,{ANI_NAME}]\e"));
        let done = wait_new(&t.run, SWITCHED, switched_before, STEP_SECS);
        let updated = wait_event(&t.run, ICON_UPDATED, &format!("ghost=\"{ANI_NAME}\""), 0);
        (done, updated)
    });
    let (done, updated) = updated;
    let kept = event_lines(&t.run, ICON_REMOVED, &a_with).is_empty();
    let after_switch = t.present(&[uid_a, uid_b]);
    t.note(format!(
        "switch done={} uid={:?} tip_before=\"areka/{emo2}\" tip_after={:?} picture={:?} new_shown={} kept={kept} present={after_switch:?} answer={}",
        done.is_some(),
        updated.as_deref().and_then(uid_of),
        updated
            .as_deref()
            .and_then(|l| quoted(l, "ghost"))
            .map(|g| format!("areka/{g}")),
        updated.as_deref().and_then(|l| quoted(l, "picture")),
        lines_with(&t.run, ICON_SHOWN).len() - shown_before,
        verdict(
            done.is_some()
                && updated.as_deref().and_then(uid_of) == Some(uid_a)
                && updated.as_deref().and_then(|l| quoted(l, "picture")) == Some("ghost")
                && lines_with(&t.run, ICON_SHOWN).len() == shown_before
                && kept
                && after_switch.iter().all(|(_, r)| r.is_some())
        )
    ));
    let _ = wait_new(&t.run, STEADY, steady, STEADY_SECS);
    // Shots half a cycle apart: a moving ANI would show blue in one; one stopped on its first frame stays red.
    t.shoot("switch", &[uid_a], 2);
    t.tip_shot("switch", uid_a, &format!("areka/{ANI_NAME}"));

    // ---- 1 体を終わらせる: emily4 のアイコンだけが消えて 1 つ ----
    let b_with = format!(" uid={uid_b} ");
    let removed = t.keeping_foreground("step_down", |t| {
        t.send(&emily, r"\-");
        wait_event(&t.run, ICON_REMOVED, &b_with, 0)
    });
    let one = t.present(&[uid_a, uid_b]);
    t.note(format!(
        "step_down removed={} ghost={:?} present={one:?} answer={}",
        removed.is_some(),
        removed.as_deref().and_then(|l| quoted(l, "ghost")),
        verdict(
            removed.is_some()
                && event_lines(&t.run, ICON_REMOVED, &a_with).is_empty()
                && one[0].1.is_some()
                && one[1].1.is_none()
        )
    ));

    // ---- 全部を終わらせる: 閉じた後にアイコンが残らない ----
    let ended = t.run.close();
    let left = t.present(&[uid_a, uid_b, UPSTREAM_UID]);
    let all = t.run.output();
    let cleared = event_lines(&t.run, ICON_REMOVED, &a_with).len();
    let failures: Vec<&str> = FAILURES
        .iter()
        .chain(&CLEAR_FAILURES)
        .filter(|f| all.contains(**f))
        .copied()
        .collect();
    t.note(format!(
        "after_exit exit={:?} by={:?} removed_lines_uid{uid_a}={cleared} failures={failures:?} present={left:?} answer={}",
        ended.status.code(),
        ended.by,
        verdict(
            ended.status.code() == Some(0)
                && cleared == 1
                && failures.is_empty()
                && left.iter().all(|(_, r)| r.is_none())
        )
    ));
    t.rec.save("child.log", &all);
    close_window(other);
    assert!(
        t.not_met.is_empty(),
        "外れた点: {:#?}\n答えは target\\{OUT_DIR}\\icons.txt",
        t.not_met
    );
}

#[path = "tray_actions.rs"]
mod actions;

#[path = "tray_restart.rs"]
mod restart;

#[path = "tray_script_run.rs"]
mod script;

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tests;
