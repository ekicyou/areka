//! バルーンの拡大率の檻の足場（窓を処理する順と、2 つの窓が進むフレームを選んで、関門を通った窓の処理へ渡す）。

use std::collections::BTreeMap;
use std::sync::mpsc::channel;
use std::time::Instant;

use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::{DisplayZoom, TargetId};
use areka_interface::skin::SkinKind;
use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use areka_placement::descript_window_keys::read_balloon_syncscale;
use areka_placement::dpi_sync::{self, DpiSyncHold};
use areka_placement::face_windowposition::apply_face_windowposition;
use areka_placement::follow::{MonitorDpiEntry, MonitorDpiTable, ResizeRule, on_balloon_drag};
use areka_placement::layout_basis::{LateExtent, note_late_extent};
use areka_placement::reseed::{apply_shell_descript, reanchor_char_windows};
use areka_placement::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::resolver::RectPx;
use areka_placement::script_balloon::{
    OffsetAxis, ScriptAlign, ScriptBalloonUnsettled, ScriptOffset, apply_script_balloon_align,
    apply_script_balloon_offset, resettle_script_balloons,
};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::seat_windows::seat_windows;
use areka_placement::source::DescriptSource;
use areka_placement::spawn::BalloonKeywordBase;
use areka_placement::waiting_balloon_ops::swap_balloon_author_dpi;
use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::entity::Entity;
use wintf::ecs::drag::{DragConfig, DragEndEvent, DragEvent, OnDragEnd, WindowDragging};
use wintf::ecs::pointer::Phase;
use wintf::ecs::{DPI, Point, SizeI, WindowPos};

use super::super::display_scaling::{
    display_scaling_phase_with, relink_after_shell_switch, standard_sizes_before,
    write_swapped_standard_sizes,
};
use super::super::display_scaling_test_support::{FakeTarget, FakeZoomPresenter};
use super::super::rescale::RescaleWindow;
use super::super::shared_test_support::steady_harness;
use super::super::switch::next_default_basis;
use super::super::test_support::{FrameHarness, placement_basis, s2_work_area_for_dpi, size_of};
use super::super::transition_test_support::{offset_of, set_position, window_pos_of};
use super::super::{balloon_target, shell_target};
use super::{GhostWindowKind, settle_proceeding_windows};
use crate::scaling_write::ScalingChange;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

/// 動かす窓のスコープ（もう 1 つのスコープは拡大率を変えない）。
const SCOPE: usize = 0;

/// 100% でのキャラクターとバルーンの大きさ。
const CHAR_SIZE: (i32, i32) = (400, 400);
const BALLOON_SIZE: (i32, i32) = (300, 200);

/// 檻のモニタの作業領域の下端（拡大率 100%）。
const GROUND: i32 = 1444;

/// バルーンを置くのが台本の命令か、descript か。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame) enum PlacedBy {
    Script,
    Descript,
}

/// 2 つの窓の拡大率の変わりが、どのフレームで処理されるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame) enum Split {
    /// 同じフレームで両方。
    SameFrame,
    /// 拡大率は同じフレームで変わり、後の窓は整合待ちの札で次のフレームまで待つ。
    SecondHeld,
    /// 後の窓は拡大率そのものが次のフレームで変わる。
    SecondLater,
}

/// 拡大率 100% に落ち着いた席と、その偽の表示層。
pub(in crate::frame) struct RescaleSeat {
    pub harness: FrameHarness,
    pub fake: FakeZoomPresenter,
    /// バルーンが今出している面の `windowposition`。
    face: (WindowPosition, WindowPositionRaw),
    /// まだ 1 度も出ていない窓の、出たときの絵。
    unshown: Vec<(GhostWindowKind, FakeTarget)>,
}

impl RescaleSeat {
    /// バルーンを `align` の標準の位置に据え、相を 1 度回して全部の窓を通した席。
    pub(in crate::frame) fn new(align: ScriptAlign, by: PlacedBy) -> Self {
        let mut harness = steady_harness();
        harness.set_work_area_source_for_dpi(96);
        let (c, b) = (harness.char_window(SCOPE), harness.balloon_window(SCOPE));
        for (window, (w, h)) in [(c, CHAR_SIZE), (b, BALLOON_SIZE)] {
            harness.world.get_mut::<WindowPos>(window).expect("窓").size = Some(SizeI::new(w, h));
        }
        for scope in harness.scopes().to_vec() {
            for window in [harness.char_window(scope), harness.balloon_window(scope)] {
                let size = size_of(&harness.world, window).expect("窓の大きさ");
                harness.world.entity_mut(window).insert(NativeExtent {
                    w: size.width as u32,
                    h: size.height as u32,
                });
            }
        }
        let x = window_pos_of(&harness, c).x;
        set_position(&mut harness, c, Point::new(x, GROUND - CHAR_SIZE.1));

        let mut shell_kv = BTreeMap::new();
        let mut keyword = None;
        if by == PlacedBy::Descript {
            match &align {
                ScriptAlign::Left => {}
                ScriptAlign::Right => {
                    shell_kv.insert("sakura.balloon.alignment".to_string(), "right".to_string());
                }
                ScriptAlign::Center => keyword = Some("center"),
                ScriptAlign::Bottom => keyword = Some("bottom"),
                ScriptAlign::Top | ScriptAlign::None | ScriptAlign::Unknown(_) => {
                    panic!("この足場が descript で組まない向き: {align:?}")
                }
            }
        }
        let mut basis = placement_basis(shell_kv, harness.scopes().len());
        // 画面の内へ押し戻さない指定にする。押し戻された窓をずらすと、ずらした量が位置の差に出ない。
        let face = face_value(keyword, None);
        basis.balloon.windowpositions.insert(SCOPE, face.clone());
        harness.world.put_first_seat_state(basis);
        assert!(reset_balloon_positions(
            &mut harness.world,
            SEAT,
            BalloonResetTrigger::Script
        ));
        if by == PlacedBy::Script {
            assert!(apply_script_balloon_align(
                &mut harness.world,
                SEAT,
                SCOPE as u32,
                align,
                true
            ));
        }

        let mut fake = FakeZoomPresenter::of(&harness);
        harness.run_dpi_phase(&mut fake);
        let _ = harness.drain_writes();
        RescaleSeat {
            harness,
            fake,
            face,
            unshown: Vec::new(),
        }
    }

    /// 台本が左右を自動にした 2 つのスコープの席。キャラクターの幅は `widths` で、作業領域の右端から
    /// スコープの順に左へ並ぶ。
    pub(in crate::frame) fn auto_pair(widths: [i32; 2]) -> Self {
        let mut seat = RescaleSeat::new(ScriptAlign::Left, PlacedBy::Descript);
        let mut right = s2_work_area_for_dpi(96).right;
        for (scope, width) in widths.into_iter().enumerate() {
            right -= width;
            let at = Point::new(right, GROUND - CHAR_SIZE.1);
            for (kind, at, (w, h)) in [
                (GhostWindowKind::Char, at, (width, CHAR_SIZE.1)),
                (
                    GhostWindowKind::Balloon,
                    Point::new(at.x - BALLOON_SIZE.0, at.y),
                    BALLOON_SIZE,
                ),
            ] {
                let window = seat.window_of(scope, kind);
                set_position(&mut seat.harness, window, at);
                let mut window = seat.harness.world.entity_mut(window);
                window.get_mut::<WindowPos>().expect("窓").size = Some(SizeI::new(w, h));
                window.insert(NativeExtent {
                    w: w as u32,
                    h: h as u32,
                });
            }
        }
        seat.fake = FakeZoomPresenter::of(&seat.harness);
        for scope in 0..widths.len() {
            for kind in [GhostWindowKind::Char, GhostWindowKind::Balloon] {
                let window = seat.window_of(scope, kind);
                note_late_extent(&mut seat.harness.world, window, None);
            }
        }
        for scope in 0..widths.len() {
            assert!(apply_script_balloon_align(
                &mut seat.harness.world,
                SEAT,
                scope as u32,
                ScriptAlign::None,
                true
            ));
        }
        seat
    }

    /// 左の標準から `shift` だけずれた位置を記憶から戻し、2 つの窓が初めて出る前に、台本が `align` に置いた席。
    pub(in crate::frame) fn restored_before_first_show(
        align: ScriptAlign,
        shift: (i32, i32),
    ) -> Self {
        let mut seat = RescaleSeat::new(ScriptAlign::Left, PlacedBy::Descript);
        let world = &mut seat.harness.world;
        let (left, top) = (-BALLOON_SIZE.0 + shift.0, shift.1);
        let saved = remembered((left, top));
        let windows = seat_windows(world, SEAT).expect("窓の一式").clone();
        let basis = world
            .first_seat_state::<DefaultPlacementBasis>()
            .expect("材料")
            .clone();
        apply_shell_descript(world, &windows, &basis.source, &basis.balloon, &saved);
        assert_eq!(seat.offset(), (left, top), "前提: 記憶の位置に戻った");

        seat.unshow();
        assert!(apply_script_balloon_align(
            &mut seat.harness.world,
            SEAT,
            SCOPE as u32,
            align,
            false
        ));
        seat
    }

    /// 2 つの窓を、まだ 1 度も出ていない窓にする。
    pub(in crate::frame) fn unshow(&mut self) {
        for kind in [GhostWindowKind::Char, GhostWindowKind::Balloon] {
            let window = self.window(kind);
            // 出たことの無い窓には、元の大きさも、描いたときの大きさの答えも無い。
            self.harness
                .world
                .entity_mut(window)
                .remove::<NativeExtent>();
            let target = self.fake.targets.remove(&target_of(kind)).expect("target");
            self.unshown.push((kind, target));
        }
    }

    /// 1 フレームで `kinds` の窓を元の大きさ `native` の面で初めて出し、大きさの突合と着地の解き直しを本番の順で行う。
    pub(in crate::frame) fn first_show(
        &mut self,
        kinds: &[(GhostWindowKind, (u32, u32))],
    ) -> (i32, i32) {
        self.harness.advance_frame();
        for &(kind, native) in kinds {
            let at = self
                .unshown
                .iter()
                .position(|(k, _)| *k == kind)
                .expect("まだ出ていない窓");
            let (_, target) = self.unshown.remove(at);
            self.fake.targets.insert(target_of(kind), target);
            self.show_face(kind, native);
        }
        self.land();
        let char_shown = self
            .fake
            .targets
            .contains_key(&target_of(GhostWindowKind::Char));
        resettle_script_balloons(&mut self.harness.world, SEAT, &|scope| {
            scope == SCOPE as u32 && char_shown
        });
        self.offset()
    }

    /// 着地の前の印が残っているか。
    pub(in crate::frame) fn is_unsettled(&self) -> bool {
        self.harness
            .world
            .get::<ScriptBalloonUnsettled>(self.window(GhostWindowKind::Char))
            .is_some()
    }

    /// 利用者がバルーンを今の位置から `shift` だけ動かし終える（掴み、動かし、離す）。
    pub(in crate::frame) fn user_moves(&mut self, shift: (i32, i32)) {
        user_moves_balloon(&mut self.harness, SCOPE, shift);
    }

    /// 掴んでいるバルーンを今の位置から `shift` だけずらす。離すまでは、言葉で決めた位置の材料が残る。
    pub(in crate::frame) fn drag(&mut self, shift: (i32, i32)) {
        drag_balloon(&mut self.harness, SCOPE, shift);
    }

    /// 利用者がバルーンを掴む。`movable` が偽なら、動かせない指定で効かないドラッグにする。
    pub(in crate::frame) fn grab(&mut self, movable: bool) {
        grab_balloon(&mut self.harness, SCOPE, movable);
    }

    /// 掴んだバルーンを、窓の今の位置で離す（本番の離したときの口）。
    pub(in crate::frame) fn release(&mut self) {
        release_balloon(&mut self.harness, SCOPE);
    }

    /// 台本がバルーンの向きを変える。
    pub(in crate::frame) fn align(&mut self, align: ScriptAlign, landed: bool) {
        assert!(apply_script_balloon_align(
            &mut self.harness.world,
            SEAT,
            SCOPE as u32,
            align,
            landed
        ));
    }

    /// 台本が、着地の後のバルーンのずらしを絶対の値で変える。
    pub(in crate::frame) fn set_offset(&mut self, (x, y): (i32, i32)) {
        assert!(apply_script_balloon_offset(
            &mut self.harness.world,
            SEAT,
            SCOPE as u32,
            ScriptOffset {
                x: OffsetAxis::Absolute(x),
                y: OffsetAxis::Absolute(y),
            },
            true
        ));
    }

    /// バルーンの面の `windowposition` が替わる（`x` は数か言葉）。画面の内へ押し戻さない指定は保つ。
    pub(in crate::frame) fn face(&mut self, x: Option<&str>, y: Option<i32>) {
        self.face = face_value(x, y);
        apply_face_windowposition(&mut self.harness.world, SEAT, SCOPE, self.face.clone());
    }

    /// シェルだけの表示倍率を `percent` にする（バルーンは連動させない）。
    pub(in crate::frame) fn scale_shell(&mut self, percent: u16) {
        let (tx, rx) = channel();
        for change in [
            ScalingChange::BalloonSync(false),
            ScalingChange::Shell(DisplayZoom::new(percent).expect("表示倍率")),
        ] {
            tx.send(change).expect("受け口");
        }
        display_scaling_phase_with(
            &mut self.fake,
            &rx,
            &mut self.harness.capped,
            SEAT,
            &mut self.harness.world,
        );
    }

    /// `shell_kv` のシェルへ切り替える（配置に関わる後始末を本番の順で行う）。`saved` は、資産づくりが読んだ記憶のずらし。
    pub(in crate::frame) fn switch_shell(
        &mut self,
        shell_kv: &[(&str, &str)],
        saved: Option<(i32, i32)>,
    ) {
        let world = &mut self.harness.world;
        let before = standard_sizes_before(world, SEAT);
        let old = world
            .first_seat_state::<DefaultPlacementBasis>()
            .expect("材料")
            .clone();
        let source = DescriptSource {
            shell_kv: shell_kv
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..old.source
        };
        let mut balloon = old.balloon;
        balloon.windowpositions.insert(SCOPE, self.face.clone());
        relink_after_shell_switch(
            &mut self.fake,
            &mut self.harness.capped,
            SEAT,
            world,
            read_balloon_syncscale(&source.ghost_kv, &source.shell_kv),
        );
        let windows = seat_windows(world, SEAT).expect("窓の一式").clone();
        let restored: Vec<_> = saved.into_iter().flat_map(remembered).collect();
        apply_shell_descript(world, &windows, &source, &balloon, &restored);
        reanchor_char_windows(world, &windows);
        let basis = next_default_basis(world, SEAT, source, balloon);
        world.put_first_seat_state(basis);
        write_swapped_standard_sizes(world, SEAT, SkinKind::Shell, &before, &Default::default());
    }

    /// 作者の DPI が `author_dpi` で、面の `windowposition.x` が `x` のバルーンへ切り替える（材料の入れ替えと面の値を本番の順で届ける）。
    pub(in crate::frame) fn switch_balloon(&mut self, author_dpi: u16, x: Option<&str>) {
        // 本番と同じく、材料を入れ替える前に新しい絵が出ている。新しいバルーンの絵は、見た目の
        // 大きさが同じで、元の大きさが作者の DPI の比だけ違う。
        let balloon = target_of(GhostWindowKind::Balloon);
        let mut unshown = self.unshown.iter_mut();
        let target = match self.fake.targets.get_mut(&balloon) {
            Some(target) => target,
            None => unshown
                .find_map(|(kind, target)| (*kind == GhostWindowKind::Balloon).then_some(target))
                .expect("まだ出ていないバルーン"),
        };
        let (from, to) = (u32::from(target.author_dpi), u32::from(author_dpi));
        target.native = (target.native.0 * to / from, target.native.1 * to / from);
        target.author_dpi = author_dpi;
        match self
            .fake
            .targets
            .get(&balloon)
            .map(|t| (t.visible, t.native))
        {
            Some((true, _)) => self.show(GhostWindowKind::Balloon),
            // 置き換えの表示は、見えない窓にも新しい絵の元の大きさを書く。
            Some((false, (w, h))) => {
                let window = self.window(GhostWindowKind::Balloon);
                let native = NativeExtent { w, h };
                self.harness.world.entity_mut(window).insert(native);
            }
            None => {}
        }
        let swapped = swap_balloon_author_dpi(&mut self.harness.world, SEAT, author_dpi);
        assert!(swapped.is_some(), "前提: 作者の DPI が替わる");
        self.face(x, None);
    }

    /// 位置の初期化で、バルーンを今の標準の位置へ戻す。
    pub(in crate::frame) fn reset(&mut self) {
        self.reset_by(BalloonResetTrigger::Script);
    }

    /// 入口 `trigger` から選んだ位置の初期化。
    pub(in crate::frame) fn reset_by(&mut self, trigger: BalloonResetTrigger) {
        assert!(reset_balloon_positions(
            &mut self.harness.world,
            SEAT,
            trigger
        ));
    }

    /// 言葉で決めた位置の材料が残っているか。
    pub(in crate::frame) fn keyword_pending(&self) -> bool {
        self.harness
            .world
            .get::<BalloonKeywordBase>(self.window(GhostWindowKind::Char))
            .is_some()
    }

    pub(in crate::frame) fn window(&self, kind: GhostWindowKind) -> Entity {
        self.window_of(SCOPE, kind)
    }

    pub(in crate::frame) fn window_of(&self, scope: usize, kind: GhostWindowKind) -> Entity {
        match kind {
            GhostWindowKind::Char => self.harness.char_window(scope),
            GhostWindowKind::Balloon => self.harness.balloon_window(scope),
        }
    }

    /// 窓の位置で見た、キャラクターの左上からバルーンの左上まで。
    pub(in crate::frame) fn shown_offset(&self) -> (i32, i32) {
        let [c, b] = [GhostWindowKind::Char, GhostWindowKind::Balloon]
            .map(|kind| window_pos_of(&self.harness, self.window(kind)));
        (b.x - c.x, b.y - c.y)
    }

    /// 追従の値が持つ、キャラクターから見たバルーンの位置。
    pub(in crate::frame) fn offset(&self) -> (i32, i32) {
        let offset = offset_of(&self.harness, SCOPE);
        (offset.x, offset.y)
    }

    /// 2 つの窓を拡大率 `to` へ移す。`first` を先に処理し、処理したフレームごとの位置を返す。
    pub(in crate::frame) fn move_both(
        &mut self,
        to: u16,
        first: GhostWindowKind,
        split: Split,
    ) -> Vec<(i32, i32)> {
        let second = match first {
            GhostWindowKind::Char => GhostWindowKind::Balloon,
            GhostWindowKind::Balloon => GhostWindowKind::Char,
        };
        match split {
            Split::SameFrame => {
                self.set_dpi(&[first, second], to);
                vec![self.run_frame(&[first, second], &[])]
            }
            Split::SecondHeld => {
                self.set_dpi(&[first, second], to);
                vec![
                    self.run_frame(&[first, second], &[second]),
                    self.run_frame(&[second], &[]),
                ]
            }
            Split::SecondLater => vec![self.move_one(to, first), self.move_one(to, second)],
        }
    }

    /// `kind` の窓だけを拡大率 `to` へ移す。
    pub(in crate::frame) fn move_one(&mut self, to: u16, kind: GhostWindowKind) -> (i32, i32) {
        self.set_dpi(&[kind], to);
        self.run_frame(&[kind], &[])
    }

    pub(in crate::frame) fn set_dpi(&mut self, kinds: &[GhostWindowKind], dpi: u16) {
        for &kind in kinds {
            let window = self.window(kind);
            self.harness
                .world
                .entity_mut(window)
                .insert(DPI::from_dpi(dpi, dpi));
        }
    }

    /// フレームを 1 つ進め、`order` の窓を関門に掛けて、通った窓をその順で処理する。
    /// `waiting` の窓は、モニタの表が追いついていないので札で待つ。
    pub(in crate::frame) fn run_frame(
        &mut self,
        order: &[GhostWindowKind],
        waiting: &[GhostWindowKind],
    ) -> (i32, i32) {
        let of_scope = |kinds: &[GhostWindowKind]| -> Vec<_> {
            kinds.iter().map(|&kind| (SCOPE, kind)).collect()
        };
        self.run_frame_of(&of_scope(order), &of_scope(waiting));
        self.offset()
    }

    /// [`run_frame`](Self::run_frame) の、スコープと窓の組を選べる版。
    pub(in crate::frame) fn run_frame_of(
        &mut self,
        order: &[(usize, GhostWindowKind)],
        waiting: &[(usize, GhostWindowKind)],
    ) {
        self.lag_monitor_table(waiting);
        let now = self.harness.advance_frame();
        let mut proceed = Vec::new();
        for &(scope, kind) in order {
            let window = self.window_of(scope, kind);
            if dpi_sync::apply_dpi_phase_gate(&mut self.harness.world, window, now) {
                proceed.push(RescaleWindow {
                    window,
                    scope,
                    kind,
                    rule: ResizeRule::Anchor,
                });
            }
        }
        for &(scope, kind) in order {
            assert_eq!(
                self.harness
                    .world
                    .get::<DpiSyncHold>(self.window_of(scope, kind))
                    .is_some(),
                waiting.contains(&(scope, kind)),
                "前提: 待つ窓だけに札がある: {scope} {kind:?}"
            );
        }
        settle_proceeding_windows(&mut self.fake, SEAT, &mut self.harness.world, &proceed);
    }

    /// `kinds` の窓を見えなくする（大きさは、次に出たときに届く）。
    pub(in crate::frame) fn hide(&mut self, kinds: &[GhostWindowKind]) {
        for &kind in kinds {
            self.fake.target_mut(target_of(kind)).visible = false;
        }
    }

    /// `kind` の窓を、作者の DPI が 96 なら元の大きさが `native` になる面へ替えて出す。大きさは次の突合で届く。
    pub(in crate::frame) fn show_face(&mut self, kind: GhostWindowKind, native: (u32, u32)) {
        let target = self.fake.target_mut(target_of(kind));
        let author = u32::from(target.author_dpi);
        target.native = (native.0 * author / 96, native.1 * author / 96);
        self.show(kind);
    }

    /// `kind` の窓を今の面のまま出す。大きさは次の突合で届く。
    pub(in crate::frame) fn show(&mut self, kind: GhostWindowKind) {
        self.fake.show(&mut self.harness.world, target_of(kind));
    }

    /// 届いた大きさを窓へ合わせ、追従の値を返す（本番で拡大率の相の後に来る突合）。
    pub(in crate::frame) fn land(&mut self) -> (i32, i32) {
        self.harness.run_reconcile(&mut self.fake);
        self.offset()
    }

    pub(in crate::frame) fn size(&self, kind: GhostWindowKind) -> (i32, i32) {
        let size = size_of(&self.harness.world, self.window(kind)).expect("窓の大きさ");
        (size.width, size.height)
    }

    /// `kind` の窓に、まだ届いていない大きさの控えがあるか。
    pub(in crate::frame) fn is_late(&self, kind: GhostWindowKind) -> bool {
        self.harness
            .world
            .get::<LateExtent>(self.window(kind))
            .is_some()
    }

    /// `waiting` の窓の中心にだけ、窓と違う拡大率のモニタを置いた表にする（空なら空の表＝どの窓も待たない）。
    fn lag_monitor_table(&mut self, waiting: &[(usize, GhostWindowKind)]) {
        let entries = waiting
            .iter()
            .map(|&(scope, kind)| {
                let window = self.window_of(scope, kind);
                let world = &self.harness.world;
                let dpi = world.get::<DPI>(window).expect("DPI").dpi_x;
                let pos = world.get::<WindowPos>(window).expect("窓");
                let (at, size) = (pos.position.expect("位置"), pos.size.expect("大きさ"));
                let (cx, cy) = (at.x + size.width / 2, at.y + size.height / 2);
                MonitorDpiEntry {
                    bounds: RectPx {
                        left: cx - 1,
                        top: cy - 1,
                        right: cx + 2,
                        bottom: cy + 2,
                    },
                    dpi: u32::from(dpi) * 2,
                    handle: 1,
                    is_primary: true,
                }
            })
            .collect();
        self.harness
            .set_monitor_dpi_table(MonitorDpiTable { entries });
    }
}

/// 記憶に残ったバルーンのずらし。
fn remembered((x, y): (i32, i32)) -> [(PersistKey, String); 2] {
    [(Axis::X, x), (Axis::Y, y)].map(|(axis, v)| {
        let scope = SCOPE as u32;
        (PersistKey::BalloonOffset { scope, axis }, v.to_string())
    })
}

fn face_value(x: Option<&str>, y: Option<i32>) -> (WindowPosition, WindowPositionRaw) {
    (
        WindowPosition::new(x.and_then(|x| x.parse().ok()), y),
        WindowPositionRaw::new(x.map(str::to_string), Some("0".to_string())),
    )
}

fn target_of(kind: GhostWindowKind) -> TargetId {
    match kind {
        GhostWindowKind::Char => shell_target(SCOPE as u32),
        GhostWindowKind::Balloon => balloon_target(SCOPE as u32),
    }
}

/// 利用者がバルーンを今の位置から `shift` だけ動かし終える（掴み、動かし、離す）。
pub(in crate::frame) fn user_moves_balloon(
    harness: &mut FrameHarness,
    scope: usize,
    shift: (i32, i32),
) {
    grab_balloon(harness, scope, true);
    drag_balloon(harness, scope, shift);
    release_balloon(harness, scope);
}

/// 掴んでいるバルーンを今の位置から `shift` だけずらした形にする（単独ドラッグのハンドラを本番の引数で呼ぶ）。
fn drag_balloon(harness: &mut FrameHarness, scope: usize, shift: (i32, i32)) {
    let balloon = harness.balloon_window(scope);
    let at = window_pos_of(harness, balloon);
    set_position(harness, balloon, Point::new(at.x + shift.0, at.y + shift.1));
    let ev = Phase::Bubble(DragEvent {
        target: balloon,
        start_position: Point::new(0, 0),
        position: Point::new(0, 0),
        timestamp: Instant::now(),
    });
    assert!(!on_balloon_drag(&mut harness.world, balloon, balloon, &ev));
}

/// 利用者がバルーンを掴む。`movable` が偽なら、動かせない指定で効かないドラッグにする。
pub(in crate::frame) fn grab_balloon(harness: &mut FrameHarness, scope: usize, movable: bool) {
    let balloon = harness.balloon_window(scope);
    let mut entity = harness.world.entity_mut(balloon);
    entity.insert(WindowDragging);
    entity
        .get_mut::<DragConfig>()
        .expect("DragConfig")
        .move_window = movable;
}

/// 掴んだバルーンを、窓の今の位置で離す（本番の離したときの口）。
pub(in crate::frame) fn release_balloon(harness: &mut FrameHarness, scope: usize) {
    let balloon = harness.balloon_window(scope);
    let world = &mut harness.world;
    let on_end = world.get::<OnDragEnd>(balloon).expect("OnDragEnd").0;
    let ev = Phase::Bubble(DragEndEvent {
        target: balloon,
        position: Point::new(0, 0),
        cancelled: false,
        timestamp: Instant::now(),
    });
    assert!(!on_end(world, balloon, balloon, &ev));
    world.entity_mut(balloon).remove::<WindowDragging>();
}
