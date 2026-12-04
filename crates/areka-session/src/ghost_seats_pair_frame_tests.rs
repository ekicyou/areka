use std::path::PathBuf;
use std::sync::mpsc;

use areka_actor::reply_channel;
use areka_emo_present::{PresentCommand, PresentOutcome, TargetId};
use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::follow::BalloonFollow;
use areka_placement::seat::{GhostSeatId, in_seat_map_mut};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::frame::wiring::test_support::max_drain_per_frame;
use areka_runtime::frame::{RuntimeWiring, frame_system};
use areka_runtime::window_state_cue::WindowStateDirective;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use wintf::ecs::DPI;
use wintf::ecs::window::StayOnTop;

use super::{FakeWiringEnds, put_fake_wiring_for_test};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};

struct Seat {
    id: GhostSeatId,
    wiring: FakeWiringEnds,
    _kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade, kanade_rx) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade,
            notices,
            scopes: vec![0, 1],
        },
    );
    let wiring = put_fake_wiring_for_test(world, id);
    Seat {
        id,
        wiring,
        _kanade: kanade_rx,
        _notices: notice_tx,
    }
}

fn two_seats() -> (World, Seat, Seat) {
    let mut world = World::new();
    let a = seat(&mut world, "Alpha");
    let b = seat(&mut world, "Beta");
    (world, a, b)
}

fn windows_of(world: &World, seat: GhostSeatId) -> Vec<Entity> {
    let windows = seat_windows(world, seat).expect("席に窓の正本がある");
    windows
        .scopes()
        .flat_map(|s| [windows.char_window(s), windows.balloon_window(s)])
        .flatten()
        .collect()
}

/// A が 1 巡の上限を越える長い台本の指令を溜めていても、同じ巡で B の指令が適用される
/// （A は上限で切られて残りを次の巡へ回し、B の指令は A の残りを待たない）。
#[test]
fn every_cycle_runs_the_phases_of_both_seats_while_one_holds_a_long_script() {
    let (mut world, a, b) = two_seats();
    let queued = 10 * max_drain_per_frame();
    for _ in 0..queued {
        a.wiring
            .present
            .send(PresentCommand::Hide {
                target: TargetId(0),
                reply: None,
            })
            .unwrap();
    }
    let (reply, b_answer) = reply_channel::<PresentOutcome>();
    b.wiring
        .present
        .send(PresentCommand::Hide {
            target: TargetId(0),
            reply: Some(reply),
        })
        .unwrap();

    frame_system(&mut world);

    // 偽の結線の表示の層には target が無いので、答えの中身は「未装着の target」になる。届いたことが適用の証し。
    let b_answered = b_answer.try_recv().expect("B の答えの口").is_some();
    let a_left = in_seat_map_mut::<RuntimeWiring>(&mut world, a.id)
        .expect("A の結線")
        .drain_received()
        .len();
    assert_eq!(
        (b_answered, a_left),
        (true, queued - max_drain_per_frame()),
        "1 巡の後の (B の指令に答えが届いたか, A に残る指令の数)"
    );
}

/// B の常に手前の指令は B の窓だけに印を付け、A の窓は変えない。
#[test]
fn stay_on_top_of_one_seat_leaves_the_other_seats_windows_alone() {
    let (mut world, a, b) = two_seats();

    b.wiring
        .window_state
        .send(WindowStateDirective::StayOnTop { on: true })
        .unwrap();
    frame_system(&mut world);

    let marked = |world: &World, seat| {
        windows_of(world, seat)
            .into_iter()
            .map(|w| world.get::<StayOnTop>(w).is_some())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (marked(&world, a.id), marked(&world, b.id)),
        (vec![false; 4], vec![true; 4]),
        "(A の窓, B の窓) の常に手前の印"
    );
}

/// 拡大率の変化の知らせで、両方の席の窓が新しい拡大率へ追従する（バルーンの追従のずれが倍になる）。
#[test]
fn a_dpi_change_makes_the_windows_of_both_seats_follow() {
    let (mut world, a, b) = two_seats();
    set_dpi(&mut world, &[a.id, b.id], 96);
    frame_system(&mut world);
    assert_eq!(
        (follow_offsets(&world, a.id), follow_offsets(&world, b.id)),
        (vec![(220, 0); 2], vec![(220, 0); 2]),
        "前提: 96 のときの (A, B) のキャラ窓のバルーンの追従のずれ"
    );

    set_dpi(&mut world, &[a.id, b.id], 192);
    frame_system(&mut world);

    assert_eq!(
        (follow_offsets(&world, a.id), follow_offsets(&world, b.id)),
        (vec![(440, 0); 2], vec![(440, 0); 2]),
        "192 へ変わった後の (A, B) のキャラ窓のバルーンの追従のずれ"
    );
}

fn set_dpi(world: &mut World, seats: &[GhostSeatId], dpi: u16) {
    for &seat in seats {
        for window in windows_of(world, seat) {
            world.entity_mut(window).insert(DPI::from_dpi(dpi, dpi));
        }
    }
}

fn follow_offsets(world: &World, seat: GhostSeatId) -> Vec<(i32, i32)> {
    windows_of(world, seat)
        .into_iter()
        .filter_map(|window| world.get::<BalloonFollow>(window))
        .map(|follow| (follow.offset().x, follow.offset().y))
        .collect()
}

/// 本体への口は席を引数で受ける。「ただ 1 つの席」を引くのは、読み直しが使う置き場のゴーストの読み口だけ。
#[test]
fn hooks_reach_for_the_only_seat_only_in_the_reload_reader() {
    let lines: Vec<&str> = include_str!("hooks.rs")
        .lines()
        .filter(|line| line.contains("only_seat(") && !line.trim_start().starts_with("//"))
        .collect();
    assert_eq!(lines, vec!["    session_of(world, only_seat(world)?)"]);
}
