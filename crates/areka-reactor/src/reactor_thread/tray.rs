//! 通知領域のアイコンの表（番号・登録・書き直し・出し直し・試し直し・消す）と文言の形。

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::path::Path;
use std::ptr::null_mut;
use std::rc::Rc;

use tracing::{debug, error, info, warn};

use crate::api::{IconId, Notice, ScreenPoint, TrayIcon, TraySource};
use crate::bindings::{
    ChangeWindowMessageFilterEx, ERROR_TIMEOUT, HWND, KillTimer, MSGFLT_ALLOW, NIF_ICON,
    NIF_MESSAGE, NIF_SHOWTIP, NIF_STATE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIS_HIDDEN, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, SetTimer, Shell_NotifyIconW, WM_APP,
};
use crate::reactor_thread::tray_picture::{OwnedIcon, load_file, load_standard, tray_icon_side};

/// 上流のアイコンの番号。
const UPSTREAM_UID: u32 = 1;
const FIRST_UID: u32 = UPSTREAM_UID + 1;
/// 上流の知らせの番号は `WM_USER` の側に在るので、`WM_APP` の側だけを配る。
const FIRST_MESSAGE: u32 = WM_APP as u32 + 1;
const LAST_MESSAGE: u32 = 0xBFFF;
/// `NOTIFYICONDATAW.szTip` の長さ（終端の NUL を含む）。
const TIP_LEN: usize = 128;

/// アイコンの表の列に積むもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrayInput {
    Set {
        id: IconId,
        icon: TrayIcon,
    },
    Remove {
        id: IconId,
    },
    Clear,
    /// 上流のアイコン（番号 1）を隠す。
    HideUpstream,
    /// `TaskbarCreated`（エクスプローラーの立ち上げ直し）。
    ShellRestarted,
    /// 拡大率が替わったかもしれない窓の知らせ（`why` は知らせの名）。寸法が替わったときだけ当て直す。
    Rescale {
        why: &'static str,
    },
    /// 試し直しの時計。
    RetryDue,
    /// 通知領域の知らせ（登録ごとの番号と種類）。
    Callback {
        message: u32,
        click: Click,
    },
}

/// アイコンへの操作の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Click {
    /// 左クリック・Enter・スペース。
    Activate,
    /// 右クリック・メニューを開くキー。
    Menu(ScreenPoint),
}

/// `Shell_NotifyIconW` の頼み。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellOp {
    Add,
    Modify,
    Delete,
    SetVersion,
    /// 上流のアイコンを `NIS_HIDDEN` にする。
    Hide,
}

impl ShellOp {
    fn name(self) -> &'static str {
        match self {
            ShellOp::Add => "add",
            ShellOp::Modify => "modify",
            ShellOp::Delete => "delete",
            ShellOp::SetVersion => "set_version",
            ShellOp::Hide => "hide",
        }
    }
}

/// 通知領域へ渡すアイコン 1 つ分。
pub(crate) struct Entry<'a, P> {
    pub(crate) uid: u32,
    pub(crate) message: u32,
    /// 消すときは `None`。
    pub(crate) picture: Option<&'a P>,
    pub(crate) tip: &'a [u16; TIP_LEN],
}

/// 通知領域に断られた理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShellRefusal {
    /// 記録に載せる理由（`GetLastError` の文と番号）。
    pub(crate) error: String,
    /// エクスプローラーの返事を待ちきれずに断られた（`ERROR_TIMEOUT`）。
    pub(crate) timed_out: bool,
}

/// 通知領域・絵の読み・時計の口（試験では代役に替える）。
pub(crate) trait IconShell {
    type Picture;
    /// `Shell_NotifyIconW`。
    fn shell(&mut self, op: ShellOp, entry: &Entry<'_, Self::Picture>) -> Result<(), ShellRefusal>;
    /// 通知領域のアイコンの一辺。
    fn icon_size(&mut self) -> u32;
    /// 絵を一辺 `size` で読む（`None` は標準のアイコン）。
    fn load(&mut self, image: Option<&Path>, size: u32) -> Result<Self::Picture, String>;
    /// 2 秒の試し直しの時計を置く（置いてあれば数え直す）。
    fn arm_retry(&mut self);
    fn disarm_retry(&mut self);
}

struct Slot<P> {
    icon: TrayIcon,
    uid: u32,
    message: u32,
    picture: Option<P>,
    standard: bool,
    /// 通知領域が持っている見込み（登録か書き直しが通った・登録が時間切れで断られた）。
    registered: bool,
    versioned: bool,
    /// 当てきれていない（断られた・絵が無い）。
    pending: bool,
    /// 次に当てる前に絵を読む（中身の変化・寸法の変化・立ち上げ直し）。
    reload: bool,
    /// 前の読みで絵が 1 つも作れなかった（次からの記録は `debug`）。
    unloadable: bool,
    /// 続けて断られた回数。
    refusals: u32,
}

/// 通知領域のアイコンの表。
pub(crate) struct TrayIcons<S: IconShell> {
    shell: S,
    size: u32,
    slots: BTreeMap<IconId, Slot<S::Picture>>,
    next_message: u32,
    /// 上流のアイコンを隠すのが済んでいない。
    hide_pending: bool,
    hide_refusals: u32,
    retry_armed: bool,
    /// 前の回が時間切れで終わった番号（次の回はその次から始める）。
    resume_after: Option<u32>,
}

impl<S: IconShell> TrayIcons<S> {
    pub(crate) fn new(mut shell: S) -> Self {
        let size = shell.icon_size();
        Self {
            shell,
            size,
            slots: BTreeMap::new(),
            next_message: FIRST_MESSAGE,
            hide_pending: false,
            hide_refusals: 0,
            retry_armed: false,
            resume_after: None,
        }
    }

    /// 列の 1 つを行い、主スレッドへ送る知らせが在れば返す。
    pub(crate) fn handle(&mut self, input: TrayInput) -> Option<Notice> {
        let mut fired = false;
        match input {
            TrayInput::Set { id, icon } => self.set(id, icon),
            TrayInput::Remove { id } => {
                self.remove(id);
            }
            TrayInput::Clear => self.clear(),
            TrayInput::HideUpstream => {
                self.hide_upstream();
            }
            TrayInput::ShellRestarted => {
                // 下ろすのは本当の立ち上げ直しの後に試し直しが終わらなくなるのを避けるため。
                self.hide_pending = false;
                let size = self.shell.icon_size();
                self.reapply(size, "shell_restarted");
            }
            TrayInput::Rescale { why } => {
                let size = self.shell.icon_size();
                if size == self.size {
                    debug!(
                        event = "tray_rescale_skipped",
                        why,
                        size,
                        current = self.size
                    );
                } else {
                    self.reapply(size, why);
                }
            }
            TrayInput::RetryDue => {
                fired = true;
                self.round("retry");
            }
            TrayInput::Callback { message, click } => return self.callback(message, click),
        }
        self.sync_timer(fired);
        None
    }

    /// 寸法 `size` で全部の絵を読み直し、全部のアイコンを当て直す。
    fn reapply(&mut self, size: u32, why: &'static str) {
        self.size = size;
        for slot in self.slots.values_mut() {
            slot.pending = true;
            slot.reload = true;
        }
        self.resume_after = None;
        self.round(why);
    }

    /// 時計は呼び出しが戻ってから置き直す（遅い呼び出しの間に次の回が溜まらない）。
    fn sync_timer(&mut self, fired: bool) {
        let needed = self.hide_pending || self.slots.values().any(|s| s.pending);
        if needed && (fired || !self.retry_armed) {
            self.shell.arm_retry();
            self.retry_armed = true;
        } else if !needed && self.retry_armed {
            self.shell.disarm_retry();
            self.retry_armed = false;
        }
    }

    /// 当てきれていないものを番号の順に当てる。時間切れで断られたら、残りは次の回へ回す。
    fn round(&mut self, why: &'static str) {
        let mut order: Vec<(u32, Option<IconId>)> = self
            .slots
            .iter()
            .filter(|(_, s)| s.pending)
            .map(|(&id, s)| (s.uid, Some(id)))
            .collect();
        if self.hide_pending {
            order.push((UPSTREAM_UID, None));
        }
        let resume_after = self.resume_after.take();
        order.sort_by_key(|&(uid, _)| (resume_after.is_some_and(|r| uid <= r), uid));
        for (uid, id) in order {
            let timed_out = match id {
                Some(id) => self.refresh(id, why),
                None => self.hide_upstream(),
            };
            if timed_out {
                self.resume_after = Some(uid);
                return;
            }
        }
    }

    fn set(&mut self, id: IconId, icon: TrayIcon) {
        let why = if let Some(slot) = self.slots.get_mut(&id) {
            slot.icon = icon;
            slot.reload = true;
            slot.unloadable = false;
            "changed"
        } else {
            let uid = self.free_uid();
            let message = self.free_message();
            self.slots.insert(
                id,
                Slot {
                    icon,
                    uid,
                    message,
                    picture: None,
                    standard: true,
                    registered: false,
                    versioned: false,
                    pending: true,
                    reload: true,
                    unloadable: false,
                    refusals: 0,
                },
            );
            "new"
        };
        self.refresh(id, why);
    }

    /// 要るときだけ絵を読んでから当てる。時間切れで断られたら true。
    fn refresh(&mut self, id: IconId, why: &'static str) -> bool {
        let Some(slot) = self.slots.get_mut(&id) else {
            return false;
        };
        let mut previous = None;
        if slot.reload || slot.picture.is_none() {
            slot.reload = false;
            // The previous picture stays alive until the shell has been told about the new one.
            match load(&mut self.shell, self.size, id, &slot.icon, slot.unloadable) {
                Some((picture, standard)) => {
                    slot.unloadable = false;
                    slot.standard = standard;
                    previous = slot.picture.replace(picture);
                }
                None => slot.unloadable = true,
            }
        }
        let timed_out = self.apply(id, why);
        drop(previous);
        timed_out
    }

    /// 当てる手順: 書き直し → 断られたら登録 → 版の指定。時間切れで断られたら true。
    fn apply(&mut self, id: IconId, why: &'static str) -> bool {
        let Some(slot) = self.slots.get_mut(&id) else {
            return false;
        };
        let Some(picture) = slot.picture.as_ref() else {
            slot.pending = true;
            return false;
        };
        let tip = tip_units(&slot.icon.tip);
        let entry = Entry {
            uid: slot.uid,
            message: slot.message,
            picture: Some(picture),
            tip: &tip,
        };
        let shell = &mut self.shell;
        let mut run = || {
            let event = match shell.shell(ShellOp::Modify, &entry) {
                Ok(()) => {
                    slot.registered = true;
                    "tray_icon_updated"
                }
                Err(refusal) if refusal.timed_out => return Err((ShellOp::Modify, refusal)),
                Err(_) => {
                    if let Err(refusal) = shell.shell(ShellOp::Add, &entry) {
                        if refusal.timed_out {
                            // The shell may have registered it anyway; keep it so removal deletes it.
                            slot.registered = true;
                            slot.versioned = false;
                        }
                        return Err((ShellOp::Add, refusal));
                    }
                    slot.registered = true;
                    slot.versioned = false;
                    "tray_icon_shown"
                }
            };
            if !slot.versioned {
                shell
                    .shell(ShellOp::SetVersion, &entry)
                    .map_err(|e| (ShellOp::SetVersion, e))?;
                slot.versioned = true;
            }
            Ok::<_, (ShellOp, ShellRefusal)>(event)
        };
        let result = run();
        match result {
            Ok(event) => {
                let attempts = slot.refusals + 1;
                let event = if slot.refusals > 0 {
                    "tray_icon_shown"
                } else {
                    event
                };
                slot.pending = false;
                slot.refusals = 0;
                info!(
                    event,
                    seat = id.0,
                    ghost = slot.icon.label.as_str(),
                    uid = slot.uid,
                    picture = if slot.standard { "standard" } else { "ghost" },
                    size = self.size,
                    why,
                    attempts,
                );
                false
            }
            Err((op, refusal)) => {
                slot.pending = true;
                slot.refusals += 1;
                if slot.refusals == 1 {
                    warn!(
                        event = "tray_icon_refused",
                        seat = id.0,
                        ghost = slot.icon.label.as_str(),
                        uid = slot.uid,
                        op = op.name(),
                        error = refusal.error.as_str(),
                    );
                } else {
                    debug!(
                        event = "tray_icon_refused",
                        seat = id.0,
                        ghost = slot.icon.label.as_str(),
                        uid = slot.uid,
                        op = op.name(),
                        error = refusal.error.as_str(),
                    );
                }
                refusal.timed_out
            }
        }
    }

    /// 上流のアイコンを隠す（登録はしない）。時間切れで断られたら true。
    fn hide_upstream(&mut self) -> bool {
        let tip = [0; TIP_LEN];
        let entry = Entry {
            uid: UPSTREAM_UID,
            message: 0,
            picture: None,
            tip: &tip,
        };
        match self.shell.shell(ShellOp::Hide, &entry) {
            Ok(()) => {
                info!(
                    event = "tray_upstream_hidden",
                    uid = UPSTREAM_UID,
                    attempts = self.hide_refusals + 1,
                );
                self.hide_pending = false;
                self.hide_refusals = 0;
                false
            }
            Err(refusal) => {
                self.hide_pending = true;
                self.hide_refusals += 1;
                if self.hide_refusals == 1 {
                    warn!(
                        event = "tray_icon_refused",
                        uid = UPSTREAM_UID,
                        op = ShellOp::Hide.name(),
                        error = refusal.error.as_str(),
                    );
                } else {
                    debug!(
                        event = "tray_icon_refused",
                        uid = UPSTREAM_UID,
                        op = ShellOp::Hide.name(),
                        error = refusal.error.as_str(),
                    );
                }
                refusal.timed_out
            }
        }
    }

    /// 全部を消す。時間切れが 1 回出たら残りは通知領域へ頼まない（持ち主の窓が壊れると Windows が片付ける）。
    fn clear(&mut self) {
        self.hide_pending = false;
        let ids: Vec<IconId> = self.slots.keys().copied().collect();
        let total = ids.len();
        for (done, id) in ids.into_iter().enumerate() {
            if self.remove(id) {
                warn!(event = "tray_icons_clear_stopped", left = total - done - 1);
                self.slots.clear();
                return;
            }
        }
    }

    /// 表から外す。通知領域に断られても外す（持ち主の窓が壊れると Windows が片付ける）。時間切れで断られたら true。
    fn remove(&mut self, id: IconId) -> bool {
        let Some(slot) = self.slots.remove(&id) else {
            return false;
        };
        if !slot.registered {
            return false;
        }
        let tip = [0; TIP_LEN];
        let entry = Entry {
            uid: slot.uid,
            message: slot.message,
            picture: None,
            tip: &tip,
        };
        match self.shell.shell(ShellOp::Delete, &entry) {
            Ok(()) => {
                info!(
                    event = "tray_icon_removed",
                    seat = id.0,
                    ghost = slot.icon.label.as_str(),
                    uid = slot.uid,
                    picture = if slot.standard { "standard" } else { "ghost" },
                    size = self.size,
                );
                false
            }
            Err(refusal) => {
                warn!(
                    event = "tray_icon_remove_failed",
                    seat = id.0,
                    ghost = slot.icon.label.as_str(),
                    uid = slot.uid,
                    op = ShellOp::Delete.name(),
                    error = refusal.error.as_str(),
                );
                refusal.timed_out
            }
        }
    }

    fn callback(&self, message: u32, click: Click) -> Option<Notice> {
        let Some((&id, _)) = self.slots.iter().find(|(_, s)| s.message == message) else {
            info!(
                event = "tray_icon_click_ignored",
                action = action_name(click),
                reason = "not_registered",
            );
            return None;
        };
        Some(match click {
            Click::Activate => Notice::IconActivated { id },
            Click::Menu(at) => Notice::IconMenu { id, at },
        })
    }

    fn free_uid(&self) -> u32 {
        (FIRST_UID..)
            .find(|&uid| self.slots.values().all(|s| s.uid != uid))
            .expect("fewer icons than numbers")
    }

    /// 登録ごとに別の番号を順に配る（終わったアイコンの遅れた知らせが、番号を継いだアイコンに化けない）。
    fn free_message(&mut self) -> u32 {
        loop {
            let message = self.next_message;
            self.next_message = if message == LAST_MESSAGE {
                FIRST_MESSAGE
            } else {
                message + 1
            };
            if self.slots.values().all(|s| s.message != message) {
                return message;
            }
        }
    }
}

/// 絵を読む。使えなければ標準のアイコン、それも作れなければ `None`（前の絵を持ち続ける）。`quiet` なら記録は `debug`。
fn load<S: IconShell>(
    shell: &mut S,
    size: u32,
    id: IconId,
    icon: &TrayIcon,
    quiet: bool,
) -> Option<(S::Picture, bool)> {
    if let Some(file) = &icon.image {
        match shell.load(Some(file), size) {
            Ok(picture) => return Some((picture, false)),
            Err(reason) => {
                let file = file.display();
                if quiet {
                    debug!(
                        event = "tray_icon_image_unusable",
                        seat = id.0,
                        ghost = icon.label.as_str(),
                        file = %file,
                        reason = reason.as_str(),
                    );
                } else {
                    warn!(
                        event = "tray_icon_image_unusable",
                        seat = id.0,
                        ghost = icon.label.as_str(),
                        file = %file,
                        reason = reason.as_str(),
                    );
                }
            }
        }
    }
    match shell.load(None, size) {
        Ok(picture) => Some((picture, true)),
        Err(reason) => {
            if quiet {
                debug!(
                    event = "tray_icon_image_unusable",
                    seat = id.0,
                    ghost = icon.label.as_str(),
                    file = "standard",
                    reason = reason.as_str(),
                );
            } else {
                error!(
                    event = "tray_icon_image_unusable",
                    seat = id.0,
                    ghost = icon.label.as_str(),
                    file = "standard",
                    reason = reason.as_str(),
                );
            }
            None
        }
    }
}

fn action_name(click: Click) -> &'static str {
    match click {
        Click::Activate => "raise",
        Click::Menu(_) => "menu",
    }
}

/// 文言を Windows の受け付ける形にする（制御文字を除き、127 単位を越えたら末尾を「…」にし、サロゲートの組を割らない）。
pub(crate) fn tip_units(tip: &str) -> [u16; TIP_LEN] {
    let shown: String = tip.chars().filter(|c| !c.is_control()).collect();
    let mut units: Vec<u16> = shown.encode_utf16().collect();
    if units.len() >= TIP_LEN {
        let mut keep = TIP_LEN - 2;
        if (0xD800..0xDC00).contains(&units[keep - 1]) {
            keep -= 1;
        }
        units.truncate(keep);
        units.push('…' as u16);
    }
    let mut out = [0; TIP_LEN];
    out[..units.len()].copy_from_slice(&units);
    out
}

/// 試し直しの時計の番号（受ける窓の `WM_TIMER` で見分ける）。
pub(crate) const RETRY_TIMER: usize = 1;
const RETRY_INTERVAL_MS: u32 = 2_000;

/// 通知領域・絵・時計を本物で呼ぶ口（受ける窓のスレッドで使う）。
pub(crate) struct OsShell {
    window: HWND,
    source: TraySource,
}

impl OsShell {
    pub(crate) fn new(window: HWND, source: TraySource) -> Self {
        Self { window, source }
    }

    /// 管理者で動かしたときも、低い権限のエクスプローラーから知らせが届くようにする。
    fn allow(&self, message: u32) {
        // SAFETY: `window` is the receiving window owned by this thread; a null filter struct is allowed.
        let allowed = unsafe {
            ChangeWindowMessageFilterEx(self.window, message, MSGFLT_ALLOW as u32, null_mut())
        };
        if !allowed.as_bool() {
            let error = io::Error::last_os_error();
            warn!(
                event = "tray_message_filter_failed",
                message,
                error = %error,
            );
        }
    }
}

impl IconShell for OsShell {
    type Picture = OwnedIcon;

    fn shell(&mut self, op: ShellOp, entry: &Entry<'_, OwnedIcon>) -> Result<(), ShellRefusal> {
        if matches!(op, ShellOp::Add | ShellOp::Modify) {
            self.allow(entry.message);
        }
        let mut data = notify_data(self.window, op, entry);
        let command = match op {
            ShellOp::Add => NIM_ADD,
            ShellOp::Modify | ShellOp::Hide => NIM_MODIFY,
            ShellOp::Delete => NIM_DELETE,
            ShellOp::SetVersion => NIM_SETVERSION,
        };
        // SAFETY: `data` is a fully initialised NOTIFYICONDATAW with the right cbSize; the icon
        // handle in it outlives the call and the shell only reads the struct during the call.
        if unsafe { Shell_NotifyIconW(command as u32, &mut data) }.as_bool() {
            Ok(())
        } else {
            Err(refusal(io::Error::last_os_error()))
        }
    }

    fn icon_size(&mut self) -> u32 {
        tray_icon_side()
    }

    fn load(&mut self, image: Option<&Path>, size: u32) -> Result<OwnedIcon, String> {
        match image {
            Some(file) => load_file(file, self.source.decode, size),
            None => load_standard(self.source.standard_icon, size),
        }
    }

    fn arm_retry(&mut self) {
        // SAFETY: `window` is owned by this thread; reusing the id restarts the existing timer.
        if unsafe { SetTimer(self.window, RETRY_TIMER, RETRY_INTERVAL_MS, None) } == 0 {
            let error = io::Error::last_os_error();
            warn!(event = "tray_retry_timer_failed", op = "arm", error = %error);
        }
    }

    fn disarm_retry(&mut self) {
        // SAFETY: `window` is owned by this thread; the id names the timer `arm_retry` set.
        if !unsafe { KillTimer(self.window, RETRY_TIMER) }.as_bool() {
            let error = io::Error::last_os_error();
            warn!(event = "tray_retry_timer_failed", op = "disarm", error = %error);
        }
    }
}

/// `op` で通知領域へ渡す中身を組む。書き直しでも知らせの番号を必ず渡す（番号を継いだ古い登録の知らせを替える）。
fn notify_data(window: HWND, op: ShellOp, entry: &Entry<'_, OwnedIcon>) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: entry.uid,
        ..Default::default()
    };
    match op {
        ShellOp::Add | ShellOp::Modify => {
            // Version 4 shows the standard tooltip only with NIF_SHOWTIP.
            data.uFlags = (NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP) as u32;
            data.uCallbackMessage = entry.message;
            data.hIcon = entry.picture.map_or(null_mut(), OwnedIcon::handle);
            data.szTip = *entry.tip;
        }
        ShellOp::SetVersion => data.Anonymous.uVersion = NOTIFYICON_VERSION_4 as u32,
        ShellOp::Hide => {
            data.uFlags = NIF_STATE as u32;
            data.dwState = NIS_HIDDEN as u32;
            data.dwStateMask = NIS_HIDDEN as u32;
        }
        ShellOp::Delete => {}
    }
    data
}

/// 断られた理由を読む。時間切れと見るのは `ERROR_TIMEOUT` だけ。
fn refusal(error: io::Error) -> ShellRefusal {
    ShellRefusal {
        timed_out: error.raw_os_error() == Some(ERROR_TIMEOUT),
        error: error.to_string(),
    }
}

/// 知らせの番号が、表の配る範囲に在るか。
pub(crate) fn is_callback(message: u32) -> bool {
    (FIRST_MESSAGE..=LAST_MESSAGE).contains(&message)
}

type Run = Rc<RefCell<dyn FnMut(TrayInput)>>;

thread_local! {
    static QUEUE: RefCell<VecDeque<TrayInput>> = const { RefCell::new(VecDeque::new()) };
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
    static DRAINING: Cell<bool> = const { Cell::new(false) };
}

/// 列を汲んだ 1 つずつを受ける先（このスレッドの表）を据える。
pub(crate) fn install(run: impl FnMut(TrayInput) + 'static) {
    let run: Run = Rc::new(RefCell::new(run));
    RUN.set(Some(run));
}

/// 受ける先を外し、列の残りを捨てる。
pub(crate) fn uninstall() {
    RUN.set(None);
    QUEUE.with_borrow_mut(VecDeque::clear);
}

/// 列へ積む（主スレッドからの仕事も、受ける窓の知らせも同じ列を通る）。
pub(crate) fn push(input: TrayInput) {
    QUEUE.with_borrow_mut(|queue| queue.push_back(input));
}

/// 列を汲む。`Shell_NotifyIconW` の待ちの間に入れ子で呼ばれたら何もせず、走っている側が列の残りを取る。
pub(crate) fn drain() {
    if DRAINING.replace(true) {
        return;
    }
    while let Some(input) = QUEUE.with_borrow_mut(VecDeque::pop_front) {
        // Cloned out so that a run that installs or uninstalls does not meet a held borrow.
        match RUN.with_borrow(Clone::clone) {
            Some(run) => (run.borrow_mut())(input),
            None => debug!(event = "tray_input_dropped", input = ?input),
        }
    }
    DRAINING.set(false);
}

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tray_shell_tests.rs"]
mod shell_tests;
