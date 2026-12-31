//! 動きを当てる側へ、表示の対象の今の姿をまとめて貸す口（`EmoPresenter::motion_subject`）。

use areka_emo_compose::DrawPlan;

use super::{AtlasTable, EmoPresenter, EmoWorld, Entity, TargetId};

/// 表示の対象 1 つの今の姿。
pub struct MotionSubject<'a> {
    /// 面の表。
    pub world: &'a EmoWorld,
    /// 絵のアトラス。
    pub atlas: &'a AtlasTable,
    /// 今表示に使っている計画（[`EmoPresenter::shown_plan`] と同じ）。
    pub plan: Option<&'a DrawPlan>,
    /// 表示の指令で面が出ているか（窓が隠れているかは含まない）。
    pub shown: bool,
    /// 表示中のサーフェスの番号。計画が無くても在る。
    pub surface: Option<u32>,
    /// 面・着せ替え・コマのどれかが替わるたびに進む番号。差し替えでも進む。装着し直すと 0 に戻る。
    pub shown_serial: u64,
    /// 装着先の窓。
    pub window: Entity,
    /// 作者の基準の DPI。
    pub author_dpi: u16,
}

impl EmoPresenter {
    /// 表示の対象 `target`（シェルでもバルーンでも）の今の姿を貸す。未装着は `None`。
    pub fn motion_subject(&self, target: TargetId) -> Option<MotionSubject<'_>> {
        let t = self.targets.get(&target)?;
        Some(MotionSubject {
            world: &t.emo_world,
            atlas: &t.atlas,
            plan: self.shown_plan(target),
            shown: t.visible,
            surface: t.current_surface_id,
            shown_serial: t.shown_serial,
            window: t.window,
            author_dpi: t.policy.author_dpi(),
        })
    }
}

#[cfg(test)]
#[path = "motion_subject_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "motion_warp_tests.rs"]
mod warp_tests;
