//! 外形の外に見せる余白（`OverflowMargin`）を受ける口と、上限に収めて物理の幅にする計算。

use areka_emo_compose::{MAX_AREA, MAX_EXTENT};
use bevy_ecs::name::Name;
use wintf::ecs::InsetsPx;
use wintf::ecs::window::WindowInsets;

use super::{EmoPresenter, Entity, PresentError, ScaleRatio, TagScale, TargetId, World};
use crate::mount::{VisualMount, write_insets};

/// 減らした記録を残す、渡された値の種類の数（対象ごと）。
const NOTED_MAX: usize = 16;

/// 外形の外に見せる幅（原寸のピクセル・絵の向きの左上右下）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct OverflowMargin {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl OverflowMargin {
    fn map(self, f: impl Fn(u32) -> u32) -> Self {
        OverflowMargin {
            left: f(self.left),
            top: f(self.top),
            right: f(self.right),
            bottom: f(self.bottom),
        }
    }
}

/// 表示の対象 1 つの余白。装着で 0 から始まり、差し替えでは記録した値だけを引き継ぐ。
#[derive(Default)]
pub(super) struct TargetOverflow {
    /// 渡された値。上限はいつもここから当て直す。
    requested: OverflowMargin,
    /// 最後に窓と描画面へ書いた、収めた後の値。
    pub(super) used: OverflowMargin,
    /// 記録した値。止める知らせを出した値も足すので、[`NOTED_MAX`] を越えたら以後は記録しない。
    pub(super) noted: Vec<OverflowMargin>,
}

impl TargetOverflow {
    /// 渡された値を外形 `native` と倍率 `scales` に収め、窓と描画面の余白へ続けて書く。
    pub(super) fn apply(
        &mut self,
        world: &mut World,
        target_id: TargetId,
        window: Entity,
        mount: &VisualMount,
        native: (u32, u32),
        scales: (ScaleRatio, TagScale),
    ) {
        let (used, px) = fit(self.requested, native, scales.0, scales.1);
        self.used = used;
        if used != self.requested {
            self.note(target_id, world.get::<Name>(window));
        }
        write_insets(world, window, WindowInsets(px));
        mount.set_insets(world, px);
    }

    fn note(&mut self, target_id: TargetId, window: Option<&Name>) {
        let (requested, used) = (self.requested, self.used);
        if self.noted.len() > NOTED_MAX || self.noted.contains(&requested) {
            return;
        }
        let window = window.map(Name::as_str);
        if self.noted.len() < NOTED_MAX {
            tracing::warn!(
                ?target_id,
                window,
                ?requested,
                ?used,
                "余白が上限を越えたので減らした"
            );
        } else {
            tracing::warn!(
                ?target_id,
                window,
                "余白を減らした値が {NOTED_MAX} 種類を越えたので、以後は記録しない"
            );
        }
        self.noted.push(requested);
    }
}

impl EmoPresenter {
    /// 余白を渡し、今使う値を返す。次に渡すまで保つ。
    ///
    /// 見えている対象にも隠れている対象にも、最後に描いた外形と倍率でその場で当てる。装着の後に一度も
    /// 表示していない対象では値を置くだけで 0 を返し、最初の表示と同じ呼び出しで効く。フレームを起こす
    /// のは呼び手である。未装着は `error!` ＋ [`PresentError::TargetNotAttached`]。
    ///
    /// `Update` の中の、表示の指令の後で `UISetup` より前に呼ぶ（`set_target_looks` との順は問わない）。
    /// 描き直すまでは前の絵が残るので、同じ相でこの後に当たりを尋ねない。
    /// シェルの中の箱の文字は、文字の層の箱の同期（`sync_boxes`）が読んだ余白で切る。同期より後に
    /// 呼ぶと、箱だけ次のフレームで切り直す。
    pub fn set_target_overflow(
        &mut self,
        world: &mut World,
        target: TargetId,
        margin: OverflowMargin,
    ) -> Result<OverflowMargin, PresentError> {
        let Some(t) = self.targets.get_mut(&target) else {
            tracing::error!(?target, "set_target_overflow: 未装着ターゲット");
            return Err(PresentError::TargetNotAttached(target));
        };
        t.overflow.requested = margin;
        // 差し替えの後は `applied` と `native_size` が前の装着の値なので、表示したかは `last_show` で見る。
        if t.last_show.is_some()
            && let (Some(mount), Some(native), Some(scales)) =
                (t.mount.as_ref(), t.native_size, t.applied_scales())
        {
            t.overflow
                .apply(world, target, t.window, mount, native, scales);
        }
        Ok(t.overflow.used)
    }

    /// 今使っている余白（収めた後の値）。未装着は `None`、未表示は 0。隠れている間は最後に当てた値。
    pub fn target_overflow(&self, target: TargetId) -> Option<OverflowMargin> {
        Some(self.targets.get(&target)?.overflow.used)
    }
}

/// 外形・倍率の上限に収めた余白と、窓と描画面へ書く幅。
fn fit(
    requested: OverflowMargin,
    native: (u32, u32),
    k: ScaleRatio,
    tag: TagScale,
) -> (OverflowMargin, InsetsPx) {
    if requested == OverflowMargin::default() {
        return (requested, InsetsPx::default());
    }
    let capped = requested.map(|side| side.min(native.0.max(native.1)));
    let (scale_x, scale_y) = tag.layout_scale(k);
    // 描画面の大きさは wintf が f32 の外接枠を切り上げて決めるので、同じ計算で数える。
    let surface = |len: u32, scale: f32| (len as f32 * scale.abs()).ceil() as u32;
    let physical = (surface(native.0, scale_x), surface(native.1, scale_y));
    let fitted = |m: OverflowMargin| {
        let px = tag.screen_insets(k, m);
        let sides = [px.left, px.top, px.right, px.bottom].map(i32::unsigned_abs);
        let fits = within_limits(native, [m.left, m.top, m.right, m.bottom])
            && within_limits(physical, sides);
        fits.then_some((m, px))
    };
    if let Some(whole) = fitted(capped) {
        return whole;
    }
    // 割り算の切り捨ても `scale_len` も `n` について減らないので、収まる `n` は 0 から続きの 1 区間になる。
    // 上の位から決める二分探索で、その端（最大の `n`）を得る。`n = 0` でも越えるときは 0 のまま残る。
    let (mut n, mut best) = (0_u64, Default::default());
    for bit in (0..16).rev() {
        let next = n | 1 << bit;
        let shrunk = capped.map(|side| (u64::from(side) * next / 65_536) as u32);
        if let Some(found) = fitted(shrunk) {
            (n, best) = (next, found);
        }
    }
    best
}

/// 左上右下に `sides` を足した範囲が、一辺と面積の上限の内か。
fn within_limits((w, h): (u32, u32), [left, top, right, bottom]: [u32; 4]) -> bool {
    let w = u64::from(w) + u64::from(left) + u64::from(right);
    let h = u64::from(h) + u64::from(top) + u64::from(bottom);
    let side = u64::from(MAX_EXTENT);
    w <= side && h <= side && w * h <= MAX_AREA
}

#[cfg(test)]
#[path = "overflow_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "overflow_target_tests.rs"]
mod target_tests;

#[cfg(test)]
#[path = "overflow_warp_tests.rs"]
mod warp_tests;

#[cfg(test)]
#[path = "overflow_dump_tests.rs"]
mod dump_tests;
