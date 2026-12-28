//! 名指しの腕（`\p` のキャリアで、面の指令をまだ受けていないスコープに既定の面を出す）・スコープを足す・出し直す・忘れると、事実・バルーンの面の集まり・差し替えの依頼・乗っている名前の送り口と、着ている組の読み口。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::PoisonError;

use areka_emo_compose::BindSet;
use areka_sakura::SURFACE_FOLLOWS_MARK;
use dola::TimePoint;
use dola::cue::{ActorKey, TalkCue};

use super::{SerikoMsg, SerikoReplace, SerikoSink, emit_display, show_shell};
use crate::bind::DressCarry;
use crate::looper::LoopRuntime;
use crate::output::{DisplayCommand, SurfaceOutput};
use crate::resolve::SurfaceTarget;
use crate::skin_facts::SkinFacts;
use crate::state::{DressNote, ScopeStates, Slot};
use crate::table::AnimationTable;

/// 名指しで出す既定の面の候補（前から試す）。どちらも空なら名指しで面を出さない。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NamingDefaults {
    /// 自分の候補を持つスコープ（descript に既定の面が書かれたもの・合成シェルでは別名の在るものも）→ 候補の並び。
    pub written: BTreeMap<ActorKey, Vec<u32>>,
    /// そのほかのスコープの候補の並び。
    pub others: Vec<u32>,
}

/// 名指しされたスコープの面がまだ決まっていなければ、候補のうち今のシェルに在る最初の面を出す。
pub(super) fn on_scope_named<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    cue: &TalkCue,
    tokens: &[&str],
) {
    let scope = &cue.actor;
    if tokens.contains(&SURFACE_FOLLOWS_MARK) {
        tracing::debug!(scope = %scope, "seriko: 名指しの後に面の指令が続くので既定の面を出さない");
        return;
    }
    if states.shell_decided(scope) {
        return;
    }
    let defaults = loop_runtime.naming_defaults();
    let candidates = defaults.written.get(scope).unwrap_or(&defaults.others);
    let surface_ids = loop_runtime.naming_surface_ids();
    let Some(&id) = candidates.iter().find(|id| surface_ids.contains(id)) else {
        if candidates.is_empty() {
            tracing::debug!(scope = %scope, "seriko: 名指しの既定の面の候補が無いので面を出さない");
        } else {
            tracing::warn!(
                scope = %scope,
                ?candidates,
                "seriko: 名指しの既定の面の候補がどれもシェルに無いので面を出さない"
            );
        }
        return;
    };
    show_shell(
        states,
        loop_runtime,
        out,
        scope,
        cue.fire_time,
        SurfaceTarget::Show(id),
    );
}

/// 足したスコープのバルーンのアニメ表を入れる。
pub(super) fn on_scope_added(
    states: &ScopeStates,
    loop_runtime: &mut LoopRuntime,
    scope: ActorKey,
    balloon_table: AnimationTable,
) {
    tracing::debug!(scope = %scope, "seriko: スコープを足した");
    if loop_runtime.add_balloon_table(scope, balloon_table) {
        loop_runtime.seed_talk_routes(states);
    }
}

/// 差し替えで残さないスコープの状態を忘れる（次の名指しで同じ面の指令が面を出すように）。
pub(super) fn forget_unkept(
    keep: &BTreeSet<ActorKey>,
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
) {
    loop_runtime.retain_scopes(keep, states);
    let forgotten = states.retain_scopes(keep);
    if !forgotten.is_empty() {
        tracing::debug!(
            ?forgotten,
            "seriko: 差し替えで残さないスコープの状態を忘れた"
        );
    }
}

impl SerikoSink {
    /// 判定に使う事実を入れ、同じ書き込みの鍵の中でバルーンの面の集まりを送る（装着の時とスコープを
    /// 足した時）。
    pub fn set_facts(&self, facts: SkinFacts) {
        let faces = facts.balloon_faces();
        // 毒は前の持ち主の panic で、置き場そのものは壊れていない。
        let mut cell = self.facts.write().unwrap_or_else(PoisonError::into_inner);
        *cell = Some(facts);
        self.send_balloon_faces(faces);
    }

    /// 今のバルーンに在る、スコープごとの面の集まりを inbox へ送る（判定に使う事実は替えない）。
    ///
    /// 受信端消失（アクター停止後）は shutdown 中の期待事象ゆえ [`SerikoSink::send_tick`] と同じく
    /// `debug!` で観測して戻る。
    pub fn send_balloon_faces(&self, faces: BTreeMap<ActorKey, BTreeSet<u32>>) {
        if let Err(err) = self.tx.send(SerikoMsg::BalloonFaces(faces)) {
            tracing::debug!(
                msg = ?err.0,
                "seriko: inbox が消失; バルーンの面の集まりを配送できず破棄した（shutdown 中の期待事象）"
            );
        }
    }

    /// 定義の差し替えの依頼を inbox へ送る。
    ///
    /// 書き込みの鍵の中で事実を `facts` へ替え、そのバルーンの面の集まりを依頼と同じ 1 通に添えて送る
    /// （分けると間に合図が入りうる）。
    /// 受信端が消えていれば `false` を返す（呼び手が `error!` を残す）。
    pub fn send_replace(&self, replace: SerikoReplace, facts: SkinFacts) -> bool {
        let balloon_faces = facts.balloon_faces();
        let mut cell = self.facts.write().unwrap_or_else(PoisonError::into_inner);
        *cell = Some(facts);
        self.tx
            .send(SerikoMsg::Replace {
                replace: Box::new(replace),
                balloon_faces,
            })
            .is_ok()
    }

    /// 外して作り直したスコープの今の面の出し直しを inbox へ送る。受信端が消えていれば `false` を返す
    /// （呼び手が記録を残す）。
    pub fn send_reshow(&self, actor: ActorKey) -> bool {
        self.tx.send(SerikoMsg::Reshow { actor }).is_ok()
    }

    /// 窓のスコープ `scope` の乗っている名前（`None`＝どこにも乗っていない）を、見た時刻 `at` で送る。
    ///
    /// 受信端消失（アクター停止後）は shutdown 中の期待事象ゆえ [`SerikoSink::send_stage`] と同じく
    /// `debug!` で観測して戻る。
    pub fn send_hover(&self, scope: u32, region: Option<String>, at: TimePoint) {
        if let Err(err) = self.tx.send(SerikoMsg::Hover { scope, region, at }) {
            tracing::debug!(
                msg = ?err.0,
                "seriko: inbox が消失; 乗っている名前の知らせを配送できず破棄した（shutdown 中の期待事象）"
            );
        }
    }

    /// 窓のスコープ `scope` の着ている組（乗っている名前の組は含まない）。一度も着せ替えを変えていなければ
    /// `None`（既定のまま）。
    pub fn worn_binds(&self, scope: u32) -> Option<BindSet> {
        self.worn.get(&ActorKey::from(scope.to_string()))
    }

    /// 合成シェルで窓のスコープ `scope` が最後に出した面（隠れている間も答える）。合成シェルでなければ `None`。
    pub fn last_surface(&self, scope: u32) -> Option<u32> {
        self.worn.last_surface(&ActorKey::from(scope.to_string()))
    }

    /// 着ている組か名前の控えの在るスコープ（昇順・窓が無くても、面を出していなくても載る）。
    pub fn dressed_scopes(&self) -> BTreeSet<u32> {
        self.worn.scopes()
    }

    /// 窓のスコープ `scope` の名前の控え（操作の古い順・合成シェルでなければ空）。
    pub fn dress_notes(&self, scope: u32) -> Vec<DressNote> {
        self.worn.notes(&ActorKey::from(scope.to_string()))
    }

    /// ゴーストの読み直しの前の着せ替えを送る: 既定との差 `carried` を、書かれた持ち主だけに当て、控え `notes` も
    /// 戻す。`at` は当てる時刻。
    ///
    /// 受信端消失（アクター停止後）は shutdown 中の期待事象ゆえ [`SerikoSink::send_tick`] と同じく
    /// `debug!` で観測して戻る。
    pub fn send_dress_restore(
        &self,
        scope: ActorKey,
        at: TimePoint,
        carried: Vec<DressCarry>,
        notes: Vec<DressNote>,
    ) {
        let msg = SerikoMsg::DressRestore {
            actor: scope,
            at,
            carried,
            notes,
        };
        if let Err(err) = self.tx.send(msg) {
            tracing::debug!(
                msg = ?err.0,
                "seriko: inbox が消失; 読み直しの前の着せ替えを配送できず破棄した（shutdown 中の期待事象）"
            );
        }
    }

    /// 窓のスコープ `scope` が最後に出した面を、表示を変えずに送る。
    ///
    /// 受信端消失（アクター停止後）は shutdown 中の期待事象ゆえ [`SerikoSink::send_tick`] と同じく
    /// `debug!` で観測して戻る。
    pub fn send_last_surface(&self, scope: u32, surface: u32) {
        let actor = ActorKey::from(scope.to_string());
        if let Err(err) = self.tx.send(SerikoMsg::LastSurface { actor, surface }) {
            tracing::debug!(
                msg = ?err.0,
                "seriko: inbox が消失; 最後に出した面を配送できず破棄した（shutdown 中の期待事象）"
            );
        }
    }
}

/// スコープのシェルの今の面をもう 1 度出す（面が決まっていない・隠したスコープは何も出さない）。
pub(super) fn on_reshow<O: SurfaceOutput>(states: &ScopeStates, out: &mut O, scope: ActorKey) {
    let Some(surface_id) = states.surface_of(&scope, Slot::Shell) else {
        tracing::debug!(scope = %scope, "seriko: 出し直す面が無い");
        return;
    };
    let command = DisplayCommand::Show {
        binds: states.current_binds(&scope).clone(),
        pattern: states.current_pattern(&scope, Slot::Shell).clone(),
        scope,
        surface_id,
    };
    emit_display(out, command);
}
