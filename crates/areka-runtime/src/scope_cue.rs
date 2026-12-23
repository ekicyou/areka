//! スコープの名指しを UI へ送り出す受け口と、上限を越えるスコープの合図を落とす包み。

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;

use areka_ghost::sink::{BootCueSink, ParallelId, TalkMeta};
use areka_sakura::TalkId;
use areka_sakura::contract::ScriptOrigin;
use dola::cue::{CueProbe, CueSink, OriginNotice, TalkCue};
use tracing::{debug, warn};
use wintf::ecs::world::TickWaker;

use crate::target_map::{ActorScope, classify_actor};

/// 台本がスコープ `scope`（2 以上・上限に収まる）を名指した知らせ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeNamed {
    /// 名指されたスコープ番号。
    pub scope: u32,
}

/// 名指しの線の送出端と、席のシェルとバルーンの切り替えが確定するたびに進む世代。
#[derive(Clone)]
pub struct ScopeNamingTx {
    tx: Sender<ScopeNamed>,
    generation: Arc<AtomicU64>,
}

impl ScopeNamingTx {
    /// 送出端と、受信端の側（席の `RuntimeWiring`）が切り替えの確定で進める世代を組む。
    pub fn new(tx: Sender<ScopeNamed>, generation: Arc<AtomicU64>) -> Self {
        Self { tx, generation }
    }

    fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }
}

/// 合図の actor を見て、台本 1 回につきスコープごとに 1 度だけ名指しを送る受け口。
///
/// 配送は台本ごとに [`BootCueSink::clone_box`] で複製するので、見たスコープの集まりは
/// 複製ごとに空から始まる（`Clone` を持たず、`begin_talk` か `begin_flow` でゴーストの名前を受け取る）。
/// 席の切り替えが確定して世代が進んだら、台本の途中でも見たスコープを忘れて名指しし直す。
pub struct ScopeCueSink {
    line: ScopeNamingTx,
    generation: u64,
    seen: BTreeSet<u32>,
    seen_over_cap: BTreeSet<String>,
    ghost: String,
}

impl ScopeCueSink {
    /// 送出端（受信端は席の `RuntimeWiring`）から受け口を組む。
    pub fn new(line: ScopeNamingTx) -> Self {
        Self {
            generation: line.generation(),
            line,
            seen: BTreeSet::new(),
            seen_over_cap: BTreeSet::new(),
            ghost: String::new(),
        }
    }
}

impl BootCueSink for ScopeCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self::new(self.line.clone()))
    }

    fn begin_talk(&mut self, _talk_id: TalkId, _origin: ScriptOrigin, meta: &TalkMeta) {
        self.ghost.clone_from(&meta.runner.name);
    }

    fn begin_flow(&mut self, _flow: ParallelId, _origin: ScriptOrigin, meta: &TalkMeta) {
        self.ghost.clone_from(&meta.runner.name);
    }
}

impl CueSink for ScopeCueSink {
    fn emit(&mut self, cue: TalkCue) {
        let generation = self.line.generation();
        if generation != self.generation {
            // 確定は作成待ちを取り消し、後始末は荷物に無い窓を外す。台本の残りの名指しを後始末に拾わせる。
            self.seen.clear();
            self.generation = generation;
        }
        match classify_actor(&cue.actor) {
            ActorScope::Fits(scope) if scope >= 2 && self.seen.insert(scope) => {
                if self.line.tx.send(ScopeNamed { scope }).is_err() {
                    warn!(
                        scope,
                        ghost = %self.ghost,
                        "ScopeCueSink: 名指しを送り出せなかった（受信端が閉じている）——台本は続ける"
                    );
                    return;
                }
                TickWaker::new().wake();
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
/// `emit`・`emit_with`・`preview` は上限を越えるスコープの合図を除いて渡す（先渡しの列と届く合図をそろえる）。
/// ほかの口（選択待ち・起点の知らせ・`begin_talk`・`begin_flow`・複製）は内側へそのまま渡す。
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

    fn begin_flow(&mut self, flow: ParallelId, origin: ScriptOrigin, meta: &TalkMeta) {
        self.inner.begin_flow(flow, origin, meta);
    }

    fn bind_release_line(&mut self, line: &areka_kanade::talk::ReleaseLine) {
        self.inner.bind_release_line(line);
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
        let over_cap = |c: &TalkCue| classify_actor(&c.actor) == ActorScope::OverCap;
        if upcoming.iter().any(over_cap) {
            let kept: Vec<TalkCue> = upcoming.iter().filter(|c| !over_cap(c)).cloned().collect();
            self.inner.preview(&kept);
        } else {
            self.inner.preview(upcoming);
        }
    }

    fn choice_wait_began(&mut self) {
        self.inner.choice_wait_began();
    }

    fn choice_wait_kept(&mut self) {
        self.inner.choice_wait_kept();
    }

    fn choice_wait_dropped(&mut self) {
        self.inner.choice_wait_dropped();
    }

    fn origin_set(&mut self, notice: OriginNotice) {
        self.inner.origin_set(notice);
    }
}

#[cfg(test)]
#[path = "scope_cue_tests.rs"]
mod tests;
