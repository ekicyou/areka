//! ほかの窓の知らせのうち要るものの絞り込みと、見張りの計画から求める登録の差分。

use std::collections::BTreeSet;

use super::other_window::{WatchPlan, WindowId};
use crate::bindings::{
    CHILDID_SELF, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, OBJID_CLIENT, OBJID_WINDOW,
};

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
