//! 乗っている名前と、着ている組・見た目の組の分け目（`ScopeStates` の子）。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

use areka_emo_compose::BindSet;
use dola::TimePoint;
use dola::cue::ActorKey;

use super::{BindApplyOutcome, DressNote, ScopeStates};

/// スコープ 1 つの乗っている名前と、乗った時刻。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HoverSeat {
    pub(super) region: Box<str>,
    pub(super) since: TimePoint,
}

/// スコープごとの着ている組と、合成シェルの名前の控え・最後に出した面の写し（seriko が書き、ほかのスレッドが読む）。
#[derive(Clone, Debug, Default)]
pub struct WornBinds(Arc<RwLock<WornCopy>>);

#[derive(Debug, Default)]
struct WornCopy {
    binds: BTreeMap<ActorKey, BindSet>,
    notes: BTreeMap<ActorKey, Vec<DressNote>>,
    surfaces: BTreeMap<ActorKey, u32>,
}

impl WornBinds {
    /// `scope` の着ている組。一度も着せ替えを変えていなければ `None`（既定のまま）。
    pub fn get(&self, scope: &ActorKey) -> Option<BindSet> {
        self.read().binds.get(scope).cloned()
    }

    /// 着ている組か名前の控えの在るスコープ（数のスコープだけ）。
    pub(crate) fn scopes(&self) -> BTreeSet<u32> {
        let copy = self.read();
        (copy.binds.keys().chain(copy.notes.keys()))
            .filter_map(|scope| scope.as_str().parse().ok())
            .collect()
    }

    /// `scope` の名前の控え（操作の古い順・合成シェルでなければ空）。
    pub(crate) fn notes(&self, scope: &ActorKey) -> Vec<DressNote> {
        self.read().notes.get(scope).cloned().unwrap_or_default()
    }

    /// 合成シェルで `scope` が最後に出した面（隠れている間も答える）。合成シェルでなければ `None`。
    pub(crate) fn last_surface(&self, scope: &ActorKey) -> Option<u32> {
        self.read().surfaces.get(scope).copied()
    }

    fn read(&self) -> RwLockReadGuard<'_, WornCopy> {
        self.0.read().unwrap_or_else(|poisoned| {
            tracing::warn!(
                event = "worn_binds_poisoned",
                "seriko: 着ている組の写しの鍵が毒になっていた——中身をそのまま読む"
            );
            poisoned.into_inner()
        })
    }

    fn write(&self) -> RwLockWriteGuard<'_, WornCopy> {
        self.0.write().unwrap_or_else(|poisoned| {
            tracing::warn!(
                event = "worn_binds_poisoned",
                "seriko: 着ている組の写しの鍵が毒になっていた——中身をそのまま書き換える"
            );
            poisoned.into_inner()
        })
    }

    pub(super) fn note_surface(&self, scope: &ActorKey, surface: u32) {
        self.write().surfaces.insert(scope.clone(), surface);
    }
}

impl ScopeStates {
    /// `scope` の乗っている名前を `region`（`None`＝どこにも乗っていない）へ替え、見た目の組を計算し直す。
    ///
    /// 名前が今と同じなら何もせず [`BindApplyOutcome::Unchanged`]（乗った時刻も保つ）。名前が替わっても
    /// 見た目の組が同じなら [`BindApplyOutcome::Unchanged`]。見た目の組が替われば、外れた組の保持コマを
    /// 捨て、表示中なら今の面を出し直す [`BindApplyOutcome::Changed`]、非表示・未知なら
    /// [`BindApplyOutcome::StateOnly`]。着ている組とその写しは変えない。
    pub fn set_hover(
        &mut self,
        scope: &ActorKey,
        region: Option<&str>,
        at: TimePoint,
    ) -> BindApplyOutcome {
        if self.hover_region(scope) == region {
            return BindApplyOutcome::Unchanged;
        }
        match region {
            Some(region) => {
                let seat = HoverSeat {
                    region: region.into(),
                    since: at,
                };
                self.hover.insert(scope.clone(), seat);
            }
            None => {
                self.hover.remove(scope);
            }
        }
        let before = self.current_binds(scope).clone();
        self.recompute_visible(scope);
        if before == *self.current_binds(scope) {
            return BindApplyOutcome::Unchanged;
        }
        // 乗る・離れるのたびの記録は出さない。
        self.show_visible(scope, &before, false)
    }

    /// `scope` の乗っている名前（乗っていなければ `None`）。
    pub fn hover_region(&self, scope: &ActorKey) -> Option<&str> {
        self.hover.get(scope).map(|seat| &*seat.region)
    }

    /// `scope` が今の名前に乗った時刻（乗っていなければ `None`）。
    pub fn hover_since(&self, scope: &ActorKey) -> Option<TimePoint> {
        self.hover.get(scope).map(|seat| seat.since)
    }

    /// `scope` で名前 `region` に乗っている間、見た目の組へ足される組の番号。
    pub(crate) fn hover_groups(&self, scope: &ActorKey, region: &str) -> Vec<u32> {
        self.static_binds.hover_groups(scope, region).collect()
    }

    /// 着ている組の写しの置き場（同じ置き場を指す複製）。
    pub fn worn_copy(&self) -> WornBinds {
        self.worn.clone()
    }

    /// `scope` の見た目の組を、着ている組と乗っている名前から計算し直す。和集合は bindoption を通さない。
    pub(super) fn recompute_visible(&mut self, scope: &ActorKey) {
        let worn = self.worn_binds(scope);
        let extra: Vec<u32> = match self.hover.get(scope) {
            Some(seat) => (self.static_binds.hover_groups(scope, &seat.region))
                .filter(|group| !worn.contains(*group))
                .collect(),
            None => Vec::new(),
        };
        if extra.is_empty() {
            self.visible.remove(scope);
        } else {
            let visible = BindSet::from_ids(worn.ids().iter().copied().chain(extra));
            self.visible.insert(scope.clone(), visible);
        }
    }

    /// 乗っているスコープ全部の見た目の組を計算し直す（シェルの差し替えの後）。
    pub(super) fn recompute_all_visible(&mut self) {
        self.visible.clear();
        let hovered: Vec<ActorKey> = self.hover.keys().cloned().collect();
        for scope in &hovered {
            self.recompute_visible(scope);
        }
    }

    /// 着ている組・名前の控え・最後に出した面を写しへ書く。
    pub(super) fn publish_worn(&self) {
        let binds = (self.dress.iter())
            .filter_map(|(scope, dress)| Some((scope.clone(), dress.worn.clone()?)))
            .collect();
        let notes = (self.dress.iter())
            .filter(|(_, dress)| !dress.notes.is_empty())
            .map(|(scope, dress)| (scope.clone(), dress.notes.clone()))
            .collect();
        let surfaces = self.last_surfaces();
        *self.worn.write() = WornCopy {
            binds,
            notes,
            surfaces,
        };
    }
}
