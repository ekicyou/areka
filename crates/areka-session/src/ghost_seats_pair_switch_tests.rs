use std::path::PathBuf;
use std::sync::mpsc;

use areka_ghost::BasewareRoot;
use areka_interface::reload_in_flight::ReloadTarget;
use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::{GhostSeatId, forget_seat, in_seat_map};
use areka_runtime::reload_args::{DescriptNotes, ScriptReload};
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use wintf::AppExit;

use super::{FakeSwitchLines, put_fake_switch_lines_for_test};
use crate::body_systems::NO_BODY;
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_session::register_systems;
use crate::ghost_switch_test_support::boot_context;
use crate::reload::ReloadInFlight;

struct Seat {
    id: GhostSeatId,
    lines: FakeSwitchLines,
    kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    register_systems(&mut world, NO_BODY);
    let root = BasewareRoot::new(PathBuf::from("ghost_seats_pair_switch_tests/root"));
    world.insert_resource(boot_context(&root, "Alpha"));
    world
}

fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade_tx, kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade: kanade_tx,
            notices,
            scopes: vec![0],
        },
    );
    let lines = put_fake_switch_lines_for_test(world, id);
    Seat {
        id,
        lines,
        kanade,
        _notices: notice_tx,
    }
}

fn reload_shiori(seat: &Seat) {
    seat.lines
        .reload
        .send(ScriptReload {
            target: ReloadTarget::Shiori,
            notes: DescriptNotes::default(),
        })
        .expect("席の受信端が生きている");
}

fn gap_waits(rx: &mpsc::Receiver<KanadeMsg>) -> usize {
    rx.try_iter()
        .filter(|m| matches!(m, KanadeMsg::AwaitTalkGap { .. }))
        .count()
}

fn reloading(world: &World, seat: GhostSeatId) -> bool {
    in_seat_map::<ReloadInFlight>(world, seat).is_some()
}

/// B の受信端に届いた台本の読み直しは B の偽の kanade にだけ届き、印は B の席にだけ立つ。
#[test]
fn script_reload_on_b_line_reaches_only_b() {
    let mut world = world();
    let a = seat(&mut world, "Alpha");
    let b = seat(&mut world, "Beta");

    reload_shiori(&b);
    crate::reload::drain(&mut world);

    assert_eq!(
        (
            gap_waits(&a.kanade),
            gap_waits(&b.kanade),
            reloading(&world, a.id),
            reloading(&world, b.id),
        ),
        (0, 1, false, true),
        "切れ目の待ちの数（A・B）・読み直しの印（A・B）"
    );
}

/// A の読み直しの最中でも B の読み直しは断られずに始まる（断りは求めた席の印だけを見る）。
#[test]
fn b_reload_starts_while_a_reload_is_in_flight() {
    let mut world = world();
    let a = seat(&mut world, "Alpha");
    let b = seat(&mut world, "Beta");

    reload_shiori(&a);
    crate::reload::drain(&mut world);
    reload_shiori(&b);
    reload_shiori(&a);
    crate::reload::drain(&mut world);

    assert_eq!(
        (
            gap_waits(&a.kanade),
            gap_waits(&b.kanade),
            reloading(&world, a.id),
            reloading(&world, b.id),
        ),
        (1, 1, true, true),
        "A の 2 件目は A の印で断られ、B は始まる"
    );
}

/// 席を忘れると、その席の受信端と印だけが消える。
#[test]
fn forgetting_b_drops_only_b_lines_and_marks() {
    let mut world = world();
    let a = seat(&mut world, "Alpha");
    let b = seat(&mut world, "Beta");
    reload_shiori(&a);
    reload_shiori(&b);
    crate::reload::drain(&mut world);

    forget_seat(&mut world, b.id);

    assert_eq!(
        (
            reloading(&world, a.id),
            reloading(&world, b.id),
            in_seat_map::<areka_runtime::reload_cue::ReloadRx>(&world, a.id).is_some(),
            in_seat_map::<areka_runtime::reload_cue::ReloadRx>(&world, b.id).is_some(),
            b.lines
                .reload
                .send(ScriptReload {
                    target: ReloadTarget::Shiori,
                    notes: DescriptNotes::default(),
                })
                .is_err(),
        ),
        (true, false, true, false, true),
        "印（A・B）・受信端（A・B）・B の受け口は閉じた"
    );
}

/// 汲まれていない要求を持つ席の受信端を据え直すと、捨てた数が記録に残る。
#[test]
fn rebinding_a_seat_with_unread_requests_logs_what_it_drops() {
    let mut world = world();
    let a = seat(&mut world, "Alpha");
    reload_shiori(&a);
    reload_shiori(&a);

    let ((), events) = log_capture_kit::capture(|| {
        put_fake_switch_lines_for_test(&mut world, a.id);
    });

    let dropped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("switch_requests_dropped"))
        .collect();
    assert_eq!(dropped.len(), 1, "{events:?}");
    assert_eq!(dropped[0].level, tracing::Level::WARN);
    assert_eq!(dropped[0].field("seat"), Some(a.id.to_string().as_str()));
    assert_eq!(dropped[0].field_str("ghost"), Some("Alpha"));
    assert_eq!(
        (
            dropped[0].field("change"),
            dropped[0].field("skin"),
            dropped[0].field("reload"),
        ),
        (Some("0"), Some("0"), Some("2"))
    );
}
