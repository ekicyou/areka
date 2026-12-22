//! ほかの窓の知らせの登録。届いた知らせのうち要るものだけで印を立て、次の刻みを起こす。

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ptr::null_mut;
use std::thread::LocalKey;

use tracing::warn;

use super::other_window::{
    LookRequest, Notices, OtherWindowPort, WatchError, WatchPlan, WindowId, WindowView,
    look_at_windows,
};
use crate::bindings::{
    CHILDID_SELF, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, GA_PARENT, GetAncestor, GetDesktopWindow, GetWindowThreadProcessId,
    HWINEVENTHOOK, HWND, OBJID_CLIENT, OBJID_WINDOW, SetWinEventHook, UnhookWinEvent,
    WINEVENT_OUTOFCONTEXT,
};
use crate::ecs::world::TickWaker;

thread_local! {
    static FACTS: Cell<bool> = const { Cell::new(false) };
    static ORDER: Cell<bool> = const { Cell::new(false) };
    /// 知らせの関数が絞り込みに使う計画。借りたまま OS を呼ばない（呼び出しの中で知らせの関数が走りうる）。
    static PLAN: RefCell<WatchPlan> = RefCell::default();
}

/// 実の OS の読みと見張り。落とすと登録を全部解く。
#[derive(Default)]
pub(super) struct Win32Windows {
    hooks: BTreeMap<Registration, Hook>,
}

impl OtherWindowPort for Win32Windows {
    fn look(&self, request: LookRequest<'_>) -> WindowView {
        look_at_windows(request)
    }

    fn watch(&mut self, plan: &WatchPlan) -> Result<bool, WatchError> {
        let threads: Vec<u32> = plan.windows.iter().map(|&id| thread_of(id)).collect();
        if threads.contains(&0) {
            raise(&FACTS);
        }
        self.apply(plan, &registrations(plan, &threads))
    }

    fn take_notice(&self) -> Notices {
        Notices {
            facts: FACTS.take(),
            order: ORDER.take(),
        }
    }
}

impl Win32Windows {
    /// 登録を `wanted` に、絞り込みの計画を `plan` に移す。失敗したら、どちらも呼ぶ前のまま。
    fn apply(
        &mut self,
        plan: &WatchPlan,
        wanted: &BTreeSet<Registration>,
    ) -> Result<bool, WatchError> {
        let (add, remove) = changes(&self.hooks.keys().copied().collect(), wanted);
        let before = PLAN.with_borrow(WatchPlan::clone);
        // 登録を足す間は、前の窓と新しい窓のどちらの知らせも落とさない。
        PLAN.set(either(&before, plan));
        let added = add
            .into_iter()
            .map(|registration| Ok((registration, Hook::new(registration)?)))
            .collect::<Result<Vec<_>, _>>();
        let added = match added {
            Ok(added) => added,
            Err(error) => {
                PLAN.set(before);
                return Err(error);
            }
        };
        PLAN.set(plan.clone());
        for registration in &remove {
            self.hooks.remove(registration);
        }
        let any_added = !added.is_empty();
        self.hooks.extend(added);
        Ok(any_added)
    }
}

fn either(a: &WatchPlan, b: &WatchPlan) -> WatchPlan {
    WatchPlan {
        foreground: a.foreground || b.foreground,
        any_window: a.any_window || b.any_window,
        windows: [a.windows.as_slice(), &b.windows].concat(),
    }
}

/// 知らせの登録 1 つ。落とすと解く。
struct Hook(HWINEVENTHOOK);

impl Hook {
    fn new(registration: Registration) -> Result<Self, WatchError> {
        let Registration {
            event_min,
            event_max,
            thread,
        } = registration;
        // SAFETY: 知らせの関数は `'static` で、DLL は渡さない。知らせは登録したこのスレッドの
        // メッセージの待ちの中で届く。`thread` の 0 は、全部のスレッドを受ける行だけが渡す。
        let hook = unsafe {
            SetWinEventHook(
                event_min,
                event_max,
                null_mut(),
                Some(on_event),
                0,
                thread,
                WINEVENT_OUTOFCONTEXT as u32,
            )
        };
        if hook.is_null() {
            return Err(WatchError {
                event_min,
                code: windows_core::Error::from_thread().code().0 as u32,
            });
        }
        Ok(Self(hook))
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: `Hook` は複製できず、生のポインタを持つので登録したスレッドの外へ出ない。
        // そのスレッドで 1 回だけ解く。
        if let Err(error) = unsafe { UnhookWinEvent(self.0) }.ok() {
            warn!(
                event = "other_window_unhook_failed",
                code = format!("0x{:08X}", error.code().0),
                "[other_window] UnhookWinEvent failed"
            );
        }
    }
}

/// 知らせを受ける関数。World・記録・ロックに触れず、panic しない。
extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // SAFETY: 引数の無い読み。返る番号は比べるだけに使う。
    let desktop = unsafe { GetDesktopWindow() };
    // SAFETY: 窓の番号を渡すだけの読み。消えた番号には空が返る。
    let is_top_level = unsafe { GetAncestor(hwnd, GA_PARENT as u32) } == desktop;
    let relevant = PLAN.try_with(|plan| {
        plan.try_borrow().ok().map(|plan| {
            is_relevant(
                event,
                WindowId::from_hwnd(hwnd),
                id_object,
                id_child,
                is_top_level,
                WindowId::from_hwnd(desktop),
                &plan,
            )
        })
    });
    match relevant {
        Ok(Some(false)) => {}
        Ok(Some(true)) if event == EVENT_OBJECT_REORDER as u32 => raise(&ORDER),
        // 計画を読めない間の知らせは、要るものとみなす。余分な読み直しが 1 回増えるだけで済む。
        _ => raise(&FACTS),
    }
}

fn raise(flag: &'static LocalKey<Cell<bool>>) {
    flag.set(true);
    TickWaker::new().wake();
}

/// 窓を持つスレッドの番号。もう無い窓は 0。
fn thread_of(id: WindowId) -> u32 {
    // SAFETY: 窓の番号を渡すだけの読み。プロセスの番号の入れ物は空でよい。
    unsafe { GetWindowThreadProcessId(id.hwnd(), null_mut()) }
}

/// 登録の幅。
enum Scope {
    /// 全部のスレッド。計画がこの関数で真になる間だけ登録する。
    Everywhere(fn(&WatchPlan) -> bool),
    /// 見張る窓のスレッドごと。
    TargetThread,
}

/// 知らせの範囲（最小・最大）と登録の幅。
const TABLE: [(i32, i32, Scope); 9] = [
    (
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_FOREGROUND,
        Scope::Everywhere(|plan| plan.foreground),
    ),
    (
        EVENT_OBJECT_REORDER,
        EVENT_OBJECT_REORDER,
        Scope::Everywhere(|plan| plan.foreground),
    ),
    (
        EVENT_OBJECT_SHOW,
        EVENT_OBJECT_HIDE,
        Scope::Everywhere(|plan| plan.any_window),
    ),
    (
        EVENT_OBJECT_NAMECHANGE,
        EVENT_OBJECT_NAMECHANGE,
        Scope::Everywhere(|plan| plan.any_window),
    ),
    (
        EVENT_OBJECT_CLOAKED,
        EVENT_OBJECT_UNCLOAKED,
        Scope::Everywhere(|plan| plan.any_window),
    ),
    (
        EVENT_SYSTEM_MINIMIZESTART,
        EVENT_SYSTEM_MINIMIZEEND,
        Scope::TargetThread,
    ),
    (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, Scope::TargetThread),
    (
        EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_OBJECT_LOCATIONCHANGE,
        Scope::TargetThread,
    ),
    (
        EVENT_OBJECT_CLOAKED,
        EVENT_OBJECT_UNCLOAKED,
        Scope::TargetThread,
    ),
];

/// 登録 1 つ分の範囲とスレッド（0 は全部のスレッド）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Registration {
    event_min: u32,
    event_max: u32,
    thread: u32,
}

/// 計画に要る登録の集まり。`threads` は見張る窓のスレッドの番号で、もう無い窓の 0 は飛ばす。
fn registrations(plan: &WatchPlan, threads: &[u32]) -> BTreeSet<Registration> {
    let mut wanted = BTreeSet::new();
    for (min, max, scope) in TABLE {
        let mut add = |thread| {
            wanted.insert(Registration {
                event_min: min as u32,
                event_max: max as u32,
                thread,
            });
        };
        match scope {
            Scope::Everywhere(when) => {
                if when(plan) {
                    add(0);
                }
            }
            Scope::TargetThread => threads.iter().copied().filter(|&t| t != 0).for_each(add),
        }
    }
    wanted
}

/// 今の登録から要る登録へ移るための、足す分と解く分。
fn changes(
    current: &BTreeSet<Registration>,
    wanted: &BTreeSet<Registration>,
) -> (Vec<Registration>, Vec<Registration>) {
    (
        wanted.difference(current).copied().collect(),
        current.difference(wanted).copied().collect(),
    )
}

/// 届いた知らせが、読み直しか前後の順の確かめを頼むものか。
fn is_relevant(
    event: u32,
    hwnd: WindowId,
    id_object: i32,
    id_child: i32,
    is_top_level: bool,
    desktop: WindowId,
    plan: &WatchPlan,
) -> bool {
    let event = event as i32;
    if event == EVENT_OBJECT_REORDER {
        // トップレベルの窓の重なりの変化は、デスクトップの窓の中身の知らせとして届く。
        return hwnd == desktop && id_object == OBJID_CLIENT;
    }
    if id_object != OBJID_WINDOW || id_child != CHILDID_SELF {
        return false;
    }
    match event {
        EVENT_SYSTEM_FOREGROUND => true,
        EVENT_OBJECT_DESTROY
        | EVENT_OBJECT_LOCATIONCHANGE
        | EVENT_SYSTEM_MINIMIZESTART
        | EVENT_SYSTEM_MINIMIZEEND => plan.windows.contains(&hwnd),
        EVENT_OBJECT_SHOW
        | EVENT_OBJECT_HIDE
        | EVENT_OBJECT_NAMECHANGE
        | EVENT_OBJECT_CLOAKED
        | EVENT_OBJECT_UNCLOAKED => {
            plan.windows.contains(&hwnd) || (plan.any_window && is_top_level)
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "other_window_watch_tests.rs"]
mod tests;
