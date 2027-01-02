//! 差し替えた絵と文言が、エクスプローラーの立ち上げ直しと主モニターの拡大率の変化の後も残り、ファイルを消した後の出し直しでは標準のアイコンと警告になることを実機で確かめる走り。
//!
//! 利用者の机に触るので、2 本とも `#[ignore]` と `AREKA_REACTOR_REAL_RUN` に加えて `AREKA_TRAY_RETURN_RUN` が無ければ
//! 何もしない。開発者の承諾を得て、1 本ずつ名で選んで 1 回だけ回す。どちらも emo2 で起こし、緑の `.ico` と文言に差し替えてから始める。
//!
//! - `script-restart`: 通知領域のエクスプローラーだけを止めて戻し（立ち上げ直しの走りの道具）、絵と文言が残ったかを見る。
//! - `script-scale`: エクスプローラーは止めない。`# waiting for scale change` の行の後に、人が拡大率を替えるのを待ち（最大 4 分）、
//!   絵と文言が残ったかを見る。続けて差し替えたファイルを消し、`# waiting for scale restore` の行の後に、人が元へ戻すのを
//!   待ち（最大 4 分）、標準のアイコンと警告になり、文言は差し替えたまま残ったかを見る。走りは拡大率を替えない。
//!   元の拡大率に戻っていなければ、落ちるときも、戻るのを最大 4 分待ってから終わる。
//!
//! 答えの行の形は差し替えの走り（親のファイル）と同じで、`target\reactor-tray\<走り>.txt` へ書く。

use std::sync::MutexGuard;

use super::*;
use crate::tray::restart::{
    RETURN_RUN_ENV, SCALE_WAIT, ShellBack, icon_side, is_reapply, taskbar_dpi, wait_until,
};

/// 人を待つ 4 分 2 回に、起動と写しの分を足した長さ。
const RETURN_SAFETY_EXIT: Duration = Duration::from_secs(900);
const RETURN_DEADLINE: Duration = Duration::from_secs(960);
const TIP: &str = "差し替えの文言";
/// 標準のアイコンの地の色。どの寸法でも絵の半分近くを占める。
const STANDARD: [u8; 3] = [124, 128, 224];

/// 元の拡大率に戻っていなければ、知らせて待つ。
struct ScaleBack(u32);

impl Drop for ScaleBack {
    fn drop(&mut self) {
        let original = self.0;
        if taskbar_dpi() == original {
            return;
        }
        eprintln!("[script-scale] RESTORE THE DISPLAY SCALE: original dpi={original}");
        let back = wait_until(SCALE_WAIT, || taskbar_dpi() == original);
        eprintln!("[script-scale] display scale restored={back}");
    }
}

/// `uid` の最後の当て直しの行が `picture` の絵か。
fn reapplied_as(lines: &[String], uid: u32, picture: &str) -> bool {
    lines
        .iter()
        .rfind(|l| is_reapply(l) && uid_of(l) == Some(uid))
        .is_some_and(|l| quoted(l, "picture") == Some(picture))
}

/// 写しの中の絵が一辺 `side` の標準のアイコンか。外れなら理由。
fn standard_fault(img: &RgbImage, side: u32) -> Option<String> {
    let count = |color| blob(img, color).map_or(0, |(_, n)| n);
    let (standard, own, replaced) = (count(STANDARD), count(YELLOW), count(GREEN));
    (standard * 5 < side * side * 2 || own + replaced > 0)
        .then(|| format!("standard={standard} own={own} replaced={replaced} side={side}"))
}

impl Script {
    /// 当て直しの後（`mark` の行より後）も、差し替えた絵と文言のままか。
    fn still_replaced(&mut self, label: &str, mark: usize) {
        let lines = self.t.log_after(mark);
        self.t.note(format!(
            "{label}_record uid={} wanted=ghost answer={}",
            self.uid,
            verdict(reapplied_as(&lines, self.uid, "ghost"))
        ));
        self.side = icon_side(taskbar_dpi());
        self.centre = None;
        self.picture(label, GREEN, (self.side, self.side));
        self.tip(label, TIP);
    }

    /// 標準のアイコンが出ているか。写しが合うまで数回写す。
    fn standard_picture(&mut self, label: &str) {
        self.side = icon_side(taskbar_dpi());
        let mut faults = Vec::new();
        for i in 0..TIP_TRIES {
            let shot = self.shoot(&format!("{label}-picture-{i}"));
            self.close_overflow();
            match shot.map(|img| standard_fault(&img, self.side)) {
                Ok(None) => {
                    faults.clear();
                    break;
                }
                Ok(Some(fault)) | Err(fault) => faults.push(fault),
            }
        }
        self.t.note(format!(
            "{label}_picture wanted=standard faults={faults:?} answer={}",
            verdict(faults.is_empty())
        ));
    }
}

/// 門が 2 つとも開いていれば、机の鍵を取る。
fn desk_opened() -> Option<MutexGuard<'static, ()>> {
    if gate_closed() {
        return None;
    }
    if std::env::var(RETURN_RUN_ENV).map_or(true, |v| v.trim().is_empty()) {
        eprintln!("skip: {RETURN_RUN_ENV} が無いので、机に触る走りを飛ばす");
        return None;
    }
    Some(DESK.lock().unwrap_or_else(|e| e.into_inner()))
}

/// emo2 で起こし、キャラクターを隠して、絵と文言を差し替える。
fn start_replaced(name: &'static str) -> Script {
    let mut s = Script::start(name, RETURN_SAFETY_EXIT, RETURN_DEADLINE);
    let ghost = s.ghost.clone();
    s.t.rec
        .add(format!("# start dpi={} side={}", taskbar_dpi(), s.side));
    s.t.send(&ghost, HIDE);
    sleep(SETTLE);
    s.apply(
        "replace",
        &format!("{ICO},{TIP}"),
        ICO,
        "replaced",
        "replaced",
    );
    s.picture("replace", GREEN, (s.side, s.side));
    s.tip("replace", TIP);
    s
}

#[test]
#[ignore = "GUI: エクスプローラーを止めて戻す（開発者の承諾を得て 1 回だけ回す）"]
fn gui_a_replaced_tray_icon_returns_after_an_explorer_restart() {
    let Some(_desk) = desk_opened() else {
        return;
    };
    let _shell = ShellBack;
    let mut s = start_replaced("script-restart");
    let mark = s.t.line_count();
    s.t.restart_explorer(&[s.uid]);
    s.still_replaced("restart", mark);
    s.end();
    s.judge();
}

#[test]
#[ignore = "GUI: 拡大率を人が 2 回替える（開発者の承諾を得て 1 回だけ回す）"]
fn gui_a_replaced_tray_icon_follows_a_scale_change_until_its_file_is_gone() {
    let Some(_desk) = desk_opened() else {
        return;
    };
    let from_dpi = taskbar_dpi();
    assert_ne!(from_dpi, 0, "タスクバーが無い");
    let _scale = ScaleBack(from_dpi);
    let mut s = start_replaced("script-scale");
    let uids = [s.uid];
    let mark = s.t.line_count();
    if let Some(dpi) = s.t.scale_change("scale_change", from_dpi, &uids, mark) {
        s.still_replaced("scale_change", mark);

        // ---- ファイルを消してから、拡大率を戻す ----
        let before = lines_with(&s.t.run, IMAGE_UNUSABLE).len();
        let mark = s.t.line_count();
        let file = s.master.join(ICO);
        std::fs::remove_file(&file)
            .unwrap_or_else(|e| panic!("{} を消せません: {e}", file.display()));
        let restored = s.t.scale_change("scale_restore", dpi, &uids, mark);
        let lines = s.t.log_after(mark);
        let warned: Vec<&String> = lines
            .iter()
            .filter(|l| l.contains(IMAGE_UNUSABLE))
            .collect();
        s.t.note(format!(
            "file_gone_record from_dpi={from_dpi} restored_dpi={restored:?} unusable_before={before} warned={warned:?} answer={}",
            verdict(
                restored == Some(from_dpi)
                    && before == 0
                    && reapplied_as(&lines, s.uid, "standard")
                    && !warned.is_empty()
                    && warned
                        .iter()
                        .all(|l| l.contains(" WARN ") && l.contains(ICO))
            )
        ));
        s.standard_picture("file_gone");
        s.tip("file_gone", TIP);
    }

    s.end();
    s.judge();
}

#[cfg(test)]
#[path = "tray_script_return_run_tests.rs"]
mod tests;
