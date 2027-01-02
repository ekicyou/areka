//! 2 つ目の areka から届いた頼みを、届いた順に扱う進め役。

use std::collections::VecDeque;
use std::fmt::Debug;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use areka_ghost::same_folder_name;
use areka_input::input_slot::InputSlot;
use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_interface::marks::is_busy;
use areka_interface::seat_ghost::{seat_ghost, seat_kanade};
use areka_interface::swap_board::{is_gated, is_hidden};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_session::boot_guard::inbox::Inbox;
use areka_session::boot_guard::wire::{BootAsk, GhostPoint, RequestId};
use areka_session::boot_handoff::{
    BootDoor, GhostServed, call_blocked, running_seat, serve_ghost_point, sync_door,
};
use areka_session::ghost_session::ghost_seats::{front_seat, is_steady, seat_running};
use areka_session::ghost_swap::operation;
use areka_session::ghost_switch::BUSY_INSTALL;
use bevy_ecs::prelude::*;
use wintf::ecs::Input;
use wintf::ecs::world::TickWaker;

use super::{log_dropped, shut_inbox};
use crate::install::startup::{
    BootTarget, CallGhost, CallGhostFacts, CallGhostSkip, end_word, judge_call_ghost,
};
use crate::install::startup_call::call_installed;
use crate::install::{
    ArchiveEnd, InstallOrder, InstallOrigin, SubmitVerdict, TicketState, submit, ticket_state,
};
use crate::seat_raise::{raise_all, raise_seat};

/// 1 件のゴーストの指定を扱えるようになるまで待つ上限。
const GHOST_WAIT_LIMIT: Duration = Duration::from_secs(60);

/// 見えている窓が 1 枚も無いときに、窓が出るのを待つ上限。
const ANY_WINDOW_LIMIT: Duration = Duration::from_secs(10);

/// 呼んだか名指しされたゴーストの窓が出るのを待つ上限。
const GHOST_WINDOW_LIMIT: Duration = Duration::from_secs(60);

/// 扱い終えていない頼みの列（届いた順）と、窓が見えるのを待つ列。
#[derive(Resource, Default)]
pub(crate) struct HandoffDesk {
    works: VecDeque<Work>,
    raises: Vec<RaiseWait>,
    next_ticket: u32,
}

struct Work {
    ask: BootAsk,
    stage: Stage,
}

/// 頼みをどこまで扱ったか。
enum Stage {
    Fresh,
    /// 出した NAR の依頼が終わるのを待つ（利用条件の画面が利用者を待つので、上限は無い）。
    Installing {
        ticket: u32,
    },
    /// ゴーストの指定か `callghost` のゴーストを扱えるのを `until` まで待つ。
    Ghost {
        /// `callghost` で呼ぶ、最後に入ったゴーストのフォルダ名。
        call: Option<String>,
        until: Instant,
        /// この段に入った時に、そのゴーストが動いていた席。
        running: Option<GhostSeatId>,
    },
}

impl Stage {
    /// 捨てた頼みの記録に使う語。
    fn progress(&self) -> &'static str {
        match self {
            Stage::Fresh => "waiting",
            Stage::Installing { .. } => "installing",
            Stage::Ghost { .. } => "waiting_ghost",
        }
    }
}

/// 窓が見えた刻みに 1 回だけ手前へ出す待ち（`id` は待ちを作った頼み）。
enum RaiseWait {
    /// どのゴーストの窓も見えていない。
    All { id: RequestId, until: Instant },
    /// 呼んだか名指しされたゴーストの窓がまだ見えていない（`folder` は [`ghost_folder`] の値）。
    Folder {
        id: RequestId,
        folder: String,
        until: Instant,
    },
}

/// 見えている窓を手前へ出す手（出した枚数を返す）。
#[derive(Clone, Copy)]
struct Raise {
    all: fn(&mut World) -> usize,
    seat: fn(&mut World, GhostSeatId) -> usize,
}

/// 届いた頼みを扱う系と、終了の始まりの受け手を登録する。
pub(crate) fn register(world: &mut World) {
    // 同じ刻みに届いたインストールの結果を見る。
    world.resource_mut::<Schedules>().add_systems(
        Input,
        run.in_set(InputSlot::AfterBalloonLeave)
            .after(crate::install::desk::drain),
    );
    let notices = subscribe(world);
    world.insert_non_send(ExitNotices(notices));
    world.resource_mut::<Schedules>().add_systems(
        LayerNoticeDrain,
        take_exit_notice.in_set(LayerNoticeOrder::Body),
    );
}

/// 終了の始まりの知らせの受信端。
struct ExitNotices(Receiver<LayerNotice>);

fn take_exit_notice(world: &mut World) {
    let notices: Vec<_> = world.non_send::<ExitNotices>().0.try_iter().collect();
    for notice in notices {
        if let LayerNotice::ExitStarted = notice {
            discard_for_exit(world);
        }
    }
}

/// 終了が始まった: 席の様子を見ずに箱を閉じ切り、残りの頼みを全部記録して捨てる。
fn discard_for_exit(world: &mut World) {
    let Some(BootDoor(inbox)) = world.get_resource::<BootDoor>().cloned() else {
        return;
    };
    shut_inbox(&inbox);
    discard(world, &inbox);
}

/// 扱い終えていない頼みを記録して捨て、番号を箱に忘れさせる。窓が見えるのを待つ列も空にする。
fn discard(world: &mut World, inbox: &Inbox) {
    let Some(mut desk) = world.get_resource_mut::<HandoffDesk>() else {
        return;
    };
    for Work { ask, stage } in desk.works.drain(..) {
        log_dropped(&ask, stage.progress());
        inbox.forget(ask.id);
    }
    desk.raises.clear();
}

/// 届いた頼みを箱から取り出して扱う（毎刻みの系・箱が無ければ何もしない）。終わりが始まっていれば、残りを捨てる。
pub(crate) fn run(world: &mut World) {
    sync_door(world);
    let Some(BootDoor(inbox)) = world.get_resource::<BootDoor>().cloned() else {
        return;
    };
    if inbox.is_closing() {
        return discard(world, &inbox);
    }
    let asks = inbox.take_all();
    let raise = Raise {
        all: raise_all,
        seat: raise_seat,
    };
    step(world, asks, Instant::now(), raise);
}

/// [`run`] の中身（取り出した頼み・今の時刻・窓を出す手を引数で受ける）。
fn step(world: &mut World, asks: Vec<BootAsk>, now: Instant, raise: Raise) {
    world.init_resource::<HandoffDesk>();
    world.resource_scope(|world, mut desk: Mut<HandoffDesk>| {
        desk.accept(world, asks, now, raise);
        desk.advance(world, now, raise);
        desk.raise_late(world, now, raise);
    });
}

impl HandoffDesk {
    /// 前の頼みが待っていても、届いた刻みに全部のゴーストの窓を 1 回手前へ出し、頼みを列へ足す。
    fn accept(&mut self, world: &mut World, asks: Vec<BootAsk>, now: Instant, raise: Raise) {
        let Some(id) = asks.last().map(|ask| ask.id) else {
            return;
        };
        let windows = (raise.all)(world);
        self.raises
            .retain(|wait| !matches!(wait, RaiseWait::All { .. }));
        if windows == 0 {
            let until = now + ANY_WINDOW_LIMIT;
            self.raises.push(RaiseWait::All { id, until });
        }
        for ask in asks {
            log_raised(ask.id, windows, None);
            self.works.push_back(Work {
                ask,
                stage: Stage::Fresh,
            });
        }
    }

    /// 先頭の頼みから順に、待ちに当たるまで進める。
    fn advance(&mut self, world: &mut World, now: Instant, raise: Raise) {
        while let Some(Work { ask, stage }) = self.works.front_mut() {
            match stage {
                Stage::Fresh if ask.archives.is_empty() => {
                    *stage = ghost_stage(world, ask, &[], now);
                }
                Stage::Fresh => {
                    // 先頭の席が無いのは、まだ誰も立っていないか、表示中のゴーストが終わる間だけなので、
                    // 上限を置かない。
                    let Some(seat) = front_seat(world).filter(|_| !is_busy(world, BUSY_INSTALL))
                    else {
                        return;
                    };
                    let ticket = self.next_ticket;
                    self.next_ticket += 1;
                    *stage = match submit_archives(world, ask, seat, ticket) {
                        SubmitVerdict::Queued => Stage::Installing { ticket },
                        refused => {
                            log_not_installed(ask, &format!("{refused:?}"));
                            ghost_stage(world, ask, &[], now)
                        }
                    };
                }
                Stage::Installing { ticket } => {
                    let ends = match ticket_state(world, *ticket) {
                        TicketState::Waiting => return,
                        TicketState::Finished(ends) => {
                            log_install_done(ask, &ends);
                            ends
                        }
                        TicketState::Lost => {
                            log_not_installed(ask, "lost");
                            Vec::new()
                        }
                    };
                    *stage = ghost_stage(world, ask, &ends, now);
                }
                Stage::Ghost {
                    call,
                    until,
                    running,
                } => {
                    let named: Option<&dyn Debug> = match (&ask.ghost, &*call) {
                        (Some(point), _) => Some(point),
                        (None, Some(folder)) => Some(folder),
                        (None, None) => None,
                    };
                    match named.and_then(|named| Some((named, wait_reason(world, *running)?))) {
                        Some(_) if now < *until => return,
                        Some((named, reason)) => log_not_served(ask.id, named, reason),
                        None => match (&ask.ghost, call.take()) {
                            (Some(point), _) => {
                                serve(world, ask.id, point, now, raise, &mut self.raises);
                            }
                            (None, Some(folder)) => {
                                serve_call(world, ask.id, folder, now, &mut self.raises);
                            }
                            (None, None) => {}
                        },
                    }
                    self.works.pop_front();
                }
            }
        }
    }

    /// 待っていた窓が見えていれば手前へ出し、期限の過ぎた待ちをやめる。
    fn raise_late(&mut self, world: &mut World, now: Instant, raise: Raise) {
        self.raises.retain(|wait| {
            let (id, until, folder) = match wait {
                RaiseWait::All { id, until } => (*id, *until, None),
                RaiseWait::Folder { id, folder, until } => (*id, *until, Some(folder)),
            };
            let named = folder.map(|folder| folder as &dyn Debug);
            if now >= until {
                log_raise_expired(id, named);
                return false;
            }
            let windows = match folder {
                None => (raise.all)(world),
                Some(folder) => {
                    seat_of_folder(world, folder).map_or(0, |seat| (raise.seat)(world, seat))
                }
            };
            if windows > 0 {
                log_raised(id, windows, named);
            }
            windows == 0
        });
    }
}

/// 頼みの NAR を全部 1 つの依頼で窓口へ出す。窓口の取り出しはこの刻みではもう済んでいるので、次の刻みを起こす。
fn submit_archives(
    world: &mut World,
    ask: &BootAsk,
    seat: GhostSeatId,
    ticket: u32,
) -> SubmitVerdict {
    let order = InstallOrder {
        archives: ask.archives.clone(),
        origin: InstallOrigin::Handoff {
            ticket,
            delete_source: ask.delete_source,
        },
        seat: Some(seat),
    };
    let verdict = submit(world, order);
    TickWaker::new().wake();
    verdict
}

/// NAR を扱い終えた頼みの、ゴーストの段（`ends` は NAR の終わり方）。
fn ghost_stage(world: &World, ask: &BootAsk, ends: &[ArchiveEnd], now: Instant) -> Stage {
    let facts = CallGhostFacts {
        requested: ask.call_ghost,
        readonly: areka_session::readonly::of(world),
        boot_target: ask.ghost.as_ref().map(|_| BootTarget::GhostOption),
        ends,
    };
    let call = match judge_call_ghost(&facts) {
        CallGhost::Choose { folder } => Some(folder),
        CallGhost::Skip(reason) => {
            log_callghost_skipped(ask.id, reason);
            None
        }
        CallGhost::NotRequested => None,
    };
    // 指定のゴーストは置き場を読んで探すので、刻みごとには聞かない。
    let running = match (&ask.ghost, &call) {
        (Some(point), _) => running_seat(world, point),
        (None, Some(folder)) => seat_running(world, folder, None),
        (None, None) => None,
    };
    Stage::Ghost {
        call,
        until: now + GHOST_WAIT_LIMIT,
        running,
    }
}

/// ゴーストの指定か `callghost` のゴーストをまだ扱えない理由（扱えるなら `None`）。`running` は、そのゴーストが動いている席。
fn wait_reason(world: &World, running: Option<GhostSeatId>) -> Option<&'static str> {
    // 待つ間にそのゴーストが終わっていれば、動いていないゴーストと同じに待つ。
    let running = running.filter(|&seat| seat_ghost(world, seat).is_some());
    // 読み直しで門を付け替える間は、隠れた席も `is_hidden` が偽になる。
    if running.is_some_and(|seat| !is_gated(world, seat) && operation(world, seat).is_some()) {
        return Some("running_seat_busy");
    }
    if running.is_some_and(|seat| !is_hidden(world, seat)) {
        return None;
    }
    let Some(front) = front_seat(world) else {
        return Some("no_front_seat");
    };
    // 切り替えの途中は前のゴーストの定常の印が残るので、印より先に見る。隠れたゴーストへの表示の切り替えも、
    // 先頭の席の実行系が降りている間は断られ、呼び出しの途中なら呼ばれたゴーストの番に置き換えられる。
    if call_blocked(world) {
        return Some("front_seat_busy");
    }
    if running.is_some() {
        return None;
    }
    // SHIORI の居ない席は定常に入らない。
    let settling = seat_kanade(world, front).is_some() && !is_steady(world, front);
    settling.then_some("front_seat_not_steady")
}

fn serve(
    world: &mut World,
    id: RequestId,
    point: &GhostPoint,
    now: Instant,
    raise: Raise,
    raises: &mut Vec<RaiseWait>,
) {
    let result = match serve_ghost_point(world, point) {
        GhostServed::Running(seat) => {
            let windows = (raise.seat)(world, seat);
            log_raised(id, windows, Some(point));
            if let Some(folder) = ghost_folder(world, seat) {
                if windows == 0 {
                    wait_for_windows(raises, id, folder, now);
                } else {
                    drop_folder_wait(raises, &folder);
                }
            }
            "running"
        }
        GhostServed::DisplaySwitched(seat) => {
            if let Some(folder) = ghost_folder(world, seat) {
                wait_for_windows(raises, id, folder, now);
            }
            "display_switched"
        }
        GhostServed::Called { folder } => {
            wait_for_windows(raises, id, folder, now);
            "called"
        }
        GhostServed::NotServed { reason } => return log_not_served(id, point, reason),
    };
    tracing::info!(
        event = "boot_request_ghost_served",
        id = ?id,
        value = ?point,
        result,
        "[boot_handoff] 頼まれたゴーストの指定を扱いました"
    );
}

/// `callghost` のゴーストを先頭の席から呼び、窓が見えたら手前へ出す（もう動いていれば呼ばず、窓にも触らない）。
fn serve_call(
    world: &mut World,
    id: RequestId,
    folder: String,
    now: Instant,
    raises: &mut Vec<RaiseWait>,
) {
    let Some(front) = front_seat(world) else {
        return log_not_served(id, &folder, "no_front_seat");
    };
    let running = seat_running(world, &folder, None).is_some();
    call_installed(world, front, folder.clone());
    if !running {
        wait_for_windows(raises, id, folder, now);
    }
}

/// そのフォルダのゴーストの窓が見えるのを待つ（前の待ちは置き換える）。
fn wait_for_windows(raises: &mut Vec<RaiseWait>, id: RequestId, folder: String, now: Instant) {
    drop_folder_wait(raises, &folder);
    let until = now + GHOST_WINDOW_LIMIT;
    raises.push(RaiseWait::Folder { id, folder, until });
}

/// 同じゴーストの窓を 2 回手前へ出さないよう、そのフォルダの待ちをやめる。
fn drop_folder_wait(raises: &mut Vec<RaiseWait>, folder: &str) {
    raises.retain(|wait| {
        !matches!(wait, RaiseWait::Folder { folder: waiting, .. } if same_folder_name(waiting, folder))
    });
}

/// 席のゴーストのフォルダ名（ドライブの根に在って名前が無ければ、そのパス）。
fn ghost_folder(world: &World, seat: GhostSeatId) -> Option<String> {
    let dir = seat_ghost(world, seat)?.ghost_dir();
    let name = dir.file_name().unwrap_or(dir.as_os_str());
    Some(name.to_string_lossy().into_owned())
}

/// [`ghost_folder`] が `folder` の席（同じフォルダ名のゴーストは 2 体立たない）。
fn seat_of_folder(world: &World, folder: &str) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .find(|&seat| ghost_folder(world, seat).is_some_and(|name| same_folder_name(&name, folder)))
}

fn log_install_done(ask: &BootAsk, ends: &[ArchiveEnd]) {
    let results: Vec<_> = ask
        .archives
        .iter()
        .enumerate()
        .map(|(index, archive)| (archive, end_word(ends.get(index))))
        .collect();
    tracing::info!(
        event = "boot_request_install_done",
        id = ?ask.id,
        results = ?results,
        "[boot_handoff] 頼まれた書庫を扱い終えました"
    );
}

fn log_not_installed(ask: &BootAsk, reason: &str) {
    tracing::warn!(
        event = "boot_request_install_done",
        id = ?ask.id,
        archives = ?ask.archives,
        reason,
        "[boot_handoff] 頼まれた書庫を窓口が受けないか、結果が失われたので、そのまま次へ進みます"
    );
}

fn log_callghost_skipped(id: RequestId, reason: CallGhostSkip) {
    tracing::info!(
        event = "boot_request_callghost_skipped",
        id = ?id,
        reason = reason.word(),
        "[boot_handoff] 頼みの callghost を使いません"
    );
}

fn log_not_served(id: RequestId, named: &dyn Debug, reason: &str) {
    tracing::warn!(
        event = "boot_request_ghost_served",
        id = ?id,
        value = ?named,
        result = "not_served",
        reason,
        "[boot_handoff] 頼まれたゴーストを呼べません"
    );
}

/// `named` は、全部の窓の後に一番手前へ出したゴーストの指定か、窓を待っていたゴーストのフォルダ名。
fn log_raised(id: RequestId, windows: usize, named: Option<&dyn Debug>) {
    tracing::info!(
        event = "boot_request_raised",
        id = ?id,
        windows,
        named = ?named,
        "[boot_handoff] 頼みが届いたので、見えているゴーストの窓を手前に出しました"
    );
}

fn log_raise_expired(id: RequestId, named: Option<&dyn Debug>) {
    tracing::debug!(
        event = "boot_request_raise_expired",
        id = ?id,
        named = ?named,
        "[boot_handoff] 待ってもゴーストの窓が見えないので、手前に出すのをやめます"
    );
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "desk_install_tests.rs"]
mod install_tests;

#[cfg(test)]
#[path = "desk_exit_tests.rs"]
mod exit_tests;
