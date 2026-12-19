//! 系を全部登録した 2〜3 体の世界で、席の線と偽の kanade の受信端を持つ足場。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_ghost::BasewareRoot;
use areka_kanade::{KanadeMsg, KanadeNotice, OtherGhostEvent};
use areka_placement::seat::GhostSeatId;
use areka_runtime::other_ghost_cue::OtherGhostCue;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use wintf::AppExit;

use crate::body_systems::NO_BODY;
use crate::ghost_seats_pair_switch_test_support::{
    FakeSwitchLines, put_fake_switch_lines_for_test,
};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_session::register_systems;
use crate::ghost_switch_test_support::boot_context;
use crate::other_ghost_line::hold;

pub(crate) struct Seat {
    pub(crate) id: GhostSeatId,
    pub(crate) line: mpsc::Sender<OtherGhostCue>,
    pub(crate) kanade: mpsc::Receiver<KanadeMsg>,
    pub(crate) switch: FakeSwitchLines,
    _notices: mpsc::Sender<KanadeNotice>,
}

impl Seat {
    /// 切り替え・読み直しと同じ道で席の線を作り直す。
    pub(crate) fn rebuild(&mut self, world: &mut World) {
        self.line = held_line(world);
        self.switch = put_fake_switch_lines_for_test(world, self.id);
    }
}

pub(crate) fn world_with(names: &[&str]) -> (World, Vec<Seat>) {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    register_systems(&mut world, NO_BODY);
    let root = BasewareRoot::new(PathBuf::from("other_ghost_world_test_support/root"));
    world.insert_resource(boot_context(&root, names[0]));
    let seats = names.iter().map(|name| seat(&mut world, name)).collect();
    (world, seats)
}

fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade_tx, kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: format!("{name}さくら"),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade: kanade_tx,
            notices,
            scopes: vec![0],
        },
    );
    let line = held_line(world);
    let switch = put_fake_switch_lines_for_test(world, id);
    Seat {
        id,
        line,
        kanade,
        switch,
        _notices: notice_tx,
    }
}

/// 起動と同じ預かりで線の受信端を預け、送り口を返す（席へ据えるのは切り替えの線の据え）。
pub(crate) fn held_line(world: &mut World) -> mpsc::Sender<OtherGhostCue> {
    let (line, rx) = mpsc::channel();
    hold(world, rx);
    line
}

pub(crate) fn other_ghost_events(seat: &Seat) -> Vec<OtherGhostEvent> {
    seat.kanade
        .try_iter()
        .filter_map(|msg| match msg {
            KanadeMsg::OtherGhostEvent(event) => Some(event),
            _ => None,
        })
        .collect()
}

pub(crate) fn take_one(seat: &Seat) -> OtherGhostEvent {
    let mut got = other_ghost_events(seat);
    assert_eq!(got.len(), 1, "受け手に届いたイベントの数");
    got.remove(0)
}
