//! looper の子: 面を離れる・新しい出番・表の差し替え。

use std::collections::{BTreeMap, BTreeSet};

use dola::TimePoint;
use dola::cue::ActorKey;

use super::exclusive::{ExclusiveEndCause, log_exclusive_end};
use super::{LoopRuntime, any_talk};
use crate::output::DisplayCommand;
use crate::state::{ScopeStates, Slot};
use crate::stop_log::{StopCause, log_top_stop};
use crate::table::AnimationTable;

impl LoopRuntime {
    /// 面を離れた（切り替え・隠す・窓の知らせの面の変化）: 離れた面 `left` の表で再生ごとに停止を記録し、
    /// 再生・引き金の状態・負の番号の記録を捨てる。部品の時計は捨てない（次の評価が見えなくなった物を捨てる）。
    pub(crate) fn on_surface_changed(
        &mut self,
        scope: &ActorKey,
        slot: Slot,
        left: u32,
        cause: StopCause,
        at: TimePoint,
    ) {
        self.carry.clear();
        // 欄は残して中身だけ空ける（次の発火で表を確保し直さない）。
        if let Some(plays) = self.playback.get_mut(&(scope.clone(), slot)) {
            let table = match slot {
                Slot::Shell => Some(&self.config.shell_table),
                Slot::Balloon => self.config.balloon_tables.get(scope),
            };
            let anims = table.map_or(&[][..], |t| t.animations(left));
            let key = (scope.clone(), slot);
            if cause == StopCause::SurfaceChanged {
                self.carry.capture(&key, plays, anims, at);
            }
            let mut ids: Vec<u32> = plays.drain().map(|(id, _)| id).collect();
            ids.sort_unstable();
            for id in ids {
                let anim = anims.iter().find(|a| a.id == id);
                log_top_stop(cause, scope, slot, id, anim.map(|a| &a.trigger));
                if let Some(anim) = anim.filter(|a| !self.carry.has(a.id)) {
                    log_exclusive_end(&key, anim, ExclusiveEndCause::SurfaceChanged);
                }
            }
        }
        // 引き金の状態も捨てる＝次の評価が「面に入った」として構え直す（同じ面の再指定・着せ替えは
        // ここへ来ないので構え直さない）。
        self.armed.remove(&(scope.clone(), slot));
        // 新しい面での負の番号は改めて 1 回 warn! する。
        self.warned_negative
            .retain(|(s, sl, _)| !(s == scope && *sl == slot));
        self.entered_faces.insert((scope.clone(), slot));
    }

    /// 表の差し替えの前段: `slot` 種の全スコープの一番上の再生と部品の時計を、今の表と `states` の今の面で
    /// 記録してから捨てる。引き金の状態と負の番号の記録も捨てる。
    pub(crate) fn stop_slot_kind(&mut self, slot: Slot, states: &ScopeStates) {
        self.carry.clear();
        let mut stopped: Vec<(ActorKey, Vec<u32>)> = Vec::new();
        self.playback.retain(|(scope, s), plays| {
            if *s == slot {
                stopped.push((scope.clone(), plays.keys().copied().collect()));
            }
            *s != slot
        });
        stopped.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        for (scope, ids) in stopped {
            self.log_replaced(&scope, slot, ids, states);
        }
        let config = &self.config;
        self.parts.clear(slot, |scope| match slot {
            Slot::Shell => Some(&config.shell_table),
            Slot::Balloon => config.balloon_tables.get(scope),
        });
        self.armed.retain(|(_, s), _| *s != slot);
        self.warned_negative.retain(|(_, s, _)| *s != slot);
        if slot == Slot::Shell {
            self.binds_on.clear();
        }
    }

    /// 捨てた一番上の再生 `ids` を、今の表と `states` の今の面で「表の差し替えで捨てた」と記録する。
    fn log_replaced(&self, scope: &ActorKey, slot: Slot, mut ids: Vec<u32>, states: &ScopeStates) {
        let table = match slot {
            Slot::Shell => Some(&self.config.shell_table),
            Slot::Balloon => self.config.balloon_tables.get(scope),
        };
        let anims = table
            .zip(states.surface_of(scope, slot))
            .map_or(&[][..], |(t, sid)| t.animations(sid));
        ids.sort_unstable();
        let key = (scope.clone(), slot);
        for id in ids {
            let anim = anims.iter().find(|a| a.id == id);
            log_top_stop(
                StopCause::TableReplaced,
                scope,
                slot,
                id,
                anim.map(|a| &a.trigger),
            );
            if let Some(anim) = anim {
                log_exclusive_end(&key, anim, ExclusiveEndCause::Replaced);
            }
        }
    }

    /// 表の差し替えの後に面を見せた: 面に入ったのと同じく、依頼の時刻 `at` で作り直す。
    pub(crate) fn refresh_replaced(
        &mut self,
        scope: &ActorKey,
        slot: Slot,
        at: TimePoint,
        states: &mut ScopeStates,
    ) -> Option<DisplayCommand> {
        self.entered_faces.insert((scope.clone(), slot));
        self.refresh(scope, slot, at, states)
    }

    /// シェルの表を入れ替える（再生と引き金の状態は先に [`LoopRuntime::stop_slot_kind`] が捨てる）。
    /// 門が閉から開へ替わったら真を返す（呼び手が [`LoopRuntime::seed_talk_routes`] を呼ぶ）。
    pub(crate) fn replace_shell_table(&mut self, table: AnimationTable) -> bool {
        self.config.shell_table = table;
        self.drop_interned_patterns();
        self.rebuild_talk_gate()
    }

    fn drop_interned_patterns(&mut self) {
        tracing::debug!(
            entries = self.interned_patterns(),
            "seriko: dropped interned pattern states"
        );
        self.patterns.clear();
    }

    /// 同じ中身のコマの状態の共有の表を引く（無ければ覚える）。
    #[cfg(test)]
    pub(crate) fn intern_pattern(
        &mut self,
        state: &areka_emo_compose::PatternState,
    ) -> areka_emo_compose::PatternState {
        self.patterns.intern(state)
    }

    #[cfg(test)]
    pub(crate) fn drafts(&self) -> &[areka_emo_compose::PatternState] {
        &self.drafts
    }

    /// 覚えているコマの状態の組の数。
    pub(crate) fn interned_patterns(&self) -> usize {
        self.patterns.len()
    }

    /// 窓の新しい出番: 一番上の引き金の状態を隠し、部品は窓が閉じたのと同じ（回数つきと取り込んだ絵の子の
    /// 時計を捨て、3 語の時計は残し、引き金の状態を隠す）。続く `refresh` が開いた窓で起点を置き直す。
    pub(crate) fn on_new_stage(&mut self, scope: &ActorKey) {
        let key = (scope.clone(), Slot::Balloon);
        if let Some(armed) = self.armed.get_mut(&key) {
            armed.hide();
        }
        if let Some(table) = self.config.balloon_tables.get(scope) {
            self.parts.drop_finite(scope, Slot::Balloon, table);
        }
    }

    /// バルーンの表を入れ替える（シェル側は触らない）。門が閉から開へ替わったら真を返す。
    pub(crate) fn replace_balloon_tables(
        &mut self,
        tables: BTreeMap<ActorKey, AnimationTable>,
    ) -> bool {
        self.config.balloon_tables = tables;
        self.drop_interned_patterns();
        self.rebuild_talk_gate()
    }

    /// 足したスコープのバルーンの表を入れる。門が閉から開へ替わったら真を返す。
    pub(crate) fn add_balloon_table(&mut self, scope: ActorKey, table: AnimationTable) -> bool {
        if self
            .config
            .balloon_tables
            .insert(scope.clone(), table)
            .is_some()
        {
            tracing::warn!(scope = %scope, "seriko: 既に表のあるスコープが足されたので、バルーンの表を新しい物へ替えた");
        }
        self.rebuild_talk_gate()
    }

    /// `keep` に無いスコープの再生・引き金・部品の時計・文字の時刻の列・ずれ・バルーンの表を捨てる。
    /// 再生中だった物は捨てる前の表と `states` の面で「表の差し替えで捨てた」と記録する（`states` は忘れる前の物）。
    pub(crate) fn retain_scopes(&mut self, keep: &BTreeSet<ActorKey>, states: &ScopeStates) {
        self.carry.clear();
        let kept = |scope: &ActorKey| keep.contains(scope);
        let mut stopped: Vec<(ActorKey, Slot, Vec<u32>)> = Vec::new();
        self.playback.retain(|(scope, slot), plays| {
            if !kept(scope) {
                stopped.push((scope.clone(), *slot, plays.keys().copied().collect()));
            }
            kept(scope)
        });
        stopped.sort_unstable_by(|a, b| {
            (&a.0, a.1 == Slot::Balloon).cmp(&(&b.0, b.1 == Slot::Balloon))
        });
        for (scope, slot, ids) in stopped {
            self.log_replaced(&scope, slot, ids, states);
        }
        let config = &self.config;
        self.parts.retain_scopes(keep, |scope, slot| match slot {
            Slot::Shell => Some(&config.shell_table),
            Slot::Balloon => config.balloon_tables.get(scope),
        });
        self.warned_negative.retain(|(scope, _, _)| kept(scope));
        self.armed.retain(|(scope, _), _| kept(scope));
        self.feeds.retain(|scope, _| kept(scope));
        self.stopped_always.retain(|(scope, _, _)| kept(scope));
        self.shifts.retain_scopes(keep);
        self.histories.retain(|(scope, _), _| kept(scope));
        self.entered_faces.retain(|(scope, _)| kept(scope));
        self.binds_on.retain(|scope, _| kept(scope));
        self.hover_seen.retain(|scope, _| kept(scope));
        self.config.balloon_tables.retain(|scope, _| kept(scope));
        self.rebuild_talk_gate();
    }

    /// 「どれかの表に `talk` が在るか」を組み直し、無くなったら文字の時刻の列（字の行き先ごと）を捨てる。
    /// 門が閉から開へ替わったら真を返す。
    fn rebuild_talk_gate(&mut self) -> bool {
        let was_open = self.has_talk;
        self.has_talk = any_talk(&self.config);
        if !self.has_talk {
            self.feeds.clear();
        }
        !was_open && self.has_talk
    }

    /// 名指しで出す既定の面の候補。
    pub(crate) fn naming_defaults(&self) -> &crate::NamingDefaults {
        &self.config.naming_defaults
    }

    /// 名指しの候補を選ぶ、今のシェルに在る面の番号。
    pub(crate) fn naming_surface_ids(&self) -> &BTreeSet<u32> {
        (self.replaced_surface_ids.as_ref()).unwrap_or(&self.config.text_routing.surface_ids)
    }

    #[cfg(test)]
    pub(crate) fn talk_surface(&self, scope: &ActorKey) -> Option<u32> {
        self.feeds.get(scope)?.surface()
    }

    /// シェルの差し替えで、字の行き先を決める番号を、同じ絵の新しい番号へ替える。差し替えの後の合図はもう
    /// 新しい番号で届くので、箱の表が効くのを待たない。
    pub(crate) fn renumber_talk(&mut self, fallback: &crate::ShellSurfaceFallback) {
        for (scope, feed) in &mut self.feeds {
            feed.renumber_surface(
                &fallback.renumber,
                &fallback.surface_ids,
                fallback.candidates_of(scope),
            );
        }
    }

    /// シェルの差し替えで、名指しの候補と、それを選ぶ面の番号を入れ替える。
    pub(crate) fn replace_naming(
        &mut self,
        defaults: crate::NamingDefaults,
        surface_ids: BTreeSet<u32>,
    ) {
        self.config.naming_defaults = defaults;
        self.replaced_surface_ids = Some(surface_ids);
    }
}
