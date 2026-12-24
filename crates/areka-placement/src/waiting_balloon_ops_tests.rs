//! 拡大率の処理を待つ間に預けた操作の列の決定論テスト。

use areka_emo_present::presenter::NativeExtent;
use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::prelude::{Entity, World};
use log_capture_kit::capture;
use wintf::ecs::DPI;
use wintf::ecs::drag::WindowDragging;

use super::{
    BasisBeforeSwap, WaitingBalloonOp, WaitingBalloonOps, apply_waiting_ops,
    swap_balloon_author_dpi,
};
use crate::balloon_settled::BalloonSettled;
use crate::display_scaling::StandardSizes;
use crate::face_windowposition::{BalloonUserMoved, apply_face_windowposition};
use crate::follow::test_support::user_moves_balloon;
use crate::follow::{Anchored, BalloonFollow};
use crate::layout_basis::note_settled_dpi;
use crate::reseed::test_support::{booted_world, new_shell};
use crate::reseed::{BalloonPlacementInputs, apply_shell_descript};
use crate::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use crate::reset_pos::DefaultPlacementBasis;
use crate::resolver::{Anchor, PointPx};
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

/// 面の `windowposition.x`（数か言葉）だけを書いた値。
fn face_value(x: &str) -> (WindowPosition, WindowPositionRaw) {
    (
        WindowPosition::new(x.parse().ok(), None),
        WindowPositionRaw::new(Some(x.to_string()), None),
    )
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

    fn reset(&mut self) -> bool {
        reset_balloon_positions(&mut self.world, SEAT, BalloonResetTrigger::Menu)
    }

    fn face(&mut self, scope: usize, x: &str) -> bool {
        apply_face_windowposition(&mut self.world, SEAT, scope, face_value(x))
    }

    /// 席の材料に入っている面の値。
    fn face_in_basis(&self, scope: usize) -> Option<(WindowPosition, WindowPositionRaw)> {
        self.world
            .first_seat_state::<DefaultPlacementBasis>()
            .unwrap()
            .balloon
            .windowpositions
            .get(&scope)
            .cloned()
    }

    /// 利用者がバルーンを掴んで同じ所で離し、動かした印を付ける（位置の初期化が当たると外れる）。
    fn mark_moved(&mut self, scope: usize) {
        let c = self.char_window(scope);
        user_moves_balloon(&mut self.world, c, (0, 0));
    }

    fn is_moved(&self, scope: usize) -> bool {
        self.world
            .get::<BalloonUserMoved>(self.char_window(scope))
            .is_some()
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

    fn swap(&mut self, author_dpi: u16) -> Option<u16> {
        swap_balloon_author_dpi(&mut self.world, SEAT, author_dpi)
    }

    /// 入れ替える前の材料の写しの、作者の DPI と、そのスコープの面の値。
    fn before_swap(
        &self,
        scope: usize,
    ) -> Option<(u16, Option<(WindowPosition, WindowPositionRaw)>)> {
        let BasisBeforeSwap(before) = self.world.get(self.char_window(scope))?;
        let face = before.balloon.windowpositions.get(&scope).cloned();
        Some((before.balloon.author_dpi, face))
    }

    /// `extra` を足したシェルへ切り替える。`saved` は、両方のスコープの記憶のずらし。
    fn shell(&mut self, extra: &[(&str, &str)], saved: Option<(i32, i32)>) {
        let source = new_shell(extra);
        let basis = self.world.first_seat_state::<DefaultPlacementBasis>();
        let mut balloon = basis.unwrap().balloon.clone();
        // 本番の呼び手は、今出している面の値を渡す。
        for scope in [0, 1] {
            if let Some(wp) = super::waiting_face(&self.world, self.char_window(scope)) {
                balloon.windowpositions.insert(scope, wp.clone());
            }
        }
        let mut restored = Vec::new();
        for scope in [0, 1] {
            let Some((x, y)) = saved else { continue };
            for (axis, v) in [(Axis::X, x), (Axis::Y, y)] {
                restored.push((PersistKey::BalloonOffset { scope, axis }, v.to_string()));
            }
        }
        let windows = self.windows.clone();
        apply_shell_descript(&mut self.world, &windows, &source, &balloon, &restored);
        let mut basis = self
            .world
            .first_seat_state_mut::<DefaultPlacementBasis>()
            .unwrap();
        basis.source = source;
        basis.balloon = balloon;
    }

    fn anchor(&self, scope: usize) -> Anchor {
        self.world
            .get::<Anchored>(self.char_window(scope))
            .unwrap()
            .0
    }

    /// 預けてあるシェルの切り替えごとの、記憶のずらしの鍵。
    fn queued_shifts(&self, scope: usize) -> Vec<Vec<PersistKey>> {
        super::waiting_ops(&self.world, self.char_window(scope))
            .filter_map(|op| match op {
                WaitingBalloonOp::Shell { restored, .. } => {
                    Some(restored.iter().map(|(key, _)| *key).collect())
                }
                _ => None,
            })
            .collect()
    }

    fn queued(&self, scope: usize) -> usize {
        self.world
            .get::<WaitingBalloonOps>(self.char_window(scope))
            .map_or(0, |queue| queue.ops.len())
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

fn applied_ops(events: &[log_capture_kit::CapturedEvent]) -> Vec<String> {
    events_with(events, "balloon_op_applied")
        .iter()
        .map(|e| e.field_str("op").unwrap().to_string())
        .collect()
}

#[test]
fn a_reset_is_kept_only_for_the_waiting_scope() {
    let mut s = Seat::new();
    s.mark_moved(0);
    s.mark_moved(1);
    s.wait(0);

    let (reset, events) = capture(|| s.reset());
    assert!(reset);
    assert_eq!((s.queued(0), s.queued(1)), (1, 0));
    assert_eq!((s.is_moved(0), s.is_moved(1)), (true, false));
    let deferred = events_with(&events, "balloon_op_deferred");
    assert_eq!(deferred.len(), 1);
    assert_eq!(deferred[0].level, tracing::Level::INFO);
    assert_eq!(deferred[0].field("scope"), Some("0"));
    let done = events_with(&events, "balloon_pos_reset");
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].field("scope"), Some("1"));

    s.settle(0);
    let ((), events) = capture(|| apply_waiting_ops(&mut s.world, SEAT));
    assert_eq!(s.queued(0), 0);
    assert!(!s.is_moved(0));
    assert_eq!(applied_ops(&events), ["balloon_pos_reset"]);
    let done = events_with(&events, "balloon_pos_reset");
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].field_str("trigger"), Some("menu"));
}

#[test]
fn a_reset_of_only_waiting_scopes_answers_that_it_worked() {
    let mut s = Seat::new();
    s.wait(0);
    s.wait(1);
    assert!(s.reset());
    assert_eq!((s.queued(0), s.queued(1)), (1, 1));
}

#[test]
fn a_reset_without_the_materials_is_not_kept() {
    let mut s = Seat::new();
    s.wait(0);
    s.world.take_first_seat_state::<DefaultPlacementBasis>();
    let (reset, events) = capture(|| s.reset());
    assert!(!reset);
    assert_eq!(s.queued(0), 0);
    let skipped = events_with(&events, "balloon_pos_reset_skipped");
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].field_str("reason"), Some("no_default_basis"));
}

#[test]
fn a_reset_and_a_command_are_applied_in_the_order_they_came() {
    type Step = fn(&mut Seat);
    let command: Step = |s| s.offset(0, abs(5, 6));
    let reset: Step = |s| assert!(s.reset());
    for (steps, want) in [
        ([command, reset], ["set,balloonoffset", "balloon_pos_reset"]),
        ([reset, command], ["balloon_pos_reset", "set,balloonoffset"]),
    ] {
        let mut s = Seat::new();
        s.mark_moved(0);
        s.wait(0);
        steps[0](&mut s);
        // 待ちが終わっても、先の操作が当たるまでは追い越さない。
        s.settle(0);
        steps[1](&mut s);
        assert_eq!(s.queued(0), 2, "{want:?}");
        assert!(s.is_moved(0), "{want:?}");
        assert_eq!(s.value(0).0, None, "{want:?}");

        let ((), events) = capture(|| apply_waiting_ops(&mut s.world, SEAT));
        assert_eq!(applied_ops(&events), want);
        assert!(!s.is_moved(0), "{want:?}");
        assert_eq!(s.value(0).0, Some(abs(5, 6)), "{want:?}");
    }
}

#[test]
fn a_reset_that_decides_the_side_again_waits_for_the_whole_seat() {
    type Prepare = fn(&mut Seat);
    let cases: [(&str, Prepare); 2] = [
        ("自動で据えた", |s| s.align(1, ScriptAlign::None)),
        (
            "ドラッグ中に自動へ替わり、側の控えがまだ古い",
            |s| {
                let b = s.balloon_window(1);
                s.world.entity_mut(b).insert(WindowDragging);
                s.align(1, ScriptAlign::None);
                s.world.entity_mut(b).remove::<WindowDragging>();
            },
        ),
    ];
    for (case, prepare) in cases {
        let mut s = Seat::new();
        prepare(&mut s);
        s.mark_moved(1);
        s.wait(0);
        assert!(s.reset(), "{case}");
        assert_eq!(s.queued(1), 1, "{case}");

        apply_waiting_ops(&mut s.world, SEAT);
        assert_eq!(s.queued(1), 1, "{case}: スコープ 0 が待っている");
        assert!(s.is_moved(1), "{case}");

        s.settle(0);
        apply_waiting_ops(&mut s.world, SEAT);
        assert_eq!(s.queued(1), 0, "{case}");
        assert!(!s.is_moved(1), "{case}");
    }
}

#[test]
fn the_standard_sizes_are_written_when_the_reset_comes() {
    let mut s = Seat::new();
    let c = s.char_window(0);
    s.wait(0);
    s.world.entity_mut(c).remove::<StandardSizes>();
    assert!(s.reset());
    assert_eq!(s.queued(0), 1);
    assert!(s.world.entity_mut(c).take::<StandardSizes>().is_some());

    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.queued(0), 0);
    assert!(!s.world.entity(c).contains::<StandardSizes>());
}

#[test]
fn a_face_is_kept_with_its_value_until_the_wait_ends() {
    let mut s = Seat::new();
    s.wait(0);
    let before = s.follow(0);

    let (kept, events) = capture(|| s.face(0, "20"));
    assert!(kept);
    assert_eq!((s.queued(0), s.queued(1)), (1, 0));
    assert_eq!(s.face_in_basis(0), None, "拡大率の相は前の面の値で解く");
    assert_eq!(s.follow(0), before);
    let deferred = events_with(&events, "balloon_op_deferred");
    assert_eq!(deferred.len(), 1);
    assert_eq!(deferred[0].level, tracing::Level::INFO);
    assert_eq!(
        deferred[0].field_str("op"),
        Some("balloon_face_windowposition")
    );

    s.settle(0);
    let ((), events) = capture(|| apply_waiting_ops(&mut s.world, SEAT));
    assert_eq!(s.queued(0), 0);
    assert_eq!(s.face_in_basis(0), Some(face_value("20")));
    assert_ne!(s.follow(0), before);
    assert_eq!(applied_ops(&events), ["balloon_face_windowposition"]);
}

#[test]
fn a_face_changed_and_changed_back_while_waiting_ends_at_the_first_one() {
    let mut s = Seat::new();
    s.face(0, "20");
    let first = s.follow(0);
    s.wait(0);
    s.face(0, "50");
    s.face(0, "20");
    assert_eq!(s.queued(0), 2);

    let c = s.char_window(0);
    s.world.entity_mut(c).insert(DPI::from_dpi(96, 96));
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.face_in_basis(0), Some(face_value("20")));
    assert_eq!(s.follow(0), first);
}

#[test]
fn a_repeated_face_does_not_grow_the_queue() {
    let mut s = Seat::new();
    s.face(0, "20");
    s.wait(0);
    for _ in 0..3 {
        assert!(s.face(0, "20"));
    }
    assert_eq!(s.queued(0), 1, "今と同じ値");
    s.offset(0, abs(5, 6));
    for _ in 0..3 {
        assert!(s.face(0, "50"));
    }
    assert_eq!(s.queued(0), 3, "替わった値");
}

#[test]
fn a_face_does_not_overtake_the_command_kept_before() {
    let mut s = Seat::new();
    s.wait(0);
    s.offset(0, abs(5, 6));
    s.settle(0);
    assert!(s.face(0, "20"));
    assert_eq!(s.queued(0), 2);
    assert_eq!(s.face_in_basis(0), None);

    let ((), events) = capture(|| apply_waiting_ops(&mut s.world, SEAT));
    assert_eq!(
        applied_ops(&events),
        ["set,balloonoffset", "balloon_face_windowposition"]
    );
}

#[test]
fn a_face_without_the_materials_is_not_kept() {
    let mut s = Seat::new();
    s.wait(0);
    s.world.take_first_seat_state::<DefaultPlacementBasis>();
    let (kept, events) = capture(|| s.face(0, "20"));
    assert!(!kept);
    assert_eq!(s.queued(0), 0);
    let skipped = events_with(&events, "balloon_face_windowposition_skipped");
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].field_str("reason"), Some("no_default_basis"));
}

#[test]
fn a_face_that_makes_the_side_automatic_waits_for_the_whole_seat() {
    for (face, waits) in [("20", true), ("bottom", false)] {
        let mut s = Seat::new();
        let c = s.char_window(1);
        s.world.entity_mut(c).remove::<ScriptBalloonPlacement>();
        s.world
            .first_seat_state_mut::<DefaultPlacementBasis>()
            .unwrap()
            .source = new_shell(&[("kero.balloon.alignment", "none")]);
        assert!(s.face(1, "center"));
        assert!(
            !s.world.get::<BalloonSettled>(c).unwrap().by_auto,
            "前提: 言葉の位置の間は、側は自動でない"
        );

        s.wait(0);
        s.face(1, face);
        assert_eq!(s.queued(1), usize::from(waits), "{face}");
        apply_waiting_ops(&mut s.world, SEAT);
        assert_eq!(s.queued(1), usize::from(waits), "{face}: 0 が待っている");

        s.settle(0);
        apply_waiting_ops(&mut s.world, SEAT);
        assert_eq!(s.queued(1), 0, "{face}");
        assert_eq!(s.face_in_basis(1), Some(face_value(face)), "{face}");
    }
}

#[test]
fn the_standard_sizes_are_written_when_a_new_face_comes_to_an_unmoved_balloon() {
    type Prepare = fn(&mut Seat);
    let cases: [(&str, Prepare, &str, bool); 4] = [
        ("動かしていない", |_| {}, "50", true),
        ("前と同じ値", |_| {}, "20", false),
        ("動かした", |s| s.mark_moved(0), "50", false),
        (
            "動かした後に初期化を預けた",
            |s| {
                s.mark_moved(0);
                s.wait(0);
                assert!(s.reset());
            },
            "50",
            true,
        ),
    ];
    for (case, prepare, face, written) in cases {
        let mut s = Seat::new();
        let c = s.char_window(0);
        s.face(0, "20");
        prepare(&mut s);
        s.wait(0);
        s.world.entity_mut(c).remove::<StandardSizes>();
        s.face(0, face);
        let sizes = s.world.entity_mut(c).take::<StandardSizes>();
        assert_eq!(sizes.is_some(), written, "{case}");

        s.settle(0);
        apply_waiting_ops(&mut s.world, SEAT);
        assert_eq!(s.queued(0), 0, "{case}");
        assert!(!s.world.entity(c).contains::<StandardSizes>(), "{case}");
    }
}

#[test]
fn a_face_that_does_not_wait_writes_the_standard_sizes_only_for_an_unmoved_balloon() {
    for moved in [false, true] {
        let mut s = Seat::new();
        let c = s.char_window(0);
        s.face(0, "20");
        if moved {
            s.mark_moved(0);
        }
        s.world.entity_mut(c).remove::<StandardSizes>();
        s.face(0, "50");
        assert_eq!(s.queued(0), 0, "待っていない");
        let written = s.world.entity(c).contains::<StandardSizes>();
        assert_eq!(written, !moved, "動かした {moved}");
    }
}

#[test]
fn swapping_the_author_dpi_returns_the_old_one_and_clears_the_face_values() {
    let mut s = Seat::new();
    s.face(0, "20");
    assert_eq!(s.swap(96), None);
    assert_eq!(s.face_in_basis(0), Some(face_value("20")));

    assert_eq!(s.swap(192), Some(96));
    assert_eq!(s.face_in_basis(0), None);
    let basis = s.world.first_seat_state::<DefaultPlacementBasis>().unwrap();
    assert_eq!(basis.balloon.author_dpi, 192);
    assert_eq!(s.before_swap(0), None, "待つ窓が無ければ写しを控えない");
}

#[test]
fn the_oldest_basis_is_kept_until_the_wait_ends_even_without_a_queue() {
    let mut s = Seat::new();
    s.face(0, "20");
    s.wait(0);
    s.swap(192);
    s.swap(144);
    let oldest = Some((96, Some(face_value("20"))));
    assert_eq!(s.before_swap(0), oldest);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.before_swap(0), oldest, "まだ待っている");

    s.settle(0);
    assert_eq!(s.queued(0), 0, "前提: 列は無い");
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.before_swap(0), None);
}

#[test]
fn a_scope_placed_without_waiting_drops_the_old_basis() {
    let mut s = Seat::new();
    s.wait(0);
    s.swap(192);
    s.face(0, "20");
    s.face(1, "20");
    assert_eq!(s.queued(0), 1);
    assert!(s.before_swap(0).is_some());
    assert_eq!(s.queued(1), 0, "前提: 左右を決めたスコープは待たない");
    assert_eq!(s.before_swap(1), None);
}

#[test]
fn a_command_or_a_reset_placed_without_waiting_drops_the_old_basis() {
    let acts: [(&str, fn(&mut Seat)); 2] = [
        ("命令", |s| s.align(1, ScriptAlign::Right)),
        ("初期化", |s| {
            s.reset();
        }),
    ];
    for (name, act) in acts {
        let mut s = Seat::new();
        s.wait(0);
        s.swap(192);
        assert!(s.before_swap(1).is_some(), "{name}: 前提");
        act(&mut s);
        assert_eq!(s.queued(1), 0, "{name}: 前提: 待たない");
        assert_eq!(s.before_swap(1), None, "{name}");
        assert!(s.before_swap(0).is_some(), "{name}: 待つスコープには残る");
    }
}

#[test]
fn a_scope_whose_side_is_automatic_keeps_the_old_basis_until_the_whole_seat_ends() {
    let mut s = Seat::new();
    s.align(1, ScriptAlign::None);
    s.wait(0);
    s.swap(192);
    s.face(1, "20");
    assert_eq!(s.queued(1), 1);
    apply_waiting_ops(&mut s.world, SEAT);
    assert!(s.before_swap(1).is_some());

    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.queued(1), 0);
    assert_eq!(s.before_swap(1), None);
    assert_eq!(s.face_in_basis(1), Some(face_value("20")));
}

#[test]
fn a_queue_left_after_the_wait_still_keeps_the_old_basis() {
    let mut s = Seat::new();
    s.wait(0);
    s.offset(0, abs(5, 6));
    s.settle(0);
    s.swap(192);
    assert_eq!(s.before_swap(0), Some((96, None)));
    assert_eq!(s.before_swap(1), None);
}

const TOP: &[(&str, &str)] = &[("seriko.alignmenttodesktop", "top")];

#[test]
fn a_shell_switch_keeps_only_the_balloon_of_the_waiting_scope() {
    let mut s = Seat::new();
    s.wait(0);
    let before = s.follow(0);

    let ((), events) = capture(|| s.shell(TOP, Some((-50, 60))));
    assert_eq!((s.queued(0), s.queued(1)), (1, 0));
    assert_eq!((s.anchor(0), s.anchor(1)), (Anchor::Top, Anchor::Top));
    assert_eq!(s.follow(0), before);
    assert!(!s.is_moved(0));
    assert!(s.is_moved(1), "待っていないスコープはその場で記憶に戻す");
    assert_eq!(s.follow(1).offset(), PointPx { x: -50, y: 60 });
    assert_eq!(
        s.queued_shifts(0),
        [[Axis::X, Axis::Y].map(|axis| PersistKey::BalloonOffset { scope: 0, axis })],
        "そのスコープの鍵だけを持つ"
    );
    let deferred = events_with(&events, "balloon_op_deferred");
    assert_eq!(deferred.len(), 1);
    assert_eq!(deferred[0].field_str("op"), Some("shell_switch"));

    s.settle(0);
    let ((), events) = capture(|| apply_waiting_ops(&mut s.world, SEAT));
    assert_eq!(applied_ops(&events), ["shell_switch"]);
    assert_eq!(s.queued(0), 0);
    assert!(s.is_moved(0));
}

#[test]
fn a_kept_reset_takes_the_remembered_shift_out_of_a_shell_switch() {
    let shifts = |s: &Seat, scope| {
        let mut counts = s.queued_shifts(scope).into_iter().map(|keys| keys.len());
        (counts.next(), counts.next())
    };
    let mut s = Seat::new();
    s.wait(0);
    s.shell(&[], Some((-50, 60)));
    assert_eq!(shifts(&s, 0), (Some(2), None));
    assert!(s.reset());
    assert_eq!(shifts(&s, 0), (Some(0), None), "先に預けた分から外す");
    s.shell(&[], Some((-50, 60)));
    assert_eq!(
        shifts(&s, 0),
        (Some(0), Some(0)),
        "後から届いた分も重ねない"
    );

    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);
    assert!(!s.is_moved(0));

    s.shell(&[], Some((-50, 60)));
    assert!(s.is_moved(0), "初期化の列が空いた後の切り替えは記憶を使う");
}

#[test]
fn a_shell_switch_keeps_the_basis_the_balloon_was_placed_by() {
    let mut s = Seat::new();
    s.wait(0);
    s.shell(&[("sakura.balloon.offsetx", "77")], None);
    let source_of = |s: &Seat, scope| {
        let BasisBeforeSwap(before) = s.world.get(s.char_window(scope))?;
        Some(before.source.shell_kv["sakura.balloon.offsetx"].clone())
    };
    assert_eq!(source_of(&s, 0).as_deref(), Some("30"));
    assert_eq!(source_of(&s, 1), None);

    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(source_of(&s, 0), None);
}

#[test]
fn a_shell_switch_without_waiting_drops_the_old_basis() {
    let mut s = Seat::new();
    s.wait(0);
    s.swap(192);
    assert!(s.before_swap(1).is_some(), "前提");
    s.shell(&[], None);
    assert_eq!(s.queued(1), 0);
    assert_eq!(s.before_swap(1), None);
    assert!(s.before_swap(0).is_some());
}

#[test]
fn a_shell_switch_does_not_overtake_the_ones_kept_after_the_wait_ended() {
    let mut s = Seat::new();
    s.wait(0);
    s.align(0, ScriptAlign::Right);
    s.settle(0);
    s.shell(&[], None);
    assert_eq!(s.queued(0), 2);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.queued(0), 0);
}

#[test]
fn a_shell_switch_that_makes_the_side_automatic_waits_for_the_whole_seat() {
    let mut s = Seat::new();
    let c = s.char_window(1);
    s.world.entity_mut(c).remove::<ScriptBalloonPlacement>();
    s.wait(0);
    s.shell(&[("kero.balloon.alignment", "none")], None);
    assert_eq!(s.queued(1), 1);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.queued(1), 1, "スコープ 0 が待っている");
    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.queued(1), 0);
    assert!(s.world.get::<BalloonSettled>(c).unwrap().by_auto);
}

#[test]
fn the_standard_sizes_are_written_when_the_shell_switch_comes() {
    let mut s = Seat::new();
    let c = s.char_window(0);
    s.wait(0);
    s.world.entity_mut(c).remove::<StandardSizes>();
    s.shell(&[], None);
    assert!(s.world.entity_mut(c).take::<StandardSizes>().is_some());

    s.settle(0);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.queued(0), 0);
    assert!(!s.world.entity(c).contains::<StandardSizes>());
}

#[test]
fn a_face_after_a_kept_shell_switch_writes_the_standard_sizes_as_if_it_were_placed() {
    for (moved, saved, written) in [(true, None, true), (false, Some((-50, 60)), false)] {
        let mut s = Seat::new();
        let c = s.char_window(0);
        if moved {
            s.mark_moved(0);
        }
        s.wait(0);
        s.shell(&[], saved);
        s.world.entity_mut(c).remove::<StandardSizes>();
        s.face(0, "50");
        let sizes = s.world.entity(c).contains::<StandardSizes>();
        assert_eq!(sizes, written, "動かした {moved} {saved:?}");
    }
}

#[path = "waiting_balloon_ops_sequence_tests.rs"]
mod sequence;

#[path = "waiting_balloon_ops_drag_tests.rs"]
mod drag;
