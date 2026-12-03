//! looper の子: 面を離れる・新しい出番・表の差し替え。

use std::collections::BTreeMap;

use areka_sakura::ActorKey;

use super::{LoopRuntime, any_talk};
use crate::state::Slot;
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
    ) {
        if let Some(plays) = self.playback.remove(&(scope.clone(), slot)) {
            let table = match slot {
                Slot::Shell => Some(&self.config.shell_table),
                Slot::Balloon => self.config.balloon_tables.get(scope),
            };
            let anims = table.map_or(&[][..], |t| t.animations(left));
            let mut ids: Vec<u32> = plays.into_keys().collect();
            ids.sort_unstable();
            for id in ids {
                let trigger = anims.iter().find(|a| a.id == id).map(|a| &a.trigger);
                log_top_stop(cause, scope, slot, id, trigger);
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

    /// シェルの表の差し替え。
    ///
    /// 全 scope のシェル slot の再生中のループを捨て、次の抽選から新しい表で始め直す。
    /// 残留コマ（PatternState）の消去は [`crate::state::ScopeStates::rebase_shell`] の責務。門が閉から開へ替わったら
    /// 真を返す（呼び手が [`LoopRuntime::seed_talk_routes`] を呼ぶ）。
    pub(crate) fn replace_shell_table(&mut self, table: AnimationTable) -> bool {
        let old = std::mem::replace(&mut self.config.shell_table, table);
        self.parts.clear(Slot::Shell, |_| Some(&old));
        self.forget_slot_kind(Slot::Shell)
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

    /// バルーンの表の差し替え。
    ///
    /// 全 scope のバルーン slot の再生中のループを捨て、次の抽選から新しい表で始め直す。
    /// シェル側の再生は触らない。門が閉から開へ替わったら真を返す。
    pub(crate) fn replace_balloon_tables(
        &mut self,
        tables: BTreeMap<ActorKey, AnimationTable>,
    ) -> bool {
        let old = std::mem::replace(&mut self.config.balloon_tables, tables);
        self.parts.clear(Slot::Balloon, |scope| old.get(scope));
        self.forget_slot_kind(Slot::Balloon)
    }

    /// 全 scope の `slot` 種の再生状態（一番上の `always` を含む）・引き金の状態・warn! 記録を捨てる
    /// （表の差し替えの共通後段）。「どれかの表に `talk` が在るか」も組み直し、
    /// 無くなったら文字の時刻の列（字の行き先ごと）を捨てる。門が閉から開へ替わったら真を返す。
    fn forget_slot_kind(&mut self, slot: Slot) -> bool {
        self.playback.retain(|(_, s), _| *s != slot);
        self.armed.retain(|(_, s), _| *s != slot);
        self.warned_negative.retain(|(_, s, _)| *s != slot);
        if slot == Slot::Shell {
            self.binds_on.clear();
        }
        let was_open = self.has_talk;
        self.has_talk = any_talk(&self.config);
        if !self.has_talk {
            self.feeds.clear();
        }
        !was_open && self.has_talk
    }
}
