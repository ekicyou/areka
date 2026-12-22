//! actor の子: 追記の始まり（`\C` の合図）を、画面に見せた字と先読みにそろえて当てる。

use std::collections::BTreeMap;

use areka_sakura::contract::TimePoint;

use super::TextLayerRuntime;

impl TextLayerRuntime {
    /// 追記の始まり（発火時刻 `at`）を当て、当てた後の状態から区間の全文を作り直す。
    ///
    /// 合図は発火時刻より後のフレームで届くことがあるので、見せ終えた字を先に `at` へ合わせる。
    /// 境目の残りは、今の配置が使っている区間の全文から取る（使っていない場所は届いた字から）。
    pub(super) fn begin_append(&mut self, at: TimePoint) {
        let seen = self.last_frame;
        self.state.fit_to_seen(at, |_| seen);
        let full: BTreeMap<_, _> = self
            .state
            .places()
            .filter_map(|(key, arrived)| {
                Some((key.clone(), self.lookahead.full_text(key, arrived)?))
            })
            .collect();
        self.state.apply_append(at, |key| full.get(key).copied());
        self.rehearse_again();
    }
}

#[cfg(test)]
#[path = "actor_append_tests.rs"]
mod tests;
