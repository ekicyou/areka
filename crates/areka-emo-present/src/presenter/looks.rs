//! 後から当てる値の置き場と口（`EmoPresenter::set_target_looks`）。合成の計画に値を当てた計画もここが持つ。

use std::collections::HashSet;

use areka_emo_compose::{
    DrawPlan, LookField, LookIssue, LookScratch, Looks, PicturePath, apply_looks,
};

use super::budget::empty_plan;
use super::{AtlasTable, EmoPresenter, PresentError, PresentOutcome, TargetId, World};

/// 表示の対象 1 つの、後から当てる値と、値を当てた計画の入れ物。
///
/// 装着で空から始まり、差し替えでは引き継がない。面・着せ替え・コマの切り替えと `Hide` では消えない。
pub(super) struct TargetLooks {
    values: Looks,
    /// 値を当てた計画（容量を使い回す・値が無い間の中身は使わない）。
    plan: DrawPlan,
    scratch: LookScratch,
    issues: Vec<LookIssue>,
    /// 記録済みの、対象と値の名前（線につぶれた絵は `None`）。値を外しても消さない。
    noted: HashSet<(PicturePath, Option<LookField>)>,
}

impl Default for TargetLooks {
    fn default() -> Self {
        Self {
            values: Looks::new(),
            plan: empty_plan(),
            scratch: LookScratch::default(),
            issues: Vec::new(),
            noted: HashSet::new(),
        }
    }
}

impl TargetLooks {
    pub(super) fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// 合成の計画 `plan` に今の値を当てる（値が無ければ何もしない）。当てなかった値は `warn!` に残す。
    pub(super) fn apply(&mut self, target_id: TargetId, plan: &DrawPlan, atlas: &AtlasTable) {
        if self.is_empty() {
            return;
        }
        apply_looks(
            plan,
            atlas,
            &self.values,
            &mut self.plan,
            &mut self.scratch,
            &mut self.issues,
        );
        for issue in self.issues.drain(..) {
            let (path, field) = match issue {
                LookIssue::NotFinite { path, field } => (path, Some(field)),
                LookIssue::Collapsed { path } => (path, None),
            };
            let key = (path, field);
            if self.noted.contains(&key) {
                continue;
            }
            let path = &key.0;
            match field {
                Some(field) => tracing::warn!(
                    ?target_id,
                    ?path,
                    ?field,
                    "後から当てる値に有限でない数が在る（その値だけ当てない）"
                ),
                None => tracing::warn!(
                    ?target_id,
                    ?path,
                    "後から当てる値で絵が線につぶれた（透明な絵として扱う）"
                ),
            }
            self.noted.insert(key);
        }
    }

    /// 画面へ写す計画: 値が在れば [`Self::apply`] で当てた計画、無ければ合成の計画 `plan` のまま。
    pub(super) fn drawn<'a>(&'a self, plan: &'a DrawPlan) -> &'a DrawPlan {
        if self.is_empty() { plan } else { &self.plan }
    }
}

impl EmoPresenter {
    /// 表示の対象 `target` に後から当てる値の全部を `looks` に替える。組から消えた対象は、値を外したことになる。
    ///
    /// 値は次の表示の指令から効く。未装着は `error!` ＋ [`PresentError::TargetNotAttached`]。
    pub fn set_target_looks(
        &mut self,
        _world: &mut World,
        target: TargetId,
        looks: &Looks,
    ) -> PresentOutcome {
        let Some(t) = self.targets.get_mut(&target) else {
            tracing::error!(?target, "set_target_looks: 未装着ターゲット");
            return Err(PresentError::TargetNotAttached(target));
        };
        t.looks.values.clone_from(looks);
        Ok(())
    }

    /// 今表示に使っている合成の計画（値を当てる前）。値を当てる対象を調べるのに使う。
    ///
    /// 未登録・未表示・`Hide` の後は `None`。合成メモを捨てた後も、次の表示が成り立つまで `None`。
    pub fn shown_plan(&self, target: TargetId) -> Option<&DrawPlan> {
        let t = self.targets.get(&target)?;
        t.current_surface_id?;
        let (surface_id, binds, pattern) = t.last_show.as_ref()?;
        Some(&t.cache.get(*surface_id, binds, pattern)?.plan)
    }

    /// 対象 `path` の範囲の大きさ（値を当てる前）。[`Self::shown_plan`] が今描いていなければ `None`。
    pub fn picture_size(&self, target: TargetId, path: &PicturePath) -> Option<(u32, u32)> {
        let atlas = &self.targets.get(&target)?.atlas;
        self.shown_plan(target)?.size_of(atlas, path)
    }
}

#[cfg(test)]
#[path = "looks_tests.rs"]
mod tests;
