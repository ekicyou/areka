//! ドラッグの控えと、組の相手を同じ量だけ動かす手続きの決定論の檻。
//!
//! 窓は偽の部品（偽 HWND・`WindowPos`・`Anchored`・`CharWindowMarker`・`DragConfig`・
//! `BalloonFollow`）だけで組み、帳簿は `apply_set_sticky` で据える。関数は受け手を通さず
//! 直接呼ぶ。

use crate::seat::GhostSeatId;
use std::collections::HashMap;

use areka_emo_compose::ScaleRatio;
use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::prelude::*;
use wintf::ecs::Point;
use wintf::ecs::drag::DragConfig;
use wintf::ecs::window::drain_window_pos_commands;

use super::super::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};
use super::sticky_follow::{
    CharDragSession, StickyStep, begin_char_drag, drag_anchor, drag_wintf_moves, finish_char_drag,
    follow_partners_on_drag, follow_sticky_move,
};
use super::test_support::{
    SylphyaRig, assert_deferred, fake_handle, point, position_of, rect, single_monitor_snapshot,
    window_pos_sized,
};
use super::{
    AnchorSource, Anchored, AxisRatio, BalloonFollow, CharWindowMarker, MonitorDpiEntry,
    MonitorDpiTable, MonitorSnapshot, OffsetBase, OsuwariSeat, ShownShellScale, apply_char_shift,
    begin_osuwari,
};
use crate::osuwari_args::OsuwariSpec;
use crate::resolver::{Anchor, PointPx};
use crate::shared_test_support::events_with;
use log_capture_kit::capture;

/// キャラクターの窓の大きさ（物理 px・96 の倍数を避ける）。
const W: i32 = 434;
const H: i32 = 687;
/// 作業領域の下端（`single_monitor_snapshot` の wa.bottom）。
const WA_BOTTOM: i32 = 1043;
/// 相手のバルーンのずらし。
const OFFSET: PointPx = PointPx { x: -412, y: -25 };

struct Win {
    char: Entity,
    balloon: Entity,
}

fn spawn_char(world: &mut World, scope: usize, anchor: Anchor, pos: (i32, i32)) -> Win {
    let raw = 0x1000 + scope * 0x10;
    let balloon = world
        .spawn((fake_handle(raw + 1), window_pos_sized(0, 0, 200, 100)))
        .id();
    let seat = crate::test_support::ensure_first_seat(world);
    let char = world
        .spawn((
            crate::spawn::GhostWindowMarker { seat },
            fake_handle(raw),
            window_pos_sized(pos.0, pos.1, W, H),
            CharWindowMarker { scope },
            Anchored(anchor),
            DragConfig {
                move_window: anchor.is_free(),
                ..Default::default()
            },
            BalloonFollow::new(balloon, OffsetBase::unpinned(OFFSET)),
        ))
        .id();
    Win { char, balloon }
}

/// 帳簿を据え、台本の組 `members` を作る。
fn group(world: &mut World, members: &[&str]) {
    seed_sticky_descript(world, GhostSeatId::FIRST, None);
    let tokens: Vec<String> = members.iter().map(|m| m.to_string()).collect();
    assert!(apply_set_sticky(world, GhostSeatId::FIRST, &tokens));
}

fn world_with_snapshot() -> World {
    let mut world = World::new();
    world.insert_resource(single_monitor_snapshot());
    world
}

fn finish(world: World) {
    drop(world);
    let _residue = drain_window_pos_commands();
}

/// 途中の量は「始めからの量」で、回を重ねても積もらない。相手のバルーンも付いて動く。
#[test]
fn partner_follows_delta_from_start_without_accumulating() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, dragged.char);
    follow_partners_on_drag(&mut world, dragged.char, point(510, 205));
    follow_partners_on_drag(&mut world, dragged.char, point(530, 215));

    // 1 回ごとの差（10,5）＋（20,10）を積むのではなく、始めからの量（30,15）。
    assert_eq!(position_of(&world, partner.char), Point { x: 930, y: 165 });
    assert_eq!(
        position_of(&world, partner.balloon),
        Point {
            x: 930 + OFFSET.x,
            y: 165 + OFFSET.y
        }
    );
    // ドラッグした窓自身は書かない（受け手の領分）。
    assert_eq!(position_of(&world, dragged.char), Point { x: 500, y: 200 });
    finish(world);
}

/// 相手が下に吸着していれば、量は横にだけ乗り、下端に付いたまま。途中は記録しない。
#[test]
fn bottom_partner_takes_only_horizontal_delta() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Bottom, (900, WA_BOTTOM - H));
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, dragged.char);
    let ((), events) = capture(|| {
        follow_partners_on_drag(&mut world, dragged.char, point(470, 120));
    });

    assert_eq!(
        position_of(&world, partner.char),
        Point {
            x: 870,
            y: WA_BOTTOM - H
        }
    );
    assert!(
        events_with(&events, "sticky_follow").is_empty(),
        "途中の 1 回ごとは記録しない: {events:?}"
    );
    finish(world);
}

/// 終わりは最終の量で相手を書き、相手の位置を記憶の形（下吸着なら下端中央）で束にして返し、
/// `sticky_follow`（drag）を 1 行記録して控えを外す。
#[test]
fn finish_writes_partner_persists_logs_and_clears_session() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Bottom, (900, WA_BOTTOM - H));
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, dragged.char);
    follow_partners_on_drag(&mut world, dragged.char, point(520, 210));
    let (entries, events) = capture(|| finish_char_drag(&mut world, dragged.char, point(537, 180)));

    let final_x = 900 + 37;
    assert_eq!(
        position_of(&world, partner.char),
        Point {
            x: final_x,
            y: WA_BOTTOM - H
        }
    );
    assert!(world.get_resource::<CharDragSession>().is_none());

    let logged = events_with(&events, "sticky_follow");
    assert_eq!(logged.len(), 1, "{events:?}");
    let e = logged[0];
    assert_eq!(e.field_str("trigger"), Some("drag"));
    assert_eq!(e.field("scope"), Some("0"));
    assert_eq!(e.field("partners"), Some("[1]"));
    assert_eq!(e.field("dx"), Some("37"));
    assert_eq!(e.field("dy"), Some("-20"));

    let loaded: HashMap<PersistKey, String> = entries.into_iter().collect();
    let key = |axis| PersistKey::WindowPos { scope: 1, axis };
    assert_eq!(
        loaded.get(&key(Axis::X)),
        Some(&(final_x + W / 2).to_string())
    );
    assert_eq!(
        loaded.get(&key(Axis::Y)),
        Some(&(WA_BOTTOM - H).to_string())
    );
    // ドラッグした窓自身の束は受け手が足す（ここでは入れない）。
    assert!(!loaded.contains_key(&PersistKey::WindowPos {
        scope: 0,
        axis: Axis::X
    }));
    finish(world);
}

/// 組の相手に面の `move` のずれが当たっていれば、記憶にはずれを引いた元の位置を書く。窓はずれたまま動く。
#[test]
fn finish_persists_partner_position_without_its_pattern_shift() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    group(&mut world, &["0", "1"]);
    assert!(apply_char_shift(
        &mut world,
        partner.char,
        (15, 25),
        ScaleRatio::ONE
    ));

    begin_char_drag(&mut world, dragged.char);
    let entries = finish_char_drag(&mut world, dragged.char, point(537, 180));

    assert_eq!(
        position_of(&world, partner.char),
        Point {
            x: 900 + 15 + 37,
            y: 150 + 25 - 20
        }
    );
    let loaded: HashMap<PersistKey, String> = entries.into_iter().collect();
    // 揃えない置き方の記憶は左上のまま。
    let key = |axis| PersistKey::WindowPos { scope: 1, axis };
    assert_eq!(loaded.get(&key(Axis::X)), Some(&(900 + 37).to_string()));
    assert_eq!(loaded.get(&key(Axis::Y)), Some(&(150 - 20).to_string()));
    finish(world);
}

/// 組の相手の記憶の形も descript の向きで選ぶ: descript は下吸着で台本が
/// 揃えない置き方へ変えた相手は、左上でなく下端中央の x で書く。
#[test]
fn finish_persists_partner_in_descript_form_not_current_anchor() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    world.entity_mut(partner.char).insert(AnchorSource {
        descript: Anchor::Bottom,
        by_script: true,
    });
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, dragged.char);
    let entries = finish_char_drag(&mut world, dragged.char, point(537, 180));

    assert_eq!(position_of(&world, partner.char), Point { x: 937, y: 130 });
    let loaded: HashMap<PersistKey, String> = entries.into_iter().collect();
    let key = |axis| PersistKey::WindowPos { scope: 1, axis };
    assert_eq!(loaded.get(&key(Axis::X)), Some(&(937 + W / 2).to_string()));
    assert_eq!(loaded.get(&key(Axis::Y)), Some(&130.to_string()));
    finish(world);
}

/// 組の相手に `Anchored` が無ければ、動かさず記憶にも書かず `warn!` を 1 行残す。
#[test]
fn partner_without_anchored_is_warned_and_left_unmoved() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    world.entity_mut(partner.char).remove::<Anchored>();
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, dragged.char);
    let (entries, events) = capture(|| finish_char_drag(&mut world, dragged.char, point(537, 180)));

    assert_eq!(position_of(&world, partner.char), Point { x: 900, y: 150 });
    let warned: Vec<_> = events
        .iter()
        .filter(|e| e.message().contains("組の相手の向きが読めない"))
        .collect();
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].level, tracing::Level::WARN);
    assert_eq!(warned[0].field("scope"), Some("1"));
    assert!(entries.is_empty(), "{entries:?}");
    finish(world);
}

/// 控えが無い・別の窓の控えなら相手を動かさず、組の相手がいるときだけ記録する。
#[test]
fn without_session_partner_stays_and_skip_is_logged() {
    let mut world = world_with_snapshot();
    let a = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let b = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    let lone = spawn_char(&mut world, 2, Anchor::Free, (100, 100));
    group(&mut world, &["0", "1"]);

    let ((), events) = capture(|| {
        follow_partners_on_drag(&mut world, a.char, point(600, 300));
        finish_char_drag(&mut world, a.char, point(600, 300));
    });
    assert_eq!(position_of(&world, b.char), Point { x: 900, y: 150 });
    let skipped = events_with(&events, "sticky_follow_skipped");
    assert_eq!(skipped.len(), 2, "{events:?}");
    for e in skipped {
        assert_eq!(e.field_str("reason"), Some("no_session"));
        assert_eq!(e.field("scope"), Some("0"));
    }

    // 別の窓（組の相手 b）の控えで a を動かしても、b の始めの位置は変わらない。
    begin_char_drag(&mut world, b.char);
    let ((), events) = capture(|| {
        follow_partners_on_drag(&mut world, a.char, point(600, 300));
    });
    assert_eq!(position_of(&world, b.char), Point { x: 900, y: 150 });
    let skipped = events_with(&events, "sticky_follow_skipped");
    assert_eq!(skipped.len(), 1, "{events:?}");
    assert_eq!(skipped[0].field_str("reason"), Some("other_window"));
    assert!(world.get_resource::<CharDragSession>().is_some());

    // 組に無い窓は記録しない。
    let ((), events) = capture(|| {
        follow_partners_on_drag(&mut world, lone.char, point(0, 0));
    });
    assert!(events_with(&events, "sticky_follow_skipped").is_empty());
    finish(world);
}

/// 組の中で窓の無い相手は、始めに `sticky_member_absent`（drag）で外す。
#[test]
fn absent_member_is_logged_at_begin_and_left_out() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    group(&mut world, &["0", "1", "2"]);

    let ((), events) = capture(|| begin_char_drag(&mut world, dragged.char));
    let absent = events_with(&events, "sticky_member_absent");
    assert_eq!(absent.len(), 1, "{events:?}");
    assert_eq!(absent[0].field("scope"), Some("2"));
    assert_eq!(absent[0].field_str("when"), Some("drag"));

    let (_, events) = capture(|| finish_char_drag(&mut world, dragged.char, point(510, 200)));
    assert_eq!(position_of(&world, partner.char), Point { x: 910, y: 150 });
    assert_eq!(
        events_with(&events, "sticky_follow")[0].field("partners"),
        Some("[1]")
    );
    finish(world);
}

/// ドラッグ中に向きと書き手が変わっても、そのドラッグの終わりまで始めの値を返し、
/// 終わりに今の向きで当て直す。
#[test]
fn anchor_change_during_drag_keeps_start_until_finish_then_reanchors() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    begin_char_drag(&mut world, dragged.char);

    // 台本がドラッグ中に下へ吸着させた（向きの適用と書き手の付け直しを模す）。
    world.get_mut::<Anchored>(dragged.char).unwrap().0 = Anchor::Bottom;
    world
        .get_mut::<DragConfig>(dragged.char)
        .unwrap()
        .move_window = false;
    assert_eq!(drag_anchor(&world, dragged.char), Some(Anchor::Free));
    assert!(drag_wintf_moves(&world, dragged.char));

    finish_char_drag(&mut world, dragged.char, point(500, 200));
    assert_eq!(
        position_of(&world, dragged.char),
        Point {
            x: 500,
            y: WA_BOTTOM - H
        }
    );
    // 控えを外した後は今の値を返す。
    assert_eq!(drag_anchor(&world, dragged.char), Some(Anchor::Bottom));
    assert!(!drag_wintf_moves(&world, dragged.char));
    finish(world);
}

/// 始めに向きか位置が読めなければ控えを作らず、同じ窓の前のドラッグの控えも外す（使い回さない）。
#[test]
fn unreadable_begin_clears_a_stale_session() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Bottom, (500, WA_BOTTOM - H));
    let partner = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, dragged.char);
    assert!(
        world.contains_resource::<CharDragSession>(),
        "前提: 前の控えがある"
    );
    world.entity_mut(dragged.char).remove::<Anchored>();
    begin_char_drag(&mut world, dragged.char);

    assert!(!world.contains_resource::<CharDragSession>());
    // 控えが無いので、ドラッグの途中でも相手は動かない。
    follow_partners_on_drag(&mut world, dragged.char, point(600, WA_BOTTOM - H));
    assert_eq!(position_of(&world, partner.char), Point { x: 900, y: 150 });
    finish(world);
}

/// キャラ窓のドラッグ中、組の相手へも面の `move` のずれを当てない（相手は `DraggingState` を
/// 持たないが「始め＋量」で書かれる）。記録を変えず
/// `debug!`（reason=drag_partner）を 1 行、`warn!` 0 行。ドラッグが終われば当たる。
#[test]
fn a_drag_partner_is_not_shifted_until_the_drag_ends() {
    let mut world = world_with_snapshot();
    let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    group(&mut world, &["0", "1"]);
    begin_char_drag(&mut world, dragged.char);
    let _residue = drain_window_pos_commands();

    let (ok, events) =
        capture(|| apply_char_shift(&mut world, partner.char, (10, 20), ScaleRatio::ONE));
    assert!(!ok, "ドラッグの相手へ当ててはならない");
    assert!(drain_window_pos_commands().is_empty(), "書込の列が空でない");
    assert!(
        world
            .get::<super::move_shift::MoveShiftApplied>(partner.char)
            .is_none(),
        "記録を変えた"
    );
    assert_deferred(&events, "drag_partner");

    finish_char_drag(&mut world, dragged.char, point(500, 200));
    assert!(
        apply_char_shift(&mut world, partner.char, (10, 20), ScaleRatio::ONE),
        "ドラッグの後は当たる"
    );
    finish(world);
}

/// ドラッグを離したときに位置が読めない・書込が断られたの 2 つの早期 return でも、控えを残さない
/// （残すと、次のドラッグまでその窓の面の `move` のずれが見送られ続ける）。
#[test]
fn drag_end_early_returns_do_not_leave_the_session() {
    use wintf::ecs::WindowHandle;
    use wintf::ecs::WindowPos;
    use wintf::ecs::pointer::Phase;

    use super::on_char_drag_end;
    use super::test_support::drag_end_event_at;

    for unreadable_position in [true, false] {
        let mut world = world_with_snapshot();
        let dragged = spawn_char(&mut world, 0, Anchor::Free, (500, 200));
        begin_char_drag(&mut world, dragged.char);
        assert!(
            world.contains_resource::<CharDragSession>(),
            "前提: 控えがある"
        );
        if unreadable_position {
            world.get_mut::<WindowPos>(dragged.char).unwrap().position = None;
        } else {
            world.entity_mut(dragged.char).remove::<WindowHandle>();
        }

        let ev = Phase::Bubble(drag_end_event_at(dragged.char, (510, 205)));
        assert!(!on_char_drag_end(
            &mut world,
            dragged.char,
            dragged.char,
            &ev
        ));
        assert!(
            !world.contains_resource::<CharDragSession>(),
            "位置が読めない={unreadable_position}: 控えが残った"
        );
        finish(world);
    }
}

/// 相手 2 つの組のドラッグの終わりは、動かした窓と相手 2 つの位置を 1 つの束で記憶へ 1 回だけ
/// 書く。束の中身は今までの N+1 回の和と同じ。
/// 隣り合いの印まで見るため、窓の一式はこのファイルの偽の部品でなく本番の `spawn_ghost_windows`
/// で組む（一式が無いと印は足されない）。組の外のスコープ 3 は鎖の次の窓として印が付く。
#[test]
fn drag_end_of_a_group_writes_memory_once() {
    use wintf::ecs::WindowPos;
    use wintf::ecs::pointer::Phase;

    use super::on_char_drag_end;
    use super::test_support::drag_end_event_at;
    use crate::resolver::{ScopePlacement, SizePx};
    use crate::shared_test_support::placement_sized;
    use crate::source::GhostTitles;

    let rig = SylphyaRig::fake();
    let mut world = world_with_snapshot();
    rig.wire(&mut world);
    // (スコープ, 向き, 左上)。組の外の 3 は、終わりの 2（137..137+W）の右の辺にちょうど付く。
    let layout = [
        (0, Anchor::Free, (500, 200)),
        (1, Anchor::Bottom, (900, WA_BOTTOM - H)),
        (2, Anchor::Free, (100, 150)),
        (3, Anchor::Free, (137 + W, 130)),
    ];
    let placements: Vec<ScopePlacement> = layout
        .iter()
        .map(|&(scope, anchor, (x, y))| ScopePlacement {
            anchor,
            ..placement_sized(
                scope,
                PointPx { x, y },
                OFFSET,
                false,
                SizePx { w: W, h: H },
                SizePx { w: 200, h: 100 },
            )
        })
        .collect();
    let titles = GhostTitles::from_scope_titles((0..4).map(|s| (s, format!("s{s}"))));
    let windows = crate::test_support::spawn_first_seat_windows(&mut world, &placements, &titles);
    let chars: Vec<Entity> = (0..4)
        .map(|s| {
            let char = windows.char_window(s).expect("キャラ窓が spawn される");
            let balloon = windows
                .balloon_window(s)
                .expect("バルーン窓が spawn される");
            world
                .entity_mut(char)
                .insert(fake_handle(0x1000 + s * 0x10));
            world
                .entity_mut(balloon)
                .insert(fake_handle(0x1001 + s * 0x10));
            char
        })
        .collect();
    group(&mut world, &["0", "1", "2"]);
    let before = rig.commit_count();

    begin_char_drag(&mut world, chars[0]);
    // wintf が動かした所（`DraggingState` の無い終わりは今の位置で確定する）。
    world.get_mut::<WindowPos>(chars[0]).unwrap().position = Some(Point { x: 537, y: 180 });
    let ev = Phase::Bubble(drag_end_event_at(chars[0], (537, 180)));
    assert!(!on_char_drag_end(&mut world, chars[0], chars[0], &ev));

    assert_eq!(rig.commit_count() - before, 1, "記憶へ書いた回数");
    assert_eq!(position_of(&world, chars[0]), Point { x: 537, y: 180 });
    assert_eq!(
        position_of(&world, chars[1]),
        Point {
            x: 937,
            y: WA_BOTTOM - H
        }
    );
    assert_eq!(position_of(&world, chars[2]), Point { x: 137, y: 130 });
    assert_eq!(position_of(&world, chars[3]), Point { x: 137 + W, y: 130 });
    let loaded: HashMap<PersistKey, String> = rig.saved().into_iter().collect();
    let pos = |scope, axis| PersistKey::WindowPos { scope, axis };
    let mark = |scope| PersistKey::WindowAdjacent { scope };
    // N+1 回の和: 0 の回が 1 の印、1 の回が 1・2 の印、2 の回が 2・3 の印を書いていた。
    // 組の 1・2 は `none`、組の外の 3 は画面の並びで `right`（0 は鎖の頭で印を持たない）。
    let expected: HashMap<PersistKey, String> = [
        (pos(0, Axis::X), 537.to_string()),
        (pos(0, Axis::Y), 180.to_string()),
        (pos(1, Axis::X), (937 + W / 2).to_string()),
        (pos(1, Axis::Y), (WA_BOTTOM - H).to_string()),
        (pos(2, Axis::X), 137.to_string()),
        (pos(2, Axis::Y), 130.to_string()),
        (mark(1), "none".to_string()),
        (mark(2), "none".to_string()),
        (mark(3), "right".to_string()),
    ]
    .into_iter()
    .collect();
    assert_eq!(loaded, expected);

    rig.close();
    finish(world);
}

/// 横に並べた `n` 枚のモニタ（左端が主モニタ・作業領域は `single_monitor_snapshot` と同じ高さ）。
fn world_with_monitors(n: i32) -> World {
    let mut world = World::new();
    world.insert_resource(MonitorSnapshot {
        work_areas: (0..n)
            .map(|i| rect(i * 1920, 0, (i + 1) * 1920, WA_BOTTOM))
            .collect(),
    });
    world.insert_resource(MonitorDpiTable {
        entries: (0..n)
            .map(|i| MonitorDpiEntry {
                bounds: rect(i * 1920, 0, (i + 1) * 1920, 1080),
                dpi: 96,
                handle: i as isize + 1,
                is_primary: i == 0,
            })
            .collect(),
    });
    world
}

/// 横にだけ動かせるお座りの窓を `scope` に、`at` を含むモニタで座らせる。
fn osuwari_parent(world: &mut World, scope: usize, at: (i32, i32)) -> Win {
    let win = spawn_char(world, scope, Anchor::Free, at);
    world
        .entity_mut(win.char)
        .insert(ShownShellScale(ScaleRatio::ONE));
    let spec = OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    };
    assert!(begin_osuwari(
        world,
        GhostSeatId::FIRST,
        scope as u32,
        win.char,
        spec,
        true,
        &[]
    ));
    win
}

/// 窓の足元の中央を作業領域（1920×1043）の中央に重ねた位置。
const OSUWARI_SEAT: Point = Point {
    x: (1920 - W) / 2,
    y: WA_BOTTOM / 2 - H,
};

/// 子のドラッグで、お座りの親は動かせる向きにだけ範囲の中で付いて動き、比率を覚える。
#[test]
fn osuwari_parent_follows_child_only_along_the_movable_axis_within_range() {
    let mut world = world_with_monitors(1);
    let parent = osuwari_parent(&mut world, 0, (100, 100));
    assert_eq!(position_of(&world, parent.char), OSUWARI_SEAT);
    let child = spawn_char(&mut world, 1, Anchor::Free, (1300, 200));
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, child.char);
    follow_partners_on_drag(&mut world, child.char, point(1100, 500));
    let moved = Point {
        x: OSUWARI_SEAT.x - 200,
        y: OSUWARI_SEAT.y,
    };
    assert_eq!(position_of(&world, parent.char), moved);
    assert_eq!(
        world.get::<OsuwariSeat>(parent.char).unwrap().ratio.x,
        Some(AxisRatio {
            offset: moved.x,
            range: 1920 - W,
        })
    );

    follow_partners_on_drag(&mut world, child.char, point(-1500, 0));
    assert_eq!(
        position_of(&world, parent.char),
        Point {
            x: 0,
            y: OSUWARI_SEAT.y
        }
    );
    finish_char_drag(&mut world, child.char, point(-1500, 0));
    assert_eq!(
        position_of(&world, parent.char),
        Point {
            x: 0,
            y: OSUWARI_SEAT.y
        }
    );
    finish(world);
}

/// 動かせる向きの無いお座りの親は、子のドラッグでも座る位置に留まる。
#[test]
fn osuwari_parent_without_movable_axis_stays_at_the_seat() {
    let mut world = world_with_monitors(1);
    let parent = osuwari_parent(&mut world, 0, (100, 100));
    assert_eq!(position_of(&world, parent.char), OSUWARI_SEAT);
    world
        .get_mut::<OsuwariSeat>(parent.char)
        .unwrap()
        .spec
        .xmove = false;
    let child = spawn_char(&mut world, 1, Anchor::Free, (1300, 200));
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, child.char);
    follow_partners_on_drag(&mut world, child.char, point(1100, 500));
    assert_eq!(position_of(&world, parent.char), OSUWARI_SEAT);
    finish(world);
}

/// 子の `\![move]` の連れ動きでも、お座りの親は動かせる向きにだけ範囲の中で動き、書けた後に比率を覚える。
#[test]
fn osuwari_parent_follows_child_move_cue_within_range() {
    let mut world = world_with_monitors(1);
    let parent = osuwari_parent(&mut world, 0, (100, 100));
    assert_eq!(position_of(&world, parent.char), OSUWARI_SEAT);
    spawn_char(&mut world, 1, Anchor::Free, (1300, 200));
    group(&mut world, &["0", "1"]);

    follow_sticky_move(
        &mut world,
        GhostSeatId::FIRST,
        1,
        PointPx { x: -2000, y: 300 },
        StickyStep::Final,
    );

    assert_eq!(
        position_of(&world, parent.char),
        Point {
            x: 0,
            y: OSUWARI_SEAT.y
        }
    );
    assert_eq!(
        world.get::<OsuwariSeat>(parent.char).unwrap().ratio.x,
        Some(AxisRatio {
            offset: 0,
            range: 1920 - W,
        })
    );
    finish(world);
}

/// 副モニタに座る親は、子のドラッグで外側の端を越えて押されても副モニタの端で止まり、モニタを替えない。
#[test]
fn osuwari_parent_on_secondary_monitor_stops_at_its_outer_edge() {
    let mut world = world_with_monitors(2);
    let parent = osuwari_parent(&mut world, 0, (2000, 100));
    assert_eq!(
        position_of(&world, parent.char),
        Point {
            x: 1920 + OSUWARI_SEAT.x,
            y: OSUWARI_SEAT.y
        }
    );
    let child = spawn_char(&mut world, 1, Anchor::Free, (2100, 200));
    group(&mut world, &["0", "1"]);

    begin_char_drag(&mut world, child.char);
    let ((), events) = capture(|| {
        follow_partners_on_drag(&mut world, child.char, point(4100, 200));
        follow_partners_on_drag(&mut world, child.char, point(4200, 200));
    });

    assert_eq!(
        position_of(&world, parent.char),
        Point {
            x: 3840 - W,
            y: OSUWARI_SEAT.y
        }
    );
    assert!(
        events_with(&events, "osuwari_monitor_replaced").is_empty(),
        "{events:?}"
    );
    finish(world);
}

/// 連れ動きの記録の段: 途中は debug、最後は今までどおり info で、どちらも相手は動く。
#[test]
fn move_follow_logs_intermediate_at_debug_and_final_at_info() {
    let mut world = world_with_snapshot();
    spawn_char(&mut world, 0, Anchor::Free, (500, 200));
    let partner = spawn_char(&mut world, 1, Anchor::Free, (900, 150));
    group(&mut world, &["0", "1"]);
    let delta = PointPx { x: 10, y: 0 };

    let ((), mid) = capture(|| {
        follow_sticky_move(
            &mut world,
            GhostSeatId::FIRST,
            0,
            delta,
            StickyStep::Intermediate,
        );
    });
    let ((), last) = capture(|| {
        follow_sticky_move(&mut world, GhostSeatId::FIRST, 0, delta, StickyStep::Final);
    });

    assert_eq!(position_of(&world, partner.char), Point { x: 920, y: 150 });
    let levels = |events| {
        events_with(events, "sticky_follow")
            .iter()
            .map(|e| e.level)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (levels(&mid), levels(&last)),
        (vec![tracing::Level::DEBUG], vec![tracing::Level::INFO])
    );
    finish(world);
}
