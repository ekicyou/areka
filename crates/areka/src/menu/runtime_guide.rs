//! Windows App Runtime の案内のダイアログとダウンロードのページを開く動作。

use std::rc::Rc;

use areka_reactor::{REQUIRED_RUNTIME, RuntimeVersion, UnavailableReason};
use areka_session::alert::{self, YesNo};
use areka_session::readme::os_port::{self, OsCall, OsPort, Verb, WindowsShell};

use super::plan::MenuPlan;
use super::reactor_show::FallbackReason;
use super::{Frame, MenuAction};

/// Windows App SDK のダウンロードのページ（Microsoft の公式・言語は開く人に合わせて切り替わる）。
pub(crate) const DOWNLOAD_URL: &str =
    "https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads";

const BODY_TAIL: &str = "ダウンロードのページ（Microsoft）をお開きになりますこと？
ページでは、お使いのパソコンに合う「Windows App Runtime」のインストーラー（ふつうは x64）をお選びなさいな。

……べ、別に、入れてほしくて申し上げているわけではありませんのよ？";

fn short_version(v: RuntimeVersion) -> String {
    let [a, b, c, _] = v.0;
    format!("{a}.{b}.{c}")
}

/// 案内のダイアログの題と本文。
pub(crate) fn guide_text(reason: &UnavailableReason) -> (String, String) {
    let (title, lead) = match reason {
        UnavailableReason::RuntimeTooOld { found } => (
            "Windows App Runtime の版が古うございますわ",
            format!(
                "あら、このパソコンの Windows App Runtime（{}）は、少々古うございますわね。",
                short_version(*found)
            ),
        ),
        _ => (
            "Windows App Runtime が入っておりませんわ",
            "あら、このパソコンには Windows App Runtime が入っておりませんのね。".to_owned(),
        ),
    };
    let required = short_version(REQUIRED_RUNTIME);
    let body = format!(
        "{lead}ですから右クリックメニューは、ひとまず簡易表示でお出ししておりますわ。\n\nWindows App Runtime（{required} 以上）を入れていただければ、メニューは Windows 11 らしい装いになって、設定の画面なども使えるようになりますの。入れた後は、areka を起動し直してくださいましね。\n\n{BODY_TAIL}"
    );
    (title.to_owned(), body)
}

/// 尋ねて「はい」のときだけダウンロードのページを開く（抑止・失敗は「いいえ」と同じ）。
pub(crate) fn run_guide(
    reason: &UnavailableReason,
    ask: impl FnOnce(&str, &str) -> YesNo,
    os: &mut impl OsPort,
) {
    let (title, body) = guide_text(reason);
    if ask(&title, &body) != YesNo::Yes {
        return;
    }
    let call = OsCall {
        verb: Verb::Open,
        file: DOWNLOAD_URL.into(),
        params: None,
        dir: None,
    };
    if let Err(code) = os.shell_execute(&call) {
        tracing::error!(
            event = "runtime_guide_open_failed",
            url = DOWNLOAD_URL,
            code,
            "[menu] ダウンロードのページを開けなかった"
        );
    }
}

fn dialog_suppressed() -> bool {
    alert::suppressed() || cfg!(test)
}

/// 案内の項目の動作: World を触らず、専用のスレッドで尋ねて開く。
pub(crate) fn guide_action(reason: UnavailableReason) -> MenuAction {
    Rc::new(move |_world, _ctx| {
        let reason = reason.clone();
        let spawned = std::thread::Builder::new()
            .name("runtime-guide".to_owned())
            .spawn(move || {
                let com = os_port::init_com_for_shell();
                run_guide(
                    &reason,
                    |t, b| alert::ask_yes_no(t, b, dialog_suppressed()),
                    &mut WindowsShell,
                );
                if com {
                    // SAFETY: 上の初期化の成功と対になる解放（同じスレッド）。
                    unsafe { crate::bindings::CoUninitialize() };
                }
            });
        if let Err(e) = spawned {
            tracing::error!(
                event = "runtime_guide_open_failed",
                url = DOWNLOAD_URL,
                error = %e,
                "[menu] 案内のスレッドを起こせなかった"
            );
        }
    })
}

/// 逃げた理由が案内を要するか: Windows App Runtime が無い・版が古いときだけ真。
pub(crate) fn guide_wanted(reason: &FallbackReason) -> bool {
    matches!(
        reason,
        FallbackReason::Unavailable(
            UnavailableReason::RuntimeMissing | UnavailableReason::RuntimeTooOld { .. }
        )
    )
}

/// 計画の先頭に案内の項目を足す。
pub(crate) fn add_guide(plan: MenuPlan, reason: UnavailableReason) -> MenuPlan {
    plan.with_leading_item(
        "Windows App Runtime のご案内...".to_owned(),
        Frame::Readme,
        guide_action(reason),
    )
}

#[cfg(test)]
#[path = "runtime_guide_tests.rs"]
mod tests;
