//! 拡大率の処理を待つ間に預けた操作の列の決定論テスト。

use areka_emo_present::presenter::NativeExtent;
use bevy_ecs::prelude::{Entity, World};
use log_capture_kit::capture;
use wintf::ecs::DPI;
use wintf::ecs::drag::WindowDragging;

use super::{WaitingBalloonOps, apply_waiting_ops};
use crate::display_scaling::StandardSizes;
use crate::follow::BalloonFollow;
use crate::layout_basis::note_settled_dpi;
use crate::reseed::BalloonPlacementInputs;
use crate::reseed::test_support::{booted_world, new_shell};
use crate::reset_pos::DefaultPlacementBasis;
use crate::script_balloon::{
    OffsetAxis, ScriptAlign, ScriptBalloonPlacement, ScriptOffset, apply_script_balloon_align,
    apply_script_balloon_offset,
};
use crate::seat::GhostSeatId;
use crate::seat_windows::SeatStateForTest as _;
use crate::shared_test_support::events_with;
use crate::spawn::GhostWindows;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

struct Seat {
    world: World,
    windows: GhostWindows,
}

fn abs(x: i32, y: i32) -> ScriptOffset {
    ScriptOffset {
        x: OffsetAxis::Absolute(x),
        y: OffsetAxis::Absolute(y),
    }
}

impl Seat {
    /// 2 スコープとも左右を決めたバルーンを 100% で据え、全部の窓の拡大率を反映ずみにした席。
    fn new() -> Self {
        let (mut world, windows) = booted_world(96);
        world.put_first_seat_state(DefaultPlacementBasis {
            source: new_shell(&[]),
            balloon: BalloonPlacementInputs {
                author_dpi: 96,
                windowpositions: Default::default(),
            },
            shiori_kv: Default::default(),
        });
        let mut seat = Seat { world, windows };
        for scope in [0, 1] {
            for window in [seat.char_window(scope), seat.balloon_window(scope)] {
                let native = NativeExtent { w: 100, h: 100 };
                seat.world.entity_mut(window).insert(native);
            }
            seat.settle(scope);
            seat.align(scope, ScriptAlign::Left);
        }
        seat
    }

    fn char_window(&self, scope: usize) -> Entity {
        self.windows.char_window(scope).unwrap()
    }

    fn balloon_window(&self, scope: usize) -> Entity {
        self.windows.balloon_window(scope).unwrap()
    }

    /// キャラクターの窓の拡大率だけが変わり、まだ反映していない形にする。
    fn wait(&mut self, scope: usize) {
        let c = self.char_window(scope);
        self.world.entity_mut(c).insert(DPI::from_dpi(144, 144));
    }

    fn settle(&mut self, scope: usize) {
        for window in [self.char_window(scope), self.balloon_window(scope)] {
            note_settled_dpi(&mut self.world, window);
        }
    }

    fn align(&mut self, scope: usize, align: ScriptAlign) {
        let scope = scope as u32;
        assert!(apply_script_balloon_align(
            &mut self.world,
            SEAT,
            scope,
            align,
            true
        ));
    }

    fn offset(&mut self, scope: usize, offset: ScriptOffset) {
        let scope = scope as u32;
        assert!(apply_script_balloon_offset(
            &mut self.world,
            SEAT,
            scope,
            offset,
            true
        ));
    }

    /// 効いている台本の値。
    fn value(&self, scope: usize) -> (Option<ScriptOffset>, Option<ScriptAlign>) {
        let value = self
            .world
            .get::<ScriptBalloonPlacement>(self.char_window(scope))
            .unwrap();
        (value.offset, value.align.clone())
    }

    fn follow(&self, scope: usize) -> BalloonFollow {
        *self
            .world
            .get::<BalloonFollow>(self.char_window(scope))
            .unwrap()
    }

    fn queued(&self, scope: usize) -> usize {
        self.world
            .get::<WaitingBalloonOps>(self.char_window(scope))
            .map_or(0, |ops| ops.0.len())
    }
}

#[test]
fn commands_are_kept_while_waiting_and_applied_in_the_order_they_came() {
    let mut s = Seat::new();
    s.wait(0);
    let before = s.follow(0);

    let ((), events) = capture(|| {
        s.align(0, ScriptAlign::Right);
        s.offset(0, abs(5, 6));
        s.align(0, ScriptAlign::Center);
        apply_waiting_ops(&mut s.world, SEAT);
    });
    assert_eq!(s.queued(0), 3);
    assert_eq!(s.value(0), (None, Some(ScriptAlign::Left)));
    assert_eq!(s.follow(0), before);
    let deferred = events_with(&events, "balloon_op_deferred");
    assert_eq!(deferred.len(), 3);
    assert!(deferred.iter().all(|e| e.level == tracing::Level::INFO));
    assert_eq!(events_with(&events, "balloon_op_applied").len(), 0);

    s.settle(0);
    let ((), events) = capture(|| apply_waiting_ops(&mut s.world, SEAT));

    assert_eq!(s.queued(0), 0);
    assert_eq!(s.value(0), (Some(abs(5, 6)), Some(ScriptAlign::Center)));
    assert_ne!(s.follow(0), before);
    let applied = events_with(&events, "balloon_op_applied");
    let ops: Vec<_> = applied.iter().map(|e| e.field_str("op")).collect();
    assert_eq!(
        ops,
        [
            Some("set,balloonalign"),
            Some("set,balloonoffset"),
            Some("set,balloonalign")
        ]
    );
    assert!(applied.iter().all(|e| e.level == tracing::Level::INFO));

    let ((), events) = capture(|| apply_waiting_ops(&mut s.world, SEAT));
    assert_eq!(events_with(&events, "balloon_op_applied").len(), 0);
}

#[test]
fn a_scope_with_a_fixed_side_does_not_wait_for_another_scope() {
    let mut s = Seat::new();
    s.wait(0);
    s.align(1, ScriptAlign::Right);
    assert_eq!(s.queued(1), 0);
    assert_eq!(s.value(1).1, Some(ScriptAlign::Right));

    s.wait(1);
    s.align(1, ScriptAlign::Left);
    assert_eq!(s.queued(1), 1);
    s.settle(1);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.queued(1), 0);
    assert_eq!(s.value(1).1, Some(ScriptAlign::Left));
}

#[test]
fn a_scope_whose_side_is_automatic_waits_for_the_whole_seat() {
    type Case = (&'static str, fn(&mut Seat), fn(&mut Seat));
    let cases: [Case; 2] = [
        (
            "今が自動",
            |s| s.align(1, ScriptAlign::None),
            |s| s.offset(1, abs(5, 6)),
        ),
        (
            "これから自動",
            |_| {},
            |s| {
                s.align(1, ScriptAlign::Unknown("x".to_string()));
                // 自動にする命令を追い越さない。
                s.offset(1, abs(5, 6));
            },
        ),
    ];
    for (case, prepare, command) in cases {
        let mut s = Seat::new();
        prepare(&mut s);
        let value = s.value(1);
        s.wait(0);
        s.wait(1);
        command(&mut s);
        let queued = s.queued(1);

        s.settle(1);
        apply_waiting_ops(&mut s.world, SEAT);
        assert_eq!(s.queued(1), queued, "{case}: スコープ 0 が待っている");
        assert_eq!(s.value(1), value, "{case}");

        s.settle(0);
        apply_waiting_ops(&mut s.world, SEAT);
        assert_eq!(s.queued(1), 0, "{case}");
        assert_eq!(
            s.value(1),
            (Some(abs(5, 6)), Some(ScriptAlign::None)),
            "{case}"
        );
    }
}

#[test]
fn the_standard_sizes_are_written_when_the_command_comes() {
    let mut s = Seat::new();
    let c = s.char_window(0);
    s.wait(0);
    s.world.entity_mut(c).remove::<StandardSizes>();
    s.offset(0, abs(5, 6));
    assert!(s.world.entity_mut(c).take::<StandardSizes>().is_some());

    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.value(0).0, Some(abs(5, 6)));
    assert!(!s.world.entity(c).contains::<StandardSizes>());

    // 待っていない席では、据え直すときに書く。
    s.offset(0, abs(1, 2));
    assert!(s.world.entity(c).contains::<StandardSizes>());
}

#[test]
fn a_command_while_the_balloon_is_dragged_replaces_only_the_value() {
    let mut s = Seat::new();
    let (c, b) = (s.char_window(0), s.balloon_window(0));
    s.wait(0);
    s.world.entity_mut(c).remove::<StandardSizes>();
    s.world.entity_mut(b).insert(WindowDragging);
    let before = s.follow(0);

    s.offset(0, abs(5, 6));

    assert_eq!(s.queued(0), 0);
    assert_eq!(s.value(0).0, Some(abs(5, 6)));
    assert_eq!(s.follow(0), before);
    assert!(!s.world.entity(c).contains::<StandardSizes>());
}

#[test]
fn a_command_while_dragged_does_not_overtake_the_ones_kept_before() {
    let mut s = Seat::new();
    let b = s.balloon_window(0);
    s.wait(0);
    s.offset(0, abs(5, 6));
    s.world.entity_mut(b).insert(WindowDragging);
    s.offset(0, abs(7, 8));
    let before = s.follow(0);

    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);

    assert_eq!(s.value(0).0, Some(abs(7, 8)));
    assert_eq!(s.follow(0), before, "ドラッグ中は置き直さない");
}
