//! エクスプローラーの立ち上げ直しと主モニターの拡大率の変化の後に、通知領域のアイコンが戻り、絵の寸法が合うことを実機で確かめる走り。
//!
//! 利用者の机に触る（タスクバーが一度消える・拡大率を人が替える）ので、2 本とも `#[ignore]`。開発者の承諾を得て、
//! 排他テストの机で 1 本ずつ `--ignored` と名で選んで 1 回だけ回す。
//!
//! 根と起こし方は増減の走り（親のファイル）と同じで、emo2 で起こし、emily4 を呼んで 2 体（標準のアイコンと
//! ゴーストの絵）にする。答えの行の形と語も同じで、`target\reactor-tray\<走り>.txt` へ書く。
//!
//! - `restart`: 通知領域のエクスプローラー（`Shell_TrayWnd` の持ち主）だけを止める。Windows が起こし直さなければ
//!   `explorer.exe` を起こす（走りが落ちても、終わりに通知領域が在るようにする）。戻った後に 2 つのアイコンが在り、
//!   上流のアイコン（番号 1）が無く、`TaskbarCreated` の当て直し（記録の `why="shell_restarted"`）が届いたか。
//! - `scale-twice`: 起こした後に、拡大率の変化と、元へ戻すのを続けて待つ。
//!
//! 拡大率は走りからは替えない。開発者が手で替えるのを、`Shell_TrayWnd` の DPI を見て 1 回につき最大 4 分待つ
//! （`# waiting for scale change`・`# waiting for scale restore` の行の後）。替わったら、届いた当て直しの `why`（`TaskbarCreated` か窓の知らせか）・
//! アイコンごとの前後の絵の寸法（記録の `size`）が新しい DPI の `SM_CXSMICON` と同じか・アイコンが在るかを残し、
//! アイコンを写す。

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_core::PCWSTR;

use super::{
    BOOT_TALK_ENDED, BOOT_TALK_SECS, HIDE_EMILY, ICON_SHOWN, ICON_UPDATED, Icons, OUT_DIR, SETTLE,
    TASKBAR_CLASS, UPSTREAM_UID, icon_rect, quoted, uid_of,
};
use crate::bindings::{
    FindWindowW, GetDpiForWindow, GetSystemMetricsForDpi, GetWindowThreadProcessId, HWND,
    SM_CXSMICON,
};
use crate::common::{lines_with, per_monitor, wait_new};
use crate::desktop::{DESK, REAL_RUN_ENV, Records, gate_closed, park_cursor, trial_point};
use crate::probe::{close_window, spawn_other_window, verdict};
use crate::{RUST_LOG, field_u64};

/// 拡大率の走りは、挨拶（最長 90 秒）の後に変化を 2 回、4 分ずつまで待つので、子の保険の自動終了と締切を延ばす。
const SCALE_SAFETY_EXIT: Duration = Duration::from_secs(660);
const SCALE_DEADLINE: Duration = Duration::from_secs(720);
/// 立ち上げ直しの走りは、挨拶とエクスプローラーの戻り（最長 1 分ほど）を足しても 4 分の内に済む。
const RESTART_SAFETY_EXIT: Duration = Duration::from_secs(240);
const RESTART_DEADLINE: Duration = Duration::from_secs(300);
pub(super) const SCALE_WAIT: Duration = Duration::from_secs(240);
/// Windows がエクスプローラーを起こし直すのを待つ長さ（過ぎたら走りが起こす）と、起こした後に待つ長さ。
const SHELL_AUTO: Duration = Duration::from_secs(15);
const SHELL_BACK: Duration = Duration::from_secs(30);
const REAPPLY_WAIT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(250);
/// 当て直しの記録の `why`（`TaskbarCreated` と、拡大率の変化で寸法が替わったときの窓の知らせ）。
const REAPPLY_WHYS: [&str; 4] = [
    "shell_restarted",
    "display_change",
    "dpi_changed",
    "setting_change",
];
pub(super) const RETURN_RUN_ENV: &str = "AREKA_TRAY_RETURN_RUN";
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

fn taskbar() -> HWND {
    // SAFETY: クラス名は 'static の w! 文字列で、題は渡さない。
    unsafe { FindWindowW(TASKBAR_CLASS, PCWSTR::null()) }
}

pub(super) fn shell_pid() -> Option<u32> {
    let h = taskbar();
    if h.is_null() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: pid はローカルの u32 で、そこへ書くだけ。窓が無効なら 0 を返すだけ。
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    (pid != 0).then_some(pid)
}

/// タスクバーの DPI（無ければ 0）。
pub(super) fn taskbar_dpi() -> u32 {
    let h = taskbar();
    if h.is_null() {
        return 0;
    }
    // SAFETY: 窓を読むだけ。壊れた窓なら 0 を返す。
    unsafe { GetDpiForWindow(h) }
}

pub(super) fn icon_side(dpi: u32) -> u32 {
    // SAFETY: 系の値を読むだけ。
    unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(0) as u32
}

pub(super) fn wait_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + limit;
    loop {
        if done() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        sleep(POLL);
    }
}

/// 通知領域が無ければ `explorer.exe` を起こし、戻るまで待つ。起こしたかを返す。
fn ensure_shell(auto: Duration) -> bool {
    if wait_until(auto, || shell_pid().is_some()) {
        return false;
    }
    // Explorer hands its environment to every program opened from it.
    let mut explorer = Command::new("explorer.exe");
    explorer.env_remove(REAL_RUN_ENV).env_remove(RETURN_RUN_ENV);
    // Outside the test's job, so a job that kills its children on close does not take the shell along.
    let started = explorer
        .creation_flags(CREATE_BREAKAWAY_FROM_JOB)
        .spawn()
        .or_else(|_| explorer.creation_flags(0).spawn())
        .is_ok();
    wait_until(SHELL_BACK, || shell_pid().is_some());
    started
}

/// 走りが落ちても、終わりに通知領域のエクスプローラーが在るようにする。
pub(super) struct ShellBack;

impl Drop for ShellBack {
    fn drop(&mut self) {
        if ensure_shell(SHELL_AUTO) {
            eprintln!("[restart] explorer.exe を起こし直した");
        }
    }
}

const SKIPPED: &str = "event=\"tray_rescale_skipped\"";

/// 当て直しの行か。
pub(super) fn is_reapply(line: &str) -> bool {
    (line.contains(ICON_SHOWN) || line.contains(ICON_UPDATED))
        && quoted(line, "why").is_some_and(|w| REAPPLY_WHYS.contains(&w))
}

/// `lines` の `why`（出た順・重なりなし）。
fn whys_of<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut whys = Vec::new();
    for why in lines.filter_map(|l| quoted(l, "why")) {
        if !whys.contains(&why) {
            whys.push(why);
        }
    }
    whys
}

/// 合図の後の記録の行から、届いた当て直しの `why`・寸法が同じで当て直さなかった知らせの `why`
/// （どちらも出た順・重なりなし）と、番号ごとの最後の絵の寸法。
fn reapplied<'a>(
    after: &[&'a str],
    uids: &[u32],
) -> (Vec<&'a str>, Vec<&'a str>, Vec<Option<u64>>) {
    let whys = whys_of(after.iter().copied().filter(|l| is_reapply(l)));
    let skipped = whys_of(after.iter().copied().filter(|l| l.contains(SKIPPED)));
    let sizes = uids
        .iter()
        .map(|&u| {
            after
                .iter()
                .rev()
                .filter(|l| l.contains(ICON_SHOWN) || l.contains(ICON_UPDATED))
                .find(|l| uid_of(l) == Some(u))
                .and_then(|l| field_u64(l, " size"))
        })
        .collect();
    (whys, skipped, sizes)
}

/// `mark` から後で最初の当て直しの行の位置（無ければ終わり）。そこまでの行が変化の前の寸法を持つ。
fn first_reapply(lines: &[&str], mark: usize) -> usize {
    let mark = mark.min(lines.len());
    lines[mark..]
        .iter()
        .position(|l| is_reapply(l))
        .map_or(lines.len(), |i| mark + i)
}

impl Icons {
    /// 子の記録。行の番号で印を付けるので、標準エラーを後ろにつなぐ `output` は使わない（印の後の行が印の前へ入る）。
    fn log(&self) -> String {
        self.run.stdout()
    }

    pub(super) fn line_count(&self) -> usize {
        self.log().lines().count()
    }

    /// `mark` の行より後の記録の行。
    pub(super) fn log_after(&self, mark: usize) -> Vec<String> {
        self.log().lines().skip(mark).map(str::to_owned).collect()
    }

    /// `mark` の行より後に届いた当て直しの `why`・当て直さなかった知らせの `why` と、番号ごとの最後の絵の寸法。
    fn reapplied_since(
        &self,
        mark: usize,
        uids: &[u32],
    ) -> (Vec<String>, Vec<String>, Vec<Option<u64>>) {
        let out = self.log_after(mark);
        let lines: Vec<&str> = out.iter().map(String::as_str).collect();
        let (whys, skipped, sizes) = reapplied(&lines, uids);
        let owned = |v: Vec<&str>| v.into_iter().map(str::to_owned).collect();
        (owned(whys), owned(skipped), sizes)
    }

    /// `mark` から後で最初の当て直しより前の行での、番号ごとの最後の絵の寸法。
    fn sizes_before(&self, mark: usize, uids: &[u32]) -> Vec<Option<u64>> {
        let out = self.log();
        let lines: Vec<&str> = out.lines().collect();
        reapplied(&lines[..first_reapply(&lines, mark)], uids).2
    }

    fn all_present(&self, uids: &[u32]) -> bool {
        self.present(uids).iter().all(|(_, r)| r.is_some())
    }

    /// 通知領域のエクスプローラーを止めて戻し、アイコンが戻ったかを残す。
    pub(super) fn restart_explorer(&mut self, uids: &[u32]) {
        let mark = self.line_count();
        let old = shell_pid();
        let killed = old.is_some_and(|pid| {
            Command::new("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
                .output()
                .is_ok_and(|o| o.status.success())
        });
        self.rec
            .add(format!("# explorer_killed pid={old:?} killed={killed}"));
        let gone = wait_until(SHELL_AUTO, || shell_pid() != old);
        let started = ensure_shell(SHELL_AUTO);
        let new = shell_pid();
        let back = wait_until(SHELL_BACK, || self.all_present(uids));
        let _ = wait_until(REAPPLY_WAIT, || {
            let (whys, _, sizes) = self.reapplied_since(mark, uids);
            whys.iter().any(|w| w == "shell_restarted") && sizes.iter().all(Option::is_some)
        });
        sleep(SETTLE);
        let side = icon_side(taskbar_dpi());
        let (whys, _, sizes) = self.reapplied_since(mark, uids);
        let arrived = whys.iter().any(|w| w == "shell_restarted");
        let present = self.present(uids);
        let upstream = icon_rect(self.receiver, UPSTREAM_UID);
        self.note(format!(
            "restart old_pid={old:?} new_pid={new:?} gone={gone} started_explorer={started} taskbar_created={arrived} side={side} sizes={sizes:?} present={present:?} upstream={upstream:?} answer={}",
            verdict(
                killed
                    && new.is_some_and(|p| Some(p) != old)
                    && arrived
                    && back
                    && sizes.iter().all(|s| *s == Some(u64::from(side)))
                    && upstream.is_none()
            )
        ));
    }

    /// 拡大率が `from_dpi` から替わるのを待ち、`mark` の行より後の当て直しと絵の寸法を残して写す。替わった DPI を返す。
    pub(super) fn scale_change(
        &mut self,
        label: &str,
        from_dpi: u32,
        uids: &[u32],
        mark: usize,
    ) -> Option<u32> {
        self.rec.add(format!(
            "# waiting for {} from_dpi={from_dpi}",
            label.replace('_', " ")
        ));
        let mut dpi = 0;
        let changed = wait_until(SCALE_WAIT, || {
            dpi = taskbar_dpi();
            dpi != 0 && dpi != from_dpi
        });
        if !changed {
            self.note(format!(
                "{label} from_dpi={from_dpi} answer=unmeasured(no_scale_change)"
            ));
            return None;
        }
        let side = icon_side(dpi);
        let _ = wait_until(REAPPLY_WAIT, || {
            let (whys, _, sizes) = self.reapplied_since(mark, uids);
            !whys.is_empty() && sizes.iter().all(|s| *s == Some(u64::from(side)))
        });
        sleep(SETTLE);
        let (whys, skipped, sizes) = self.reapplied_since(mark, uids);
        let before = self.sizes_before(mark, uids);
        let present = self.present(uids);
        let upstream = icon_rect(self.receiver, UPSTREAM_UID);
        self.note(format!(
            "{label} from_dpi={from_dpi} to_dpi={dpi} side={side} reapply_why={whys:?} skipped_why={skipped:?} sizes_before={before:?} sizes={sizes:?} present={present:?} upstream={upstream:?} answer={}",
            verdict(
                !whys.is_empty()
                    && sizes.iter().all(|s| *s == Some(u64::from(side)))
                    && present.iter().all(|(_, r)| r.is_some())
                    && upstream.is_none()
            )
        ));
        self.shoot(label, uids, 1);
        Some(dpi)
    }

    /// emily4 を呼び、初回の挨拶が済むのを待ってキャラクターを隠す。2 つの番号を返す。
    fn two_icons(&mut self, first: &str, emo2: &str, emily: &str) -> [u32; 2] {
        let uid_a = uid_of(first).unwrap_or_else(|| panic!("番号が無い: {first}"));
        let boot_talks = lines_with(&self.run, BOOT_TALK_ENDED).len();
        let uid_b = self.call_emily(emo2, emily);
        let talked = wait_new(&self.run, BOOT_TALK_ENDED, boot_talks, BOOT_TALK_SECS).is_some();
        self.send(emily, HIDE_EMILY);
        sleep(SETTLE);
        self.rec.add(format!(
            "# emo2={emo2} emily={emily} boot_talk_ended={talked}"
        ));
        [uid_a, uid_b]
    }

    fn end(&mut self, uids: &[u32]) {
        let ended = self.run.close();
        let mut all = uids.to_vec();
        all.push(UPSTREAM_UID);
        self.note_ending(
            "ending",
            uids.len(),
            &all,
            ended.status.code(),
            format!("by={:?}", ended.by),
        );
    }
}

/// 根を作り、別の窓を出し、子を長い上限で起こす。
fn launch(
    name: &'static str,
    safety_exit: Duration,
    deadline: Duration,
) -> (Icons, String, String, String) {
    per_monitor();
    let (_, work) = trial_point();
    let (root, emo2, emily) = super::stage_root(&format!("{name}-root"));
    let other_rect = [work[0] + 40, work[1] + 40, work[0] + 400, work[1] + 260];
    let other = spawn_other_window(other_rect);
    park_cursor(work);
    let rec = Records::new(OUT_DIR, name);
    let (t, first, _) = Icons::start_for(
        &root,
        RUST_LOG,
        rec,
        other,
        other_rect,
        safety_exit,
        deadline,
    );
    (t, first, emo2, emily)
}

fn finish(t: &Icons, name: &str) {
    close_window(t.other);
    assert!(
        t.not_met.is_empty(),
        "外れた点: {:#?}\n答えは target\\{OUT_DIR}\\{name}.txt",
        t.not_met
    );
}

#[test]
#[ignore = "実機: エクスプローラーを止める／拡大率を人が替える（開発者の承諾を得て 1 回だけ回す）"]
fn icons_come_back_after_an_explorer_restart() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let _back = ShellBack;
    let from_dpi = taskbar_dpi();
    let (mut t, first, emo2, emily) = launch("restart", RESTART_SAFETY_EXIT, RESTART_DEADLINE);
    let uids = t.two_icons(&first, &emo2, &emily);
    t.rec.add(format!(
        "# start dpi={from_dpi} side={}",
        icon_side(from_dpi)
    ));
    t.shoot("before", &uids, 1);

    t.restart_explorer(&uids);
    t.shoot("restart", &uids, 1);
    t.end(&uids);
    finish(&t, "restart");
}

#[test]
#[ignore = "実機: エクスプローラーを止める／拡大率を人が替える（開発者の承諾を得て 1 回だけ回す）"]
fn icons_follow_a_scale_change_and_its_restore() {
    if gate_closed() {
        return;
    }
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let from_dpi = taskbar_dpi();
    let (mut t, first, emo2, emily) = launch("scale-twice", SCALE_SAFETY_EXIT, SCALE_DEADLINE);
    let uids = t.two_icons(&first, &emo2, &emily);
    t.rec.add(format!(
        "# start dpi={from_dpi} side={}",
        icon_side(from_dpi)
    ));
    // Read from the child's start, so a change made during the greeting is still seen; the
    // sizes before come from the lines up to the first re-apply.
    let changed = t.scale_change("scale_change", from_dpi, &uids, 0);
    if let Some(dpi) = changed {
        let mark = t.line_count();
        let _ = t.scale_change("scale_restore", dpi, &uids, mark);
    }
    t.end(&uids);
    finish(&t, "scale-twice");
}

#[cfg(test)]
#[path = "tray_restart_tests.rs"]
mod tests;
