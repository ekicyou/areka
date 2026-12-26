//! 切替の写し。
//!
//! 切替の受理の直後に [`start`] が、写す要が在れば背景のスレッドで `copy_for_write` を走らせる。
//! [`boot_dir`] は前のゴーストが止まった時点で起こすフォルダを答え、写し中なら段を「写し待ち」にする。
//! UI スレッドは写しを待って止まらない。ただし入れ先を守る走り（`InstallSide::Sealed`）では、受理が
//! 今のゴーストへ何も送る前に同期で写し終えるので、[`start`] に写す物は残らない。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use areka_ghost::{BasewareRoots, StoreKind};
use areka_kanade::{ChangeHandoff, KanadeStopCause};
use areka_placement::seat::{
    GhostSeatId, forget_in_seat_map, in_seat_map_mut, put_in_seat_map, seats_in_map,
    take_from_seat_map,
};
use bevy_ecs::world::World;
use wintf::ecs::world::waking_channel;

use super::ghost_switch::{SwitchInFlight, SwitchStage, drop_switch_for_close, switch_to};
use crate::roots::user_root::{CopyPlan, copy_for_write, copy_unless_readonly, plan_copy};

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

/// 写し待ちの間に席ごとに預かった握手の中身（[`poll`] が受け取った時点で `switch_to` へ渡す）。
struct CopyWaitHandoff(ChangeHandoff);

/// 写し待ちに入った前のゴーストの止まりの起因（写し待ちの間に席が止まりかけになったとき止まりとして渡す）。
struct CopyWaitCause(KanadeStopCause);

/// 受理の直後に呼ぶ。`plan_copy` が `Copy` なら `std::thread` で `copy_for_write` を走らせる。
/// 読み取りだけの走りでは写さず、スレッドも起こさず `Done(dir)`（写すはずだったときだけ
/// `user_data_copy_withheld` を 1 件）。
pub(crate) fn start(
    readonly: bool,
    roots: &BasewareRoots,
    exe_dir: Option<&Path>,
    dir: &Path,
) -> SwitchCopy {
    if readonly {
        return SwitchCopy::Done(copy_unless_readonly(
            true,
            roots,
            exe_dir,
            StoreKind::Ghost,
            dir,
        ));
    }
    if plan_copy(roots, exe_dir, StoreKind::Ghost, dir) == CopyPlan::AsIs {
        return SwitchCopy::None;
    }
    let (tx, rx) = waking_channel();
    let (roots, exe_dir, dir) = (
        roots.clone(),
        exe_dir.map(Path::to_path_buf),
        dir.to_path_buf(),
    );
    std::thread::spawn(move || {
        let used = copy_for_write(&roots, exe_dir.as_deref(), StoreKind::Ghost, &dir);
        // 受け手が居ない（予約が下りた）なら答えは捨てる（写しは書ける根に残り、次の切替で使われる）。
        let _ = tx.send(used);
    });
    SwitchCopy::Running(rx)
}

/// 写しの答えを 1 回だけ覗く（写し中でない・届いていなければ `None`）。受け取ったら `Done` にする。
/// 受信端が切れていたら `lost` を呼んで元のフォルダ `origin` を答えにする（切り替えと呼び出しで分け合う）。
pub(crate) fn take_done(
    copy: &mut SwitchCopy,
    origin: &Path,
    lost: impl FnOnce(),
) -> Option<PathBuf> {
    let SwitchCopy::Running(rx) = copy else {
        return None;
    };
    let dir = match rx.try_recv() {
        Ok(dir) => dir,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => {
            lost();
            origin.to_path_buf()
        }
    };
    *copy = SwitchCopy::Done(dir.clone());
    Some(dir)
}

fn try_take(flight: &mut SwitchInFlight) -> Option<PathBuf> {
    let folder = &flight.target.folder;
    take_done(&mut flight.copy, &flight.target.dir, || {
        tracing::error!(
            event = "ghost_switch_copy_lost",
            ghost = %folder,
            "写しのスレッドが答えを返さずに終わった——元のフォルダから起こす"
        );
    })
}

/// `switch_to` の先頭で呼ぶ。起こすフォルダを答える（写す要なし＝切替先のまま・写し終えた＝答えの
/// フォルダ）。写し中なら段を「写し待ち」にして握手の中身を預かり `None`（呼び手はそのまま戻る）。
pub(crate) fn boot_dir(
    world: &mut World,
    seat: GhostSeatId,
    handoff: &ChangeHandoff,
) -> Option<PathBuf> {
    let flight = in_seat_map_mut::<SwitchInFlight>(world, seat)?;
    let _ = try_take(flight);
    match &flight.copy {
        SwitchCopy::None => Some(flight.target.dir.clone()),
        SwitchCopy::Done(dir) => Some(dir.clone()),
        SwitchCopy::Running(_) => {
            flight.stage = SwitchStage::CopyWait;
            tracing::info!(
                event = "ghost_switch_copy_wait",
                ghost = %flight.target.folder,
                "前のゴーストは止まったが写しが終わっていない——写し待ちにする"
            );
            put_in_seat_map(world, seat, CopyWaitHandoff(handoff.clone()));
            None
        }
    }
}

/// `drain_change_requests` の先頭で毎回呼ぶ。予約の在る席ごとに、写しの答えが届けば受け取り、段が
/// 「写し待ち」なら `switch_to` の続きを走らせる。
pub(crate) fn poll(world: &mut World) {
    for seat in seats_in_map::<SwitchInFlight>(world) {
        poll_seat(world, seat);
    }
}

fn poll_seat(world: &mut World, seat: GhostSeatId) {
    let Some(flight) = in_seat_map_mut::<SwitchInFlight>(world, seat) else {
        return;
    };
    if try_take(flight).is_none() || flight.stage != SwitchStage::CopyWait {
        return;
    }
    let cause = take_from_seat_map::<CopyWaitCause>(world, seat);
    let Some(CopyWaitHandoff(handoff)) = take_from_seat_map::<CopyWaitHandoff>(world, seat) else {
        tracing::error!(
            event = "ghost_switch_copy_wait_lost",
            seat = %seat,
            "写し待ちの握手の中身が無い——続きを走らせられない"
        );
        return;
    };
    if crate::seat_closing::is_closing(world, seat) {
        let cause = cause.map_or_else(
            || {
                tracing::error!(
                    event = "ghost_switch_copy_wait_cause_lost",
                    seat = %seat,
                    "写し待ちの止まりの起因が無い——正規の終了として止まりへ渡す"
                );
                KanadeStopCause::Quit
            },
            |CopyWaitCause(cause)| cause,
        );
        let target = flight_target_name(world, seat);
        drop_switch_for_close(world, seat, &target, cause, handoff);
        return;
    }
    switch_to(world, seat, handoff);
}

fn flight_target_name(world: &mut World, seat: GhostSeatId) -> String {
    in_seat_map_mut::<SwitchInFlight>(world, seat)
        .map_or_else(String::new, |f| f.target.name.clone())
}

/// 写し待ちに入った席に、前のゴーストの止まりの起因を預ける（写し待ちでなければ何もしない）。
pub(crate) fn keep_cause(world: &mut World, seat: GhostSeatId, cause: KanadeStopCause) {
    if in_seat_map_mut::<CopyWaitHandoff>(world, seat).is_some() {
        put_in_seat_map(world, seat, CopyWaitCause(cause));
    }
}

/// 席の預かった握手の中身を消す（席の消し方から）。
pub(crate) fn forget(world: &mut World, seat: GhostSeatId) {
    forget_in_seat_map::<CopyWaitHandoff>(world, seat);
    forget_in_seat_map::<CopyWaitCause>(world, seat);
}

#[cfg(test)]
#[path = "switch_copy_tests.rs"]
mod tests;
