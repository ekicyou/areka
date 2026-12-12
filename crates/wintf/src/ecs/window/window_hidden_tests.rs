//! 窓を隠す印の付け外しと、積まれる指令の対応。

use super::*;
use crate::bindings::{
    SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
};
use crate::ecs::window::{WindowHandle, drain_window_pos_commands};
use crate::ecs::world::{EcsWorld, UISetup};

const KEEP_REST: i32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
const HIDE: u32 = (SWP_HIDEWINDOW | KEEP_REST) as u32;
const SHOW: u32 = (SWP_SHOWWINDOW | KEEP_REST) as u32;

fn fake_handle(raw: usize) -> WindowHandle {
    WindowHandle::from_raw(raw as *mut _)
}

/// 窓の段を 1 回回し、積まれた指令を（窓・旗）で返す。挿入位置はいつも無し。
fn run(ecs: &mut EcsWorld) -> Vec<(usize, u32)> {
    ecs.world_mut().run_schedule(UISetup);
    ecs.world_mut().clear_trackers();
    drain_window_pos_commands()
        .into_iter()
        .map(|cmd| {
            assert!(cmd.hwnd_insert_after.is_none());
            (cmd.hwnd.as_raw() as usize, cmd.flags.0)
        })
        .collect()
}

/// 付けた窓にだけ隠す指令、外すと出す指令が 1 本ずつ。変わらない回は 0 本。
#[test]
fn marker_enqueues_hide_and_its_removal_enqueues_show() {
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    let target = world.spawn(fake_handle(0xFFFF_FE11)).id();
    world.spawn(fake_handle(0xFFFF_FE13));
    assert_eq!(run(&mut ecs), []);

    ecs.world_mut().entity_mut(target).insert(WindowHidden);
    assert_eq!(run(&mut ecs), [(0xFFFF_FE11, HIDE)]);
    ecs.world_mut().entity_mut(target).insert(WindowHidden);
    assert_eq!(run(&mut ecs), [], "付いている窓へ付け直しても積まない");

    ecs.world_mut().entity_mut(target).remove::<WindowHidden>();
    assert_eq!(run(&mut ecs), [(0xFFFF_FE11, SHOW)]);
    assert_eq!(run(&mut ecs), []);
}

/// 同じ回のうちに外して付け直した窓は隠れたまま（出す指令を積まない）。
#[test]
fn marker_removed_and_reinserted_in_one_round_never_shows() {
    let mut ecs = EcsWorld::new();
    let target = ecs
        .world_mut()
        .spawn((fake_handle(0xFFFF_FE11), WindowHidden))
        .id();
    run(&mut ecs);

    ecs.world_mut()
        .entity_mut(target)
        .remove::<WindowHidden>()
        .insert(WindowHidden);
    assert_eq!(run(&mut ecs), [(0xFFFF_FE11, HIDE)]);
}

/// まだ窓の無い実体の付け外しと、印つきの実体の片付けは指令を積まない。
#[test]
fn entities_without_a_window_enqueue_nothing() {
    let mut ecs = EcsWorld::new();
    let pending = ecs.world_mut().spawn(WindowHidden).id();
    let closing = ecs
        .world_mut()
        .spawn((fake_handle(0xFFFF_FE11), WindowHidden))
        .id();
    run(&mut ecs);

    ecs.world_mut().entity_mut(pending).remove::<WindowHidden>();
    ecs.world_mut().despawn(closing);
    assert_eq!(run(&mut ecs), []);
}

/// 前面の窓として読ませる窓（偽のハンドル）。
const FOREGROUND: usize = 0xFFFF_FE11;

/// 前面の読みだけを差し替えた系。
fn apply_with_fake_foreground(
    commands: Commands,
    shown: Local<Vec<Entity>>,
    pairs: Query<(Entity, &KeepDirectlyAbove)>,
    hidden: Query<(Entity, &WindowHandle), Added<WindowHidden>>,
    unmarked: RemovedComponents<WindowHidden>,
    visible: Query<&WindowHandle, Without<WindowHidden>>,
) {
    let foreground = || Some(fake_handle(FOREGROUND).hwnd());
    apply_hidden(
        commands, shown, pairs, hidden, unmarked, visible, foreground,
    );
}

/// バルーンとキャラクターの組を 2 つ置き、`hide` の組を隠すのと同じ回に `show` の組を出して、積まれた指令を返す。
fn swap_pairs(hide: [usize; 2], show: [usize; 2]) -> Vec<(usize, u32)> {
    let mut world = World::new();
    let mut round = Schedule::default();
    round.set_executor(bevy_ecs::schedule::SingleThreadedExecutor::new());
    round.add_systems(apply_with_fake_foreground);
    let mut pair = |[character, balloon]: [usize; 2], hidden: bool| {
        let character = world.spawn(fake_handle(character)).id();
        let above = KeepDirectlyAbove { peer: character };
        let balloon = world.spawn((fake_handle(balloon), above)).id();
        // バルーンを先に出しても、前面はキャラクターの窓へ渡ること。
        let pair = [balloon, character];
        if hidden {
            for window in pair {
                world.entity_mut(window).insert(WindowHidden);
            }
        }
        pair
    };
    let leaving = pair(hide, false);
    let coming = pair(show, true);
    let mut turn = |world: &mut World| {
        round.run(world);
        world.clear_trackers();
        drain_window_pos_commands()
            .into_iter()
            .map(|cmd| (cmd.hwnd.as_raw() as usize, cmd.flags.0))
            .collect()
    };
    let _: Vec<_> = turn(&mut world);
    for window in leaving {
        world.entity_mut(window).insert(WindowHidden);
    }
    for window in coming {
        world.entity_mut(window).remove::<WindowHidden>();
    }
    turn(&mut world)
}

/// 前面の窓を隠す回に出る組が在れば、その組のキャラクターの窓だけが前面を受け取る（隠れた窓に前面を残さない）。
#[test]
fn hiding_the_foreground_window_hands_the_foreground_to_the_window_shown_with_it() {
    let show_active = SHOW & !(SWP_NOACTIVATE as u32);
    assert_eq!(
        swap_pairs([FOREGROUND, 0xFFFF_FE13], [0xFFFF_FE15, 0xFFFF_FE17]),
        [
            (FOREGROUND, HIDE),
            (0xFFFF_FE13, HIDE),
            (0xFFFF_FE17, SHOW),
            (0xFFFF_FE15, show_active),
        ]
    );
}

/// ほかの窓（ほかのアプリなど）が前面なら、隠す側も出す側も前面を変えない。
#[test]
fn the_foreground_stays_with_a_window_that_is_not_hidden() {
    assert_eq!(
        swap_pairs([0xFFFF_FE19, 0xFFFF_FE13], [0xFFFF_FE15, 0xFFFF_FE17]),
        [
            (0xFFFF_FE19, HIDE),
            (0xFFFF_FE13, HIDE),
            (0xFFFF_FE17, SHOW),
            (0xFFFF_FE15, SHOW),
        ]
    );
}
