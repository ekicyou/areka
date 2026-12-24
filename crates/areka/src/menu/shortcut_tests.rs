//! 位置初期化の近道の檻。
//!
//! 受け手は本物の `on_ghost_key_down` を World へ直に呼ぶ（wintf の窓の手続きから受け手までは
//! wintf の `keyboard_tests.rs` が固定済み）。「シェル位置初期化」はゴーストへの往復の送りと答えの
//! 受け手の有無で、「バルーン位置初期化」は `reset_balloon_positions` の記録のきっかけで見る。

use areka_placement::seat_windows::SeatStateForTest as _;
use areka_session::ghost_seats_test_support::seat_for_test;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;

use areka_kanade::{KanadeMsg, RaiseOutcome};
use bevy_ecs::prelude::*;
use wintf::ecs::window::{KeyDown, OnKeyDown};

use super::{PositionShortcut, attach_shortcut_receivers, on_ghost_key_down, shortcut_of};
use crate::menu::reset_pos_frame::PendingResetRaise;
use areka_placement::follow::OffsetBase;
use areka_placement::reseed::BalloonPlacementInputs;
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};
use areka_placement::source::{DescriptSource, GhostTitles};
use areka_placement::spawn::{CharWindowMarker, GhostWindowMarker, GhostWindows};
use areka_session::ghost_session::GhostSession;
use log_capture_kit::{CapturedEvent, capture};

const F10: u16 = 0x79;
const F12: u16 = 0x7B;

fn key(vk: u16, ctrl: bool, shift: bool, alt: bool, repeat: bool) -> KeyDown {
    KeyDown {
        vk,
        ctrl,
        shift,
        alt,
        repeat,
    }
}

fn ctrl_shift(vk: u16) -> KeyDown {
    key(vk, true, true, false, false)
}

fn placement() -> ScopePlacement {
    ScopePlacement {
        scope: 0,
        char_pos: PointPx { x: 1483, y: 733 },
        char_size: SizePx { w: 434, h: 687 },
        balloon_pos: PointPx { x: 1071, y: 708 },
        balloon_size: SizePx { w: 223, h: 158 },
        balloon_offset: PointPx { x: -412, y: -25 },
        balloon_offset_base: OffsetBase::unpinned(PointPx { x: -412, y: -25 }),
        balloon_limit: true,
        anchor: Anchor::Bottom,
        balloon_keyword_base: None,
    }
}

fn spawn_one_scope(world: &mut World) -> GhostWindows {
    areka_placement::test_support::spawn_first_seat_windows(
        world,
        &[placement()],
        &GhostTitles::from_scope_titles([(0, "s".to_string())]),
    )
}

fn basis() -> DefaultPlacementBasis {
    DefaultPlacementBasis {
        shiori_kv: Default::default(),
        source: DescriptSource {
            ghost_kv: BTreeMap::new(),
            shell_kv: BTreeMap::new(),
            shell_dir: PathBuf::from("shell/master"),
            titles: GhostTitles::from_scope_titles([(0, "s".to_string())]),
        },
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: BTreeMap::new(),
        },
    }
}

/// ゴーストへの送り口を置いた World（受信端を返す）。
fn world_with_ghost() -> (World, mpsc::Receiver<KanadeMsg>) {
    let (tx, rx) = mpsc::channel();
    let mut world = World::new();
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), PathBuf::from("ghost/A")),
    );
    (world, rx)
}

fn named<'a>(events: &'a [CapturedEvent], name: &str) -> Vec<&'a CapturedEvent> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(name))
        .collect()
}

/// バルーン位置初期化の記録（成功・外し）のきっかけの欄。
fn balloon_reset_triggers(events: &[CapturedEvent]) -> Vec<Option<String>> {
    events
        .iter()
        .filter(|e| {
            matches!(
                e.field_str("event"),
                Some("balloon_pos_reset" | "balloon_pos_reset_skipped")
            )
        })
        .map(|e| e.field_str("trigger").map(str::to_owned))
        .collect()
}

/// 組み合わせの判定: Ctrl＋Shift の F12／F10 だけを拾う。
#[test]
fn only_ctrl_shift_f12_and_f10_without_alt_or_repeat_are_picked() {
    assert_eq!(
        shortcut_of(ctrl_shift(F12)),
        Some(PositionShortcut::ResetShellPosition)
    );
    assert_eq!(
        shortcut_of(ctrl_shift(F10)),
        Some(PositionShortcut::ResetBalloonPosition)
    );
    for vk in [F12, F10] {
        assert_eq!(
            shortcut_of(key(vk, true, true, true, false)),
            None,
            "Alt つき"
        );
        assert_eq!(
            shortcut_of(key(vk, true, false, false, false)),
            None,
            "Ctrl だけ"
        );
        assert_eq!(
            shortcut_of(key(vk, false, true, false, false)),
            None,
            "Shift だけ"
        );
        assert_eq!(
            shortcut_of(key(vk, false, false, false, false)),
            None,
            "修飾なし"
        );
        assert_eq!(
            shortcut_of(key(vk, true, true, false, true)),
            None,
            "繰り返し"
        );
    }
    assert_eq!(shortcut_of(ctrl_shift(0x7A)), None, "F11 は拾わない");
}

/// 組み合わせが合わない押下は消費せず、近道を働かせず、`OnKeyPress` として送る。
#[test]
fn other_keys_are_not_consumed() {
    let (mut world, rx) = world_with_ghost();
    world.put_first_seat_state(basis());
    let e = spawn_one_scope(&mut world).char_window(0).unwrap();
    let (consumed, events) =
        capture(|| on_ghost_key_down(&mut world, e, key(F12, true, true, true, false)));
    assert!(!consumed);
    match rx.try_recv() {
        Ok(KanadeMsg::RaiseEvent { id, references, .. }) => {
            assert_eq!(id, "OnKeyPress");
            assert_eq!(references, ["f12", "123", "1", "0", "shift,ctrl,alt"]);
        }
        _ => panic!("OnKeyPress が送られる"),
    }
    assert!(rx.try_recv().is_err());
    assert!(!world.contains_non_send::<PendingResetRaise>());
    assert!(balloon_reset_triggers(&events).is_empty(), "{events:?}");
    assert!(named(&events, "position_shortcut_ignored").is_empty());
}

/// kanade に届いたイベントの名前を届いた順に全部取る。返信端には「返事なし」を返し、
/// 返事待ちが理由で繰り返しが落ちないようにする。
fn drain(rx: &mpsc::Receiver<KanadeMsg>) -> Vec<String> {
    rx.try_iter()
        .map(|message| match message {
            KanadeMsg::RaiseEvent { id, reply, .. } => {
                if let Some(reply) = reply {
                    // F12 の往復の受け口は World が持つ。落ちていてもこの檻の対象でない。
                    let _ = reply.send(RaiseOutcome::NoReply);
                }
                id
            }
            _ => "RaiseEvent でないもの".to_owned(),
        })
        .collect()
}

/// 近道の 2 キーと、その最初の押下がゴーストへ送るもの（`OnKeyPress` は含まない）。
const SHORTCUT_SENDS: [(u16, &[&str]); 2] = [(F12, &["OnResetWindowPos"]), (F10, &[])];

/// 押下を渡し、消費したかと、ゴーストへ届いたイベントの名前を返す。
fn pressed(
    world: &mut World,
    rx: &mpsc::Receiver<KanadeMsg>,
    window: Entity,
    key: KeyDown,
) -> (bool, Vec<String>) {
    let consumed = on_ghost_key_down(world, window, key);
    (consumed, drain(rx))
}

/// ゴーストの窓が 1 組ある World と、その受信端とキャラクターの窓。
fn shortcut_scene() -> (World, mpsc::Receiver<KanadeMsg>, Entity) {
    let (mut world, rx) = world_with_ghost();
    world.put_first_seat_state(basis());
    let window = spawn_one_scope(&mut world).char_window(0).unwrap();
    (world, rx, window)
}

#[test]
fn the_first_press_of_a_shortcut_sends_no_key_press() {
    for (vk, sends) in SHORTCUT_SENDS {
        let (mut world, rx, e) = shortcut_scene();
        let (consumed, sent) = pressed(&mut world, &rx, e, ctrl_shift(vk));
        assert!(consumed, "{vk}");
        assert_eq!(sent, sends, "{vk}");
    }
}

#[test]
fn repeats_of_a_shortcut_send_nothing() {
    for (vk, sends) in SHORTCUT_SENDS {
        let (mut world, rx, e) = shortcut_scene();
        assert_eq!(pressed(&mut world, &rx, e, ctrl_shift(vk)).1, sends);
        for _ in 0..2 {
            let (consumed, sent) = pressed(&mut world, &rx, e, key(vk, true, true, false, true));
            assert!(!consumed, "{vk}");
            assert!(sent.is_empty(), "{vk}: {sent:?}");
        }
    }
}

#[test]
fn repeats_after_the_modifiers_are_released_send_nothing() {
    for (vk, sends) in SHORTCUT_SENDS {
        let (mut world, rx, e) = shortcut_scene();
        assert_eq!(pressed(&mut world, &rx, e, ctrl_shift(vk)).1, sends);
        // Shift を先に離す → Ctrl も離す。
        for ctrl in [true, false, false] {
            let (consumed, sent) = pressed(&mut world, &rx, e, key(vk, ctrl, false, false, true));
            assert!(!consumed, "{vk}");
            assert!(sent.is_empty(), "{vk}: {sent:?}");
        }
    }
}

/// F12／F10 だけを押して送った 1 続きは、同じキーの近道で終わる。
#[test]
fn a_shortcut_ends_the_live_hold() {
    for (vk, sends) in SHORTCUT_SENDS {
        let (mut world, rx, e) = shortcut_scene();
        let alone = key(vk, false, false, false, false);
        let held = key(vk, false, false, false, true);
        assert_eq!(pressed(&mut world, &rx, e, alone).1, ["OnKeyPress"]);
        assert_eq!(
            pressed(&mut world, &rx, e, held).1,
            ["OnKeyPress"],
            "{vk}: 1 続きが生きている"
        );
        assert_eq!(pressed(&mut world, &rx, e, ctrl_shift(vk)).1, sends);
        let (_, sent) = pressed(&mut world, &rx, e, held);
        assert!(sent.is_empty(), "{vk}: {sent:?}");
    }
}

/// F12: メニューと同じ往復 —— `OnResetWindowPos` を送り、答えの受け手を置き、消費する。
#[test]
fn ctrl_shift_f12_raises_the_reset_round_trip() {
    let (mut world, rx) = world_with_ghost();
    let e = spawn_one_scope(&mut world).char_window(0).unwrap();
    assert!(on_ghost_key_down(&mut world, e, ctrl_shift(F12)));
    match rx.try_recv() {
        Ok(KanadeMsg::RaiseEvent { id, reply, .. }) => {
            assert_eq!(id, "OnResetWindowPos");
            assert!(reply.is_some(), "答えの受け手つき");
        }
        _ => panic!("OnResetWindowPos が答えの受け手つきで送られる"),
    }
    assert!(world.contains_non_send::<PendingResetRaise>());
}

/// F10: バルーン位置初期化をきっかけ「近道」で呼び、ゴーストへは送らず、消費する。
#[test]
fn ctrl_shift_f10_resets_balloons_with_shortcut_trigger() {
    let (mut world, rx) = world_with_ghost();
    world.put_first_seat_state(basis());
    let e = spawn_one_scope(&mut world).balloon_window(0).unwrap();
    let (consumed, events) = capture(|| on_ghost_key_down(&mut world, e, ctrl_shift(F10)));
    assert!(consumed);
    let triggers = balloon_reset_triggers(&events);
    assert!(!triggers.is_empty(), "初期化を呼んだ: {events:?}");
    assert!(
        triggers.iter().all(|t| t.as_deref() == Some("shortcut")),
        "{triggers:?}"
    );
    assert!(named(&events, "position_shortcut_ignored").is_empty());
    assert!(rx.try_recv().is_err(), "ゴーストへ何も送らない");
}

/// 選べない場面: 何もせず `position_shortcut_ignored` を 1 行記録し、押下は消費する。
#[test]
fn not_selectable_only_logs_and_consumes() {
    for (vk, name) in [
        (F12, "reset_shell_position"),
        (F10, "reset_balloon_position"),
    ] {
        // 窓の組が無い ⇒ どちらも選べない。
        let (mut world, rx) = world_with_ghost();
        let e = world
            .spawn((
                CharWindowMarker { scope: 0 },
                GhostWindowMarker {
                    seat: areka_placement::seat::GhostSeatId::FIRST,
                },
            ))
            .id();
        let (consumed, events) = capture(|| on_ghost_key_down(&mut world, e, ctrl_shift(vk)));
        assert!(consumed, "{name}");
        let ignored = named(&events, "position_shortcut_ignored");
        assert_eq!(ignored.len(), 1, "{name}: {events:?}");
        assert_eq!(ignored[0].level, tracing::Level::INFO);
        assert_eq!(ignored[0].field_str("shortcut"), Some(name));
        assert_eq!(ignored[0].field_str("reason"), Some("not_selectable"));
        assert!(balloon_reset_triggers(&events).is_empty(), "{name}");
        assert!(rx.try_recv().is_err(), "{name}: ゴーストへ何も送らない");
        assert!(!world.contains_non_send::<PendingResetRaise>(), "{name}");
    }

    // 答え待ちの間の F12 も選べない（メニューの灰色と同じ式）。
    let (mut world, rx) = world_with_ghost();
    let e = spawn_one_scope(&mut world).char_window(0).unwrap();
    assert!(on_ghost_key_down(&mut world, e, ctrl_shift(F12)));
    assert!(rx.try_recv().is_ok());
    let (consumed, events) = capture(|| on_ghost_key_down(&mut world, e, ctrl_shift(F12)));
    assert!(consumed);
    assert_eq!(named(&events, "position_shortcut_ignored").len(), 1);
    assert!(rx.try_recv().is_err(), "2 度目は送らない");
}

/// メニューが開いている間（門が閉じている間）の近道は何も起こさず、押下は消費する。
#[test]
fn a_shortcut_while_the_menu_is_open_only_logs_and_consumes() {
    for (vk, name) in [
        (F12, "reset_shell_position"),
        (F10, "reset_balloon_position"),
    ] {
        let (mut world, rx) = world_with_ghost();
        world.put_first_seat_state(basis());
        let windows = spawn_one_scope(&mut world);
        let e = windows.char_window(0).unwrap();
        let gate = areka_input::hold::engage();
        let (consumed, events) = capture(|| on_ghost_key_down(&mut world, e, ctrl_shift(vk)));
        drop(gate);
        assert!(consumed, "{name}");
        let ignored = named(&events, "position_shortcut_ignored");
        assert_eq!(ignored.len(), 1, "{name}: {events:?}");
        assert_eq!(ignored[0].field_str("shortcut"), Some(name));
        assert_eq!(ignored[0].field_str("reason"), Some("menu_open"));
        assert!(balloon_reset_triggers(&events).is_empty(), "{name}");
        assert!(rx.try_recv().is_err(), "{name}: ゴーストへ何も送らない");
        assert!(!world.contains_non_send::<PendingResetRaise>(), "{name}");
    }
}

/// 席を引けない窓の近道は何もせず `position_shortcut_ignored`（`no_seat`）を記録し、押下は消費する。
#[test]
fn a_window_without_a_seat_only_logs_and_consumes() {
    let (mut world, rx) = world_with_ghost();
    spawn_one_scope(&mut world);
    let e = world.spawn_empty().id();
    let (consumed, events) = capture(|| on_ghost_key_down(&mut world, e, ctrl_shift(F12)));
    assert!(consumed);
    let ignored = named(&events, "position_shortcut_ignored");
    assert_eq!(ignored.len(), 1, "{events:?}");
    assert_eq!(ignored[0].field_str("reason"), Some("no_seat"));
    assert!(rx.try_recv().is_err(), "ゴーストへ何も送らない");
}

/// すべてのゴーストの窓（キャラクターの窓とバルーンの窓）に受け手が付き、印なしの窓には付かない。
#[test]
fn receivers_go_on_every_ghost_window_only() {
    type Receiver = fn(&mut World, Entity, KeyDown) -> bool;
    let mut world = World::new();
    let windows = spawn_one_scope(&mut world);
    let plain = world.spawn(wintf::ecs::Window::default()).id();
    attach_shortcut_receivers(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    let has = |world: &World, e: Entity| {
        world
            .get::<OnKeyDown>(e)
            .is_some_and(|c| std::ptr::fn_addr_eq(c.0, on_ghost_key_down as Receiver))
    };
    let ghost: Vec<Entity> = world
        .query_filtered::<Entity, With<GhostWindowMarker>>()
        .iter(&world)
        .collect();
    assert_eq!(ghost.len(), 2, "キャラクターの窓とバルーンの窓");
    assert!(ghost.contains(&windows.char_window(0).unwrap()));
    assert!(ghost.contains(&windows.balloon_window(0).unwrap()));
    for e in ghost {
        assert!(has(&world, e), "{e:?}");
    }
    assert!(!has(&world, plain), "印なしの窓には付かない");
}
