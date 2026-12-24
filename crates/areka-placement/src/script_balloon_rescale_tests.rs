//! 拡大率の変わりで台本のバルーンを組み直す部品の決定論テスト（窓の処理は手で真似る）。

use std::collections::BTreeSet;

use areka_emo_present::DisplayZoom;
use bevy_ecs::entity::Entity;
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::drag::{DragConfig, WindowDragging};
use wintf::ecs::{DPI, SizeI, WindowPos};

use super::*;
use crate::display_scaling::DisplayScaling;
use crate::display_scaling::char_window_zoom;
use crate::face_windowposition::{BalloonUserMoved, mark_user_moved};
use crate::follow::{BalloonFollow, OffsetRescale, rescale_follow_offset};
use crate::layout_basis::note_settled_dpi;
use crate::reseed::BalloonPlacementInputs;
use crate::reseed::test_support::{booted_world, new_shell, position_of};
use crate::reset_pos::DefaultPlacementBasis;
use crate::script_balloon::{ScriptAlign, apply_script_balloon_align, resettle_script_balloons};
use crate::seat_windows::SeatStateForTest as _;
use crate::shared_test_support::{events_with, one_event_with};
use crate::spawn::{BalloonKeywordBase, GhostWindows};

const SEAT: GhostSeatId = GhostSeatId::FIRST;
/// 100% でのキャラクターとバルーンの大きさ。
const CHAR: (i32, i32) = (400, 400);
const BALLOON: (i32, i32) = (300, 200);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Char,
    Balloon,
}
use Part::{Balloon, Char};

const BOTH: [Part; 2] = [Char, Balloon];

struct Seat {
    world: World,
    windows: GhostWindows,
}

fn at(size: (i32, i32), dpi: u16) -> (i32, i32) {
    let px = |v: i32| (v * i32::from(dpi) + 48) / 96;
    (px(size.0), px(size.1))
}

impl Seat {
    /// 作者のずらしが 0 の 2 スコープを、拡大率 `dpi` に落ち着かせた席（台本の値はまだ無い）。
    fn new(dpi: u16) -> Self {
        let (mut world, windows) = booted_world(dpi);
        world.put_first_seat_state(DefaultPlacementBasis {
            source: new_shell(&[
                ("sakura.balloon.alignment", "left"),
                ("sakura.balloon.offsetx", "0"),
                ("sakura.balloon.offsety", "0"),
                ("kero.balloon.offsetx", "0"),
                ("kero.balloon.offsety", "0"),
            ]),
            balloon: BalloonPlacementInputs {
                author_dpi: 96,
                windowpositions: Default::default(),
            },
            shiori_kv: Default::default(),
        });
        let mut seat = Seat { world, windows };
        for scope in [0, 1] {
            for (part, size) in [(Char, CHAR), (Balloon, BALLOON)] {
                seat.set_size(scope, part, at(size, dpi));
                let window = seat.window(scope, part);
                note_settled_dpi(&mut seat.world, window);
            }
        }
        seat
    }

    /// 台本がスコープ 0 のバルーンを `align` に置き、利用者が `shift` だけ動かした席。
    fn placed(dpi: u16, align: ScriptAlign, shift: Option<(i32, i32)>) -> Self {
        let mut seat = Seat::new(dpi);
        seat.align(0, align, true);
        if let Some(shift) = shift {
            seat.user_moves(0, shift);
        }
        seat
    }

    fn window(&self, scope: usize, part: Part) -> Entity {
        match part {
            Char => self.windows.char_window(scope),
            Balloon => self.windows.balloon_window(scope),
        }
        .expect("窓")
    }

    fn set_size(&mut self, scope: usize, part: Part, (w, h): (i32, i32)) {
        let window = self.window(scope, part);
        self.world.get_mut::<WindowPos>(window).unwrap().size = Some(SizeI::new(w, h));
    }

    fn align(&mut self, scope: u32, align: ScriptAlign, landed: bool) {
        assert!(apply_script_balloon_align(
            &mut self.world,
            SEAT,
            scope,
            align,
            landed
        ));
    }

    fn follow(&self, scope: usize) -> BalloonFollow {
        *self
            .world
            .get::<BalloonFollow>(self.window(scope, Char))
            .unwrap()
    }

    fn offset(&self, scope: usize) -> (i32, i32) {
        let offset = self.follow(scope).offset();
        (offset.x, offset.y)
    }

    /// 利用者がバルーンを今の位置から `shift` だけ動かす。
    fn user_moves(&mut self, scope: usize, shift: (i32, i32)) {
        let c = self.window(scope, Char);
        let mut follow = self.follow(scope);
        let base = follow.base();
        let offset = PointPx {
            x: follow.offset().x + shift.0,
            y: follow.offset().y + shift.1,
        };
        follow.reestablish(offset, base.dpi.expect("係留ずみ"), base.zoom);
        self.world.entity_mut(c).insert(follow);
        mark_user_moved(&mut self.world, c);
    }

    /// 前の材料を控えてから `change` で窓を変え、組み直す。
    fn around(&mut self, proceed: usize, change: impl FnOnce(&mut Self)) {
        let shifts = capture_script_shifts(&self.world, SEAT, &BTreeSet::from([proceed]));
        change(self);
        rebuild_script_balloons(&mut self.world, SEAT, shifts, PlacementRoute::DpiReproject);
    }

    /// スコープ 0 の `parts` の窓を拡大率 `dpi` へ移す。
    fn move_to(&mut self, dpi: u16, parts: &[Part]) {
        for &part in parts {
            let window = self.window(0, part);
            self.world
                .entity_mut(window)
                .insert(DPI::from_dpi(dpi, dpi));
        }
        self.around(0, |seat| {
            for &part in parts {
                let window = seat.window(0, part);
                note_settled_dpi(&mut seat.world, window);
                match part {
                    Char => {
                        seat.scale_follow(dpi);
                        // キーワードの材料は、キャラクターの最初の大きさの変わりが使い切る。
                        seat.world.entity_mut(window).remove::<BalloonKeywordBase>();
                        seat.set_size(0, Char, at(CHAR, dpi));
                    }
                    Balloon => seat.set_size(0, Balloon, at(BALLOON, dpi)),
                }
            }
        });
    }

    fn scale_follow(&mut self, dpi: u16) {
        let c = self.window(0, Char);
        let base = self.follow(0).base();
        let zoom = char_window_zoom(&self.world, c);
        let offset = match rescale_follow_offset(&base, DPI::from_dpi(dpi, dpi), zoom) {
            OffsetRescale::Rescaled { offset, .. } => offset,
            OffsetRescale::Unchanged => base.offset,
            other => panic!("比を掛けられる: {other:?}"),
        };
        self.world
            .get_mut::<BalloonFollow>(c)
            .unwrap()
            .apply_rescaled(offset);
    }
}

fn skipped(events: &[CapturedEvent]) -> &CapturedEvent {
    one_event_with(events, "script_balloon_reanchor_skipped")
}

/// 100% → 150% の後の (両方・バルーンだけ・キャラクターだけ) の標準の位置。
fn standards() -> [(ScriptAlign, [(i32, i32); 3]); 4] {
    [
        (ScriptAlign::Left, [(-450, 0), (-450, 0), (-300, 0)]),
        (ScriptAlign::Right, [(600, 0), (400, 0), (600, 0)]),
        (ScriptAlign::Center, [(75, -300), (-25, -300), (150, -200)]),
        (ScriptAlign::Bottom, [(75, 600), (-25, 400), (150, 600)]),
    ]
}

#[test]
fn moved_balloon_sits_at_the_new_standard_plus_the_scaled_shift() {
    for (shift, scaled) in [
        ((10, 7), (15, 11)),
        ((-10, -7), (-15, -11)),
        ((0, 0), (0, 0)),
    ] {
        for (align, [both, balloon, char]) in standards() {
            for (parts, standard, added) in [
                (&BOTH[..], both, scaled),
                (&[Balloon][..], balloon, shift),
                (&[Char][..], char, scaled),
            ] {
                let mut seat = Seat::placed(96, align.clone(), Some(shift));

                seat.move_to(144, parts);

                let want = (standard.0 + added.0, standard.1 + added.1);
                let case = format!("{align:?} {shift:?} {parts:?}");
                assert_eq!(seat.offset(0), want, "{case}");
                let c = seat.window(0, Char);
                assert!(seat.world.entity(c).contains::<BalloonUserMoved>());
                let base = seat.follow(0).base();
                let dpi = if parts.contains(&Char) { 144 } else { 96 };
                assert_eq!((base.offset.x, base.offset.y), want, "{case}");
                assert_eq!(base.dpi, Some(DPI::from_dpi(dpi, dpi)), "{case}");
            }
        }
    }
}

#[test]
fn untouched_balloon_sits_at_the_new_standard() {
    for (align, [both, balloon, char]) in standards() {
        for (parts, standard) in [
            (&BOTH[..], both),
            (&[Balloon][..], balloon),
            (&[Char][..], char),
        ] {
            let mut seat = Seat::placed(96, align.clone(), None);

            seat.move_to(144, parts);

            assert_eq!(seat.offset(0), standard, "{align:?} {parts:?}");
            let c = seat.window(0, Char);
            assert!(!seat.world.entity(c).contains::<BalloonUserMoved>());
        }
    }
}

#[test]
fn windows_moved_in_separate_frames_end_at_the_same_place() {
    for order in [[Char, Balloon], [Balloon, Char]] {
        let mut seat = Seat::placed(96, ScriptAlign::Center, Some((10, 7)));
        for part in order {
            seat.move_to(144, &[part]);
        }
        assert_eq!(seat.offset(0), (90, -289), "{order:?}");
    }
}

#[test]
fn rebuilt_balloon_window_is_placed_beside_the_character() {
    let mut seat = Seat::placed(96, ScriptAlign::Left, Some((10, 0)));

    seat.move_to(144, &BOTH);

    let (c, b) = (seat.window(0, Char), seat.window(0, Balloon));
    let (c, b) = (position_of(&seat.world, c), position_of(&seat.world, b));
    assert_eq!((b.x - c.x, b.y - c.y), (-435, 0));
}

#[test]
fn round_trips_return_to_the_first_position() {
    for (start, stops, shift) in [
        (384, &[96, 384][..], (2, -2)),
        (240, &[96, 144, 240][..], (4, -1)),
    ] {
        for align in [ScriptAlign::Left, ScriptAlign::Center] {
            let mut seat = Seat::placed(start, align.clone(), Some(shift));
            let first = seat.offset(0);
            for lap in 0..5 {
                for &dpi in stops {
                    seat.move_to(dpi, &BOTH);
                }
                assert_eq!(seat.offset(0), first, "{align:?} {stops:?} {lap} 周目");
            }
        }
    }
}

#[test]
fn shift_decided_again_replaces_the_unrounded_one() {
    // 動かし直して、直前に足したずらしと違う値になった。
    let mut seat = Seat::placed(384, ScriptAlign::Left, Some((2, 0)));
    seat.move_to(96, &BOTH);
    seat.user_moves(0, (2, 0));
    seat.move_to(384, &BOTH);
    assert_eq!(seat.offset(0), (-1200 + 12, 0));

    // 値は同じ 1 でも、決めた拡大率が違う。
    let mut seat = Seat::placed(384, ScriptAlign::Left, Some((3, 0)));
    seat.move_to(96, &BOTH);
    let b = seat.window(0, Balloon);
    seat.world.entity_mut(b).insert(WindowDragging);
    seat.move_to(192, &BOTH);
    seat.world.entity_mut(b).remove::<WindowDragging>();
    let released = PointPx { x: -600 + 1, y: 0 };
    let c = seat.window(0, Char);
    seat.world.get_mut::<BalloonFollow>(c).unwrap().reestablish(
        released,
        DPI::from_dpi(192, 192),
        DisplayZoom::FULL,
    );
    seat.move_to(384, &BOTH);
    assert_eq!(seat.offset(0), (-1200 + 2, 0));

    // 値は同じ 1 でも、決めた表示倍率が違う（控えを使うと 2 の 2 倍の 4 になる）。
    let mut seat = Seat::placed(144, ScriptAlign::Left, Some((2, 0)));
    seat.move_to(96, &BOTH);
    assert_eq!(seat.offset(0), (-300 + 1, 0));
    seat.world.put_first_seat_state(DisplayScaling {
        shell: DisplayZoom::new(200).unwrap(),
        ..DisplayScaling::default()
    });
    seat.move_to(144, &BOTH);
    assert_eq!(seat.offset(0), (-450 + 2, 0));
}

#[test]
fn keyword_base_returns_only_where_it_was_waiting() {
    for waiting in [true, false] {
        let mut seat = Seat::placed(96, ScriptAlign::Center, None);
        let c = seat.window(0, Char);
        assert!(seat.world.entity(c).contains::<BalloonKeywordBase>());
        if !waiting {
            seat.world.entity_mut(c).remove::<BalloonKeywordBase>();
        }

        seat.move_to(144, &BOTH);

        assert_eq!(seat.offset(0), (75, -300));
        assert_eq!(
            seat.world.entity(c).contains::<BalloonKeywordBase>(),
            waiting
        );
    }
}

#[test]
fn balloon_waiting_to_land_adds_only_the_size_difference_afterwards() {
    let mut seat = Seat::placed(96, ScriptAlign::Left, Some((10, 0)));
    seat.align(0, ScriptAlign::Right, false);
    seat.move_to(144, &BOTH);
    assert_eq!(seat.offset(0), (615, 0));

    seat.set_size(0, Char, (700, 600));
    resettle_script_balloons(&mut seat.world, SEAT, &|scope| scope == 0);

    assert_eq!(seat.offset(0), (715, 0));
}

#[test]
fn dragged_balloon_is_left_alone_but_a_held_drag_is_not() {
    for held in [false, true] {
        let mut seat = Seat::placed(96, ScriptAlign::Left, Some((10, 0)));
        let b = seat.window(0, Balloon);
        seat.world.entity_mut(b).insert(WindowDragging);
        if held {
            seat.world.get_mut::<DragConfig>(b).unwrap().move_window = false;
        }

        let (_, events) = capture(|| seat.move_to(144, &[Char]));

        if held {
            assert_eq!(seat.offset(0), (-285, 0));
        } else {
            assert_eq!(seat.offset(0), (-435, 0), "比だけの値");
            assert_eq!(
                skipped(&events).field_str("reason"),
                Some("balloon_dragging")
            );
        }
    }
}

#[test]
fn balloon_without_script_value_keeps_the_ratio_only_position() {
    let mut seat = Seat::new(96);
    let c = seat.window(0, Char);
    assert_eq!(seat.offset(0), (-223, 0), "起動の配置のまま");

    let (_, events) = capture(|| seat.move_to(144, &BOTH));

    assert_eq!(seat.offset(0), (-335, 0));
    assert!(!seat.world.entity(c).contains::<BalloonUserMoved>());
    assert_eq!(events_with(&events, "script_balloon_reanchored").len(), 0);
}

#[test]
fn other_scope_is_placed_again_only_when_its_untouched_standard_changed() {
    // スコープ 0 が広がると、左右が自動のスコープ 1 の標準は左（-300）から右（400）へ替わる。
    let widen = |seat: &mut Seat| {
        seat.around(0, |seat| seat.set_size(0, Char, (1800, 400)));
    };

    let mut seat = Seat::new(96);
    seat.align(1, ScriptAlign::None, true);
    assert_eq!(seat.offset(1), (-300, 0));
    let (_, events) = capture(|| seat.around(0, |_| {}));
    assert_eq!(events_with(&events, "script_balloon_reanchored").len(), 0);
    widen(&mut seat);
    assert_eq!(seat.offset(1), (400, 0));

    let mut seat = Seat::new(96);
    seat.align(1, ScriptAlign::None, true);
    seat.user_moves(1, (10, 0));
    widen(&mut seat);
    assert_eq!(seat.offset(1), (-290, 0), "利用者が動かした");

    let mut seat = Seat::new(96);
    seat.align(1, ScriptAlign::None, true);
    let b = seat.window(1, Balloon);
    seat.world.entity_mut(b).insert(WindowDragging);
    widen(&mut seat);
    assert_eq!(seat.offset(1), (-300, 0), "ドラッグの最中");
}

/// 自分の窓が進んでも拡大率と大きさが変わらなかったスコープ。
#[test]
fn proceeding_scope_without_a_change_of_its_own_follows_its_changed_standard() {
    let widen = |seat: &mut Seat| {
        seat.around(1, |seat| seat.set_size(0, Char, (1800, 400)));
    };

    let mut seat = Seat::new(96);
    seat.align(1, ScriptAlign::None, true);
    assert_eq!(seat.offset(1), (-300, 0));
    widen(&mut seat);
    assert_eq!(seat.offset(1), (400, 0));

    let mut seat = Seat::new(96);
    seat.align(1, ScriptAlign::None, true);
    seat.user_moves(1, (10, 0));
    widen(&mut seat);
    assert_eq!(seat.offset(1), (-290, 0), "利用者が動かした");
}

#[test]
fn unsolvable_standard_warns_and_keeps_the_ratio_only_position() {
    let basis_gone_before = capture(|| {
        let mut seat = Seat::placed(96, ScriptAlign::Left, Some((10, 0)));
        seat.world
            .take_first_seat_state::<DefaultPlacementBasis>()
            .unwrap();
        seat.move_to(144, &[Char]);
        seat.offset(0)
    });
    let basis_gone_after = capture(|| {
        let mut seat = Seat::placed(96, ScriptAlign::Left, Some((10, 0)));
        seat.around(0, |seat| {
            seat.world
                .take_first_seat_state::<DefaultPlacementBasis>()
                .unwrap();
            seat.scale_follow(144);
        });
        seat.offset(0)
    });

    for (offset, events) in [basis_gone_before, basis_gone_after] {
        assert_eq!(offset, (-435, 0));
        let warn = skipped(&events);
        assert_eq!(warn.level, tracing::Level::WARN);
        assert_eq!(warn.field_str("reason"), Some("no_default_basis"));
    }
}

#[test]
fn rebuild_is_recorded_with_the_sizes_and_the_dpi_on_both_sides() {
    let mut seat = Seat::placed(96, ScriptAlign::Left, Some((10, 0)));

    let (_, events) = capture(|| seat.move_to(144, &BOTH));

    let log = one_event_with(&events, "script_balloon_reanchored");
    assert_eq!(log.level, tracing::Level::INFO);
    for (name, value) in [
        ("before_w", "300"),
        ("before_h", "200"),
        ("after_w", "450"),
        ("after_h", "300"),
        ("before_dpi", "96"),
        ("after_dpi", "144"),
        ("user_moved", "true"),
    ] {
        assert_eq!(log.field(name), Some(value), "{name}");
    }
}
