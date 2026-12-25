//! 席の望む前後の順を、本番の `frame_system` と確定段の系で偽の画面の重なりへ当てて固定する檻。

use areka_placement::chain_finalize::ChainFinalized;
use areka_placement::follow::end_osuwari;
use areka_placement::osuwari_args::{OsuwariTarget, OsuwariZOrder};
use areka_placement::seat_windows::{put_seat_state, seat_windows};
use areka_placement::source::GhostTitles;
use areka_placement::spawn::spawn_ghost_windows;
use areka_placement::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};
use areka_placement::test_support::fake_handle;
use areka_placement::test_support::other_windows::OWN_PROCESS;
use wintf::ecs::window::band_double::{Script, with_script};
use wintf::ecs::window::{
    WindowBandQueue, WindowBesidePlan, WindowFacts, ZOrderChainPlan, apply_window_band,
    apply_window_beside,
};

use super::super::super::zorder_test_support::placement;
use super::*;
use crate::window_state_cue::WindowStateDirective;
use crate::zorder_cue::ZOrderDirective;

#[path = "raise_on_talk_beside_tests.rs"]
mod raise_on_talk_beside;

const BROWSER: WindowId = WindowId(501);
const E: isize = EDITOR.0;
const W: isize = BROWSER.0;
/// 最初の席の窓（スコープ 0 のキャラクターとバルーン・スコープ 1 のキャラクターとバルーン）。
const A: [isize; 4] = [0x100, 0x101, 0x102, 0x103];
const B: [isize; 4] = [0x200, 0x201, 0x202, 0x203];
const C: [isize; 4] = [0x300, 0x301, 0x302, 0x303];

/// 最初の席の窓が EDITOR に座っている [`Rig`] と、偽の画面の重なり。
struct Stage {
    rig: Rig,
    screen: Script,
    now_ms: i64,
}

fn spec(target: OsuwariTarget, zorder: OsuwariZOrder) -> OsuwariSpec {
    OsuwariSpec {
        target,
        zorder,
        ..OsuwariSpec::default()
    }
}

/// 番号 `raw` の窓の手前か奥に座るオプション。
fn on(raw: isize, zorder: OsuwariZOrder) -> OsuwariSpec {
    spec(OsuwariTarget::Handle(raw as _), zorder)
}

impl Stage {
    /// 手前から奥へ `normal` の順に並んだ、最前面の窓の無い画面。
    fn new(zorder: OsuwariZOrder, normal: &[&[isize]]) -> Self {
        let mut rig = Rig::new(spec(OsuwariTarget::Active, zorder));
        let world = &mut rig.harness.world;
        world.init_resource::<WindowBesidePlan>();
        world.init_resource::<WindowBandQueue>();
        rig.os.borrow_mut().windows.push(app(BROWSER, LEFT, "Web"));
        let mut stage = Self {
            rig,
            screen: Script {
                other_apps: [E, W].into(),
                ..Script::default()
            },
            now_ms: 0,
        };
        stage.own_windows(&A);
        stage.stack(normal);
        stage
    }

    /// EDITOR が最前面の窓で、最初の席の窓がその手前に座り終えた画面。
    fn on_a_topmost_window() -> Self {
        let mut stage = Self::new(OsuwariZOrder::Front, &[&[E, W], &A]);
        stage.screen.in_band.insert(E, true);
        stage.round();
        assert_eq!(stage.order(), [&A[..], &[E, W]].concat());
        assert!(stage.is_topmost(), "前提: 最前面の並びへ入った");
        stage
    }

    /// ゴーストの窓を、偽の OS の窓にもする。
    fn own_windows(&mut self, raws: &[isize]) {
        let mut os = self.rig.os.borrow_mut();
        os.children.extend(raws.iter().map(|&raw| WindowFacts {
            process: OWN_PROCESS,
            ..app(WindowId(raw), LEFT, "ghost")
        }));
    }

    /// `index` 番目の席に、番号が `raws` の 2 スコープの窓を持たせる（席が無ければ足す）。
    fn ghost(&mut self, index: usize, raws: &[isize; 4]) -> GhostSeatId {
        let world = &mut self.rig.harness.world;
        let known = world
            .resource::<GhostSeatIndex>()
            .in_boot_order()
            .nth(index);
        let seat = known.unwrap_or_else(|| {
            let names = GhostSeatNames {
                name: String::new(),
                sakura_name: String::new(),
            };
            let seat = GhostSeatIndex::allocate(world, names).0;
            put_in_seat_map(world, seat, wiring().1);
            seat
        });
        let titles = GhostTitles::from_scope_titles([(0, "s".to_owned())]);
        let windows = spawn_ghost_windows(world, seat, &[placement(0), placement(1)], &titles);
        put_seat_state(world, seat, ChainFinalized);
        let entities = [0, 1].map(|s| [windows.char_window(s), windows.balloon_window(s)]);
        for (entity, &raw) in entities.as_flattened().iter().zip(raws) {
            let handle = fake_handle(raw as usize);
            world.entity_mut(entity.unwrap()).insert(handle);
        }
        self.own_windows(raws);
        seat
    }

    fn character(&self, seat: GhostSeatId, scope: usize) -> Entity {
        let windows = seat_windows(&self.rig.harness.world, seat).unwrap();
        windows.char_window(scope).unwrap()
    }

    /// お座りを始め、相手の窓に座ったことを確かめる。
    fn sit(&mut self, seat: GhostSeatId, scope: usize, spec: OsuwariSpec) {
        let window = self.character(seat, scope);
        let world = &mut self.rig.harness.world;
        world
            .entity_mut(window)
            .insert(ShownShellScale(ScaleRatio::ONE));
        assert!(begin_osuwari(
            world,
            seat,
            scope as u32,
            window,
            spec,
            true,
            &[]
        ));
        assert_eq!(self.seated(seat, scope), SeatedOn::Target, "前提");
    }

    fn seated(&self, seat: GhostSeatId, scope: usize) -> SeatedOn {
        let world = &self.rig.harness.world;
        let seat = world.get::<OsuwariSeat>(self.character(seat, scope));
        seat.unwrap().seated
    }

    fn stack(&mut self, normal: &[&[isize]]) {
        self.screen.z = normal.concat();
        self.screen.in_band = self.screen.z.iter().map(|&raw| (raw, false)).collect();
    }

    /// 相手の窓を読み直す知らせを立てる。
    fn notice(&mut self) {
        self.rig.os.borrow_mut().raised.facts = true;
    }

    fn notice_order(&mut self) {
        self.rig.os.borrow_mut().raised.order = true;
    }

    /// 本番の相を 1 フレーム回し、確定段の帯と相手の隣の系を当てる。書いた窓を返す。
    fn round(&mut self) -> Vec<isize> {
        self.frame();
        self.finalize()
    }

    fn frame(&mut self) {
        self.now_ms += 16;
        self.rig.frame(self.now_ms);
    }

    fn finalize(&mut self) -> Vec<isize> {
        let world = &mut self.rig.harness.world;
        let ((), used) = with_script(std::mem::take(&mut self.screen), || {
            apply_window_band(world);
            apply_window_beside(world);
        });
        self.screen = used;
        if let Some(mut chain) = world.get_resource_mut::<ZOrderChainPlan>() {
            chain.dirty = false;
        }
        self.screen.writes.drain(..).map(|(raw, ..)| raw).collect()
    }

    fn order(&self) -> &[isize] {
        &self.screen.z
    }

    /// 最初の席の窓が全部、最前面の窓か（混ざっていたら落ちる）。
    fn is_topmost(&self) -> bool {
        let topmost = A.map(|raw| self.screen.in_band[&raw]);
        assert!(topmost.iter().all(|&t| t == topmost[0]), "{topmost:?}");
        topmost[0]
    }

    fn has_item(&self, seat: GhostSeatId) -> bool {
        let plan = self.rig.harness.world.resource::<WindowBesidePlan>();
        plan.contains(seat.chain_key())
    }

    fn wiring(&mut self) -> &mut RuntimeWiring {
        in_seat_map_mut::<RuntimeWiring>(&mut self.rig.harness.world, SEAT).unwrap()
    }
}

#[test]
fn every_window_of_the_ghost_goes_beside_the_target_together() {
    let front: [&[isize]; 3] = [&[W], &A, &[E]];
    let back: [&[isize]; 3] = [&[W], &[E], &A];
    for (zorder, start, expected) in [
        (OsuwariZOrder::Front, back, front),
        (OsuwariZOrder::Back, front, back),
    ] {
        let mut stage = Stage::new(zorder, &start);
        let window = stage.rig.window;
        // 隠れている窓も同じに移す。
        stage
            .rig
            .harness
            .world
            .entity_mut(window)
            .insert(WindowHidden);

        stage.round();

        assert_eq!(stage.order(), expected.concat(), "{zorder:?}");
        assert!(stage.round().is_empty(), "同じ順は書き直さない");
    }
}

#[test]
fn the_smallest_sitting_scope_decides_the_target_and_the_side() {
    let mut stage = Stage::new(OsuwariZOrder::Front, &[&[W], &A, &[E]]);
    stage.sit(SEAT, 0, on(W, OsuwariZOrder::Back));
    stage.stack(&[&A, &[E, W]]);

    stage.round();
    assert_eq!(stage.order(), [&[E, W], &A[..]].concat());

    let window = stage.character(SEAT, 0);
    end_osuwari(&mut stage.rig.harness.world, window, Anchor::Bottom, true);
    stage.round();
    assert_eq!(stage.order(), [&A[..], &[E, W]].concat());
}

#[test]
fn a_scope_sitting_on_a_window_of_its_own_ghost_is_skipped() {
    for own in [A[2], A[3]] {
        let mut stage = Stage::new(OsuwariZOrder::Back, &[&A, &[E]]);
        stage.sit(SEAT, 0, on(own, OsuwariZOrder::Front));

        stage.round();

        assert_eq!(stage.order(), [&[E], &A[..]].concat());
    }
}

#[test]
fn the_ghost_leaves_the_topmost_windows_when_it_no_longer_sits_on_the_target() {
    let clipped: fn(&mut Stage) = |stage| {
        stage.rig.move_editor(-5000);
    };
    let closed: fn(&mut Stage) = |stage| {
        let mut os = stage.rig.os.borrow_mut();
        os.close(EDITOR);
        os.foreground = None;
        os.raised.facts = true;
    };
    let grouped: fn(&mut Stage) = |stage| {
        let world = &mut stage.rig.harness.world;
        seed_sticky_descript(world, SEAT, None);
        let tokens = ["0".to_owned(), "1".to_owned()];
        assert!(apply_set_sticky(world, SEAT, &tokens));
    };
    let stopped: fn(&mut Stage) = |stage| {
        let window = stage.rig.window;
        end_osuwari(&mut stage.rig.harness.world, window, Anchor::Bottom, true);
    };
    for (name, leave) in [
        ("clipped", clipped),
        ("closed", closed),
        ("grouped", grouped),
        ("stopped", stopped),
    ] {
        let mut stage = Stage::on_a_topmost_window();

        leave(&mut stage);
        stage.round();

        assert!(!stage.is_topmost(), "{name}");
        assert!(!stage.has_item(SEAT), "{name}");
        if name == "clipped" {
            assert_eq!(stage.seated(SEAT, SCOPE), SeatedOn::Base, "前提: 見切れ");
            assert!(stage.rig.seat().target.is_some(), "前提: 相手は在る");
        }
    }
}

#[test]
fn a_ghost_that_does_not_sit_does_not_touch_the_plan() {
    let mut stage = Stage::new(OsuwariZOrder::Front, &[&A, &[E]]);
    let window = stage.rig.window;
    end_osuwari(&mut stage.rig.harness.world, window, Anchor::Bottom, true);
    stage.round();
    stage.rig.harness.world.clear_trackers();

    stage.notice();
    stage.round();

    let world = &stage.rig.harness.world;
    assert!(!world.is_resource_changed::<WindowBesidePlan>());
}

#[test]
fn only_the_later_of_two_ghosts_sitting_on_each_other_gives_way() {
    let front = OsuwariZOrder::Front;
    let mut stage = Stage::new(front, &[&[E, W], &B, &A]);
    let later = stage.ghost(1, &B);
    stage.sit(SEAT, 1, on(B[0], front));
    stage.sit(later, 0, on(A[0], front));

    let written = stage.round();
    assert_eq!(stage.order(), [&[E, W], &A[..], &B].concat());
    assert!(written.iter().all(|raw| A.contains(raw)), "{written:x?}");

    for _ in 0..4 {
        stage.notice();
        stage.notice_order();
        assert!(stage.round().is_empty(), "書き込みが続く");
    }
    assert!(stage.has_item(SEAT) && !stage.has_item(later));
    assert_eq!(stage.seated(SEAT, 1), SeatedOn::Target);
    assert_eq!(stage.seated(later, 0), SeatedOn::Target);
}

#[test]
fn the_later_ghost_gives_way_even_when_the_two_sides_differ() {
    let mut stage = Stage::new(OsuwariZOrder::Front, &[&[E, W], &B, &A]);
    let later = stage.ghost(1, &B);
    stage.sit(SEAT, 1, on(B[1], OsuwariZOrder::Front));
    stage.sit(later, 0, on(A[0], OsuwariZOrder::Back));

    stage.round();
    let expected = [&[E, W, B[0]], &A[..], &B[1..]].concat();
    assert_eq!(stage.order(), expected);

    for _ in 0..4 {
        stage.notice();
        stage.notice_order();
        assert!(stage.round().is_empty(), "書き込みが続く");
    }
    assert_eq!(stage.order(), expected);
    assert!(stage.has_item(SEAT) && !stage.has_item(later));
}

#[test]
fn one_of_three_ghosts_sitting_in_a_ring_gives_way() {
    let front = OsuwariZOrder::Front;
    let mut stage = Stage::new(front, &[&[E, W], &C, &B, &A]);
    let (second, third) = (stage.ghost(1, &B), stage.ghost(2, &C));
    stage.sit(SEAT, 1, on(B[0], front));
    stage.sit(second, 0, on(C[0], front));
    stage.sit(third, 0, on(A[0], front));

    stage.round();
    stage.notice();
    stage.round();

    assert_eq!(stage.order(), [&[E, W], &A[..], &B, &C].concat());
    stage.notice();
    assert!(stage.round().is_empty(), "書き込みが続く");
    assert!(stage.has_item(second) && !stage.has_item(third));
}

#[test]
fn a_ghost_outside_the_ring_keeps_its_order() {
    let front = OsuwariZOrder::Front;
    let mut stage = Stage::new(front, &[&[E, W], &A, &B, &C]);
    let (second, third) = (stage.ghost(1, &B), stage.ghost(2, &C));
    stage.sit(SEAT, 1, on(B[0], front));
    stage.sit(second, 0, on(A[0], front));
    stage.sit(third, 0, on(A[0], front));

    stage.round();

    assert_eq!(stage.order(), [&[E, W], &C[..], &A, &B].concat());
    assert!(stage.has_item(third) && !stage.has_item(second));
}

#[test]
fn each_trigger_repairs_an_order_that_changed() {
    let mut stage = Stage::new(OsuwariZOrder::Back, &[&[E], &A]);
    let (window_state_tx, window_state_rx) = std::sync::mpsc::channel();
    let (zorder_tx, zorder_rx) = std::sync::mpsc::channel();
    let wiring = stage.wiring();
    wiring.window_state.rx = Some(window_state_rx);
    wiring.zorder_rx = zorder_rx;
    stage.round();
    let changed = [&A[..], &[E]].concat();
    let right = [&[E], &A[..]].concat();
    assert_eq!(stage.order(), right);

    stage.stack(&[&A, &[E]]);
    assert!(stage.round().is_empty(), "きっかけが無ければ調べない");
    assert_eq!(stage.order(), changed);
    stage.notice();
    stage.round();
    assert_eq!(stage.order(), right, "相手の知らせ");

    stage.stack(&[&A, &[E]]);
    stage.notice_order();
    stage.round();
    assert_eq!(stage.order(), right, "重なりの変化");

    window_state_tx.send(WindowStateDirective::Raise).unwrap();
    assert!(!stage.round().is_empty());
    assert_eq!(stage.order(), right, "手前へ出す指令");

    stage.stack(&[&A, &[E]]);
    let tokens = vec!["1".to_owned(), "0".to_owned()];
    zorder_tx.send(ZOrderDirective::Set { tokens }).unwrap();
    stage.round();
    assert_eq!(stage.order(), right, "鎖の計画の変化");
}

/// 書いても望みの順にならなかった後、重なりの変化だけでは書き直さず、ほかのきっかけで直す。
#[test]
fn an_order_change_alone_does_not_retry_a_write_that_had_no_effect() {
    let mut stage = Stage::new(OsuwariZOrder::Back, &[&A, &[E]]);
    stage.screen.stuck = A.into();
    assert!(!stage.round().is_empty());
    stage.screen.stuck.clear();

    stage.notice_order();
    assert!(stage.round().is_empty());

    stage.notice();
    stage.round();
    assert_eq!(stage.order(), [&[E], &A[..]].concat());
}

#[test]
fn a_return_from_topmost_that_failed_is_retried_without_a_target() {
    let mut stage = Stage::on_a_topmost_window();
    stage.screen.stuck = A.into();
    stage.rig.os.borrow_mut().close(EDITOR);
    stage.rig.os.borrow_mut().foreground = None;
    stage.notice();
    stage.round();
    assert!(stage.is_topmost() && stage.rig.seat().target.is_none());
    stage.screen.stuck.clear();

    stage.notice();
    stage.round();

    assert!(!stage.is_topmost());
}
