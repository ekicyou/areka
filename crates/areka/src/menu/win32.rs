//! メニューの OS 表示。
//!
//! 計画から `HMENU` を組み立て、`TrackPopupMenuEx` で表示して選ばれた識別子を返す。
//! フォアグラウンドの作法とクライアント座標からスクリーン座標への変換もここに置く。
//! メニュー module の本番の `unsafe` は、このファイルと `clipboard.rs`（クリップボードへの書き込み）・
//! `runtime_guide.rs`（COM の後始末）だけに置く。
//!
//! 描画・キーボード操作・メニュー外クリックでの閉じ方は OS に任せ、自前の窓は作らない（持ち主はキャラクター窓そのもの）。記録は呼び手が知りえないことだけを
//! ここで出し、表示・選択・未選択・失敗の記録は呼び手（`trigger`）が戻り値から出す。

use windows_core::{Error, HSTRING, PCWSTR, Result, WIN32_ERROR};
use wintf::ecs::window::standing_to_client;
use wintf::ecs::{Point, WindowHandle};

use crate::bindings::{
    AppendMenuW, ClientToScreen, CreatePopupMenu, DestroyMenu, GetForegroundWindow, GetLastError,
    HMENU, HWND, MF_CHECKED, MF_ENABLED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, MSG, PM_REMOVE, POINT, PeekMessageW, PostMessageW, PostQuitMessage,
    SetForegroundWindow, SetLastError, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
    TrackPopupMenuEx, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_NULL, WM_QUIT,
};

use super::plan::{MenuPlan, PlanEntry};

/// 表示の関数の失敗。どの段で失敗したかを呼び手の記録へ渡す（記録は呼び手が出す）。
#[derive(Debug)]
pub(crate) enum ShowError {
    /// `CreatePopupMenu` か `AppendMenuW` が失敗した（メニューを組み立てられなかった）。
    Build(Error),
    /// 組み立てたメニューを `TrackPopupMenuEx` で出せなかった。
    Track(Error),
}

/// 計画をメニューとして `screen_pos`（画面座標）に出し、閉じるまで待って結果を返す。
///
/// 戻り値で 3 つを区別する: `Ok(Some(id))`＝項目が選ばれた・`Ok(None)`＝何も選ばれずに
/// 閉じた・`Err`＝組み立て（[`ShowError::Build`]）か表示（[`ShowError::Track`]）に失敗した
/// （どちらも何も表示されていない）。
/// `owner` はキャラクター窓の実ハンドルで、メニューのための窓は別に作らない。
pub(crate) fn show(
    owner: HWND,
    screen_pos: (i32, i32),
    plan: &MenuPlan,
) -> std::result::Result<Option<u32>, ShowError> {
    let menu = build(&plan.entries).map_err(ShowError::Build)?;
    let flags = (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_TOPALIGN) as u32;

    // 持ち主を前面にしてから出す。そうしないとメニューの外をクリックしても閉じない
    // （Microsoft KB Q135788 の作法）。前面にできなくても表示は試みる。
    // SAFETY: 窓ハンドルを値で渡すだけで、無効なハンドルには API が失敗を返す。
    if !unsafe { SetForegroundWindow(owner) }.as_bool() {
        tracing::debug!(
            event = "menu_foreground_refused",
            "[menu] SetForegroundWindow refused: the menu may not close on an outside click"
        );
    }

    // `TPM_RETURNCMD` の戻り値 0 は「未選択」と「失敗」の両方を表すので、直前に最終エラーを
    // 0 にしておき、0 が返ったときの最終エラーで見分ける。読むのは戻った直後（間に別の
    // API を挟むと値が変わる）。
    // SAFETY: `menu` はこの関数が持つ有効なメニューで、呼び出しの間ずっと生存する。
    // 窓ハンドルは値で渡すだけで、無効なら API が失敗を返す。残りは値と null。
    let (selected, error) = unsafe {
        SetLastError(0);
        let selected = TrackPopupMenuEx(
            *menu,
            flags,
            screen_pos.0,
            screen_pos.1,
            owner,
            std::ptr::null_mut(),
        );
        (selected.0 as u32, GetLastError())
    };

    // 同じ作法の後半: 閉じた後に持ち主へ無害なメッセージを 1 通送る。送れなくても結果は返す。
    // SAFETY: 窓ハンドルと値を渡すだけで、無効なハンドルには API が失敗を返す。
    if let Err(err) = unsafe { PostMessageW(owner, WM_NULL as u32, 0, 0) }.ok() {
        tracing::debug!(
            event = "menu_null_post_failed",
            error = %err,
            "[menu] PostMessageW(WM_NULL) failed after the menu closed"
        );
    }

    outcome(selected, error)
}

/// [`show`] と同じに出し、閉じた後も持ち主が前面に残っていれば、出す前に前面だった窓へ戻す。
///
/// 持ち主が見えない窓（タスクバーのボタンの窓）のときに使う。残すと、ゴーストの窓が受ける
/// キーの近道が、利用者がゴーストを押し直すまで効かない。
pub(crate) fn show_and_return_foreground(
    owner: HWND,
    screen_pos: (i32, i32),
    plan: &MenuPlan,
) -> std::result::Result<Option<u32>, ShowError> {
    // SAFETY: 引数なし。前面の窓の値を読むだけである。
    let before = unsafe { GetForegroundWindow() };
    let result = show(owner, screen_pos, plan);
    // SAFETY: 同上。
    let now = unsafe { GetForegroundWindow() };
    // SAFETY: 窓ハンドルを値で渡すだけで、もう無い窓には API が失敗を返す。
    if returns_foreground(before, owner, now) && !unsafe { SetForegroundWindow(before) }.as_bool() {
        tracing::debug!(
            event = "menu_foreground_not_returned",
            "[menu] SetForegroundWindow refused the window that was in front before the menu"
        );
    }
    result
}

/// 閉じた後に前面を戻すか。利用者がメニューの外の窓を押して前面が移っていれば戻さない。
fn returns_foreground(before: HWND, owner: HWND, now: HWND) -> bool {
    now == owner && before != owner && !before.is_null()
}

/// `TrackPopupMenuEx` の戻り値と最終エラーを結果へ分ける。未選択なら、残った左押下を取り除く。
fn outcome(selected: u32, error: u32) -> std::result::Result<Option<u32>, ShowError> {
    match (selected, error) {
        (0, 0) => {
            discard_queued_left_presses();
            Ok(None)
        }
        (0, error) => Err(ShowError::Track(Error::from(WIN32_ERROR(error)))),
        (id, _) => Ok(Some(id)),
    }
}

/// このスレッドのキューに残る左の押下・離し・ダブルクリックを取り除く。
///
/// OS はメニューを閉じた左押下を消費せず、戻った後に下の窓へ配る。そのままだと、メニューの外を
/// 押して閉じただけで、下の選択肢やキャラクターに効く。
fn discard_queued_left_presses() {
    let (first, last) = (WM_LBUTTONDOWN as u32, WM_LBUTTONDBLCLK as u32);
    let mut msg = MSG::default();
    // SAFETY: `msg` は呼び出しの間だけ貸す書き込み先で、見るのはこのスレッドのキューだけである。
    while unsafe {
        PeekMessageW(
            &mut msg,
            std::ptr::null_mut(),
            first,
            last,
            PM_REMOVE as u32,
        )
    }
    .as_bool()
    {
        // `WM_QUIT` は範囲の外でも取り出されるので、積み直して抜ける。
        if msg.message == WM_QUIT as u32 {
            // SAFETY: 終了コードを値で渡すだけである。
            unsafe { PostQuitMessage(msg.wParam as i32) };
            break;
        }
    }
}

/// 立つ矩形の左上から数えた座標を画面座標へ写す。窓が既に無いなどで写せなければ `None`
/// （呼び手はメニューの要求を捨てる）。余白の幅は窓を作ったスレッドだけが持つので、UI スレッドで呼ぶ。
pub(crate) fn client_to_screen(hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    let client = standing_to_client(WindowHandle::from_raw(hwnd.cast()), Point::new(x, y));
    let mut point = POINT {
        x: client.x,
        y: client.y,
    };
    // SAFETY: `point` は呼び出しの間だけ貸す書き込み先で、無効な窓ハンドルには API が失敗を返す。
    unsafe { ClientToScreen(hwnd, &mut point) }
        .as_bool()
        .then_some((point.x, point.y))
}

/// 計画の要素を順にメニューへ足す。途中で失敗したら作りかけは残さず `Err` を返す。
///
/// 戻り値の [`OwnedMenu`] は手放すときに `DestroyMenu` を呼ぶ。子メニューは親へ足せた時点で
/// 親のものになり、親を壊すと一緒に壊れる。だから子の [`OwnedMenu`] は足せた後にだけ手放し
/// （二重に壊さない）、足す前に失敗した子は自分の [`OwnedMenu`] が壊す（漏らさない）。
fn build(entries: &[PlanEntry]) -> Result<OwnedMenu> {
    // SAFETY: 引数なし。失敗は null で返り、理由はこのスレッドの最終エラーに残る。
    let raw = unsafe { CreatePopupMenu() };
    if raw.is_null() {
        return Err(Error::from_thread());
    }
    let menu = OwnedMenu(raw);
    for entry in entries {
        match entry {
            PlanEntry::Item {
                id,
                label,
                enabled,
                checked,
                icon: _,
            } => {
                let checked = if *checked { MF_CHECKED } else { MF_UNCHECKED };
                let flags = (MF_STRING | checked) as u32 | grayed(*enabled);
                append(*menu, flags, *id as usize, label)?;
            }
            PlanEntry::Submenu {
                label,
                enabled,
                children,
                icon: _,
            } => {
                let child = build(children)?;
                // `MF_POPUP` のときは識別子の場所に子メニューのハンドルを渡す。
                append(
                    *menu,
                    MF_POPUP as u32 | grayed(*enabled),
                    *child as usize,
                    label,
                )?;
                std::mem::forget(child);
            }
            // 区切り線では識別子も文字列も無視される。
            PlanEntry::Separator => append(*menu, MF_SEPARATOR as u32, 0, "")?,
        }
    }
    Ok(menu)
}

/// 作ったメニューの唯一の持ち主。落ちるときに `DestroyMenu` を呼ぶ。
struct OwnedMenu(HMENU);

impl std::ops::Deref for OwnedMenu {
    type Target = HMENU;

    fn deref(&self) -> &HMENU {
        &self.0
    }
}

impl Drop for OwnedMenu {
    fn drop(&mut self) {
        // SAFETY: `self.0` は `CreatePopupMenu` が返した有効なメニューで、持ち主はこの値だけ
        // （親へ足せた子は `std::mem::forget` で手放してあり、ここへ来ない）。
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

/// 選べない項目は灰色にする。
fn grayed(enabled: bool) -> u32 {
    (if enabled { MF_ENABLED } else { MF_GRAYED }) as u32
}

fn append(menu: HMENU, flags: u32, id: usize, label: &str) -> Result<()> {
    // 終端 0 付きの UTF-16。OS は呼び出しの中で写しを取る。
    let label = HSTRING::from(label);
    // SAFETY: `menu` は呼び手が持つ有効なメニューで、`label` は呼び出しの間ずっと生存する。
    unsafe { AppendMenuW(menu, flags, id, PCWSTR(label.as_ptr())) }.ok()
}

#[cfg(test)]
#[path = "win32_tests.rs"]
mod win32_tests;
