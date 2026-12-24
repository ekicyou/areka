//! バルーンを置いた側の控えの決定論テスト。

use std::collections::BTreeSet;

use areka_emo_present::presenter::NativeExtent;
use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use wintf::ecs::pointer::Phase;
use wintf::ecs::{SizeI, WindowDragging, WindowPos};

use super::*;
use crate::display_scaling::StandardSizes;
use crate::face_windowposition::{apply_face_windowposition, mark_user_moved};
use crate::follow::test_support::drag_end_event_at;
use crate::follow::{BalloonFollow, MonitorSnapshot, OffsetBase, on_balloon_drag_end};
use crate::persist::{balloon_offset_entries, char_pos_entries, restore_and_judge};
use crate::reseed::test_support::{booted_world, new_shell};
use crate::reseed::{BalloonPlacementInputs, apply_shell_descript};
use crate::reseed_scaling::reseed_for_scaling;
use crate::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::PointPx;
use crate::sample_test_support::{balloon_root, emo2_root};
use crate::script_balloon::{
    ScriptAlign, apply_script_balloon_align, reanchor_after_balloon_resize,
};
use crate::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use crate::seat_windows::{SeatStateForTest as _, SeatWindowsSeed, seed_seat_windows_state};
use crate::source::DescriptSource;
use crate::source::tests::unique_temp_dir;
use crate::spawn::{GhostWindows, spawn_ghost_windows};
use crate::test_support::{WA, synth_declared_dpi_ghost, with_com_initialized};

const SEAT: GhostSeatId = GhostSeatId::FIRST;
/// 相方のバルーンの大きさ（拡大率が変わる前と後）。
const BEFORE: SizeI = SizeI {
    width: 300,
    height: 200,
};
const AFTER: SizeI = SizeI {
    width: 450,
    height: 300,
};
/// 作業領域（幅 3840）の中で、相方の標準が左に出る本体の幅と、右に出る本体の幅。
const SAKURA_NARROW: i32 = 400;
const SAKURA_WIDE: i32 = 1800;
const KERO_WIDTH: i32 = 400;

const LEFT_BY_AUTO: BalloonSettled = BalloonSettled {
    direction: BalloonDirection::Left,
    by_auto: true,
};
const RIGHT_BY_AUTO: BalloonSettled = BalloonSettled {
    direction: BalloonDirection::Right,
    by_auto: true,
};

/// 相方の `balloon.alignment` が `none`（自動）で、ずらしの無いシェル。
fn auto_shell() -> DescriptSource {
    new_shell(&[
        ("kero.balloon.alignment", "none"),
        ("kero.balloon.offsetx", "0"),
        ("kero.balloon.offsety", "0"),
    ])
}

fn no_balloon() -> BalloonPlacementInputs {
    BalloonPlacementInputs {
        author_dpi: 96,
        windowpositions: Default::default(),
    }
}

fn set_size(world: &mut World, window: Entity, width: i32, height: i32) {
    world.get_mut::<WindowPos>(window).unwrap().size = Some(SizeI::new(width, height));
}

/// 相方の標準が左に出る席（控えはまだ無い）。
fn seat_with_auto_kero() -> (World, GhostWindows) {
    let (mut world, windows) = booted_world(96);
    world.put_first_seat_state(DefaultPlacementBasis {
        source: auto_shell(),
        balloon: no_balloon(),
        shiori_kv: Default::default(),
    });
    set_size(
        &mut world,
        windows.char_window(0).unwrap(),
        SAKURA_NARROW,
        600,
    );
    set_size(&mut world, windows.char_window(1).unwrap(), KERO_WIDTH, 600);
    set_size(
        &mut world,
        windows.balloon_window(1).unwrap(),
        BEFORE.width,
        BEFORE.height,
    );
    (world, windows)
}

fn widen_sakura(world: &mut World, windows: &GhostWindows) {
    set_size(world, windows.char_window(0).unwrap(), SAKURA_WIDE, 600);
}

fn align(world: &mut World, align: ScriptAlign) {
    assert!(apply_script_balloon_align(world, SEAT, 1, align, true));
}

/// 利用者が相方のバルーンを今の位置から右へ 10 動かす。
fn move_right_by_10(world: &mut World, windows: &GhostWindows) {
    let c = windows.char_window(1).unwrap();
    let follow = *world.get::<BalloonFollow>(c).unwrap();
    let offset = PointPx {
        x: follow.offset().x + 10,
        y: follow.offset().y,
    };
    let base = OffsetBase {
        offset,
        ..follow.base()
    };
    world
        .entity_mut(c)
        .insert(BalloonFollow::new(windows.balloon_window(1).unwrap(), base));
    mark_user_moved(world, c);
}

/// 相方のバルーンの大きさを変え、台本のバルーンの据え直しを通す。
fn grow_balloon(world: &mut World, windows: &GhostWindows) {
    set_size(
        world,
        windows.balloon_window(1).unwrap(),
        AFTER.width,
        AFTER.height,
    );
    reanchor_after_balloon_resize(world, SEAT, 1, BEFORE, AFTER);
}

fn offset_x(world: &World, windows: &GhostWindows) -> i32 {
    world
        .get::<BalloonFollow>(windows.char_window(1).unwrap())
        .unwrap()
        .offset()
        .x
}

fn settled(world: &World, windows: &GhostWindows) -> Option<BalloonSettled> {
    world
        .get::<BalloonSettled>(windows.char_window(1).unwrap())
        .copied()
}

#[test]
fn moved_auto_balloon_keeps_the_side_it_was_placed_on() {
    let (mut world, windows) = seat_with_auto_kero();
    align(&mut world, ScriptAlign::None);
    assert_eq!(settled(&world, &windows), Some(LEFT_BY_AUTO));
    move_right_by_10(&mut world, &windows);
    assert_eq!(offset_x(&world, &windows), -290);

    widen_sakura(&mut world, &windows);
    grow_balloon(&mut world, &windows);

    assert_eq!(offset_x(&world, &windows), -440);
    assert_eq!(settled(&world, &windows), Some(LEFT_BY_AUTO));
}

#[test]
fn position_reset_decides_the_side_again() {
    let (mut world, windows) = seat_with_auto_kero();
    align(&mut world, ScriptAlign::None);
    move_right_by_10(&mut world, &windows);
    widen_sakura(&mut world, &windows);

    assert!(reset_balloon_positions(
        &mut world,
        SEAT,
        BalloonResetTrigger::Script
    ));

    assert_eq!(offset_x(&world, &windows), KERO_WIDTH);
    assert_eq!(settled(&world, &windows), Some(RIGHT_BY_AUTO));
}

#[test]
fn untouched_auto_balloon_decides_the_side_again() {
    let (mut world, windows) = seat_with_auto_kero();
    align(&mut world, ScriptAlign::None);
    widen_sakura(&mut world, &windows);

    grow_balloon(&mut world, &windows);

    assert_eq!(offset_x(&world, &windows), KERO_WIDTH);
    assert_eq!(settled(&world, &windows), Some(RIGHT_BY_AUTO));
}

#[test]
fn side_fixed_by_script_is_not_kept_after_switching_to_auto() {
    let (mut world, windows) = seat_with_auto_kero();
    align(&mut world, ScriptAlign::Left);
    assert_eq!(
        settled(&world, &windows),
        Some(BalloonSettled {
            direction: BalloonDirection::Left,
            by_auto: false,
        })
    );
    move_right_by_10(&mut world, &windows);
    widen_sakura(&mut world, &windows);

    align(&mut world, ScriptAlign::None);

    assert_eq!(offset_x(&world, &windows), KERO_WIDTH + 10);
    assert_eq!(settled(&world, &windows), Some(RIGHT_BY_AUTO));
}

#[test]
fn release_notes_the_side_the_script_chose_during_the_drag() {
    let (mut world, windows) = seat_with_auto_kero();
    align(&mut world, ScriptAlign::None);
    move_right_by_10(&mut world, &windows);
    let b = windows.balloon_window(1).unwrap();

    for (chosen, note) in [
        (
            ScriptAlign::Right,
            BalloonSettled {
                direction: BalloonDirection::Right,
                by_auto: false,
            },
        ),
        (ScriptAlign::None, LEFT_BY_AUTO),
    ] {
        let before = settled(&world, &windows);
        world.entity_mut(b).insert(WindowDragging);
        align(&mut world, chosen.clone());
        assert_eq!(settled(&world, &windows), before, "{chosen:?}: ドラッグ中");

        let ev = Phase::Bubble(drag_end_event_at(b, (0, 0)));
        on_balloon_drag_end(&mut world, b, b, &ev);
        world.entity_mut(b).remove::<WindowDragging>();

        assert_eq!(settled(&world, &windows), Some(note), "{chosen:?}");
    }
}

#[test]
fn moved_window_without_a_note_solves_with_the_current_center() {
    let (mut world, windows) = seat_with_auto_kero();
    align(&mut world, ScriptAlign::None);
    move_right_by_10(&mut world, &windows);
    world
        .entity_mut(windows.char_window(1).unwrap())
        .remove::<BalloonSettled>();
    widen_sakura(&mut world, &windows);

    grow_balloon(&mut world, &windows);

    assert_eq!(offset_x(&world, &windows), -290);
}

#[test]
fn every_way_of_placing_notes_the_side() {
    type Place = fn(&mut World, &GhostWindows);
    let ways: [(&str, Place); 5] = [
        ("シェルの切り替え", |world, windows| {
            apply_shell_descript(world, windows, &auto_shell(), &no_balloon(), &[])
        }),
        ("位置の初期化", |world, _| {
            assert!(reset_balloon_positions(
                world,
                SEAT,
                BalloonResetTrigger::Menu
            ));
        }),
        ("バルーンの面", |world, _| {
            assert!(apply_face_windowposition(world, SEAT, 1, face("5")));
        }),
        ("台本の向き", |world, _| {
            align(world, ScriptAlign::None)
        }),
        ("表示倍率", |world, windows| {
            for (scope, w) in [(0, SAKURA_NARROW), (1, KERO_WIDTH)] {
                let char = NativeExtent {
                    w: w as u32,
                    h: 600,
                };
                let balloon = NativeExtent { w: 300, h: 200 };
                world
                    .entity_mut(windows.char_window(scope).unwrap())
                    .insert(StandardSizes { char, balloon });
            }
            reseed_for_scaling(world, SEAT, &BTreeSet::from([1]), &BTreeSet::new());
        }),
    ];
    for (name, place) in ways {
        let (mut world, windows) = seat_with_auto_kero();
        assert_eq!(settled(&world, &windows), None);
        place(&mut world, &windows);
        assert_eq!(settled(&world, &windows), Some(LEFT_BY_AUTO), "{name}");
    }
}

#[test]
fn face_switch_notes_the_new_side_of_a_moved_balloon_without_moving_it() {
    let (mut world, windows) = seat_with_auto_kero();
    place_at_standard(&mut world);
    move_right_by_10(&mut world, &windows);

    assert!(!apply_face_windowposition(
        &mut world,
        SEAT,
        1,
        face("center")
    ));

    assert_eq!(offset_x(&world, &windows), -290);
    assert_eq!(
        settled(&world, &windows),
        Some(BalloonSettled {
            direction: BalloonDirection::Above,
            by_auto: false,
        })
    );
}

/// 台本の値を持たせずに標準の位置へ据える。
fn place_at_standard(world: &mut World) {
    assert!(reset_balloon_positions(
        world,
        SEAT,
        BalloonResetTrigger::Menu
    ));
}

/// `windowposition.x` が `x` の面の値。
fn face(x: &str) -> (WindowPosition, WindowPositionRaw) {
    (
        WindowPosition::new(x.parse().ok(), None),
        WindowPositionRaw::new(Some(x.to_string()), None),
    )
}

/// 記憶で別の半分へ戻した起動の窓にも、戻す前の位置の側が控えられる。
#[test]
fn boot_window_restored_from_memory_notes_the_side_of_the_standard_position() {
    with_com_initialized(|| {
        let temp = unique_temp_dir("balloon-settled-boot");
        let (root, balloon) =
            synth_declared_dpi_ghost(temp.path(), &emo2_root(), &balloon_root(), "96", "96", None);
        let shell = root.join("shell").join("master").join("descript.txt");
        let mut text = std::fs::read_to_string(&shell).expect("shell descript");
        text.push_str("sakura.balloon.alignment,right\nkero.balloon.alignment,none\n");
        std::fs::write(&shell, text).expect("shell descript");
        let prepared = crate::prepare_ghost_windows_with_work_area(&root, &balloon, WA, Some(96))
            .expect("準備は通る");
        let standard = prepared.placements[1];
        let remembered_x = WA.right - 500;
        assert!(standard.char_pos.x + standard.char_size.w / 2 < (WA.left + WA.right) / 2);
        let mut memory = char_pos_entries(
            1,
            PointPx {
                x: remembered_x,
                y: 30,
            },
        );
        memory.extend(balloon_offset_entries(1, PointPx { x: 7, y: 8 }));
        let desk = MonitorSnapshot {
            work_areas: vec![WA],
        };
        let (merged, _) = restore_and_judge(prepared.placements, &memory, &desk);
        assert!(merged[1].char_pos.x > (WA.left + WA.right) / 2);
        assert_ne!(merged[1].balloon_offset, standard.balloon_offset);

        let mut world = World::new();
        let names = GhostSeatNames {
            name: "えも".to_string(),
            sakura_name: "むらさき".to_string(),
        };
        let seat = GhostSeatIndex::allocate(&mut world, names).0;
        let windows = spawn_ghost_windows(&mut world, seat, &merged, &prepared.titles);
        seed_seat_windows_state(
            &mut world,
            seat,
            SeatWindowsSeed {
                clamped: false,
                default_basis: prepared.default_basis,
                sticky_window_raw: None,
                balloon_dontmove: &BTreeSet::new(),
                restored_scopes: &Default::default(),
                scaling: prepared.scaling,
                balloon_settled: &prepared.balloon_settled,
            },
        );

        assert_eq!(settled(&world, &windows), Some(RIGHT_BY_AUTO));
        assert_eq!(
            world.get::<BalloonSettled>(windows.char_window(0).unwrap()),
            Some(&BalloonSettled {
                direction: BalloonDirection::Right,
                by_auto: false,
            })
        );
    });
}

#[test]
fn placed_direction_answers_every_setting() {
    use BalloonDirection::{Above, Below, Left, Right};
    let sc = |balloon_x_mode, balloon_alignment, balloon_kept_side| ScopeConfig {
        balloon_x_mode,
        balloon_alignment,
        balloon_kept_side,
        ..ScopeConfig::default()
    };
    let side = BalloonXMode::Side;
    for (sc, left_half, right_half) in [
        (sc(side, BalloonSide::Left, Some(Right)), Left, Left),
        (sc(side, BalloonSide::Right, Some(Left)), Right, Right),
        (sc(side, BalloonSide::Auto, None), Right, Left),
        (sc(side, BalloonSide::Auto, Some(Left)), Left, Left),
        (sc(side, BalloonSide::Auto, Some(Right)), Right, Right),
        (
            sc(BalloonXMode::CenterTop, BalloonSide::Auto, Some(Left)),
            Above,
            Above,
        ),
        (
            sc(BalloonXMode::CenterBottom, BalloonSide::Auto, Some(Left)),
            Below,
            Below,
        ),
    ] {
        assert_eq!(placed_direction(&sc, 499, 500), left_half, "{sc:?}");
        assert_eq!(placed_direction(&sc, 500, 500), right_half, "{sc:?}");
    }
}
