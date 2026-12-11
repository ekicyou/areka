//! 土台の公開の型。

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// 土台の状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundationState {
    Starting,
    Usable,
    Unavailable(UnavailableReason),
    Stopped,
}

/// 「使えない」の理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnavailableReason {
    /// Windows App Runtime が無い。
    RuntimeMissing,
    /// 版が足りない（要る版は `REQUIRED_RUNTIME`）。
    RuntimeTooOld { found: RuntimeVersion },
    /// reactor のスレッドを起こせなかった。
    StartFailed(StartFailure),
    /// 走っている途中で終わった。
    EndedWhileRunning,
}

/// reactor のスレッドを起こせなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartFailure {
    /// 在否の確かめそのものの失敗。
    RuntimeCheckFailed,
    /// 通知領域が無い・登録を受け付けない。
    NotificationAreaMissing,
    /// 絵を用意できない。
    NotifyIconUnavailable,
    /// 上流の入口が失敗を返した・「使える」になる前に戻った。
    EntryFailed,
    /// 起動の上限。
    TimedOut,
    /// プロセスで 2 回目の start。
    AlreadyStarted,
}

/// Windows App Runtime の版（表示は `2.6.4.0`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuntimeVersion(pub [u16; 4]);

impl fmt::Display for RuntimeVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        write!(f, "{a}.{b}.{c}.{d}")
    }
}

/// 要る Windows App Runtime の版。
pub const REQUIRED_RUNTIME: RuntimeVersion = RuntimeVersion([2, 6, 4, 0]);

/// 画面の座標（物理ピクセル）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}

/// 呼び手が決める項目の id。土台は意味を解釈しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(pub u32);

/// 部品の記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartDescription {
    Menu(MenuDescription),
}

/// メニューの記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuDescription {
    pub entries: Vec<MenuEntry>,
    pub bounds: PopupBounds,
}

/// メニューの要素。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Item(MenuItemDescription),
    Submenu(SubmenuDescription),
    Separator,
}

/// メニューの項目の記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemDescription {
    pub id: ItemId,
    pub label: MenuLabel,
    pub enabled: bool,
    pub checked: bool,
}

/// サブメニューの記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmenuDescription {
    pub label: MenuLabel,
    pub enabled: bool,
    pub entries: Vec<MenuEntry>,
}

/// 表示の文字（`&` の綴りを含まない）とアクセスキーの 1 文字。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuLabel {
    pub text: String,
    pub access_key: Option<char>,
}

/// メニューを収める範囲。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupBounds {
    /// 作業域（タスクバーを除く）。
    WorkArea,
    /// 画面全体。
    Monitor,
}

/// 部品を開いた結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Selected(ItemId),
    /// 何も選ばれなかった。
    Dismissed,
    Failed {
        detail: String,
    },
    Unavailable(UnavailableReason),
    Stopped,
}

/// 土台を起こすときの指定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundationConfig {
    pub notify_icon: NotifyIconSource,
    pub runtime_check: RuntimeCheck,
    pub start_limit: Duration,
}

/// 通知領域のアイコンの元。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifyIconSource {
    /// `.ico` のファイルの中身。
    pub ico_bytes: &'static [u8],
    /// 書き出す先（呼び手が決める）。
    pub ico_path: PathBuf,
    /// 固定の文言。
    pub tooltip: String,
}

/// 在否の確かめの道。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeCheck {
    Os,
    /// 確かめの走りだけで使う。
    PretendAbsent,
}
