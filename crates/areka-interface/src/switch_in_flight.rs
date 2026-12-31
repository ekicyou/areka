//! ゴーストの切替の予約（切替先・直前のゴースト・段・写しの見込み）。

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

/// 切替先（`OnGhostChanging` の Ref0〜3 の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchTarget {
    pub dir: PathBuf,
    pub folder: String,
    /// `descript.txt` の `name`（無ければフォルダ名）。
    pub name: String,
    /// `descript.txt` の `sakura.name`（切替先だけ読む）。
    pub sakura_name: Option<String>,
}

/// 直前のゴースト（`OnGhostChanged` の Ref0・2・3 の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrevGhost {
    pub dir: PathBuf,
    pub name: Option<String>,
    pub sakura_name: Option<String>,
    /// シェルのフォルダ名（無ければ空）。
    pub shell_folder: String,
}

/// 切替の段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchStage {
    /// kanade へ切替の要求を送り、送り出しの握手の終わり（停止通知）を待っている。
    SendOff,
    /// 起こしたゴーストの定常到達を待っている（起こしたのが切替先か既定か）。
    Welcoming { attempt: WelcomeAttempt },
    /// 前のゴーストは止まったが写しが終わっていない（`areka-session` の `switch_copy::poll` が続きを走らせる）。
    CopyWait,
}

/// 迎え入れているゴースト（既定へ戻す試みは 1 回だけ＝`Default` からは戻らない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelcomeAttempt {
    Target,
    Default,
}

/// 切替の予約（席の表に席ごと・在ればその席は切替中）。二重要求の判定はその席の予約の有無で行う。
#[derive(Debug)]
pub struct SwitchInFlight {
    pub target: SwitchTarget,
    pub prev: PrevGhost,
    pub stage: SwitchStage,
    /// 切替先を起こすときの起動の知らせ（切替要求 `SwitchRequest` の `boot_event` の写し）。
    pub boot_event: Option<(&'static str, Vec<String>)>,
    /// 写しの見込み（受理の直後に `areka-session` の `switch_copy::start` が決める）。
    pub copy: SwitchCopy,
}

/// 写しの見込み（予約 [`SwitchInFlight`] に持たせる）。
#[derive(Debug)]
pub enum SwitchCopy {
    /// 写す要が無い（`plan_copy` が `AsIs`）。
    None,
    /// 背景のスレッドで写している（答えのフォルダが届く受信端）。
    Running(Receiver<PathBuf>),
    /// 写し終えた（写しのフォルダ・失敗なら元のフォルダ）。
    Done(PathBuf),
}
