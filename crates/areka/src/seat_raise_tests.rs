//! 全部の席の窓を 1 つの指令で手前へ出すことの決定論テスト（HWND の無い偽の窓と、偽の画面の重なり）。

use std::sync::mpsc;

use areka_placement::seat_windows::seat_windows;
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use wintf::ecs::window::band_double::{Script, with_script};
use wintf::ecs::window::{BandOp, WindowBandQueue, apply_window_band};
use wintf::ecs::{WindowHandle, WindowHidden};

use super::*;

const A: isize = 0x100;
const B: isize = 0x200;
const OTHER_APP: isize = 0x900;

/// 席を足し、窓（スコープ順・キャラクター→バルーン）へ `base` からの偽の HWND を付ける。
fn seat(world: &mut World, ghost: &str, base: isize) -> (GhostSeatId, Vec<Entity>) {
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: ghost.to_owned(),
            sakura_name: String::new(),
            ghost_dir: format!("ghost/{ghost}").into(),
            kanade: mpsc::channel().0,
            notices: mpsc::channel().1,
            scopes: vec![0, 1],
        },
    );
    let w = seat_windows(world, id).expect("窓の正本");
    let windows: Vec<Entity> = (0..2)
        .flat_map(|s| [w.char_window(s).unwrap(), w.balloon_window(s).unwrap()])
        .collect();
    for (i, &window) in (0..).zip(&windows) {
        world
            .entity_mut(window)
            .insert(WindowHandle::from_raw((base + i) as *mut c_void));
    }
    (id, windows)
}

fn all_shown(_: *mut c_void) -> bool {
    true
}

fn queue_text(ops: &[&[Entity]]) -> String {
    let mut queue = WindowBandQueue::default();
    for windows in ops {
        queue.push(BandOp::Raise, windows.to_vec());
    }
    format!("{queue:?}")
}

fn queued(world: &World) -> Option<String> {
    world
        .get_resource::<WindowBandQueue>()
        .map(|q| format!("{q:?}"))
}

/// 積まれた指令を `z`（最上→奥）の偽の画面へ当てた後の（重なり, 常に手前の帯に居る窓）。
fn stacked(world: &mut World, z: &[isize], topmost: &[isize]) -> (Vec<isize>, Vec<isize>) {
    let script = Script {
        z: z.to_vec(),
        in_band: z.iter().map(|w| (*w, topmost.contains(w))).collect(),
        other_apps: [OTHER_APP].into(),
        ..Script::default()
    };
    let used = with_script(script, || apply_window_band(world)).1;
    let band = used.z.iter().copied().filter(|w| used.in_band[w]).collect();
    (used.z, band)
}

const INTERLEAVED: [isize; 9] = [OTHER_APP, B, A + 1, B + 1, A, A + 3, B + 2, A + 2, B + 3];

#[test]
fn raising_all_queues_one_command_and_keeps_the_stacking_between_ghosts() {
    let mut world = World::new();
    let (_, wa) = seat(&mut world, "A", A);
    let (_, wb) = seat(&mut world, "B", B);

    assert_eq!(raise_all_where(&mut world, all_shown), 8);

    let all = [wa, wb].concat();
    assert_eq!(queued(&world), Some(queue_text(&[&all])));
    let (z, band) = stacked(&mut world, &INTERLEAVED, &[]);
    assert_eq!(z, [&INTERLEAVED[1..], &[OTHER_APP]].concat());
    assert!(band.is_empty(), "常に手前にはならない: {band:?}");
}

#[test]
fn raising_all_leaves_the_stay_on_top_windows_as_they_are() {
    let mut world = World::new();
    seat(&mut world, "A", A);
    seat(&mut world, "B", B);
    let on_top = [B, B + 1, B + 2, B + 3];
    let ordinary = [A + 1, A, A + 3, A + 2];
    let before = [&on_top[..], &[OTHER_APP], &ordinary].concat();

    raise_all_where(&mut world, all_shown);

    let (z, band) = stacked(&mut world, &before, &on_top);
    assert_eq!(z, [&on_top[..], &ordinary, &[OTHER_APP]].concat());
    assert_eq!(band, on_top);
}

#[test]
fn a_named_ghost_is_raised_by_a_second_command_and_ends_up_in_front() {
    let mut world = World::new();
    let (a, wa) = seat(&mut world, "A", A);
    let (_, wb) = seat(&mut world, "B", B);

    raise_all_where(&mut world, all_shown);
    assert_eq!(raise_where(&mut world, &[a], all_shown), 4);

    let all = [wa.clone(), wb].concat();
    assert_eq!(queued(&world), Some(queue_text(&[&all, &wa])));
    let (z, _) = stacked(&mut world, &INTERLEAVED, &[]);
    assert_eq!(
        z,
        [A + 1, A, A + 3, A + 2, B, B + 1, B + 2, B + 3, OTHER_APP]
    );
}

#[test]
fn hidden_windows_are_left_out() {
    let mut world = World::new();
    let (_, wa) = seat(&mut world, "A", A);
    let (_, wb) = seat(&mut world, "B", B);
    world.entity_mut(wa[1]).insert(WindowHidden);
    world.entity_mut(wb[0]).insert(WindowHidden);

    // wb[3] は OS の上で見えていない
    let raised = raise_all_where(&mut world, |raw| raw as isize != B + 3);

    assert_eq!(raised, 5);
    let shown = [wa[0], wa[2], wa[3], wb[1], wb[2]];
    assert_eq!(queued(&world), Some(queue_text(&[&shown])));
}

#[test]
fn nothing_is_queued_when_every_window_is_hidden() {
    let mut world = World::new();
    assert_eq!(raise_all_where(&mut world, all_shown), 0, "席が無い");
    let (_, wa) = seat(&mut world, "A", A);
    for window in wa {
        world.entity_mut(window).insert(WindowHidden);
    }

    assert_eq!(raise_all_where(&mut world, all_shown), 0);
    assert!(queued(&world).is_none());
}

#[test]
fn the_real_visibility_check_rejects_handles_that_are_not_windows() {
    let mut world = World::new();
    let (a, _) = seat(&mut world, "A", A);

    assert_eq!((raise_all(&mut world), raise_seat(&mut world, a)), (0, 0));
    assert!(queued(&world).is_none());
}
