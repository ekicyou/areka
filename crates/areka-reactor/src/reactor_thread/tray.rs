//! 通知領域のアイコンの表（番号・登録・書き直し・出し直し・試し直し・消す）と文言の形。
#![cfg_attr(not(test), expect(dead_code))]

use std::collections::BTreeMap;
use std::path::Path;

use tracing::{error, info, warn};

use crate::api::{IconId, Notice, ScreenPoint, TrayIcon};
use crate::bindings::WM_APP;

/// 上流のアイコンは番号 1 を使う。
const FIRST_UID: u32 = 2;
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
}

impl ShellOp {
    fn name(self) -> &'static str {
        match self {
            ShellOp::Add => "add",
            ShellOp::Modify => "modify",
            ShellOp::Delete => "delete",
            ShellOp::SetVersion => "set_version",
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
}

/// 通知領域・絵の読みの口（試験では代役に替える）。
pub(crate) trait IconShell {
    type Picture;
    /// `Shell_NotifyIconW`。
    fn shell(&mut self, op: ShellOp, entry: &Entry<'_, Self::Picture>) -> Result<(), ShellRefusal>;
    /// 通知領域のアイコンの一辺。
    fn icon_size(&mut self) -> u32;
    /// 絵を一辺 `size` で読む（`None` は標準のアイコン）。
    fn load(&mut self, image: Option<&Path>, size: u32) -> Result<Self::Picture, String>;
}

struct Slot<P> {
    icon: TrayIcon,
    uid: u32,
    message: u32,
    picture: Option<P>,
    standard: bool,
    /// 通知領域が持っている見込み（登録か書き直しが通った）。
    registered: bool,
    versioned: bool,
    /// 当てきれていない（断られた・絵が無い）。
    pending: bool,
}

/// 通知領域のアイコンの表。
pub(crate) struct TrayIcons<S: IconShell> {
    shell: S,
    size: u32,
    slots: BTreeMap<IconId, Slot<S::Picture>>,
    next_message: u32,
}

impl<S: IconShell> TrayIcons<S> {
    pub(crate) fn new(mut shell: S) -> Self {
        let size = shell.icon_size();
        Self {
            shell,
            size,
            slots: BTreeMap::new(),
            next_message: FIRST_MESSAGE,
        }
    }

    /// 列の 1 つを行い、主スレッドへ送る知らせが在れば返す。
    pub(crate) fn handle(&mut self, input: TrayInput) -> Option<Notice> {
        match input {
            TrayInput::Set { id, icon } => self.set(id, icon),
            TrayInput::Remove { id } => self.remove(id),
            TrayInput::Clear => {
                let ids: Vec<IconId> = self.slots.keys().copied().collect();
                for id in ids {
                    self.remove(id);
                }
            }
            TrayInput::Callback { message, click } => return self.callback(message, click),
        }
        None
    }

    fn set(&mut self, id: IconId, icon: TrayIcon) {
        let loaded = self.load(id, &icon);
        let why = if let Some(slot) = self.slots.get_mut(&id) {
            slot.icon = icon;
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
                },
            );
            "new"
        };
        let slot = self.slots.get_mut(&id).expect("inserted above");
        // The previous picture stays alive until the shell has been told about the new one.
        let previous = match loaded {
            Some((picture, standard)) => {
                slot.standard = standard;
                slot.picture.replace(picture)
            }
            None => None,
        };
        self.apply(id, why);
        drop(previous);
    }

    fn load(&mut self, id: IconId, icon: &TrayIcon) -> Option<(S::Picture, bool)> {
        if let Some(file) = &icon.image {
            match self.shell.load(Some(file), self.size) {
                Ok(picture) => return Some((picture, false)),
                Err(reason) => warn!(
                    event = "tray_icon_image_unusable",
                    seat = id.0,
                    ghost = icon.label.as_str(),
                    file = %file.display(),
                    reason = reason.as_str(),
                ),
            }
        }
        match self.shell.load(None, self.size) {
            Ok(picture) => Some((picture, true)),
            Err(reason) => {
                error!(
                    event = "tray_icon_image_unusable",
                    seat = id.0,
                    ghost = icon.label.as_str(),
                    file = "standard",
                    reason = reason.as_str(),
                );
                None
            }
        }
    }

    /// 当てる手順: 書き直し → 断られたら登録 → 版の指定。
    fn apply(&mut self, id: IconId, why: &'static str) {
        let Some(slot) = self.slots.get_mut(&id) else {
            return;
        };
        let Some(picture) = slot.picture.as_ref() else {
            slot.pending = true;
            return;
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
            let event = if shell.shell(ShellOp::Modify, &entry).is_ok() {
                slot.registered = true;
                "tray_icon_updated"
            } else {
                shell
                    .shell(ShellOp::Add, &entry)
                    .map_err(|e| (ShellOp::Add, e))?;
                slot.registered = true;
                slot.versioned = false;
                "tray_icon_shown"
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
                slot.pending = false;
                info!(
                    event,
                    seat = id.0,
                    ghost = slot.icon.label.as_str(),
                    uid = slot.uid,
                    picture = if slot.standard { "standard" } else { "ghost" },
                    size = self.size,
                    why,
                );
            }
            Err((op, refusal)) => {
                slot.pending = true;
                warn!(
                    event = "tray_icon_refused",
                    seat = id.0,
                    ghost = slot.icon.label.as_str(),
                    uid = slot.uid,
                    op = op.name(),
                    error = refusal.error.as_str(),
                );
            }
        }
    }

    /// 表から外す。通知領域に断られても外す（持ち主の窓が壊れると Windows が片付ける）。
    fn remove(&mut self, id: IconId) {
        let Some(slot) = self.slots.remove(&id) else {
            return;
        };
        if !slot.registered {
            return;
        }
        let tip = [0; TIP_LEN];
        let entry = Entry {
            uid: slot.uid,
            message: slot.message,
            picture: None,
            tip: &tip,
        };
        match self.shell.shell(ShellOp::Delete, &entry) {
            Ok(()) => info!(
                event = "tray_icon_removed",
                seat = id.0,
                ghost = slot.icon.label.as_str(),
                uid = slot.uid,
                picture = if slot.standard { "standard" } else { "ghost" },
                size = self.size,
            ),
            Err(refusal) => warn!(
                event = "tray_icon_remove_failed",
                seat = id.0,
                ghost = slot.icon.label.as_str(),
                uid = slot.uid,
                op = ShellOp::Delete.name(),
                error = refusal.error.as_str(),
            ),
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

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tests;
