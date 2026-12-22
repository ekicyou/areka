//! 後から当てる値の置き場と口（`EmoPresenter::set_target_looks`）。合成の計画に値を当てた計画もここが持つ。

use std::collections::HashSet;

use areka_emo_compose::{
    DrawPlan, LookField, LookIssue, LookScratch, Looks, PicturePath, apply_looks,
};

use crate::gpu_atlas::LeafTone;

use super::budget::empty_plan;
use super::show::prepare_gpu;
use super::{AtlasTable, EmoPresenter, PresentError, PresentOutcome, TargetId, World};

/// 表示の対象 1 つの、後から当てる値と、値を当てた計画の入れ物。
///
/// 装着で空から始まり、差し替えでは引き継がない。面・着せ替え・コマの切り替えと `Hide` では消えない。
pub(super) struct TargetLooks {
    values: Looks,
    /// 画面に映せた値。描き直しや表示が失敗した間は `values` と違う。
    shown: Looks,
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
            shown: Looks::new(),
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

    /// 画面に映せた値が在るか。
    pub(super) fn has_shown(&self) -> bool {
        !self.shown.is_empty()
    }

    /// 最後に表示した絵の計画 `plan` に、画面に映せた値を当てた計画（書き出し用）。当てなかった値の記録は、
    /// 画面に映したときの [`Self::apply`] が済ませている。
    pub(super) fn over_last_shown(&self, plan: &DrawPlan, atlas: &AtlasTable) -> DrawPlan {
        let mut valued = empty_plan();
        apply_looks(
            plan,
            atlas,
            &self.shown,
            &mut valued,
            &mut LookScratch::default(),
            &mut Vec::new(),
        );
        valued
    }

    /// 今の値を画面に映せたことにする。
    pub(super) fn mark_shown(&mut self) {
        store(&mut self.shown, &self.values);
    }
}

/// `to` を `from` と同じ組にする。対象が同じなら値だけを写す（`clone_from` は木を作り直して確保する）。
fn store(to: &mut Looks, from: &Looks) {
    if to.keys().eq(from.keys()) {
        for (to, from) in to.values_mut().zip(from.values()) {
            *to = *from;
        }
    } else {
        to.clone_from(from);
    }
}

/// 同じ絵と同じ記録になる組か（NaN は自分とも等しくないので、有限でない値は名前で比べる）。
fn same(a: &Looks, b: &Looks) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|((p, a), (q, b))| p == q && a.finite() == b.finite())
}

impl EmoPresenter {
    /// 表示の対象 `target` に後から当てる値の全部を `looks` に替え、見えている絵へ同じ呼び出しの中で映す。
    /// 組から消えた対象は、値を外したことになる。
    ///
    /// 画面に映せた値と同じなら何も書かない。合成の計画は作り直さず、外形・窓・当たりの絵を変えず、
    /// [`ShownPictureChanged`](super::ShownPictureChanged) も出さない（合成メモを捨てた後だけは、最後の表示を
    /// 表示の指令と同じ道で出し直す）。見えていない対象では値を置くだけで、次に表示したときから効く。
    ///
    /// 葉を用意できなければ今の表示を保って `Err` を返し、同じ値がもう 1 度来れば描き直す。未装着は
    /// `error!` ＋ [`PresentError::TargetNotAttached`]。
    pub fn set_target_looks(
        &mut self,
        world: &mut World,
        target: TargetId,
        looks: &Looks,
    ) -> PresentOutcome {
        let Some(t) = self.targets.get_mut(&target) else {
            tracing::error!(?target, "set_target_looks: 未装着ターゲット");
            return Err(PresentError::TargetNotAttached(target));
        };
        store(&mut t.looks.values, looks);
        let Some((surface_id, binds, pattern)) = t.last_show.as_ref().filter(|_| t.visible) else {
            return Ok(());
        };
        if same(&t.looks.values, &t.looks.shown) {
            return Ok(());
        }
        let Some(entry) = t.cache.get(*surface_id, binds, pattern) else {
            let (surface_id, binds, pattern) = (*surface_id, binds.clone(), pattern.clone());
            return self.apply_show(world, target, surface_id, binds, pattern, false);
        };

        let tone = LeafTone::of(t.emo_world.asset_space(), t.emo_world.compose_mode());
        t.looks.apply(target, &entry.plan, &t.atlas);
        let drawn = t.looks.drawn(&entry.plan);
        prepare_gpu(
            world,
            t.gpu.get_mut(),
            &t.atlas,
            drawn,
            tone,
            t.looks.is_empty(),
            target,
            &mut t.failure_note,
        )?;
        let gpu = t.gpu.get_mut().as_mut().expect("直前に用意した");
        let nodes = t.nodes.as_mut().expect("見えている対象は装着済み");
        let rebuilt = nodes.sync(world, gpu, drawn, tone)?;
        t.budget.note_rebuilds(rebuilt);
        t.looks.mark_shown();
        t.failure_note = None;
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
