//! お座り・移動・連れ動き・移動の終わりの知らせ・位置の保存・モニタの境目で、キャラクターと
//! バルーンの立つ矩形と知らせる値が、窓の余白の有無と幅で変わらないこと。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::MutexGuard;
use std::sync::mpsc::{Receiver, Sender, channel};

use areka_emo_compose::ScaleRatio;
use areka_kanade::KanadeMsg;
use areka_placement::dpi_sync;
use areka_placement::follow::{
    Anchored, ShownShellScale, apply_balloon_shift, apply_char_shift, begin_osuwari,
};
use areka_placement::osuwari_args::{OsuwariSpec, OsuwariTarget};
use areka_placement::resolver::{Anchor, OffsetBase, PointPx, ScopePlacement, SizePx};
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames, put_in_seat_map};
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::source::GhostTitles;
use areka_placement::spawn::{BalloonLimit, spawn_ghost_windows};
use areka_placement::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};
use areka_placement::test_support::other_windows::{FakePort, Os, app};
use areka_sakura::EasingChoice;
use areka_sylphya::PersistKey;
use areka_talk::TalkId;
use bevy_ecs::prelude::{Entity, Resource, World};
use dola::time::testing::{at_ms, ms};
use wintf::ecs::window::{OtherWindows, WindowId};
use wintf::ecs::{FrameTime, RectI, WindowHandle};

use crate::frame::persist_test_support::PersistStore;
use crate::frame::shared_test_support::{LOW_DPI, LOW_SIZE_0, low_sizes, steady_harness, wiring};
use crate::frame::test_support::{
    FrameHarness, all_shown, placement_basis, s2_monitors, s2_monitors_with_work_area,
    s2_neighbor_work_area, s2_taskbar_hidden_work_area, s2_work_area_for_dpi, tick_wake_lock,
};
use crate::frame::{RuntimeWiring, frame_system, run_move_drain_with, run_timed_window_phase};
use crate::move_cue::{
    AxisSpec, CueStamp, MotionSpec, MoveBase, MoveDirective, MoveMode, PositionCue, RefPoint,
    apply_move_directive,
};
use crate::overflow_parity_test_support::{Desk, Step, same_with_every_margin, step};
use crate::session_hooks::{NO_BODY, SessionHooks};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn size(at: RectI) -> (i32, i32) {
    (at.right - at.left, at.bottom - at.top)
}

/// `base` の中央に、`size` の窓の足元の中央を重ねた左上。
fn seated_on(base: RectI, size: (i32, i32)) -> (i32, i32) {
    (
        (base.left + base.right) / 2 - size.0 / 2,
        (base.top + base.bottom) / 2 - size.1,
    )
}

fn corner(at: RectI) -> (i32, i32) {
    (at.left, at.top)
}

fn work_area_rect(hidden_taskbar: bool) -> RectI {
    let area = if hidden_taskbar {
        s2_taskbar_hidden_work_area(LOW_DPI)
    } else {
        s2_work_area_for_dpi(LOW_DPI)
    };
    RectI {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    }
}

fn id_of(world: &World, window: Entity) -> WindowId {
    let handle = world.get::<WindowHandle>(window).expect("取っ手");
    WindowId(handle.as_raw() as isize)
}

/// ほかの窓を読む口と毎フレームの処理を持つ、お座りの足場。
struct Sitting {
    harness: FrameHarness,
    desk: Desk,
    os: Rc<RefCell<Os>>,
    now: i64,
    _wakes: MutexGuard<'static, ()>,
}

const EDITOR: WindowId = WindowId(500);

impl Sitting {
    fn new(margin: wintf::ecs::InsetsPx) -> Self {
        let wakes = tick_wake_lock();
        let mut harness = steady_harness();
        harness.set_monitor_sources_for_dpi(LOW_DPI);
        harness.set_monitor_table_for_dpi(LOW_DPI);
        let os = Rc::new(RefCell::new(Os {
            windows: vec![app(EDITOR, 400, "Editor")],
            foreground: Some(EDITOR),
            ..Os::default()
        }));
        harness
            .world
            .insert_non_send(OtherWindows::new(FakePort(os.clone())));
        put_in_seat_map(&mut harness.world, SEAT, wiring().1);
        let mut desk = Desk::adopt(&mut harness.world, margin);
        desk.settle(&mut harness.world, "初め");
        Self {
            harness,
            desk,
            os,
            now: 0,
            _wakes: wakes,
        }
    }

    fn frame(&mut self, name: &str) {
        self.now += 16;
        self.harness.advance_frame();
        self.harness
            .world
            .insert_resource(FrameTime(at_ms(self.now)));
        frame_system(&mut self.harness.world);
        self.desk.settle(&mut self.harness.world, name);
    }

    fn sit(&mut self, scope: usize, target: OsuwariTarget, name: &str) {
        let window = self.harness.char_window(scope);
        self.harness
            .world
            .entity_mut(window)
            .insert(ShownShellScale(ScaleRatio::ONE));
        let spec = OsuwariSpec {
            target,
            ..OsuwariSpec::default()
        };
        assert!(begin_osuwari(
            &mut self.harness.world,
            SEAT,
            scope as u32,
            window,
            spec,
            true,
            &[]
        ));
        self.frame(name);
    }

    fn finish(self) -> Vec<Step> {
        self.desk.finish()
    }
}

#[test]
fn a_seat_on_the_screen_stands_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let mut s = Sitting::new(margin);
        s.sit(1, OsuwariTarget::Fix, "画面に座る");
        s.harness.set_monitor_table(s2_monitors_with_work_area(
            LOW_DPI,
            s2_taskbar_hidden_work_area(LOW_DPI),
        ));
        s.frame("タスクバーを隠す");
        s.finish()
    });
    for (name, hidden) in [("画面に座る", false), ("タスクバーを隠す", true)] {
        let at = step(&steps, name).character(1);
        assert_eq!(
            corner(at),
            seated_on(work_area_rect(hidden), size(at)),
            "{name}"
        );
    }
}

#[test]
fn a_seat_on_another_programs_window_stands_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let mut s = Sitting::new(margin);
        s.sit(1, OsuwariTarget::Active, "ほかの窓に座る");
        s.os.borrow_mut().move_to(EDITOR, 1100);
        s.os.borrow_mut().raised.facts = true;
        s.frame("ほかの窓が動く");
        s.finish()
    });
    for (name, left) in [("ほかの窓に座る", 400), ("ほかの窓が動く", 1100)] {
        let frame = areka_placement::test_support::other_windows::frame_at(left);
        let at = step(&steps, name).character(1);
        assert_eq!(corner(at), seated_on(frame, size(at)), "{name}");
    }
}

/// 座る相手の窓も余白で広がっている。座る先は相手の立つ矩形で、広げた矩形ではない。
#[test]
fn a_seat_on_a_widened_character_window_is_its_standing_rect() {
    let steps = same_with_every_margin(|margin| {
        let mut s = Sitting::new(margin);
        let seat = s.harness.char_window(0);
        s.harness
            .world
            .entity_mut(seat)
            .insert(Anchored(Anchor::Free));
        let id = id_of(&s.harness.world, seat);
        let shown = |s: &Sitting| {
            let mut facts = app(id, 0, "seat");
            facts.process = areka_placement::test_support::other_windows::OWN_PROCESS;
            facts.frame = Some(s.desk.seen_frame(seat));
            facts
        };
        let facts = shown(&s);
        s.os.borrow_mut().windows.push(facts);
        s.sit(1, OsuwariTarget::Handle(id.0 as i64), "キャラの窓に座る");

        let directive = MoveDirective {
            scope: 0,
            x: AxisSpec::Px(700),
            y: AxisSpec::Px(500),
            base: MoveBase::Screen,
            base_offset: RefPoint::LEFT_TOP,
            move_offset: RefPoint::LEFT_TOP,
            ignore_sticky_window: false,
        };
        assert!(apply_move_directive(
            &mut s.harness.world,
            SEAT,
            &directive,
            ScaleRatio::ONE
        ));
        s.desk.settle(&mut s.harness.world, "座られた窓が動く");
        let facts = shown(&s);
        *s.os.borrow_mut().window(id) = facts;
        s.os.borrow_mut().raised.facts = true;
        s.frame("付いて行く");
        s.finish()
    });
    let seat_before = step(&steps, "キャラの窓に座る").character(0);
    let seat_after = step(&steps, "付いて行く").character(0);
    assert_ne!(
        corner(seat_before),
        corner(seat_after),
        "前提: 相手が動いた"
    );
    for (name, seat) in [
        ("キャラの窓に座る", seat_before),
        ("付いて行く", seat_after),
    ] {
        let at = step(&steps, name).character(1);
        assert_eq!(corner(at), seated_on(seat, size(at)), "{name}");
    }
}

/// 両方のキャラクターを自由な向きにして（吸い付きが行き先を変えない）引き取る。
fn free_desk(margin: wintf::ecs::InsetsPx) -> (FrameHarness, Desk) {
    let mut harness = steady_harness();
    harness.set_monitor_sources_for_dpi(LOW_DPI);
    for scope in [0, 1] {
        let window = harness.char_window(scope);
        harness
            .world
            .entity_mut(window)
            .insert(Anchored(Anchor::Free));
    }
    let mut desk = Desk::adopt(&mut harness.world, margin);
    desk.settle(&mut harness.world, "初め");
    (harness, desk)
}

fn directive(scope: u32, x: i32, y: i32, base: MoveBase) -> MoveDirective {
    MoveDirective {
        scope,
        x: AxisSpec::Px(x),
        y: AxisSpec::Px(y),
        base,
        base_offset: RefPoint::LEFT_TOP,
        move_offset: RefPoint::LEFT_TOP,
        ignore_sticky_window: false,
    }
}

fn link(harness: &mut FrameHarness) {
    seed_sticky_descript(&mut harness.world, SEAT, None);
    let members = ["0", "1"].map(String::from);
    assert!(apply_set_sticky(&mut harness.world, SEAT, &members));
}

#[test]
fn moves_from_another_scope_and_another_ghost_stand_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let mut harness = steady_harness();
        harness.set_monitor_sources_for_dpi(LOW_DPI);
        let names = GhostSeatNames {
            name: "other".to_owned(),
            sakura_name: "べ".to_owned(),
        };
        let other = GhostSeatIndex::allocate(&mut harness.world, names).0;
        let placements: Vec<_> = [(1500, 100), (700, 200)]
            .into_iter()
            .enumerate()
            .map(|(scope, (x, y))| ScopePlacement {
                scope,
                char_pos: PointPx { x, y },
                char_size: SizePx { w: 300, h: 400 },
                balloon_pos: PointPx { x: x - 200, y },
                balloon_size: SizePx { w: 200, h: 150 },
                balloon_offset: PointPx { x: -200, y: 0 },
                balloon_offset_base: OffsetBase::unpinned(PointPx { x: -200, y: 0 }),
                balloon_limit: false,
                anchor: Anchor::Free,
                balloon_keyword_base: None,
            })
            .collect();
        spawn_ghost_windows(
            &mut harness.world,
            other,
            &placements,
            &GhostTitles::from_scope_titles([(0, "0".to_string()), (1, "1".to_string())]),
        );
        for scope in [0, 1] {
            let window = harness.char_window(scope);
            harness
                .world
                .entity_mut(window)
                .insert(Anchored(Anchor::Free));
        }
        let mut desk = Desk::adopt(&mut harness.world, margin);
        desk.settle(&mut harness.world, "初め");
        for (name, d) in [
            ("スコープが基準", directive(1, 40, -30, MoveBase::Scope(0))),
            (
                "ほかのゴーストが基準",
                directive(
                    1,
                    25,
                    35,
                    MoveBase::OtherGhost {
                        sakura_name: "べ".to_owned(),
                        scope: 1,
                    },
                ),
            ),
        ] {
            assert!(apply_move_directive(
                &mut harness.world,
                SEAT,
                &d,
                ScaleRatio::ONE
            ));
            desk.settle(&mut harness.world, name);
        }
        desk.finish()
    });
    let at = |name: &str, scope| corner(step(&steps, name).character(scope));
    let base = at("初め", 0);
    assert_eq!(at("スコープが基準", 1), (base.0 + 40, base.1 - 30));
    assert_eq!(at("ほかのゴーストが基準", 1), (700 + 25, 200 + 35));
    assert_eq!(at("ほかのゴーストが基準", 0), base);
}

#[test]
fn linked_windows_and_a_surface_move_stand_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let (mut harness, mut desk) = free_desk(margin);
        link(&mut harness);
        let body = harness.char_window(0);
        desk.drag(&mut harness.world, body, (-90, -40));
        desk.settle(&mut harness.world, "組の親をドラッグ");
        assert!(apply_move_directive(
            &mut harness.world,
            SEAT,
            &directive(0, 800, 300, MoveBase::Screen),
            ScaleRatio::ONE
        ));
        desk.settle(&mut harness.world, "組の親を移動");
        let balloon = harness.balloon_window(0);
        assert!(apply_char_shift(
            &mut harness.world,
            body,
            (37, -21),
            ScaleRatio::ONE
        ));
        assert!(apply_balloon_shift(
            &mut harness.world,
            balloon,
            (-11, 13),
            ScaleRatio::ONE
        ));
        desk.settle(&mut harness.world, "面の move");
        desk.finish()
    });
    let at = |name: &str, scope| corner(step(&steps, name).character(scope));
    let delta = |a: (i32, i32), b: (i32, i32)| (b.0 - a.0, b.1 - a.1);
    for (before, after) in [
        ("初め", "組の親をドラッグ"),
        ("組の親をドラッグ", "組の親を移動"),
    ] {
        let moved = delta(at(before, 0), at(after, 0));
        assert_ne!(moved, (0, 0), "{after}");
        assert_eq!(delta(at(before, 1), at(after, 1)), moved, "{after}: 相方");
    }
    assert_eq!(delta(at("組の親を移動", 0), at("面の move", 0)), (37, -21));
    let balloon = |name: &str| corner(step(&steps, name).balloon(0));
    assert_eq!(
        delta(balloon("組の親を移動"), balloon("面の move")),
        (37 - 11, -21 + 13),
        "本体のずれにバルーン自身のずれが重なる"
    );
}

/// 相方は下の辺に吸い付いたまま横だけ付いて動く。
#[test]
fn a_linked_partner_on_the_work_area_edge_stays_there_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let mut harness = steady_harness();
        harness.set_monitor_sources_for_dpi(LOW_DPI);
        link(&mut harness);
        let partner = harness.char_window(1);
        assert_eq!(
            harness.world.get::<Anchored>(partner).map(|a| a.0),
            Some(Anchor::Bottom),
            "前提: 相方は下の辺に吸い付く"
        );
        let mut desk = Desk::adopt(&mut harness.world, margin);
        desk.settle(&mut harness.world, "初め");
        let body = harness.char_window(0);
        desk.drag(&mut harness.world, body, (-90, -40));
        desk.settle(&mut harness.world, "組の親をドラッグ");
        desk.finish()
    });
    let before = step(&steps, "初め").character(1);
    let after = step(&steps, "組の親をドラッグ").character(1);
    assert_eq!(after.left, before.left - 90);
    assert_eq!(after.bottom, work_area_rect(false).bottom);
}

#[derive(Resource)]
struct Kanade(Sender<KanadeMsg>);

fn kanade(world: &World, _: GhostSeatId) -> Option<&Sender<KanadeMsg>> {
    world.get_resource::<Kanade>().map(|k| &k.0)
}

/// 届いた移動の終わりの知らせ（結果・位置・残りの量）。
fn notices(rx: &Receiver<KanadeMsg>) -> Vec<String> {
    rx.try_iter()
        .filter_map(|message| match message {
            KanadeMsg::MoveFinished(f) => Some(format!(
                "scope={} {:?} position={:?} remaining={:?}",
                f.notice.scope, f.notice.result, f.notice.position, f.notice.remaining
            )),
            _ => None,
        })
        .collect()
}

fn timed_cue(d: MoveDirective, duration_ms: u32, event: &str, fire_ms: i64) -> PositionCue {
    PositionCue::Move {
        directive: d,
        motion: MotionSpec {
            duration: ms(duration_ms),
            easing: EasingChoice::Linear,
        },
        mode: MoveMode::Async {
            event: Some(event.to_owned()),
        },
        stamp: CueStamp {
            fire_time: at_ms(fire_ms),
            flow: Some(areka_talk::FlowId::Main(TalkId(7))),
        },
        release: None,
    }
}

/// 時間つきの移動を `now_ms` まで進め、届いた知らせごと控える。
fn advance(
    harness: &mut FrameHarness,
    desk: &mut Desk,
    wiring: &mut RuntimeWiring,
    rx: &Receiver<KanadeMsg>,
    now_ms: i64,
    name: &str,
) {
    harness.world.insert_resource(FrameTime(at_ms(now_ms)));
    run_move_drain_with(wiring, &all_shown, SEAT, &mut harness.world);
    run_timed_window_phase(wiring, SEAT, &mut harness.world);
    desk.settle(&mut harness.world, name);
    desk.note_remembered(notices(rx));
}

#[test]
fn timed_moves_and_their_end_notices_are_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let (mut harness, mut desk) = free_desk(margin);
        link(&mut harness);
        let (to_kanade, rx) = channel();
        harness.world.insert_resource(Kanade(to_kanade));
        harness
            .world
            .insert_resource(SessionHooks { kanade, ..NO_BODY });
        let (tx, mut wiring) = wiring();
        let (h, d, w) = (&mut harness, &mut desk, &mut wiring);
        let global = |x, y| directive(0, x, y, MoveBase::Global);
        tx.send(timed_cue(global(900, 200), 1000, "first", 0))
            .unwrap();
        advance(h, d, w, &rx, 400, "途中");
        tx.send(timed_cue(global(300, 600), 1000, "second", 500))
            .unwrap();
        advance(h, d, w, &rx, 500, "置き換え");
        advance(h, d, w, &rx, 1500, "終わり");
        desk.finish()
    });
    let at = |name: &str, scope| corner(step(&steps, name).character(scope));
    assert_ne!(at("初め", 0), at("途中", 0));
    assert_ne!(at("途中", 0), (900, 200), "前提: 途中は行き先でない");
    assert_ne!(at("途中", 1), at("初め", 1), "相方が途中で動く");
    assert_eq!(at("終わり", 0), (300, 600));
    let replaced = &step(&steps, "置き換え").remembered;
    assert_eq!(replaced.len(), 1, "{replaced:?}");
    assert!(replaced[0].contains("remaining=Some"), "{replaced:?}");
    let arrived = &step(&steps, "終わり").remembered;
    assert_eq!(arrived.len(), 1, "{arrived:?}");
    assert!(arrived[0].contains("Complete"), "{arrived:?}");
    assert!(
        arrived[0].contains("position=Some((300, 600))"),
        "{arrived:?}"
    );
}

#[test]
fn an_instant_move_reports_the_same_position_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let (mut harness, mut desk) = free_desk(margin);
        let (to_kanade, rx) = channel();
        harness.world.insert_resource(Kanade(to_kanade));
        harness
            .world
            .insert_resource(SessionHooks { kanade, ..NO_BODY });
        let (tx, mut wiring) = wiring();
        let to = directive(0, 900, 200, MoveBase::Global);
        tx.send(timed_cue(to, 0, "instant", 0)).unwrap();
        advance(&mut harness, &mut desk, &mut wiring, &rx, 0, "瞬時の移動");
        desk.finish()
    });
    let moved = step(&steps, "瞬時の移動");
    assert_eq!(corner(moved.character(0)), (900, 200));
    let notice = &moved.remembered;
    assert_eq!(notice.len(), 1, "{notice:?}");
    assert!(
        notice[0].contains("position=Some((900, 200))"),
        "{notice:?}"
    );
}

/// 起動の並べの後に記憶の送り口へ書く位置。
#[test]
fn the_positions_saved_after_the_start_arrangement_are_the_same_with_every_margin() {
    let steps = same_with_every_margin(|margin| {
        let mut harness = FrameHarness::new();
        harness.set_monitor_sources_for_dpi(LOW_DPI);
        harness.set_monitor_table_for_dpi(LOW_DPI);
        harness
            .world
            .put_first_seat_state(placement_basis(BTreeMap::new(), 2));
        let store = PersistStore::fake();
        store.wire(&mut harness.world);
        let mut desk = Desk::adopt(&mut harness.world, margin);
        desk.settle(&mut harness.world, "窓を作る");
        harness.run_resnap(&low_sizes());
        harness.run_chain_finalize(&low_sizes());
        desk.settle(&mut harness.world, "起動の並べ");
        let mut saved: Vec<String> = store
            .load()
            .into_iter()
            .filter(|(key, _)| matches!(key, PersistKey::WindowPos { .. }))
            .map(|(key, value)| format!("{key:?}={value}"))
            .collect();
        saved.sort();
        desk.note_remembered(saved);
        desk.finish()
    });
    let saved = &step(&steps, "起動の並べ").remembered;
    assert_eq!(saved.len(), 4, "前提: 2 体の縦横の位置を書く: {saved:?}");
}

/// 本体を境目の余白の幅より近くに置き、バルーンを作業領域の内へ収める。隣のモニタは 200%。
#[test]
fn a_character_beside_a_monitor_of_another_scale_stands_the_same_with_every_margin() {
    let border = s2_neighbor_work_area().left;
    let width = LOW_SIZE_0.0 as i32;
    for (case, left) in [
        ("右の端が境目の 20 px 手前", border - width - 20),
        ("中心が境目の 20 px 先", border + 20 - width / 2),
    ] {
        let steps = same_with_every_margin(|margin| {
            let (mut harness, mut desk) = {
                let mut harness = FrameHarness::new();
                harness.set_monitor_sources_for_dpi(LOW_DPI);
                let mut monitors = s2_monitors(LOW_DPI);
                monitors[1].dpi = 192;
                harness.set_monitor_table(monitors);
                harness
                    .world
                    .put_first_seat_state(placement_basis(BTreeMap::new(), 2));
                harness.run_work_area_sync();
                harness.run_resnap(&low_sizes());
                harness.run_chain_finalize(&low_sizes());
                let desk = Desk::adopt(&mut harness.world, margin);
                (harness, desk)
            };
            desk.settle(&mut harness.world, "初め");
            let body = harness.char_window(0);
            let balloon = harness.balloon_window(0);
            harness.world.entity_mut(balloon).insert(BalloonLimit(true));
            let by = left - crate::frame::shared_test_support::char_x(&harness, 0);
            desk.drag(&mut harness.world, body, (by, 0));
            desk.settle(&mut harness.world, "境目へ");
            let chosen = dpi_sync::evaluate(&harness.world, body, 0);
            desk.note_remembered(vec![format!("table_dpi={:?}", chosen.table_dpi)]);
            // 境目の向こうへ引いたバルーンは、本体のモニタの作業領域へ戻る。
            let outward = if left + width / 2 < border { 900 } else { -900 };
            desk.drag(&mut harness.world, balloon, (outward, 0));
            desk.settle(&mut harness.world, "バルーンを境目の向こうへ");
            desk.finish()
        });
        let placed = step(&steps, "境目へ");
        assert_eq!(placed.character(0).left, left, "{case}");
        let want = if left + width / 2 < border { 96 } else { 192 };
        assert_eq!(
            placed.remembered,
            [format!("table_dpi=Some({want})")],
            "{case}"
        );
        let balloon = step(&steps, "バルーンを境目の向こうへ").balloon(0);
        let edge = if want == 96 {
            balloon.right
        } else {
            balloon.left
        };
        assert_eq!(edge, border, "{case}: バルーンは端に寄る");
    }
}
