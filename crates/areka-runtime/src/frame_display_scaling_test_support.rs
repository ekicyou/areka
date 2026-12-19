//! 表示倍率の相の檻（偽の表示層と [`FrameHarness`] の相の口）。`frame_test_support.rs` は 1,000 行の上限に近いので兄弟に置く。

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Receiver;

use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::{
    AppliedScale, DEFAULT_AUTHOR_DPI, DisplayZoom, ScaleChange, ScalePolicy, ScaleRatio, TargetId,
    derive_scale,
};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use wintf::ecs::{DPI, WindowPos};

use super::display_scaling::{ZoomSource, display_scaling_phase_with};
use super::dpi::ScaleReportSource;
use super::scale_notice::note_scale_caps;
use super::test_support::FrameHarness;
use super::{balloon_target, shell_target};
use crate::scaling_write::ScalingChange;
use areka_placement::seat::GhostSeatId;

/// 偽の表示層の target 1 つ（窓・元の大きさ・表示倍率・成立した倍率・見えているか）。
pub struct FakeTarget {
    pub window: Entity,
    pub native: (u32, u32),
    pub author_dpi: u16,
    pub zoom: DisplayZoom,
    pub applied: ScaleRatio,
    pub shown_size: (u32, u32),
    pub visible: bool,
}

/// 表示倍率の相の決定論の偽の表示層（描き直し・見えていない窓の大きさ・失敗を写す）。
///
/// 描き直しは、成立した倍率が今の倍率と同じなら起きず（`refresh_scale` の門）、失敗した target は
/// 成立した倍率と絵の大きさを保つ。
#[derive(Default)]
pub struct FakeZoomPresenter {
    pub targets: HashMap<TargetId, FakeTarget>,
    /// 次の描き直しを 1 回だけ失敗させる target。
    pub fail_next: HashSet<TargetId>,
    /// 描き直しが成立した target（順のまま）。
    pub redraws: Vec<TargetId>,
    /// 大きさだけを出した見えていない target（順のまま）。
    pub hidden_resizes: Vec<TargetId>,
    /// 描き直しで表示層が積む倍率の記録（イベントの元・順のまま）。
    pub scale_changes: Vec<ScaleChange>,
    /// 表示の成立が積んだ、まだ取り出されていない窓の大きさの要求。
    pub pending: HashMap<TargetId, (u32, u32)>,
}

impl FakeZoomPresenter {
    /// ハーネスの全窓を、今の窓の大きさを元の大きさ・席の今の表示倍率で、見えている target として持つ。
    pub fn of(harness: &FrameHarness) -> Self {
        let scaling = areka_placement::display_scaling::seat_display_scaling(
            &harness.world,
            GhostSeatId::FIRST,
        );
        let mut fake = FakeZoomPresenter::default();
        for scope in harness.scopes().to_vec() {
            let id = u32::try_from(scope).expect("小さいスコープ");
            let zooms = scaling.zooms(id);
            for (target, window, zoom) in [
                (shell_target(id), harness.char_window(scope), zooms.shell),
                (
                    balloon_target(id),
                    harness.balloon_window(scope),
                    zooms.balloon,
                ),
            ] {
                let size = harness
                    .world
                    .get::<WindowPos>(window)
                    .and_then(|wp| wp.size)
                    .expect("窓の大きさがある");
                let native = (size.width as u32, size.height as u32);
                let applied = scale_of(&harness.world, window, DEFAULT_AUTHOR_DPI, zoom);
                fake.targets.insert(
                    target,
                    FakeTarget {
                        window,
                        native,
                        author_dpi: DEFAULT_AUTHOR_DPI,
                        zoom,
                        applied,
                        shown_size: applied.scaled_extent(native.0, native.1),
                        visible: true,
                    },
                );
            }
        }
        fake
    }

    pub fn target(&self, target: TargetId) -> &FakeTarget {
        self.targets.get(&target).expect("偽の表示層の target")
    }

    pub fn target_mut(&mut self, target: TargetId) -> &mut FakeTarget {
        self.targets.get_mut(&target).expect("偽の表示層の target")
    }

    /// 見えていない target を今の倍率で出す（表示の成立と同じく、倍率の記録・元の大きさ・大きさの要求を積む）。
    pub fn show(&mut self, world: &mut World, target: TargetId) {
        let t = self.targets.get_mut(&target).expect("偽の表示層の target");
        let scale = scale_of(world, t.window, t.author_dpi, t.zoom);
        let dpi_x = world.get::<DPI>(t.window).map(|d| d.dpi_x);
        if t.applied != scale {
            self.scale_changes.push(ScaleChange {
                target,
                before: Some(AppliedScale {
                    ratio: t.applied,
                    dpi_x,
                    tag: areka_emo_present::TagScale::ONE,
                }),
                after: AppliedScale {
                    ratio: scale,
                    dpi_x,
                    tag: areka_emo_present::TagScale::ONE,
                },
            });
        }
        t.visible = true;
        t.applied = scale;
        t.shown_size = scale.scaled_extent(t.native.0, t.native.1);
        let window_size = world
            .get::<WindowPos>(t.window)
            .and_then(|wp| wp.size)
            .map(|s| (s.width as u32, s.height as u32));
        if window_size != Some(t.shown_size) {
            self.pending.insert(target, t.shown_size);
        }
        world.entity_mut(t.window).insert(NativeExtent {
            w: t.native.0,
            h: t.native.1,
        });
    }
}

pub(super) fn scale_of(
    world: &World,
    window: Entity,
    author_dpi: u16,
    zoom: DisplayZoom,
) -> ScaleRatio {
    let dpi = world.get::<DPI>(window).map(|d| (d.dpi_x, d.dpi_y));
    derive_scale(ScalePolicy::new(author_dpi, zoom), dpi)
}

impl ScaleReportSource for FakeZoomPresenter {
    fn refresh_scale_report(&mut self, world: &mut World, target: TargetId) -> Option<(u32, u32)> {
        let fail = self.fail_next.remove(&target);
        let t = self.targets.get_mut(&target)?;
        let scale = scale_of(world, t.window, t.author_dpi, t.zoom);
        if t.applied == scale || !t.visible || fail {
            return None;
        }
        let dpi_x = world.get::<DPI>(t.window).map(|d| d.dpi_x);
        self.scale_changes.push(ScaleChange {
            target,
            before: Some(AppliedScale {
                ratio: t.applied,
                dpi_x,
                tag: areka_emo_present::TagScale::ONE,
            }),
            after: AppliedScale {
                ratio: scale,
                dpi_x,
                tag: areka_emo_present::TagScale::ONE,
            },
        });
        t.applied = scale;
        self.redraws.push(target);
        self.pending.remove(&target);
        let size = scale.scaled_extent(t.native.0, t.native.1);
        (std::mem::replace(&mut t.shown_size, size) != size).then_some(size)
    }

    fn take_scale_report(&mut self, target: TargetId) -> Option<(u32, u32)> {
        self.pending.remove(&target)
    }
}

impl ZoomSource for FakeZoomPresenter {
    fn set_zoom(&mut self, target: TargetId, zoom: DisplayZoom) -> bool {
        let Some(t) = self.targets.get_mut(&target) else {
            return false;
        };
        std::mem::replace(&mut t.zoom, zoom) != zoom
    }

    fn is_visible(&self, target: TargetId) -> bool {
        self.targets.get(&target).is_some_and(|t| t.visible)
    }

    fn resize_hidden_report(&mut self, world: &World, target: TargetId) -> Option<(u32, u32)> {
        let t = self.targets.get(&target).filter(|t| !t.visible)?;
        let size =
            scale_of(world, t.window, t.author_dpi, t.zoom).scaled_extent(t.native.0, t.native.1);
        self.hidden_resizes.push(target);
        Some(size)
    }
}

impl FrameHarness {
    /// 倍率の記録の窓について、合計の上限で下げ始めたかの記録を 1 回回す（倍率の変わりの相が呼ぶ関数）。
    pub fn run_scale_caps(&mut self, changes: &[ScaleChange]) {
        note_scale_caps(&mut self.capped, GhostSeatId::FIRST, &self.world, changes);
    }

    /// 表示倍率の相を 1 回回す（本番の DPI の相の直後の相と同じ関数）。
    pub fn run_display_scaling_phase<S: ZoomSource>(
        &mut self,
        source: &mut S,
        notices: &Receiver<ScalingChange>,
    ) {
        display_scaling_phase_with(
            source,
            notices,
            &mut self.capped,
            GhostSeatId::FIRST,
            &mut self.world,
        );
    }
}
