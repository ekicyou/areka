//! 全部の席の台本の要求を、機能ごとに 1 つの受け端で受け、起動の鍵から席へ当てる器。
//!
//! 受け口は席を据えるより先に起動の中で作られるので、要求は起動の鍵を添えて届く。鍵と席の対応は、席を据えた知らせ
//! （`SeatBound`）から作る。窓口の取り出しは [`take`] で、席の決まっていない要求は待たせる。

use std::fmt::Debug;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use areka_ghost::sink::BootKey;
use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_placement::seat::{GhostSeatForgetters, GhostSeatId, GhostSeatMap, seat_ghost_name};
use areka_runtime::tray_icon_cue::{PictureField, TrayIconCue, TrayIconDirective};
use areka_session::readme::readme_cue::WindowOpen;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use tracing::{error, info, warn};
use wintf::ecs::world::{WakingSender, waking_channel};

use crate::install::RawInstallRequest;
use crate::update::RawUpdateRequest;

/// 席の今の起動の鍵。
#[derive(Default)]
struct Boots {
    seats: GhostSeatMap<BootKey>,
    /// 今までに席へ当てた鍵のうち、いちばん新しいもの。
    newest: Option<BootKey>,
}

impl Boots {
    fn seat_of(&self, boot: BootKey) -> Option<GhostSeatId> {
        self.seats
            .iter()
            .find_map(|(seat, key)| (*key == boot).then_some(seat))
    }

    /// 席を失ったか、席を据えずに終わった起動の鍵か。当てたどの鍵よりも新しい鍵は、起こしている最中のものである。
    ///
    /// 鍵を作ってから席を据えるまでが 1 つの同期の処理で、起動が重ならないことに頼る。起動を並べると、先に始めた起動の要求が捨てられる。
    fn is_closed(&self, boot: BootKey) -> bool {
        self.newest.is_some_and(|newest| boot <= newest) && self.seat_of(boot).is_none()
    }
}

/// 送り口は配送や選ぶ画面のスレッドからも見る。
#[derive(Clone, Default)]
struct SharedBoots(Arc<Mutex<Boots>>);

impl SharedBoots {
    fn lock(&self) -> MutexGuard<'_, Boots> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 鍵と席の対応と、それを新しくする知らせの受信端。
struct SeatCues {
    boots: SharedBoots,
    notices: Receiver<LayerNotice>,
}

/// 機能 1 つの受け端（全部の席に 1 つ）。
pub(crate) struct BootInbox<T> {
    /// 鍵の無い送り口の写し。
    tx: BootSender<T>,
    rx: Receiver<(BootKey, T)>,
    /// 汲んだが、まだ窓口へ渡していない要求（届いた順）。
    waiting: Vec<(BootKey, T)>,
}

/// 受け口と、メニューの選ぶ画面が持つ送り口（要求に起動の鍵を添える）。
pub(crate) struct BootSender<T> {
    tx: WakingSender<(BootKey, T)>,
    boots: SharedBoots,
    boot: Option<BootKey>,
}

impl<T> Clone for BootSender<T> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            boots: self.boots.clone(),
            boot: self.boot,
        }
    }
}

/// 送れなかった訳。
#[derive(Debug)]
pub(crate) enum Unsent<T> {
    /// 受け端が無いか、鍵の席が据え直されたか忘れられた。
    Closed(T),
    /// 鍵を受けていない（記録済み）。
    NoKey,
}

impl<T: Debug> BootSender<T> {
    pub(crate) fn bind_boot(&mut self, boot: BootKey) {
        self.boot = Some(boot);
    }

    pub(crate) fn send(&self, request: T) -> Result<(), Unsent<T>> {
        let Some(boot) = self.boot else {
            error!(
                event = "seat_cue_no_boot_key",
                request = ?request,
                "起動の鍵を受けていない受け口が要求を受けたので送らない（結線の誤り）"
            );
            return Err(Unsent::NoKey);
        };
        if self.boots.lock().is_closed(boot) {
            return Err(Unsent::Closed(request));
        }
        self.tx
            .send((boot, request))
            .map_err(|err| Unsent::Closed(err.0.1))
    }
}

/// 鍵と席の対応・知らせの受け手・席の消し方を据える（2 度目からは何もしない）。
pub(crate) fn register(world: &mut World) {
    if world.contains_non_send::<SeatCues>() {
        return;
    }
    let notices = subscribe(world);
    world.insert_non_send(SeatCues {
        boots: SharedBoots::default(),
        notices,
    });
    world.get_resource_or_init::<Schedules>().add_systems(
        LayerNoticeDrain,
        read_notices.in_set(LayerNoticeOrder::Body),
    );
    world
        .get_resource_or_init::<GhostSeatForgetters>()
        .register(forget);
}

/// 機能の受け端を据え、元になる受け口へ持たせる鍵の無い送り口を返す（機能の登録の中で 1 回）。
pub(crate) fn open<T: 'static>(world: &mut World) -> BootSender<T> {
    register(world);
    let (tx, rx) = waking_channel();
    let tx = BootSender {
        tx,
        boots: world.non_send::<SeatCues>().boots.clone(),
        boot: None,
    };
    world.insert_non_send(BootInbox {
        tx: tx.clone(),
        rx,
        waiting: Vec::new(),
    });
    tx
}

/// 届いている知らせを読み、鍵と席の対応を新しくする。
fn read_notices(world: &mut World) {
    let Some(cues) = world.get_non_send::<SeatCues>() else {
        return;
    };
    let notices: Vec<_> = cues.notices.try_iter().collect();
    for notice in notices {
        if let LayerNotice::SeatBound { seat, boot } = notice {
            bind(world, seat, boot);
        }
    }
}

/// 差し替えの合図を、当てずに捨てた訳。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropReason {
    Rebound,
    SeatClosed,
    #[cfg_attr(not(test), expect(dead_code))]
    GhostGone,
    #[cfg_attr(not(test), expect(dead_code))]
    Exiting,
}

/// 当てずに捨てた差し替えの合図 1 つを記録する。
pub(crate) fn record_dropped(seat: GhostSeatId, cue: &TrayIconCue, reason: DropReason) {
    let file = match &cue.directive {
        TrayIconDirective::Set {
            picture: PictureField::File { written, .. },
            ..
        } => written.as_str(),
        TrayIconDirective::Set {
            picture: PictureField::Restore,
            ..
        } => "",
        TrayIconDirective::Reset => "--reset",
    };
    let reason = match reason {
        DropReason::Rebound => "rebound",
        DropReason::SeatClosed => "seat_closed",
        DropReason::GhostGone => "ghost_gone",
        DropReason::Exiting => "exiting",
    };
    // 席の名前は次のゴーストに替わっていることがあるので、合図の控えを使う。
    info!(
        event = "tray_icon_tag_dropped",
        seat = %seat,
        ghost = cue.runner.name.as_str(),
        file,
        reason,
        "[tray_icon] 当てる相手が居ないので、差し替えの合図を捨てました"
    );
}

/// 起動 `boot` の、窓口へ渡していない差し替えの合図を、届いた順に写して返す（取り出さない）。
fn unread_cues(world: &mut World, boot: BootKey) -> Vec<TrayIconCue> {
    let Some(mut inbox) = world.get_non_send_mut::<BootInbox<TrayIconCue>>() else {
        return Vec::new();
    };
    inbox.pull();
    let unread = inbox.waiting.iter().filter(|(key, _)| *key == boot);
    unread.map(|(_, cue)| cue.clone()).collect()
}

/// 席に起動の鍵を当てる（ほかの席の要求には触らない）。
fn bind(world: &mut World, seat: GhostSeatId, boot: Option<BootKey>) {
    let boots = world.non_send::<SeatCues>().boots.clone();
    let old = boots.lock().seats.get(seat).copied();
    if old == boot {
        return;
    }
    if let Some(old) = old {
        let windows = unread::<WindowOpen>(world, old);
        if windows > 0 {
            warn!(
                target: "areka_session::readme",
                event = "readme_requests_dropped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                requests = windows,
                "据え直す席の説明書の受信端に汲んでいない要求が残っていたので捨てました"
            );
        }
        let install = unread::<RawInstallRequest>(world, old);
        let update = unread::<RawUpdateRequest>(world, old);
        if install + update > 0 {
            warn!(
                event = "seat_cue_requests_dropped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                install,
                update,
                "据え直す席の受け端に汲んでいない台本の要求が残っていたので捨てました"
            );
        }
        for cue in unread_cues(world, old) {
            record_dropped(seat, &cue, DropReason::Rebound);
        }
    }
    let mut boots = boots.lock();
    match boot {
        Some(boot) => {
            boots.seats.insert(seat, boot);
            boots.newest = boots.newest.max(Some(boot));
        }
        None => {
            boots.seats.remove(seat);
        }
    }
}

/// 窓口へ渡していない、起動 `boot` の要求の数（捨てるのは、鍵が席を失った後の [`take`]）。
fn unread<T: 'static>(world: &mut World, boot: BootKey) -> usize {
    let Some(mut inbox) = world.get_non_send_mut::<BootInbox<T>>() else {
        return 0;
    };
    inbox.pull();
    inbox.waiting.iter().filter(|(key, _)| *key == boot).count()
}

impl<T> BootInbox<T> {
    fn pull(&mut self) {
        self.waiting.extend(self.rx.try_iter());
    }
}

/// 席の鍵を消す（席の消し方として登録する）。
pub(crate) fn forget(world: &mut World, seat: GhostSeatId) {
    // 読み残した `SeatBound` を後で読むと、消した席が戻る。
    read_notices(world);
    let Some(boots) = world
        .get_non_send::<SeatCues>()
        .map(|cues| cues.boots.clone())
    else {
        return;
    };
    let old = boots.lock().seats.get(seat).copied();
    if let Some(old) = old {
        for cue in unread_cues(world, old) {
            record_dropped(seat, &cue, DropReason::SeatClosed);
        }
    }
    boots.lock().seats.remove(seat);
}

/// 席のインストールの送り口（席に鍵が無ければ `None`）。席を据え直すか忘れると送れなくなる。
pub(crate) fn install_sender(
    world: &mut World,
    seat: GhostSeatId,
) -> Option<BootSender<RawInstallRequest>> {
    read_notices(world);
    let mut tx = world
        .get_non_send::<BootInbox<RawInstallRequest>>()?
        .tx
        .clone();
    let boot = *tx.boots.lock().seats.get(seat)?;
    tx.bind_boot(boot);
    Some(tx)
}

/// 届いている要求を、席を起きた順・席の中は届いた順に取り出す。席の決まっていない要求は残す。
pub(crate) fn take<T: 'static>(world: &mut World) -> Vec<(GhostSeatId, T)> {
    // 取り出しの段を待つと、席を据えた刻みに届いている要求が 1 刻み遅れる。
    read_notices(world);
    let Some(mut inbox) = world.get_non_send_mut::<BootInbox<T>>() else {
        return Vec::new();
    };
    inbox.pull();
    let boots = inbox.tx.boots.clone();
    let boots = boots.lock();
    let mut taken = Vec::new();
    for (boot, request) in std::mem::take(&mut inbox.waiting) {
        if let Some(seat) = boots.seat_of(boot) {
            taken.push((seat, request));
        } else if !boots.is_closed(boot) {
            inbox.waiting.push((boot, request));
        }
    }
    taken.sort_by_key(|(seat, _)| *seat);
    taken
}

#[cfg(test)]
#[path = "seat_cues_test_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "seat_cues_tests.rs"]
mod tests;
