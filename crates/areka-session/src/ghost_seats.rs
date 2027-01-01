//! ゴーストの席の表（席ごとのセッション）と、席を据える・降ろす手続き。

use areka_ghost::same_folder_name;
use areka_ghost::sink::BootKey;
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_interface::seat_current::{CurrentGhost, GhostSeatCurrent};
use areka_interface::seat_ghost::{SeatGhost, seat_ghost};
use areka_kanade::CloseReason;
use areka_placement::persist::PersistWiring;
use areka_placement::seat::{
    GhostSeatForgetters, GhostSeatId, GhostSeatIndex, GhostSeatMap, GhostSeatNames,
    forget_in_seat_map, forget_seat, put_in_seat_map, seat_ghost_name, take_from_seat_map,
};
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::shell_cursor_assets::ShellCursorAssets;
use bevy_ecs::prelude::*;
use wintf::ecs::world::TickWaker;

use super::{GhostSession, SeatedSession};

/// 席ごとのゴーストのセッションの表（World の NonSend）。
///
/// ゴーストの切り替えの間は席が残り、セッションだけが外れる（`get` が `None`）。席のゴーストの値
/// （実行系・送り手・根）は持たない（席の表 `GhostSeatMap<SeatGhost>` に在る）。
#[derive(Default)]
pub struct GhostSeats(GhostSeatMap<SeatedSession>);

impl GhostSeats {
    pub fn get(&self, seat: GhostSeatId) -> Option<&SeatedSession> {
        self.0.get(seat)
    }

    pub fn get_mut(&mut self, seat: GhostSeatId) -> Option<&mut SeatedSession> {
        self.0.get_mut(seat)
    }

    fn take(&mut self, seat: GhostSeatId) -> Option<SeatedSession> {
        self.0.remove(seat)
    }

    fn put(&mut self, seat: GhostSeatId, session: SeatedSession) {
        self.0.insert(seat, session);
    }

    /// セッションの居る席を起きた順に。
    pub fn in_boot_order<'a>(
        &'a self,
        index: &'a GhostSeatIndex,
    ) -> impl Iterator<Item = (GhostSeatId, &'a SeatedSession)> {
        index
            .in_boot_order()
            .filter_map(|seat| self.get(seat).map(|session| (seat, session)))
    }

    /// セッションの居る席のうち最も後に起きた席。
    pub fn latest(&self, index: &GhostSeatIndex) -> Option<GhostSeatId> {
        self.in_boot_order(index).last().map(|(seat, _)| seat)
    }
}

/// ほかの席でそのゴースト（フォルダ名）が動いているか。`except` の席は数えない。
///
/// 動いている＝席がセッションを持つ。比べ方は目録と同じフォルダ名（置き場の写しと元の置き場を同じゴーストとみなす）。
pub fn seat_running(
    world: &World,
    folder: &str,
    except: Option<GhostSeatId>,
) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .filter(|&seat| Some(seat) != except)
        .find(|&seat| {
            seat_ghost(world, seat)
                .and_then(|ghost| ghost.ghost_dir().file_name())
                .is_some_and(|name| same_folder_name(&name.to_string_lossy(), folder))
        })
}

/// 席の由来。
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum GhostSeatOrigin {
    Startup,
    TestEntry,
    Called,
}

impl GhostSeatOrigin {
    /// App スコープの記憶（最後のゴースト・起動中の印）を書く席か。
    pub fn writes_app_scope(self) -> bool {
        matches!(self, Self::Startup | Self::Called)
    }
}

/// 席の由来（席か由来が無ければ `None`）。
pub fn seat_origin(world: &World, seat: GhostSeatId) -> Option<GhostSeatOrigin> {
    let entity = world.get_resource::<GhostSeatIndex>()?.entity(seat)?;
    world.get::<GhostSeatOrigin>(entity).copied()
}

/// 席が App スコープの記憶を書くか（席か由来が無ければ書く＝1 体の起動の前と同じ）。
pub fn writes_app_scope(world: &World, seat: Option<GhostSeatId>) -> bool {
    seat.and_then(|seat| seat_origin(world, seat))
        .is_none_or(GhostSeatOrigin::writes_app_scope)
}

/// 席を持たない注文の宛先（交代モードの表示中の席 → 残っている席のうち最も先に起きた席・由来を問わない）。
pub fn orderless_target_seat(world: &World) -> Option<GhostSeatId> {
    crate::ghost_swap::displayed_seat(world).or_else(|| {
        world
            .get_resource::<GhostSeatIndex>()?
            .in_boot_order()
            .next()
    })
}

/// 先頭のゴーストの席（交代モードでは表示中の席だけ・そうでなければ最も先に起きた席。どちらも止まりかけを除く）。
pub fn front_seat(world: &World) -> Option<GhostSeatId> {
    let open = |seat: &GhostSeatId| !crate::seat_closing::is_closing(world, *seat);
    if crate::ghost_swap::is_on(world) {
        return crate::ghost_swap::displayed_seat(world).filter(open);
    }
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .find(open)
}

/// 席の今のゴーストが定常に入った印。
#[derive(Component)]
pub struct SteadySeat;

/// 席の今のゴーストが定常に入ったか。
pub fn is_steady(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
        .is_some_and(|entity| world.entity(entity).contains::<SteadySeat>())
}

/// 定常に入った印を席に付け、次の刻みを起こす（席が無ければ何もしない）。
pub(crate) fn mark_steady(world: &mut World, seat: GhostSeatId) {
    if let Some(entity) = world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
    {
        world.entity_mut(entity).insert(SteadySeat);
        TickWaker::new().wake();
    }
}

/// App スコープの記憶の書き手の席（記憶を書く席のうち最も先に起きた席・検査用の入口の席は除く）。
pub fn app_scope_writer_seat(world: &World) -> Option<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()?
        .in_boot_order()
        .find(|&seat| writes_app_scope(world, Some(seat)))
}

/// 席の今のゴースト・シェル・バルーンの決め（席か決めが無ければ `None`）。
pub fn seat_current(world: &World, seat: GhostSeatId) -> Option<&CurrentGhost> {
    let entity = world.get_resource::<GhostSeatIndex>()?.entity(seat)?;
    world.get::<GhostSeatCurrent>(entity).map(|c| &c.0)
}

/// ゴーストのフォルダの比べ（大小・区切りの向き・末尾の区切りを区別しない）。
pub fn same_folder(a: &str, b: &str) -> bool {
    fn norm(s: &str) -> String {
        s.to_lowercase()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_string()
    }
    norm(a) == norm(b)
}

pub(crate) fn seat_names(ghost: &SeatGhost) -> GhostSeatNames {
    let name = ghost
        .names()
        .and_then(|n| n.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            ghost
                .ghost_dir()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
    let sakura_name = ghost
        .names()
        .and_then(|n| n.sakura_name.clone())
        .unwrap_or_default();
    GhostSeatNames { name, sakura_name }
}

/// 席を据える。席の entity に名前・由来・今のゴーストの決めを付け、席の識別子を返す。
/// App の範囲を書く由来なら、起こす前に名簿へ加えた項目にこの席を結び、起動が成功していれば
/// 名簿の定常到達を書く（最後のゴーストに載る）。
pub fn seat_session(
    world: &mut World,
    session: GhostSession,
    current: CurrentGhost,
    origin: GhostSeatOrigin,
) -> GhostSeatId {
    let (seat, entity) = GhostSeatIndex::allocate(world, seat_names(&session.ghost));
    let folder = crate::boot_resolve::running_folder(&current.ghost);
    let remembered = current.ghost.route != areka_interface::seat_current::GhostRoute::Switched;
    world
        .entity_mut(entity)
        .insert((origin, GhostSeatCurrent(current)));
    let booted = session.ghost.runtime().is_some();
    if let Some(runtime) = session.ghost.runtime() {
        crate::ghost_session::ghost_session_scope_rect::wire(world, seat, runtime);
        crate::boot_seam::insert_persist_wiring(world, seat, runtime.sylphya_publisher().clone());
    }
    put_session(world, seat, session);
    if origin.writes_app_scope() {
        crate::seat_roster::update(world, |roster, dir| {
            roster.bind(&folder, seat);
            if booted && remembered {
                roster.running(dir, seat)
            } else {
                Ok(())
            }
        });
    }
    seat
}

/// 残した席へ新しいセッションを入れ、席の名前と今のゴーストの決めを書き直す。
pub(crate) fn reseat_session(
    world: &mut World,
    seat: GhostSeatId,
    session: GhostSession,
    current: CurrentGhost,
) {
    let names = seat_names(&session.ghost);
    if let Some(entity) = world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
    {
        world
            .entity_mut(entity)
            .insert((names, GhostSeatCurrent(current)));
    }
    // 倒れ先の起動は席を知らずに起きるので、ここで記憶の送り口を新しい実行系へ結び直す。
    if let Some(runtime) = session.ghost.runtime() {
        crate::boot_seam::insert_persist_wiring(world, seat, runtime.sylphya_publisher().clone());
    }
    put_session(world, seat, session);
}

/// 席の名前を席のゴーストの今の名前へ書き直す（ゴーストか席の entity が無ければ何もしない）。
pub(crate) fn rewrite_seat_names(world: &mut World, seat: GhostSeatId) {
    let Some(names) = seat_ghost(world, seat).map(seat_names) else {
        return;
    };
    if let Some(entity) = world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
    {
        world.entity_mut(entity).insert(names);
    }
}

/// 席を据えたときの結線の移し（入力の結線 → 説明書の順）。終えたら席を据えたことを知らせる。
/// 起こし直した席なら、前のゴーストの定常に入った印を外す（実行系だけの組み直しもここを通る）。
/// `boot` は席の実行系の起動の鍵（実行系の無い席は `None`）。
pub(crate) fn bind_seat_wiring(world: &mut World, seat: GhostSeatId, boot: Option<BootKey>) {
    if let Some(entity) = world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
    {
        world.entity_mut(entity).remove::<SteadySeat>();
    }
    areka_input::seat_route::bind_pending_input(world, seat);
    crate::readme::bind_pending_readme(world, seat);
    tell(world, LayerNotice::SeatBound { seat, boot });
}

pub(crate) fn put_session(world: &mut World, seat: GhostSeatId, mut session: GhostSession) {
    if let Some(wiring) = session.seated.take_runtime_wiring() {
        put_in_seat_map(world, seat, wiring);
    }
    bind_seat_wiring(world, seat, session.ghost.boot());
    crate::switch_seat::bind_pending_switch_lines(world, seat);
    crate::ghost_swap::gate::bind_pending(world, seat);
    store_session(world, seat, session);
}

/// 席のゴーストを席の表へ、残りを [`GhostSeats`] へ入れる（入れるのはこの関数だけ）。
/// 居たセッションは降ろさずに落ちるので、先に取り出しておくこと。
fn store_session(world: &mut World, seat: GhostSeatId, session: GhostSession) {
    if !world.contains_non_send::<GhostSeats>() {
        world.insert_non_send(GhostSeats::default());
    }
    let GhostSession { ghost, seated } = session;
    put_in_seat_map(world, seat, ghost);
    world.non_send_mut::<GhostSeats>().put(seat, seated);
}

/// 席を残したまま、2 つの置き場から取り出して 1 つのセッションへ戻す（取り出すのはこの関数だけ・降ろすのは呼び手）。
pub(crate) fn take_session(world: &mut World, seat: GhostSeatId) -> Option<GhostSession> {
    let seated = world
        .get_non_send_mut::<GhostSeats>()
        .and_then(|mut seats| seats.take(seat));
    match (take_from_seat_map::<SeatGhost>(world, seat), seated) {
        (Some(ghost), Some(seated)) => Some(GhostSession { ghost, seated }),
        (None, None) => None,
        (ghost, _) => {
            tracing::error!(
                event = "seat_tables_disagree",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                has_ghost = ghost.is_some(),
                "席の 2 つの置き場の片方にだけ値が在った——セッションへ戻せないので捨てる"
            );
            None
        }
    }
}

/// テストが結線の移しをせずに席へセッションを入れる。
#[cfg(any(test, feature = "test-support"))]
pub fn store_session_for_test(world: &mut World, seat: GhostSeatId, session: GhostSession) {
    store_session(world, seat, session);
}

/// テストが席を指してセッションを取り出す。
#[cfg(any(test, feature = "test-support"))]
pub fn take_seat_session_for_test(world: &mut World, seat: GhostSeatId) -> Option<GhostSession> {
    take_session(world, seat)
}

/// 席を降ろす。窓を閉じて席を忘れ、席に居たセッションを返す（セッションを降ろすのは呼び手）。
pub fn unseat(world: &mut World, seat: GhostSeatId) -> Option<GhostSession> {
    let session = take_session(world, seat);
    if let Some(session) = &session {
        session.seated.drain_notices_on_remove(seat, &session.ghost);
    }
    // 降ろす席は起こし直さないので、閉じた印は窓の作り直しへ渡さない。
    let _ = areka_runtime::app_exit::close_windows_for_restart(world, seat);
    world.insert_resource(UnseatingGhost(seat_ghost_name(world, seat).to_owned()));
    forget_seat(world, seat);
    world.remove_resource::<UnseatingGhost>();
    session
}

/// 席を降ろす間だけ在る、降ろす席のゴーストの名前（席の消し方が動く時には席の表から引けない）。
#[derive(Resource)]
pub(crate) struct UnseatingGhost(pub(crate) String);

/// 降ろしている席のゴーストの名前（席の消し方の中でだけ空でない）。
pub fn unseating_ghost_name(world: &World) -> &str {
    world
        .get_resource::<UnseatingGhost>()
        .map_or("", |g| g.0.as_str())
}

/// 席の表の消し方を登録し、席の止まりの判定を据える（系の登録のときに 1 回）。
pub(crate) fn install(world: &mut World) {
    let mut forgetters = world.get_resource_or_init::<GhostSeatForgetters>();
    forgetters.register(forget_session);
    forgetters.register(forget_in_seat_map::<PersistWiring>);
    forgetters.register(forget_in_seat_map::<ShellCursorAssets>);
    forgetters.register(forget_in_seat_map::<RuntimeWiring>);
    forgetters.register(areka_input::seat_route::forget_seat_input);
    forgetters.register(forget_in_seat_map::<crate::readme::ReadmeWiring>);
    forgetters.register(crate::switch_seat::forget_switch_seat);
    forgetters.register(crate::seat_closing::forget_closing_seat);
    forgetters.register(crate::seat_arrival::forget_arrival);
    forgetters.register(crate::ghost_swap::handover::forget_seat);
    world.init_resource::<areka_interface::seat_closing::SeatClosing>();
}

fn forget_session(world: &mut World, seat: GhostSeatId) {
    let Some(session) = take_session(world, seat) else {
        return;
    };
    tracing::warn!(
        event = "seat_forgotten_with_session",
        seat = %seat,
        ghost = %seat_names(&session.ghost).name,
        "セッションの居る席が忘れられた——セッションを降ろす"
    );
    let _ = session.shutdown(CloseReason::System);
}

#[cfg(test)]
#[path = "ghost_seats_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ghost_seats_sender_drop_tests.rs"]
mod sender_drop_tests;
