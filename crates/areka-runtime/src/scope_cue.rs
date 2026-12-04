//! スコープの名指しを UI へ送り出す受け口と、上限を越えるスコープの合図を落とす包み。

use std::collections::BTreeSet;
use std::sync::mpsc::Sender;

use areka_ghost::sink::{BootCueSink, TalkMeta};
use areka_sakura::TalkId;
use areka_sakura::contract::ScriptOrigin;
use dola::cue::{CueProbe, CueSink, OriginNotice, TalkCue};
use tracing::{debug, warn};
use wintf::ecs::world::tick_wake;

use crate::target_map::{ActorScope, classify_actor};

/// 台本がスコープ `scope`（2 以上・上限に収まる）を名指した知らせ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeNamed {
    /// 名指されたスコープ番号。
    pub scope: u32,
}

/// 合図の actor を見て、台本 1 回につきスコープごとに 1 度だけ名指しを送る受け口。
///
/// 配送は台本ごとに [`BootCueSink::clone_box`] で複製するので、見たスコープの集まりは
/// 複製ごとに空から始まる（`Clone` を持たず、`begin_talk` でゴーストの名前を受け取る）。
pub struct ScopeCueSink {
    tx: Sender<ScopeNamed>,
    seen: BTreeSet<u32>,
    seen_over_cap: BTreeSet<String>,
    ghost: String,
}

impl ScopeCueSink {
    /// 送信端（受信端は席の `RuntimeWiring`）から受け口を組む。
    pub fn new(tx: Sender<ScopeNamed>) -> Self {
        Self {
            tx,
            seen: BTreeSet::new(),
            seen_over_cap: BTreeSet::new(),
            ghost: String::new(),
        }
    }
}

impl BootCueSink for ScopeCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self::new(self.tx.clone()))
    }

    fn begin_talk(&mut self, _talk_id: TalkId, _origin: ScriptOrigin, meta: &TalkMeta) {
        self.ghost.clone_from(&meta.runner.name);
    }
}

impl CueSink for ScopeCueSink {
    fn emit(&mut self, cue: TalkCue) {
        match classify_actor(&cue.actor) {
            ActorScope::Fits(scope) if scope >= 2 && self.seen.insert(scope) => {
                if self.tx.send(ScopeNamed { scope }).is_err() {
                    warn!(
                        scope,
                        ghost = %self.ghost,
                        "ScopeCueSink: 名指しを送り出せなかった（受信端が閉じている）——台本は続ける"
                    );
                    return;
                }
                tick_wake::mark(tick_wake::PRESENT);
            }
            ActorScope::OverCap if self.seen_over_cap.insert(cue.actor.as_str().to_owned()) => {
                warn!(
                    event = "scope_over_cap",
                    scope = cue.actor.as_str(),
                    ghost = %self.ghost,
                    "台本が上限を越えるスコープを名指した——窓を作らず、そのスコープの表示と文字を読み捨てる"
                );
            }
            _ => {}
        }
    }
}

/// seriko と文字の受け口を包み、上限を越えるスコープの合図だけを内側へ渡さない包み。
///
/// ほかの口（`emit_with`・`preview`・選択待ち・起点の知らせ・`begin_talk`・複製）は内側へそのまま渡す。
pub struct ScopeGate {
    inner: Box<dyn BootCueSink>,
}

impl ScopeGate {
    /// 内側の受け口を包む。
    pub fn new(inner: impl BootCueSink + 'static) -> Self {
        Self {
            inner: Box::new(inner),
        }
    }

    fn passes(cue: &TalkCue) -> bool {
        if classify_actor(&cue.actor) == ActorScope::OverCap {
            debug!(
                scope = cue.actor.as_str(),
                command = ?cue.command,
                "ScopeGate: 上限を越えるスコープの合図を内側へ渡さない"
            );
            return false;
        }
        true
    }
}

impl BootCueSink for ScopeGate {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self {
            inner: self.inner.clone_box(),
        })
    }

    fn begin_talk(&mut self, talk_id: TalkId, origin: ScriptOrigin, meta: &TalkMeta) {
        self.inner.begin_talk(talk_id, origin, meta);
    }
}

impl CueSink for ScopeGate {
    fn emit(&mut self, cue: TalkCue) {
        if Self::passes(&cue) {
            self.inner.emit(cue);
        }
    }

    fn emit_with(&mut self, cue: TalkCue, probe: &CueProbe) {
        if Self::passes(&cue) {
            self.inner.emit_with(cue, probe);
        }
    }

    fn preview(&mut self, upcoming: &[TalkCue]) {
        self.inner.preview(upcoming);
    }

    fn choice_wait_began(&mut self) {
        self.inner.choice_wait_began();
    }

    fn origin_set(&mut self, notice: OriginNotice) {
        self.inner.origin_set(notice);
    }
}

#[cfg(test)]
#[path = "scope_cue_tests.rs"]
mod tests;
