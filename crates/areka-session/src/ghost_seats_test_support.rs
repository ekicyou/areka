//! テストが 1 つの席を組む入口（2 つの席を組むのは `ghost_seats_pair_test_support`）。

use areka_interface::seat_current::GhostSeatCurrent;
use areka_interface::seat_ghost::{SeatGhost, seat_ghost, seat_ghost_mut};
use std::sync::mpsc::Receiver;

use areka_kanade::KanadeNotice;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use bevy_ecs::world::{Mut, World};

use crate::ghost_session::{
    GhostSeatOrigin, GhostSeats, GhostSession, SeatedSession, seat_current,
};
use areka_interface::boot_context::BootContext;
use areka_interface::seat_current::CurrentGhost;

/// 席に `session` を据える（1 体の World は席 1 つ）。
pub fn seat_for_test(world: &mut World, session: GhostSession) {
    seat_slot_for_test(world, Some(session));
}

/// 1 体の World の席を据える（2 度目からは同じ席の中身を替える）。席に決めが無ければ起動の文脈の起動の決めを付ける。`None` は降ろした後（ゴーストが居ない）の席。
/// 起動の文脈が在れば、初めて据える席を `fn main` と同じく名簿へ加えて結ぶ（起動が成功していれば定常到達も書く）。
pub fn seat_slot_for_test(world: &mut World, session: Option<GhostSession>) {
    let booted = session
        .as_ref()
        .is_some_and(|s| s.ghost.runtime().is_some());
    let seat = first_seat(world).unwrap_or_else(|| {
        let names = session
            .as_ref()
            .map(|s| crate::ghost_session::ghost_seats::seat_names(&s.ghost))
            .unwrap_or(GhostSeatNames {
                name: String::new(),
                sakura_name: String::new(),
            });
        let (seat, entity) = GhostSeatIndex::allocate(world, names);
        world.entity_mut(entity).insert((
            GhostSeatOrigin::Startup,
            areka_placement::display_scaling::DisplayScaling::default(),
            areka_placement::raise_on_talk::RaiseOnTalkSetting::new(true),
        ));
        add_to_roster(world, seat, booted);
        seat
    });
    let entity = world.resource::<GhostSeatIndex>().entity(seat);
    let current = world
        .get_resource::<BootContext>()
        .map(|ctx| GhostSeatCurrent(ctx.startup.clone()));
    if let (Some(entity), Some(current)) = (entity, current)
        && !world.entity(entity).contains::<GhostSeatCurrent>()
    {
        world.entity_mut(entity).insert(current);
    }
    if let Some(runtime) = session.as_ref().and_then(|s| s.ghost.runtime()) {
        crate::ghost_session::ghost_session_scope_rect::wire(world, seat, runtime);
        crate::boot_seam::insert_persist_wiring(world, seat, runtime.sylphya_publisher().clone());
    }
    match session {
        Some(session) => crate::ghost_session::ghost_seats::put_session(world, seat, session),
        None => {
            drop(crate::ghost_session::ghost_seats::take_session(world, seat));
        }
    }
}

fn add_to_roster(world: &mut World, seat: GhostSeatId, booted: bool) {
    let Some(folder) = world
        .get_resource::<BootContext>()
        .map(|ctx| crate::boot_resolve::running_folder(&ctx.startup.ghost))
    else {
        return;
    };
    crate::seat_roster::update(world, |roster, dir| {
        roster.add(dir, &folder)?;
        roster.bind(&folder, seat);
        if booted {
            roster.running(dir, seat)
        } else {
            Ok(())
        }
    });
}

/// 最初の席の知らせの受信端を `notices` に替える（席が無ければ実行系の無いセッションで据える）。
pub fn seat_notices_for_test(world: &mut World, notices: Receiver<KanadeNotice>) {
    if session_for_test(world).is_none() {
        seat_for_test(
            world,
            GhostSession::for_test(None, std::path::PathBuf::new()),
        );
    }
    if let Some(session) = session_for_test_mut(world) {
        session.replace_notices_for_test(notices);
    }
}

/// 最初の席のゴーストの値（1 体の World の読み口）。
pub fn ghost_for_test(world: &World) -> Option<&SeatGhost> {
    seat_ghost(world, first_seat(world)?)
}

/// 最初の席のゴーストの値（書き換える口）。
pub fn ghost_for_test_mut(world: &mut World) -> Option<&mut SeatGhost> {
    let seat = first_seat(world)?;
    seat_ghost_mut(world, seat)
}

/// 最初の席のセッションの残り（1 体の World の読み口）。
pub fn session_for_test(world: &World) -> Option<&SeatedSession> {
    world.get_non_send::<GhostSeats>()?.get(first_seat(world)?)
}

/// 最初の席のセッションの残り（書き換える口）。
pub fn session_for_test_mut(world: &mut World) -> Option<&mut SeatedSession> {
    let seat = first_seat(world)?;
    world
        .get_non_send_mut::<GhostSeats>()?
        .into_inner()
        .get_mut(seat)
}

/// 最初の席からセッションを取り出す（席は残る）。
pub fn take_session_for_test(world: &mut World) -> Option<GhostSession> {
    let seat = first_seat(world)?;
    crate::ghost_session::ghost_seats::take_session(world, seat)
}

/// 最初の席の識別子（1 体の World の席）。
pub fn first_seat(world: &World) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .next()
}

/// 最初の席の今のゴーストの決め。
pub fn current_for_test(world: &World) -> Option<&CurrentGhost> {
    seat_current(world, first_seat(world)?)
}

/// 席の今のゴースト・シェル・バルーンの決めを書き換える口。
pub fn seat_current_mut(world: &mut World, seat: GhostSeatId) -> Option<Mut<'_, GhostSeatCurrent>> {
    let entity = world.get_resource::<GhostSeatIndex>()?.entity(seat)?;
    world.get_mut::<GhostSeatCurrent>(entity)
}

/// 最初の席の今のゴーストの決め（書き換える口）。
pub fn current_for_test_mut(world: &mut World) -> Option<Mut<'_, GhostSeatCurrent>> {
    let seat = first_seat(world)?;
    seat_current_mut(world, seat)
}

/// [`watched_seriko`] の seriko の終わりを見る端。
#[cfg(test)]
pub(crate) struct SerikoEnd(Receiver<()>);

#[cfg(test)]
impl SerikoEnd {
    /// seriko の受信端が切れて、アクターが終わったか（送り手が残っていれば 10 秒待って偽）。
    pub(crate) fn disconnected(&self) -> bool {
        self.0.recv_timeout(std::time::Duration::from_secs(10))
            == Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
    }
}

/// 定義の空な seriko を起こし、ただ 1 本の送り手と、終わりを見る端を返す。
#[cfg(test)]
pub(crate) fn watched_seriko() -> (areka_seriko::SerikoSink, SerikoEnd) {
    /// アクターと一緒に落ちる出力先。
    struct EndsWithActor(#[expect(dead_code)] std::sync::mpsc::Sender<()>);
    impl areka_seriko::SurfaceOutput for EndsWithActor {
        fn send(&mut self, _: areka_seriko::DisplayCommand) {}
    }

    let (tx, rx) = std::sync::mpsc::channel();
    let (sink, _) = areka_seriko::spawn_seriko(
        areka_seriko::SurfaceResolver::new(std::collections::BTreeMap::new()),
        areka_seriko::DefaultBinds::uniform(areka_emo_compose::BindSet::default()),
        areka_seriko::BindResolver::empty(),
        areka_seriko::SerikoLoopConfig::disabled(),
        EndsWithActor(tx),
    );
    (sink, SerikoEnd(rx))
}
