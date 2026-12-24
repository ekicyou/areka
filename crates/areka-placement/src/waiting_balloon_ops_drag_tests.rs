//! 拡大率の処理を待つ間に、操作を預けたバルーンを利用者がドラッグする場面の決定論テスト。

use std::collections::BTreeMap;

use wintf::ecs::drag::DragConfig;
use wintf::ecs::pointer::Phase;
use wintf::ecs::{Point, WindowPos};

use super::*;
use crate::follow::test_support::{drag_end_event_at, drag_event};
use crate::follow::{on_balloon_drag, on_balloon_drag_end};
use crate::persist::finalize_save_tests::Store;
use crate::reseed::test_support::position_of;
use crate::script_balloon::ScriptBalloonUnsettled;
use crate::spawn::BalloonLimit;

type Op = (&'static str, fn(&mut Seat));

/// 利用者がバルーンを離す、キャラクターの左上からの位置。
const RELEASED: PointPx = PointPx { x: -123, y: 45 };

const AT_LEFT_EDGE: &[(&str, &str)] = &[
    ("sakura.balloon.alignment", "none"),
    ("sakura.defaultx", "10"),
];
const AT_RIGHT_EDGE: &[(&str, &str)] = &[
    ("sakura.balloon.alignment", "none"),
    ("sakura.defaultx", "3000"),
];

const OPS: [Op; 11] = [
    ("ずらし", |s| s.offset(0, abs(5, 6))),
    ("右", |s| s.align(0, ScriptAlign::Right)),
    ("自動", |s| s.align(0, ScriptAlign::None)),
    ("着地の前の center", |s| {
        assert!(apply_script_balloon_align(
            &mut s.world,
            SEAT,
            0,
            ScriptAlign::Center,
            false
        ));
    }),
    ("初期化", |s| assert!(s.reset())),
    ("画面の外を許す面", |s| {
        let raw = WindowPositionRaw::new(Some("50".to_string()), Some("0".to_string()));
        let wp = (WindowPosition::new(Some(50), None), raw);
        apply_face_windowposition(&mut s.world, SEAT, 0, wp);
    }),
    ("center の面", |s| {
        s.face(0, "center");
    }),
    ("左端の自動のシェル", |s| {
        s.shell(AT_LEFT_EDGE, None)
    }),
    ("右端の自動のシェル", |s| {
        s.shell(AT_RIGHT_EDGE, None)
    }),
    ("左端の自動のシェルと記憶", |s| {
        s.shell(AT_LEFT_EDGE, Some((-50, 60)));
    }),
    ("作者の DPI の違うバルーン", |s| {
        s.swap(if s.author_dpi() == 96 { 192 } else { 96 });
        s.face(0, "40");
    }),
];

impl Seat {
    fn author_dpi(&self) -> u16 {
        let basis = self.world.first_seat_state::<DefaultPlacementBasis>();
        basis.unwrap().balloon.author_dpi
    }

    fn set_char_dpi(&mut self, dpi: u16) {
        let c = self.char_window(0);
        self.world.entity_mut(c).insert(DPI::from_dpi(dpi, dpi));
    }

    /// 利用者がバルーンを掴み、キャラクターの左上から `RELEASED` の所へ動かす（知らせはまだ届かない）。
    fn hold(&mut self) {
        let (c, b) = (self.char_window(0), self.balloon_window(0));
        let at = position_of(&self.world, c);
        self.world.entity_mut(b).insert(WindowDragging);
        self.world.get_mut::<WindowPos>(b).unwrap().position =
            Some(Point::new(at.x + RELEASED.x, at.y + RELEASED.y));
    }

    fn notify_drag(&mut self) {
        let b = self.balloon_window(0);
        on_balloon_drag(&mut self.world, b, b, &Phase::Bubble(drag_event(b)));
    }

    fn release(&mut self, cancelled: bool) {
        let b = self.balloon_window(0);
        let mut ev = drag_end_event_at(b, (0, 0));
        ev.cancelled = cancelled;
        on_balloon_drag_end(&mut self.world, b, b, &Phase::Bubble(ev));
        self.world.entity_mut(b).remove::<WindowDragging>();
    }

    /// ドラッグの後に残る席の状態（席の材料・台本の値・追従の値・印と控え）。
    fn left_behind(&self) -> (DefaultPlacementBasis, String) {
        let (c, b) = (self.char_window(0), self.balloon_window(0));
        let basis = self.world.first_seat_state::<DefaultPlacementBasis>();
        let rest = format!(
            "{:?} {:?} {:?} {:?} {:?} {}",
            self.world.get::<ScriptBalloonPlacement>(c),
            self.follow(0),
            self.world.get::<BalloonSettled>(c),
            self.world.get::<ScriptBalloonUnsettled>(c),
            self.world.get::<BalloonLimit>(b),
            self.is_moved(0),
        );
        (basis.unwrap().clone(), rest)
    }
}

/// 1 つの席に `ops` を届け、バルーンを掴んで離した後の状態と記憶。
///
/// `waits` なら、操作が届いてから離すまで拡大率の処理を待たせる。
fn drag_after(
    store: &Store,
    (scripted, moved): (bool, bool),
    ops: &[fn(&mut Seat)],
    notified: bool,
    waits: bool,
) -> (
    (DefaultPlacementBasis, String),
    BTreeMap<String, String>,
    Seat,
) {
    let mut s = Seat::new();
    store.wire(&mut s.world);
    if !scripted {
        let c = s.char_window(0);
        s.world.entity_mut(c).remove::<ScriptBalloonPlacement>();
    }
    if moved {
        s.mark_moved(0);
    }
    if waits {
        s.wait(0);
    }
    for op in ops {
        op(&mut s);
    }
    assert_eq!(s.queued(0) > 0, waits, "前提: 待つ間だけ預ける");
    s.hold();
    if notified {
        s.notify_drag();
        assert_eq!(s.queued(0), 0, "基準を書く前に列を空にする");
    }
    s.release(false);
    let saved = store.load();
    let saved = saved.into_iter().map(|(k, v)| (format!("{k:?}"), v));
    let saved = saved.collect();
    (s.left_behind(), saved, s)
}

/// 待ちの間に預けた操作は、待たずに当ててから同じ所で離した席と、同じ値・側・指定・記憶を残す。
#[test]
fn operations_kept_before_a_drag_leave_what_they_would_without_the_wait() {
    let store = Store::new();
    let mut wrong = Vec::new();
    let starts = [(true, false), (true, true), (false, false), (false, true)];
    for (at, start) in starts.into_iter().enumerate() {
        for (i, (first_name, first)) in OPS.into_iter().enumerate() {
            for (j, (second_name, second)) in OPS.into_iter().enumerate() {
                // どの組も、知らせの後に離す席と、知らせの無いまま離す席の両方で見る。
                let notified = (at + i + j) % 2 == 0;
                let ops = [first, second];
                let (kept, kept_memory, s) = drag_after(&store, start, &ops, notified, true);
                let (direct, memory, _) = drag_after(&store, start, &ops, notified, false);
                let case = format!(
                    "台本・動かした {start:?} 知らせ {notified} {first_name} → {second_name}"
                );
                assert_eq!(s.queued(0), 0, "{case}");
                assert_eq!(s.before_swap(0), None, "{case}");
                assert_eq!(s.follow(0).offset(), RELEASED, "{case}");
                if kept != direct || kept_memory != memory {
                    let (kept, direct) = (kept.1, direct.1);
                    wrong.push(format!(
                        "{case}\n  {kept} {kept_memory:?}\n  {direct} {memory:?}"
                    ));
                }
            }
        }
    }
    store.finish();
    assert!(wrong.is_empty(), "{} 件\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_side_is_the_one_decided_by_the_materials_each_operation_came_to() {
    let store = Store::new();
    let side_after = |ops: &[fn(&mut Seat)]| {
        let (_, _, s) = drag_after(&store, (true, true), ops, true, true);
        *s.world.get::<BalloonSettled>(s.char_window(0)).unwrap()
    };
    // 記憶から戻したバルーンは、動かしたバルーンとして側を保つ。
    let to_left: fn(&mut Seat) = |s| s.shell(AT_LEFT_EDGE, Some((-50, 60)));
    let to_right: fn(&mut Seat) = |s| s.shell(AT_RIGHT_EDGE, None);
    let auto: fn(&mut Seat) = |s| s.align(0, ScriptAlign::None);
    let reset: fn(&mut Seat) = |s| assert!(s.reset());

    let left = side_after(&[to_left, auto]);
    let right = side_after(&[to_right, auto]);
    assert!(left.by_auto && right.by_auto);
    assert_ne!(left.direction, right.direction, "前提");
    assert_eq!(
        side_after(&[to_left, auto, to_right]),
        left,
        "動かしたバルーンは決めた側を保つ"
    );
    assert_eq!(
        side_after(&[to_left, auto, reset, to_right, reset]),
        right,
        "初期化は決め直す"
    );
    store.finish();
}

#[test]
fn a_drag_that_cannot_move_the_balloon_leaves_the_kept_operations() {
    let mut s = Seat::new();
    s.wait(0);
    assert_eq!(s.swap(192), Some(96));
    s.offset(0, abs(5, 6));
    let b = s.balloon_window(0);
    s.world.get_mut::<DragConfig>(b).unwrap().move_window = false;
    let before = s.follow(0);

    s.world.entity_mut(b).insert(WindowDragging);
    s.notify_drag();
    s.release(false);

    assert_eq!(s.queued(0), 1);
    assert!(s.before_swap(0).is_some());
    assert_eq!(s.follow(0), before);
    assert_eq!(s.value(0).0, None);
}

#[test]
fn a_wait_that_ends_during_a_drag_that_cannot_move_still_applies_the_operations() {
    let mut s = Seat::new();
    s.wait(0);
    s.offset(0, abs(5, 6));
    let b = s.balloon_window(0);
    s.world.get_mut::<DragConfig>(b).unwrap().move_window = false;
    s.world.entity_mut(b).insert(WindowDragging);

    s.settle(0);
    let ((), events) = capture(|| apply_waiting_ops(&mut s.world, SEAT));

    assert_eq!(s.queued(0), 0);
    assert_eq!(s.value(0).0, Some(abs(5, 6)));
    assert!(!s.is_moved(0));
    assert_eq!(events_with(&events, "balloon_op_applied").len(), 1);
}

#[test]
fn a_held_balloon_without_kept_operations_is_not_touched() {
    let mut s = Seat::new();
    s.wait(0);
    s.hold();
    let before = s.left_behind();

    let ((), events) = capture(|| {
        apply_waiting_ops(&mut s.world, SEAT);
        s.settle(0);
        apply_waiting_ops(&mut s.world, SEAT);
    });

    assert_eq!(s.left_behind(), before);
    assert_eq!(events_with(&events, "balloon_op_value_kept").len(), 0);
}

/// 左右が自動のバルーンは、自分の待ちが終わってもほかのスコープを待つ。その待ちが終わっても、手から離れない。
#[test]
fn a_held_balloon_that_waits_only_for_another_scope_stays_in_the_hand() {
    let run = |op: fn(&mut Seat), notified: bool, waits: bool| {
        let mut s = Seat::new();
        s.align(0, ScriptAlign::None);
        s.wait(1);
        if !waits {
            s.settle(1);
        }
        if notified {
            s.hold();
            s.notify_drag();
        }
        op(&mut s);
        assert_eq!(s.queued(0) > 0, waits, "前提: 待つ間だけ預ける");
        s.hold();

        let b = s.balloon_window(0);
        let at = position_of(&s.world, b);
        apply_waiting_ops(&mut s.world, SEAT);
        let waiting = position_of(&s.world, b);
        s.settle(1);
        apply_waiting_ops(&mut s.world, SEAT);
        let moved = [waiting, position_of(&s.world, b)] != [at, at];
        assert_eq!(s.queued(0), 0);
        s.release(false);
        (moved, s.left_behind())
    };
    let mut wrong = Vec::new();
    for notified in [false, true] {
        for (name, op) in OPS {
            // 知らせの後の台本の命令は、列が空なら預けずに値だけを替える。
            let kept_after_notice = matches!(
                name,
                "初期化" | "左端の自動のシェル" | "右端の自動のシェル" | "左端の自動のシェルと記憶"
            );
            if notified && !kept_after_notice {
                continue;
            }
            let (moved, kept) = run(op, notified, true);
            let (_, direct) = run(op, notified, false);
            if moved || kept != direct {
                let (kept, direct) = (kept.1, direct.1);
                wrong.push(format!(
                    "知らせ {notified} {name}: 動いた {moved}\n  {kept}\n  {direct}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{} 件\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_cancelled_drag_leaves_the_same_values_as_a_released_one() {
    let run = |cancelled| {
        let mut s = Seat::new();
        s.wait(0);
        s.offset(0, abs(5, 6));
        s.face(0, "50");
        s.hold();
        s.release(cancelled);
        assert_eq!(s.queued(0), 0);
        s.left_behind()
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn operations_that_come_after_the_first_drag_notice_keep_their_order() {
    let mut s = Seat::new();
    s.wait(0);
    s.offset(0, abs(1, 2));
    s.hold();
    s.notify_drag();
    assert_eq!(s.value(0).0, Some(abs(1, 2)));

    s.offset(0, abs(3, 4));
    assert_eq!(s.queued(0), 0, "列が空なら値だけを替える");
    assert_eq!(s.value(0).0, Some(abs(3, 4)));

    s.face(0, "50");
    s.offset(0, abs(5, 6));
    assert_eq!(s.queued(0), 2, "先に預けた面を追い越さない");
    assert_eq!(s.value(0).0, Some(abs(3, 4)));

    s.notify_drag();
    assert_eq!(s.queued(0), 0);
    assert_eq!(s.value(0).0, Some(abs(5, 6)));
    assert_eq!(s.face_in_basis(0), Some(face_value("50")));
    assert_eq!(s.follow(0).offset(), RELEASED);
}

#[test]
fn a_memory_written_by_a_release_is_used_by_the_shell_switch_after_it() {
    let mut s = Seat::new();
    let store = Store::new();
    store.wire(&mut s.world);
    s.wait(0);
    s.align(0, ScriptAlign::Right);
    assert!(s.reset());
    s.hold();
    s.release(false);

    let saved = store.load();
    let shift = [Axis::X, Axis::Y].map(|axis| {
        let key = PersistKey::BalloonOffset { scope: 0, axis };
        saved[&key].parse::<i32>().unwrap()
    });
    store.finish();
    s.shell(&[], Some((shift[0], shift[1])));
    assert_eq!(s.queued_shifts(0)[0].len(), 2, "離したずらしを落とさない");

    // 拡大率が離したときの値に戻ってから当たると、離した位置に戻る。
    s.set_char_dpi(96);
    apply_waiting_ops(&mut s.world, SEAT);
    assert_eq!(s.queued(0), 0);
    assert_eq!(s.follow(0).offset(), RELEASED);
}
