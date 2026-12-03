//! looper の子: 面を離れる・新しい出番・表の差し替え。

use std::collections::BTreeMap;

use areka_sakura::ActorKey;

use super::{LoopRuntime, any_talk};
use crate::state::Slot;
use crate::table::AnimationTable;

impl LoopRuntime {
    /// surface 切替／Hide 連動: 当該 (scope, slot) の再生状態と引き金の状態を全除去する（表示従属性）。
    ///
    /// ukadoc「そのサーフェスである間」＝再生とコマは表示中 surface に従属するため、面が変われば
    /// 再生状態は破棄される。PatternState のクリアは ScopeStates 側 apply の責務（本メソッドは playback のみ）。
    pub(crate) fn on_surface_changed(&mut self, scope: &ActorKey, slot: Slot) {
        self.playback.remove(&(scope.clone(), slot));
        // 引き金の状態も捨てる＝次の評価が「面に入った」として構え直す（同じ面の再指定・着せ替えは
        // ここへ来ないので構え直さない）。
        self.armed.remove(&(scope.clone(), slot));
        // 残留 warn! 記録も当該 slot ぶんは無効化（新面での負 surface は再度 1 回 warn! されるべき）。
        self.warned_negative
            .retain(|(s, sl, _)| !(s == scope && *sl == slot));
    }

    /// シェルの表の差し替え。
    ///
    /// 全 scope のシェル slot の再生中のループを捨て、次の抽選から新しい表で始め直す。
    /// 残留コマ（PatternState）の消去は [`ScopeStates::rebase_shell`] の責務。門が閉から開へ替わったら
    /// 真を返す（呼び手が [`LoopRuntime::seed_talk_routes`] を呼ぶ）。
    pub(crate) fn replace_shell_table(&mut self, table: AnimationTable) -> bool {
        self.config.shell_table = table;
        self.forget_slot_kind(Slot::Shell)
    }

    /// `scope` の `slot` の面の回数つきの時計を全部捨てる（窓が閉じた知らせ・新しい出番）。表が無ければ何もしない。
    pub(crate) fn drop_finite(&mut self, scope: &ActorKey, slot: Slot) {
        let table = match slot {
            Slot::Shell => &self.config.shell_table,
            Slot::Balloon => match self.config.balloon_tables.get(scope) {
                Some(table) => table,
                None => return,
            },
        };
        self.parts.drop_finite(scope, slot, table);
    }

    /// バルーンの表の差し替え。
    ///
    /// 全 scope のバルーン slot の再生中のループを捨て、次の抽選から新しい表で始め直す。
    /// シェル側の再生は触らない。門が閉から開へ替わったら真を返す。
    pub(crate) fn replace_balloon_tables(
        &mut self,
        tables: BTreeMap<ActorKey, AnimationTable>,
    ) -> bool {
        self.config.balloon_tables = tables;
        self.forget_slot_kind(Slot::Balloon)
    }

    /// 全 scope の `slot` 種の再生状態（一番上の `always` を含む）・引き金の状態・部品の時計・warn! 記録を捨てる
    /// （表の差し替えの共通後段）。「どれかの表に `talk` が在るか」も組み直し、
    /// 無くなったら文字の時刻の列（字の行き先ごと）を捨てる。門が閉から開へ替わったら真を返す。
    fn forget_slot_kind(&mut self, slot: Slot) -> bool {
        self.playback.retain(|(_, s), _| *s != slot);
        self.armed.retain(|(_, s), _| *s != slot);
        self.warned_negative.retain(|(_, s, _)| *s != slot);
        self.parts.clear(slot);
        let was_open = self.has_talk;
        self.has_talk = any_talk(&self.config);
        if !self.has_talk {
            self.feeds.clear();
        }
        !was_open && self.has_talk
    }
}
