//! 動いている席から 1 スコープを外す口の檻。

use super::super::super::default_pos_query::ResetGate;
use super::super::super::move_base_wait::BaseAt;
use super::super::super::move_hold::release_ready;
use crate::balloon_visibility::test_support::{Frame as VisFrame, known_scopes, seen};
use crate::frame::status_report::test_support::{remember_scope, remembers_scope};
use crate::move_cue::{AxisSpec, MoveBase, MoveDirective, PositionCue, RefPoint};
use crate::target_map::TargetWindow;
use areka_emo_present::{AppliedScale, ScaleRatio};
use areka_placement::follow::OffsetBase;
use areka_placement::resolver::{Anchor, PointPx, ScopePlacement};
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_placement::source::GhostTitles;
use areka_placement::spawn::spawn_ghost_windows;
use bevy_ecs::entity::Entity;
use wintf::ecs::WindowPos;

use super::*;

fn move_of(scope: u32) -> PositionCue {
    PositionCue::instant_move(MoveDirective {
        scope,
        x: AxisSpec::Px(10),
        y: AxisSpec::Px(20),
        base: MoveBase::Screen,
        base_offset: RefPoint::LEFT_TOP,
        move_offset: RefPoint::LEFT_TOP,
        ignore_sticky_window: false,
    })
}

/// 表示していない窓への位置の指令を預かりの列へ入れる。
fn hold_moves(rig: &Rig, cues: Vec<PositionCue>) {
    let windows = seat_windows(&rig.world, SEAT).cloned().expect("席の窓の表");
    let ready = release_ready(
        &mut rig.wiring.move_held.borrow_mut(),
        cues,
        &mut Default::default(),
        0,
        0,
        None,
        &windows,
        &BTreeSet::new(),
        &|_: u32| None,
        None,
        &|_: &MoveBase| BaseAt::Unwaited,
        &mut ResetGate::default(),
    );
    assert!(ready.is_empty(), "前提: 全部預かる: {ready:?}");
}

fn held_moves(rig: &Rig) -> Vec<(u32, bool)> {
    rig.wiring
        .move_held
        .borrow()
        .iter()
        .map(|h| match h.cue {
            PositionCue::Move {
                directive: ref d, ..
            } => (d.scope, true),
            PositionCue::BalloonMoveLock { scope, .. } => (scope, false),
            ref other => panic!("預けていない指令: {other:?}"),
        })
        .collect()
}

#[test]
fn removing_a_scope_leaves_nothing_of_it_in_the_seat_fields_targets_or_text_layer() {
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.deliver_real(0);
    rig.phase();
    rig.say(3, "アヒル");
    present_frame(
        &mut rig.wiring.runtime.borrow_mut(),
        &mut rig.world,
        at_ms(0),
    )
    .expect("装着");
    let three = ActorKey::from("3");
    assert!(
        rig.wiring.runtime.borrow().is_attached(&three),
        "前提: 文字の層に繋がった"
    );
    assert!(rig.wiring.balloon_models.contains_key(&3));
    assert!(rig.wiring.balloon_definitions.contains_key(&3));
    assert!(rig.wiring.scope_adds.box_markers.contains_key(&three));
    rig.wiring.balloon_faces.insert(3, 0);
    rig.wiring.unconnected_text.insert(3, (0, 0, 0));
    rig.wiring.text_scale_warned.insert(3);
    let scale = AppliedScale {
        ratio: ScaleRatio::new(3, 2).unwrap(),
        dpi_x: Some(144),
        tag: areka_emo_present::TagScale::ONE,
    };
    for window in [TargetWindow::Shell, TargetWindow::Balloon] {
        rig.wiring.scope_scale.set(3, window, scale);
        rig.wiring.scope_scale.set(0, window, scale);
    }
    remember_scope(&mut rig.wiring.balloon_status, 3);
    remember_scope(&mut rig.wiring.balloon_status, 0);
    VisFrame::new(&[(0, seen(1, true)), (3, seen(1, true))])
        .at(at_ms(0))
        .run(&mut rig.wiring.balloon_visibility);
    hold_moves(
        &rig,
        vec![
            move_of(3),
            PositionCue::BalloonMoveLock {
                scope: 3,
                locked: true,
            },
            move_of(0),
        ],
    );

    let logs = capture_logs(|| {
        rig.wiring
            .remove_scope(SEAT, &mut rig.world, 3, "shell_switch")
    });

    let w = &rig.wiring;
    assert!(!w.balloon_models.contains_key(&3), "balloon_models");
    assert!(
        !w.balloon_definitions.contains_key(&3),
        "balloon_definitions"
    );
    assert!(!w.balloon_faces.contains_key(&3), "balloon_faces");
    assert!(!w.unconnected_text.contains_key(&3), "unconnected_text");
    assert!(!w.text_scale_warned.contains(&3), "text_scale_warned");
    assert_eq!(
        known_scopes(&w.balloon_visibility),
        vec![0],
        "balloon_visibility"
    );
    for window in [TargetWindow::Shell, TargetWindow::Balloon] {
        assert_eq!(w.scope_scale.get(3, window), None, "scope_scale {window:?}");
        assert_eq!(
            w.scope_scale.get(0, window),
            Some(scale),
            "ほかのスコープの倍率は残る"
        );
    }
    assert_eq!(
        remembers_scope(&w.balloon_status, 3),
        [false; 3],
        "balloon_status"
    );
    assert_eq!(
        remembers_scope(&w.balloon_status, 0),
        [true; 3],
        "ほかのスコープの覚えは残る"
    );
    assert_eq!(
        held_moves(&rig),
        vec![(0, true)],
        "move_held はほかのスコープの指令だけ残す"
    );
    assert!(
        !w.scope_adds.box_markers.contains_key(&three),
        "box_markers"
    );
    assert_eq!(rig.has_targets(3), (false, false), "表示対象が残らない");
    assert_eq!(
        rig.has_targets(0),
        (true, true),
        "ほかのスコープの表示対象は残る"
    );
    assert!(
        !w.runtime.borrow().is_attached(&three),
        "文字の層の描き手が残らない"
    );
    assert!(
        w.runtime.borrow().state().actor_state(&three).is_none(),
        "文字の層の文字が残らない"
    );
    assert_eq!(rig.window_scopes(), vec![0, 1], "窓を片付ける");
    assert_eq!(
        rig.world.resource::<WindowsChanged>().0,
        2,
        "足しと外しで 1 回ずつ"
    );
    assert_eq!(
        count_level(&logs, "ERROR") + count_level(&logs, "WARN"),
        0,
        "{logs:#?}"
    );
    let removed: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("scope_removed"))
        .collect();
    assert_eq!(removed.len(), 1, "{logs:#?}");
    assert!(
        removed[0].contains("level=INFO") && removed[0].contains("reason=\"shell_switch\""),
        "{removed:#?}"
    );
    assert_eq!(rig.text_warns(), 0, "次の文字の相も warn を出さない");
}

#[test]
fn removing_a_pending_scope_drops_its_held_commands_and_the_next_naming_makes_it_again() {
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.route(show(shell_target(3), 0));

    let logs = capture_logs(|| {
        rig.wiring
            .remove_scope(SEAT, &mut rig.world, 3, "balloon_switch")
    });
    assert_eq!(
        count_level(&logs, "ERROR"),
        0,
        "窓の無いスコープの表示対象は外そうとしない: {logs:#?}"
    );
    assert!(
        logs.iter()
            .any(|l| l.contains("scope_removed") && l.contains("dropped_held=1")),
        "{logs:#?}"
    );
    assert!(rig.wiring.scope_adds.pending.is_empty());
    assert!(rig.wiring.attached(), "作成待ちが無くなった");
    assert_eq!(
        rig.world.resource::<WindowsChanged>().0,
        0,
        "窓は増減していない"
    );

    rig.name(3);
    rig.phase();
    assert_eq!(rig.requested(), vec![3, 3], "外した後の名指しで作り直す");
}

#[test]
fn adding_and_removing_on_one_seat_leaves_the_other_seats_windows_alone() {
    let mut rig = Rig::new();
    let other = GhostSeatIndex::allocate(
        &mut rig.world,
        GhostSeatNames {
            name: "べ-ghost".into(),
            sakura_name: "べ".into(),
        },
    )
    .0;
    let placement = |scope: usize, x: i32| ScopePlacement {
        scope,
        char_pos: PointPx { x, y: 100 },
        char_size: SizePx { w: 300, h: 400 },
        balloon_pos: PointPx { x: x + 300, y: 100 },
        balloon_size: SizePx { w: 200, h: 150 },
        balloon_offset: PointPx { x: 300, y: 0 },
        balloon_offset_base: OffsetBase::unpinned(PointPx { x: 300, y: 0 }),
        balloon_limit: false,
        anchor: Anchor::Free,
        balloon_keyword_base: None,
    };
    spawn_ghost_windows(
        &mut rig.world,
        other,
        &[placement(0, 1500), placement(3, 900)],
        &GhostTitles::from_scope_titles([(0, "0".to_string()), (3, "3".to_string())]),
    );
    let snapshot = |world: &World| -> Vec<(usize, Option<WindowPos>, Option<WindowPos>)> {
        let gw = seat_windows(world, other).expect("もう片方の席の窓の表");
        gw.scopes()
            .map(|s| {
                let pos = |e: Option<Entity>| e.and_then(|e| world.get::<WindowPos>(e).cloned());
                (s, pos(gw.char_window(s)), pos(gw.balloon_window(s)))
            })
            .collect()
    };
    let before = snapshot(&rig.world);

    rig.name(3);
    rig.phase();
    rig.deliver(0, Ok(built(3)));
    rig.phase();
    assert_eq!(
        rig.window_scopes(),
        vec![0, 1, 3],
        "前提: 片方の席にスコープ 3 を足した"
    );
    let after_add = snapshot(&rig.world);
    rig.wiring
        .remove_scope(SEAT, &mut rig.world, 3, "shell_switch");

    assert_eq!(rig.window_scopes(), vec![0, 1]);
    assert_eq!(after_add, before, "足してももう片方の窓は変わらない");
    assert_eq!(
        snapshot(&rig.world),
        before,
        "外してももう片方の窓（同じ番号 3 を含む）は変わらない"
    );
}

#[test]
fn a_removed_scope_capped_again_under_the_same_number_leaves_one_line() {
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.deliver_real(0);
    rig.phase();
    rig.wiring
        .capped
        .extend([shell_target(3), balloon_target(3), shell_target(0)]);
    rig.wiring
        .remove_scope(SEAT, &mut rig.world, 3, "shell_switch");

    let zoom = areka_emo_present::DisplayZoom::new(400).expect("25〜400");
    let logs = capture_logs(|| {
        super::super::super::display_scaling::note_capped(
            &mut rig.wiring.capped,
            SEAT,
            &rig.world,
            &[(shell_target(3), zoom, 192)],
        )
    });

    let lines = logs
        .iter()
        .filter(|line| line.contains("display_zoom_capped"))
        .count();
    assert_eq!(lines, 1, "{logs:#?}");
    assert!(
        rig.wiring.capped.contains(&shell_target(0)),
        "ほかのスコープは残る"
    );
}
