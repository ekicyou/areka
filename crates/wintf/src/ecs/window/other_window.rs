//! ほかの窓の事実（見た目の枠・見え方・所有・題名）の値と、それを読む口。読むだけで、窓へは何も書かない。

use std::collections::HashSet;
use std::ops::{Deref, DerefMut};

use tracing::warn;
use windows_core::{BOOL, PWSTR};

use super::other_window_watch::Win32Windows;
use super::window_band::{RANK_WALK_LIMIT, os_next, os_top};
use super::window_handle::WindowHandle;
use super::window_insets::standing_rect;
use crate::api::{get_foreground_window, get_window_long_ptr, is_window_visible};
use crate::bindings::{
    CloseHandle, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute, GW_OWNER,
    GWL_STYLE, GetClassNameW, GetWindow, GetWindowThreadProcessId, HWND, InternalGetWindowText,
    IsIconic, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, RECT,
    WS_CAPTION,
};
use crate::ecs::types::RectI;

/// 窓の番号（`HWND` の値）。束縛の型を crate の外へ出さないための包み。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(pub isize);

/// 読んだ窓 1 つの事実。`Debug` は題名を出さない（ほかのアプリの題名を記録に残さないため）。
#[derive(Clone, PartialEq, Eq)]
pub struct WindowFacts {
    pub id: WindowId,
    pub process: u32,
    pub owned: bool,
    pub visible: bool,
    pub minimized: bool,
    /// 題名バーを持つか（`WS_CAPTION` の全部のビットが立つ）。読めなければ偽。
    pub captioned: bool,
    /// 隠れているか（別の仮想デスクトップの窓を含む）。非表示・最小化の窓では読まず、偽のまま。
    pub cloaked: bool,
    /// 見た目の枠（物理 px）。余白のある自分の窓では立つ矩形。読めないか、非表示・最小化・隠れの窓なら `None`。
    pub frame: Option<RectI>,
    pub class: String,
    /// 実行ファイルの名（フォルダを除く）。[`LookRequest::needs_exe`] が真を返したクラスの窓だけ読む。読めなければ `None`。
    pub exe: Option<String>,
    /// 題名。[`LookRequest::titles`] で頼まれたときだけ入る。
    pub title: Option<String>,
}

impl std::fmt::Debug for WindowFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowFacts")
            .field("id", &self.id)
            .field("process", &self.process)
            .field("owned", &self.owned)
            .field("visible", &self.visible)
            .field("minimized", &self.minimized)
            .field("captioned", &self.captioned)
            .field("cloaked", &self.cloaked)
            .field("frame", &self.frame)
            .field("class", &self.class)
            .field("exe", &self.exe)
            .finish_non_exhaustive()
    }
}

/// 読んだ窓の列と前面の窓。
#[derive(Debug, Clone)]
pub struct WindowView {
    pub own_process: u32,
    pub foreground: Option<WindowId>,
    /// 題名を頼まれたときは、見えるトップレベルの窓が手前から奥への順に並び、その後ろに残りの頼まれた窓が続く。
    /// 頼まれないときは、前面の窓、頼まれた順。もう無い窓は入らない。
    pub windows: Vec<WindowFacts>,
}

/// 読みの頼み。
pub struct LookRequest<'a> {
    /// 前面の窓のほかに読む窓。
    pub ids: &'a [WindowId],
    /// 真なら、見えるトップレベルの窓を全部、題名つきで読む。
    pub titles: bool,
    /// 実行ファイルの名も読むクラス名か。
    pub needs_exe: fn(&str) -> bool,
}

/// 見張りたいもの。既定（空）は何も登録しない。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WatchPlan {
    /// 前面の交代と、重なりの変化を受ける。
    pub foreground: bool,
    /// 窓が現れた・隠れた・題名が変わったを受ける。
    pub any_window: bool,
    /// 動き・大きさ・破棄・最小化・見え方を見張る窓（昇順・重複なし）。
    pub windows: Vec<WindowId>,
}

/// 見張りの登録の失敗（登録しようとした知らせの番号と OS のコード）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchError {
    pub event_min: u32,
    pub code: u32,
}

/// 前に取り出した後に届いた知らせの印。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Notices {
    /// 事実を読み直す知らせ（重なりの変化のほかの全部）。
    pub facts: bool,
    /// 重なりの変化の知らせ。
    pub order: bool,
}

/// ほかの窓の読みと見張りの口（テストでは偽物に差し替える）。
pub trait OtherWindowPort {
    /// 頼まれた窓と前面の窓を読む。
    fn look(&self, request: LookRequest<'_>) -> WindowView;
    /// 見張りを `plan` にそろえる。新しい登録をしたら真。空の `plan` は全部を解く。
    fn watch(&mut self, plan: &WatchPlan) -> Result<bool, WatchError>;
    /// 前に呼んだ後に届いた知らせ（読むと両方の印が倒れる）。
    fn take_notice(&self) -> Notices;
}

/// UI スレッドの World に NonSend で据える、ほかの窓の口の入れ物。
pub struct OtherWindows(Box<dyn OtherWindowPort>);

impl OtherWindows {
    /// 口を包む。
    pub fn new(port: impl OtherWindowPort + 'static) -> Self {
        Self(Box::new(port))
    }

    /// 実の OS を読んで見張る、本番の口を作る。UI スレッドに 1 つだけ据える（知らせの印と見張りの計画はスレッドに 1 組）。
    pub fn win32() -> Self {
        Self::new(Win32Windows::default())
    }
}

impl Deref for OtherWindows {
    type Target = dyn OtherWindowPort;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

impl DerefMut for OtherWindows {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut *self.0
    }
}

/// 頼まれた窓と前面の窓の事実を、今の OS から読む。
pub(super) fn look_at_windows(request: LookRequest<'_>) -> WindowView {
    let foreground = get_foreground_window().map(WindowId::from_hwnd);
    let mut ids = Vec::new();
    if request.titles {
        ids.extend(
            std::iter::successors(os_top(), |&hwnd| os_next(hwnd))
                .take(RANK_WALK_LIMIT)
                .filter(|&hwnd| is_window_visible(hwnd))
                .map(WindowId::from_hwnd),
        );
    }
    ids.extend(foreground);
    ids.extend(request.ids);
    // 辿る間に重なりが変わると、列挙の中でも同じ窓が 2 回出る。
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(*id));
    WindowView {
        own_process: std::process::id(),
        foreground,
        windows: ids
            .into_iter()
            .filter_map(|id| read_facts(id, &request))
            .collect(),
    }
}

impl WindowId {
    pub(super) fn from_hwnd(hwnd: HWND) -> Self {
        Self(hwnd as isize)
    }

    pub(super) fn hwnd(self) -> HWND {
        self.0 as HWND
    }
}

/// 窓 1 つの事実を安い順に読む。もう無い窓は `None`。
fn read_facts(id: WindowId, request: &LookRequest<'_>) -> Option<WindowFacts> {
    let hwnd = id.hwnd();
    let mut process = 0;
    // SAFETY: 渡すのは窓の番号と、呼び出しの間だけ生きる u32。消えた番号には 0 が返る。
    if unsafe { GetWindowThreadProcessId(hwnd, &mut process) } == 0 {
        return None;
    }
    // SAFETY: 窓の番号を渡すだけの読み。消えた番号には空が返る。
    let owned = !unsafe { GetWindow(hwnd, GW_OWNER as u32) }.is_null();
    let visible = is_window_visible(hwnd);
    // SAFETY: 窓の番号を渡すだけの読み。消えた番号には偽が返る。
    let minimized = unsafe { IsIconic(hwnd) }.as_bool();
    let captioned = get_window_long_ptr(hwnd, GWL_STYLE)
        .is_ok_and(|style| style as u32 & WS_CAPTION as u32 == WS_CAPTION as u32);
    let class = class_name(hwnd);
    let exe = (request.needs_exe)(&class)
        .then(|| exe_of(id, &class, process))
        .flatten();
    let title = request.titles.then(|| title_of(hwnd));
    let (mut cloaked, mut frame) = (false, None);
    if visible && !minimized {
        cloaked = is_cloaked(hwnd);
        if !cloaked {
            frame =
                visible_frame(hwnd).map(|os| standing_rect(WindowHandle::new(hwnd)).unwrap_or(os));
        }
    }
    Some(WindowFacts {
        id,
        process,
        owned,
        visible,
        minimized,
        captioned,
        cloaked,
        frame,
        class,
        exe,
        title,
    })
}

fn class_name(hwnd: HWND) -> String {
    // クラス名の上限は 256 文字（`WNDCLASSEXW` の決まり）。
    let mut buf = [0u16; 257];
    // SAFETY: 渡す長さは入れ物の長さ。消えた番号には 0 が返る。
    let len = unsafe { GetClassNameW(hwnd, PWSTR(buf.as_mut_ptr()), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

/// 題名。相手へメッセージを送らない読み方なので、応答しない窓でも待たない。
fn title_of(hwnd: HWND) -> String {
    // shortcut: 4095 文字より後ろは読まない。それより長い題名で探す人が出たら入れ物を伸ばす。
    let mut buf = [0u16; 4096];
    // SAFETY: 渡す長さは入れ物の長さ。返った長さの範囲だけを読む。消えた番号には 0 が返る。
    let len = unsafe { InternalGetWindowText(hwnd, PWSTR(buf.as_mut_ptr()), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut value = 0u32;
    // SAFETY: 隠れの属性の型は u32 で、入れ物はその大きさのまま渡し、呼び出しの間だけ生きる。
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&raw mut value).cast(),
            size_of::<u32>() as u32,
        )
    };
    hr.is_ok() && value != 0
}

fn visible_frame(hwnd: HWND) -> Option<RectI> {
    let mut r = RECT::default();
    // SAFETY: 枠の属性の型は RECT で、入れ物はその大きさのまま渡し、呼び出しの間だけ生きる。
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut r).cast(),
            size_of::<RECT>() as u32,
        )
    };
    hr.is_ok().then_some(RectI {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    })
}

/// 窓のプロセスの実行ファイルの名（フォルダを除く）。読めなければ `warn!` を残して `None`。
fn exe_of(id: WindowId, class: &str, process: u32) -> Option<String> {
    match exe_path(process) {
        Ok(path) => path.rsplit('\\').next().map(str::to_owned),
        Err(error) => {
            warn!(
                event = "other_window_exe_unreadable",
                hwnd = format!("0x{:X}", id.0),
                class,
                code = format!("0x{:08X}", error.code().0),
                "[other_window] executable name not readable"
            );
            None
        }
    }
}

fn exe_path(process: u32) -> windows_core::Result<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: 権限は名前の読みだけ。取っ手は空なら使わず、読みの成否によらずここで 1 回だけ閉じる。
    // `len` は入れ物の長さで、成功したときだけ返った長さの範囲を読む。
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION as u32, BOOL(0), process);
        if handle.is_null() {
            return Err(windows_core::Error::from_thread());
        }
        let read = QueryFullProcessImageNameW(handle, 0, PWSTR(buf.as_mut_ptr()), &mut len).ok();
        let _ = CloseHandle(handle);
        read?;
    }
    Ok(String::from_utf16_lossy(&buf[..len as usize]))
}

#[cfg(test)]
#[path = "other_window_tests.rs"]
mod tests;
