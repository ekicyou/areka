//! 重なりと帯の窓口の偽物（偽の画面と、書かれた窓の記録）。`zorder_chain_apply_test_support.rs` と同じ流儀。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use windows_core::HRESULT;

use crate::bindings::HWND;
use crate::win_style::SetWindowPosFlags;

/// 偽の画面と、走行中に書かれた窓の記録。
#[derive(Default)]
pub struct Script {
    /// 今の重なり（最上 → 奥）。
    pub z: Vec<isize>,
    /// 帯の印（載っていない窓は読めない＝`None`）。
    pub in_band: HashMap<isize, bool>,
    /// 書き込みを失敗させる窓。
    pub write_fails: HashSet<isize>,
    /// 見える、ほかのプロセスの窓。
    pub other_apps: HashSet<isize>,
    /// 挿入位置にすると断られる窓。
    pub refuses_neighbours: HashSet<isize>,
    /// 書き込みがこの回数だけ通ったところで消える窓。
    pub vanishes: Option<(usize, isize)>,
    /// この回数目の書き込みが届く直前に、最前面の最上に現れる窓。
    pub opens: Option<(usize, isize)>,
    /// 書き込みは通るが帯も重なりも変わらない窓。
    pub stuck: HashSet<isize>,
    /// 書いた窓の列（窓, 挿入位置, フラグ）（順序込み）。
    pub writes: Vec<(isize, isize, SetWindowPosFlags)>,
}

impl Script {
    fn topmost(&self, of: isize) -> bool {
        self.in_band.get(&of) == Some(&true)
    }

    /// OS の決まりどおりに重なりと帯を変える。HWND_TOPMOST = -1 は最前面の最上へ、
    /// HWND_NOTOPMOST = -2 は最前面の窓だけを普通の窓の最上へ、窓の番号はその直後へ移して
    /// 帯もその窓に合わせる。
    fn restack(&mut self, key: isize, after: isize) {
        if after == -2 && !self.topmost(key) {
            self.in_band.insert(key, false);
            return;
        }
        self.z.retain(|&w| w != key);
        let (at, topmost) = match after {
            -1 => (0, true),
            -2 => (self.z.iter().filter(|&&w| self.topmost(w)).count(), false),
            _ => {
                let after_at = self.z.iter().position(|&w| w == after);
                (after_at.map_or(0, |at| at + 1), self.topmost(after))
            }
        };
        self.z.insert(at, key);
        self.in_band.insert(key, topmost);
    }
}

thread_local! {
    static SCRIPT: RefCell<Option<Script>> = const { RefCell::new(None) };
}

/// 偽の画面を据えて `body` を走らせ、走行後の台本を返す。
pub fn with_script<R>(script: Script, body: impl FnOnce() -> R) -> (R, Script) {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            SCRIPT.with(|cell| *cell.borrow_mut() = None);
        }
    }
    SCRIPT.with(|cell| *cell.borrow_mut() = Some(script));
    let _restore = Restore;
    let out = body();
    let used = SCRIPT.with(|cell| cell.borrow_mut().take());
    (out, used.expect("台本は走行中に落ちない"))
}

fn with<R>(f: impl FnOnce(&mut Script) -> R) -> Option<R> {
    SCRIPT.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn hwnd(raw: isize) -> HWND {
    crate::ecs::window::WindowHandle::from_raw(raw as *mut _).hwnd()
}

pub(super) fn top() -> Option<Option<HWND>> {
    with(|s| s.z.first().map(|&w| hwnd(w)))
}

pub(super) fn next(of: HWND) -> Option<Option<HWND>> {
    with(|s| {
        let at = s.z.iter().position(|&w| w == of as isize)?;
        s.z.get(at + 1).map(|&w| hwnd(w))
    })
}

pub(super) fn in_band(of: HWND) -> Option<Option<bool>> {
    with(|s| s.in_band.get(&(of as isize)).copied())
}

pub(super) fn is_other_app(of: HWND) -> Option<bool> {
    with(|s| s.other_apps.contains(&(of as isize)))
}

pub(super) fn write(
    of: HWND,
    insert_after: HWND,
    flags: SetWindowPosFlags,
) -> Option<windows_core::Result<()>> {
    with(|s| {
        let key = of as isize;
        let after = insert_after as isize;
        s.writes.push((key, after, flags));
        if let Some((writes, opened)) = s.opens
            && s.writes.len() == writes
        {
            s.restack(opened, -1);
        }
        let gone = after > 0 && !s.z.contains(&after);
        if s.write_fails.contains(&key) || gone || s.refuses_neighbours.contains(&after) {
            return Err(windows_core::Error::from(HRESULT(0x8007_0578u32 as i32)));
        }
        if !s.stuck.contains(&key) {
            s.restack(key, after);
        }
        if let Some((writes, gone)) = s.vanishes
            && s.writes.len() == writes
        {
            s.z.retain(|&w| w != gone);
        }
        Ok(())
    })
}
