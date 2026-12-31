//! 実際の窓や外部のプロセスなしに 2 体以上のゴーストの席を組むテストの支え。

use areka_interface::seat_current::GhostSeatCurrent;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::resolver::{Anchor, OffsetBase, PointPx, ScopePlacement, SizePx};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use areka_placement::source::GhostTitles;
use areka_placement::spawn::spawn_ghost_windows;
use bevy_ecs::world::World;

use crate::ghost_session::{GhostSeatOrigin, GhostSession};
use areka_interface::boot_context::BootContext;

/// テストが据える席の中身。
pub struct SeatFixture {
    pub name: String,
    pub sakura_name: String,
    pub ghost_dir: PathBuf,
    /// 偽の kanade の送り口（受け端はテストが持つ）。
    pub kanade: Sender<KanadeMsg>,
    /// 席の知らせの受け端（送り口の写しはテストが持つ）。
    pub notices: Receiver<KanadeNotice>,
    /// 窓を作るスコープ（HWND の無い偽の窓）。
    pub scopes: Vec<usize>,
}

/// 新しい席を据えて識別子を返す。席の entity に名前・由来・窓の正本を付け、セッションを席に置く。
/// 起動の文脈があれば、その起動の決めを席の今のゴーストの決めにする。
pub fn add_seat_for_test(world: &mut World, fixture: SeatFixture) -> GhostSeatId {
    let SeatFixture {
        name,
        sakura_name,
        ghost_dir,
        kanade,
        notices,
        scopes,
    } = fixture;
    let title = name.clone();
    let (seat, entity) = GhostSeatIndex::allocate(world, GhostSeatNames { name, sakura_name });
    world.entity_mut(entity).insert((
        GhostSeatOrigin::TestEntry,
        areka_placement::display_scaling::DisplayScaling::default(),
        areka_placement::raise_on_talk::RaiseOnTalkSetting::new(true),
    ));
    if let Some(ctx) = world.get_resource::<BootContext>() {
        let current = GhostSeatCurrent(ctx.startup.clone());
        world.entity_mut(entity).insert(current);
    }

    let mut session = GhostSession::for_test(Some(kanade), ghost_dir);
    session.seated.replace_notices_for_test(notices);
    crate::ghost_session::ghost_seats::store_session_for_test(world, seat, session);

    spawn_seat_windows_for_test(world, seat, &scopes, &title);
    seat
}

/// 席を、起動の台詞を終えたら周りへ `OnOtherGhostBooted` を知らせる席にする。
pub fn tell_others_on_arrival_for_test(world: &mut World, seat: GhostSeatId) {
    areka_placement::seat::put_in_seat_map(
        world,
        seat,
        crate::seat_arrival::ArrivalPending::Booted,
    );
}

/// 席に `scopes` の窓（HWND の無い偽の窓・題は `title`）を生やす。
pub fn spawn_seat_windows_for_test(
    world: &mut World,
    seat: GhostSeatId,
    scopes: &[usize],
    title: &str,
) {
    let titles = GhostTitles::from_scope_titles(scopes.iter().map(|&s| (s, title.to_owned())));
    let placements: Vec<_> = scopes.iter().copied().map(placement).collect();
    spawn_ghost_windows(world, seat, &placements, &titles);
}

fn placement(scope: usize) -> ScopePlacement {
    let offset = PointPx { x: 220, y: 0 };
    ScopePlacement {
        scope,
        char_pos: PointPx { x: 100, y: 100 },
        char_size: SizePx { w: 200, h: 300 },
        balloon_pos: PointPx { x: 320, y: 100 },
        balloon_size: SizePx { w: 180, h: 120 },
        balloon_offset: offset,
        balloon_offset_base: OffsetBase::unpinned(offset),
        balloon_limit: false,
        anchor: Anchor::Bottom,
        balloon_keyword_base: None,
    }
}

#[cfg(test)]
#[path = "ghost_seats_pair_test_support_tests.rs"]
mod tests;
