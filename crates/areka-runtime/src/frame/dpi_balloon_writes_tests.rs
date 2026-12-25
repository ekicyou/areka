//! 拡大率が変わるときの窓の書き込みの回数、位置の記憶への書き込みの回数、材料が足りない席の決定論テスト。
//!
//! 100% でキャラクターの幅 400・バルーン 300×200。150% へ移ると幅 600 と 450×300 になる。

use std::path::PathBuf;

use areka_placement::persist::PersistWiring;
use areka_placement::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::script_balloon::ScriptAlign::{self, Bottom, Center, Left, Right};
use areka_placement::script_balloon::{
    OffsetAxis, ScriptOffset, apply_script_balloon_align, apply_script_balloon_offset,
};
use areka_placement::seat::{GhostSeatId, put_in_seat_map};
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::test_support::CountingBackend;
use areka_sylphya::{ScopeRoots, SylphyaInit, spawn_sylphya};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::WindowHandle;

use super::GhostWindowKind::{self, Balloon, Char};
use super::balloon_rescale_test_support::{PlacedBy, RescaleSeat, Split};
use super::balloon_wait_tests::{
    FACE_OPS, Op, RESET_OPS, SCRIPT_OPS, SHELL_OPS, SHIFT, WAITS, finish,
};
use super::balloon_zoom_tests::capped_after_a_move;

const SPLITS: [Split; 3] = [Split::SameFrame, Split::SecondHeld, Split::SecondLater];

const SEAT: GhostSeatId = GhostSeatId::FIRST;

/// フレームの終わりに、積まれた窓の書き込み（同じ窓への指令をまとめた後の `SetWindowPos` の指令）を
/// 取り出し、キャラクターとバルーンの窓ごとに 1 本以下であることを確かめて、本数を `total` に足す。
fn end_frame(s: &mut RescaleSeat, total: &mut [usize; 2], case: &str) {
    let writes = s.harness.drain_writes();
    for (i, kind) in [Char, Balloon].into_iter().enumerate() {
        let window = s.window(kind);
        let handle = s.harness.world.get::<WindowHandle>(window).expect("HWND");
        let raw = handle.as_raw();
        let count = writes.iter().filter(|w| w.hwnd.as_raw() == raw).count();
        assert!(
            count <= 1,
            "{case}: {kind:?} の書き込みが {count} 本: {writes:#?}"
        );
        total[i] += count;
    }
}

/// 2 つの窓を拡大率 `to` へ移し、拡大率の相と大きさの突合を回したフレームごとに `end` を呼ぶ。
fn move_frames(
    s: &mut RescaleSeat,
    to: u16,
    first: GhostWindowKind,
    split: Split,
    end: &mut dyn FnMut(&mut RescaleSeat),
) {
    let second = if first == Char { Balloon } else { Char };
    let both = [first, second];
    let frames: &[(&[GhostWindowKind], &[GhostWindowKind], &[GhostWindowKind])] = match split {
        Split::SameFrame => &[(&both, &both, &[])],
        Split::SecondHeld => &[(&both, &both, &both[1..]), (&[], &both[1..], &[])],
        Split::SecondLater => &[(&both[..1], &both[..1], &[]), (&both[1..], &both[1..], &[])],
    };
    for &(changed, order, held) in frames {
        s.set_dpi(changed, to);
        s.run_frame(order, held);
        s.land();
        end(s);
    }
}

/// 拡大率の変わりだけを起こす場面（隠れた窓・続けて移る・合計の上限を含む）。
/// `ready` は席を組んだ直後、`end` はフレームの終わりに呼ぶ。
fn scale_scenes(
    ready: &mut dyn FnMut(&mut RescaleSeat),
    end: &mut dyn FnMut(&mut RescaleSeat, &str),
) {
    let hidden: [&[GhostWindowKind]; 4] = [&[], &[Balloon], &[Char], &[Char, Balloon]];
    for align in [Left, Right, Center, Bottom] {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                for first in [Char, Balloon] {
                    for split in SPLITS {
                        for hidden in hidden {
                            let case = format!(
                                "{align:?} {by:?} moved={moved} {first:?} {split:?} hidden={hidden:?}"
                            );
                            let mut s = seat(align.clone(), by, moved);
                            ready(&mut s);
                            s.hide(hidden);
                            for to in [144, 192, 96] {
                                move_frames(&mut s, to, first, split, &mut |s| end(s, &case));
                            }
                            for &kind in hidden {
                                s.show(kind);
                                s.land();
                                end(&mut s, &case);
                            }
                        }
                    }
                }
            }
        }
    }
    for align in [Left, Right] {
        for by in [PlacedBy::Script, PlacedBy::Descript] {
            for moved in [false, true] {
                for first in [Char, Balloon] {
                    for split in SPLITS {
                        let case =
                            format!("上限 {align:?} {by:?} moved={moved} {first:?} {split:?}");
                        let mut s = capped_after_a_move(align.clone(), by, moved);
                        ready(&mut s);
                        for to in [192, 96] {
                            move_frames(&mut s, to, first, split, &mut |s| end(s, &case));
                        }
                    }
                }
            }
        }
    }
}

fn seat(align: ScriptAlign, by: PlacedBy, moved: bool) -> RescaleSeat {
    let mut s = RescaleSeat::new(align, by);
    if moved {
        s.user_moves(SHIFT);
    }
    let _ = s.harness.drain_writes();
    s
}

#[test]
fn a_scale_change_writes_each_window_at_most_once_a_frame() {
    let mut total = [0, 0];
    scale_scenes(
        &mut |s| {
            let _ = s.harness.drain_writes();
        },
        &mut |s, case| end_frame(s, &mut total, case),
    );
    assert!(
        total[0] > 0 && total[1] > 0,
        "書き込みを数えている: {total:?}"
    );
}

/// 待ちの間の 1 フレームに `op` を届け、待ちが終わって列を当てるフレームまで、フレームごとに数える。
fn count_through_a_wait(
    by: PlacedBy,
    moved: bool,
    wait: (&[GhostWindowKind], &[GhostWindowKind]),
    op: &dyn Fn(&mut RescaleSeat),
    total: &mut [usize; 2],
    case: &str,
) {
    let (first, held) = wait;
    let mut s = seat(Left, by, moved);
    s.set_dpi(&[Char, Balloon], 144);
    // 札の無い待ち方は、相が拡大率の変わりを見る前のフレームに操作が届く。
    if !held.is_empty() {
        s.run_frame(&[first, held].concat(), held);
        s.land();
        end_frame(&mut s, total, case);
    }
    op(&mut s);
    s.land();
    end_frame(&mut s, total, case);
    finish(&mut s, wait);
    s.land();
    end_frame(&mut s, total, case);
}

#[test]
fn the_frames_of_a_wait_with_an_operation_write_each_window_at_most_once() {
    let more: [(&str, Op); 4] = [
        ("作者の DPI の違うバルーン", |s| {
            s.switch_balloon(192, Some("center"))
        }),
        ("掴んだまま", |s| {
            s.grab(true);
            s.drag(SHIFT);
        }),
        ("ドラッグして離す", |s| s.user_moves(SHIFT)),
        ("命令の次にドラッグして離す", |s| {
            s.align(Right, true);
            s.user_moves(SHIFT);
        }),
    ];
    let ops = [
        &SCRIPT_OPS[..],
        &RESET_OPS[..],
        &FACE_OPS[..],
        &SHELL_OPS[..],
        &more[..],
    ]
    .concat();
    let mut total = [0, 0];
    for by in [PlacedBy::Script, PlacedBy::Descript] {
        for moved in [false, true] {
            for wait in WAITS {
                for (name, op) in &ops {
                    let case = format!("{by:?} moved={moved} {wait:?} {name}");
                    count_through_a_wait(by, moved, wait, op, &mut total, &case);
                }
            }
        }
    }
    assert!(
        total[0] > 0 && total[1] > 0,
        "書き込みを数えている: {total:?}"
    );
}

#[test]
fn scale_changes_alone_never_write_the_remembered_position() {
    let io = CountingBackend::new();
    let roots = ScopeRoots {
        ghost: Some(PathBuf::from("/g")),
        ..ScopeRoots::default()
    };
    let parts = spawn_sylphya(SylphyaInit::new(roots, io.backend()));
    let commits = || {
        parts.publisher.barrier().expect("書き手は生きている");
        io.commit_count()
    };
    let wire = |s: &mut RescaleSeat| {
        let publisher = parts.publisher.clone();
        put_in_seat_map(&mut s.harness.world, SEAT, PersistWiring { publisher });
    };

    scale_scenes(&mut |s| wire(s), &mut |_, case| {
        assert_eq!(commits(), 0, "{case}");
    });

    let mut s = seat(Left, PlacedBy::Script, false);
    wire(&mut s);
    s.move_both(144, Char, Split::SameFrame);
    s.user_moves(SHIFT);
    assert_eq!(commits(), 1, "離したときは 1 回書く（数え方の確かめ）");
    parts.publisher.close();
    parts.handle.join().expect("書き手が終わる");
}

/// 席の材料が無いことを理由にした警告の、出来事の名前ごとの並び。
fn missing_basis(events: &[CapturedEvent]) -> Vec<&str> {
    events
        .iter()
        .filter(|e| e.field_str("reason") == Some("no_default_basis"))
        .map(|e| e.field_str("event").expect("event"))
        .collect()
}

const SKIPPED: &str = "script_balloon_reanchor_skipped";

#[test]
fn a_seat_without_materials_warns_once_a_scope_and_moves_by_the_ratio() {
    for (align, moved, at_96, at_144) in [
        (Left, false, (-300, 0), (-450, 0)),
        (Left, true, (-290, 7), (-435, 11)),
        (Right, false, (400, 0), (600, 0)),
        (Right, true, (410, 7), (615, 11)),
    ] {
        for first in [Char, Balloon] {
            for split in SPLITS {
                for script_scopes in [1, 2] {
                    let case = format!(
                        "{align:?} moved={moved} {first:?} {split:?} scopes={script_scopes}"
                    );
                    let mut s = seat(align.clone(), PlacedBy::Script, moved);
                    if script_scopes == 2 {
                        assert!(apply_script_balloon_align(
                            &mut s.harness.world,
                            SEAT,
                            1,
                            Left,
                            true
                        ));
                    }
                    s.harness
                        .world
                        .take_first_seat_state::<DefaultPlacementBasis>()
                        .expect("材料");
                    // 相が窓を処理するフレームごとに、台本の値のあるスコープごとに 1 行。
                    let lines = if split == Split::SameFrame { 1 } else { 2 } * script_scopes;

                    for (to, want) in [(144, at_144), (96, at_96)] {
                        let ((), events) = capture(|| {
                            s.move_both(to, first, split);
                            s.land();
                        });
                        assert_eq!(missing_basis(&events), vec![SKIPPED; lines], "{case} {to}");
                        assert_eq!((s.offset(), s.shown_offset()), (want, want), "{case} {to}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_seat_that_loses_its_materials_during_a_wait_drops_the_queue() {
    // 材料の無い席への操作は、本番の入口が断ってよいので、戻り値は見ない。
    let ops: [(&str, Op); 3] = [
        ("向き", |s| {
            apply_script_balloon_align(&mut s.harness.world, SEAT, 0, Center, true);
        }),
        ("ずらし", |s| {
            let offset = ScriptOffset {
                x: OffsetAxis::Absolute(-30),
                y: OffsetAxis::Absolute(20),
            };
            apply_script_balloon_offset(&mut s.harness.world, SEAT, 0, offset, true);
        }),
        ("初期化", |s| {
            reset_balloon_positions(&mut s.harness.world, SEAT, BalloonResetTrigger::Script);
        }),
    ];
    for (name, op) in ops {
        for wait in &WAITS[1..] {
            for queued_first in [true, false] {
                let case = format!("{name} {wait:?} 預けた後に外す={queued_first}");
                let (first, held) = *wait;
                let mut s = seat(Left, PlacedBy::Script, false);
                let basis = s
                    .harness
                    .world
                    .first_seat_state::<DefaultPlacementBasis>()
                    .expect("材料")
                    .clone();
                s.set_dpi(&[Char, Balloon], 144);
                s.run_frame(&[first, held].concat(), held);
                if queued_first {
                    op(&mut s);
                }
                s.harness
                    .world
                    .take_first_seat_state::<DefaultPlacementBasis>();
                if !queued_first {
                    op(&mut s);
                }

                let ((), events) = capture(|| {
                    finish(&mut s, *wait);
                    s.land();
                });
                let warned = missing_basis(&events);
                // 当てる段の 1 行と、操作の入口が自分で出す 1 行。
                let own = match name {
                    "初期化" if queued_first => Some("balloon_pos_reset_skipped"),
                    "初期化" => None,
                    _ => Some("script_balloon_place_deferred"),
                };
                let want: Vec<_> = [SKIPPED].into_iter().chain(own).collect();
                assert_eq!(warned, want, "{case}");
                let applied_queue = events
                    .iter()
                    .any(|e| e.field_str("event") == Some("balloon_op_applied"));
                // 材料の無いまま届いた初期化は入口が断るので、列に入らない。
                assert_eq!(applied_queue, name != "初期化" || queued_first, "{case}");
                let ((), again) = capture(|| {
                    s.run_frame(&[], &[]);
                });
                assert!(
                    again.iter().all(|e| {
                        !e.field_str("event")
                            .is_some_and(|name| name.starts_with("balloon_op_"))
                    }),
                    "{case}: 列は残らない"
                );
                assert!(missing_basis(&again).is_empty(), "{case}");

                // 列が残っていると、後の操作は待ちが無くても預けられて動かない。
                s.harness.world.put_first_seat_state(basis);
                s.set_offset((8, -6));
                assert_eq!(s.shown_offset(), s.offset(), "{case}");
                let applied = s.offset();
                // 150% では (8, -6) → (9, -5) の 1 px の差が (2, 1) になる。
                s.set_offset((9, -5));
                assert_eq!(
                    s.offset(),
                    (applied.0 + 2, applied.1 + 1),
                    "{case}: 後の命令はすぐ当たる"
                );
            }
        }
    }
}
