//! サーフェス状態モジュール（状態層・per-scope の現 surface 状態と静的 bind 集合の所有者）。
//!
//! 話者スコープ（`ActorKey`）ごとの表示状態（表示中 surface / 非表示）を、スコープの昇順に並ぶ
//! `BTreeMap` で保持する（抽選で乱数を引く順がここで決まる）。shell descript 由来の静的 bind 集合と
//! per-scope の着せ替え `dress` も同居する。Show 発行の bind 供給源は見た目の組
//! （着ている組＝動的集合を優先・無ければ静的既定集合 ∪ 乗っている名前に結び付いた組）。
//!
//! [`ScopeStates::apply`] は 1 cue = 1 scope の更新を境界とし、状態が実際に変化したときだけ
//! 発行すべき [`DisplayCommand`] を [`ApplyOutcome::Changed`] で返す。状態不変なら
//! [`ApplyOutcome::Unchanged`] を返して再発行を抑止する。実際の発行はアクター層の `emit_display` が
//! 受け持つ。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use areka_emo_compose::{
    BindSet, PatternState, SettledSurface, SurfaceKeyOutcome, SurfaceRenumber,
};
use dola::cue::ActorKey;

use crate::bind::{DefaultBinds, accumulate};
use crate::output::DisplayCommand;
use crate::resolve::SurfaceTarget;
use crate::shell_fallback::{ShellFallbackOutcome, ShellSurfaceFallback};

#[path = "state_balloon_face.rs"]
mod balloon_face;
use balloon_face::BalloonAsk;
pub(crate) use balloon_face::BalloonFaceFallback;

#[path = "state_cast.rs"]
mod cast;
use cast::Cast;

#[path = "state_dress.rs"]
mod dress;
#[cfg(test)]
pub(crate) use dress::tests::composite;
pub use dress::{DressNote, ScopeDress};

#[path = "state_hover.rs"]
mod hover;
use hover::HoverSeat;
pub use hover::WornBinds;

/// あるスコープの現 surface 状態。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ScopeState {
    /// 表示中の surface id。
    Shown(u32),
    /// 非表示（`\s[-1]` 相当）。
    Hidden,
}

/// `apply`・`apply_balloon` の適用結果（指令を発行すべきかを発行層へ伝える）。
///
/// - [`ApplyOutcome::Changed`]: 同梱の [`DisplayCommand`] を発行すべき（今の面が替わった、または
///   バルーンを隠す指定）。
/// - [`ApplyOutcome::Unchanged`]：状態不変＝再発行不要。
#[derive(Clone, Debug, PartialEq)]
pub enum ApplyOutcome {
    /// 発行すべき指令。
    Changed(DisplayCommand),
    /// 状態不変＝発行しない（冪等）。
    Unchanged,
}

/// [`ScopeStates::apply_bind`] の適用結果（着せ替え変化に応じた表示発行の判定）。
///
/// 表示発行が要るかは対象 scope の**シェル面**表示状態で決まる。[`ApplyOutcome`] を鏡映しつつ、
/// 非表示 scope での「状態のみ更新」を第 3 の区分 [`BindApplyOutcome::StateOnly`] で表す。
///
/// - [`BindApplyOutcome::Changed`]: 集合が変化し、かつ対象 scope が表示中（`Shown(id)`）→ 現在の
///   シェル surface id を載せた [`DisplayCommand::Show`] を発行すべき。
/// - [`BindApplyOutcome::StateOnly`]: 集合は変化したが対象 scope が非表示（`Hidden`）または未知
///   （未表示）→ 発行せず状態のみ更新し、次の Show へ新集合を保留する（`\s[-1]` 意味論を
///   破らないため非表示 scope へ Show を強制しない）。
/// - [`BindApplyOutcome::Unchanged`]: 適用結果が直前と同値の集合 → 状態も書き込まず発行もしない
///   （冪等）。
#[derive(Clone, Debug, PartialEq)]
pub enum BindApplyOutcome {
    /// 表示中 scope での集合変化 → 現シェル surface id を載せた Show を発行すべき。
    Changed(DisplayCommand),
    /// 非表示／未知 scope での集合変化 → 発行なし・状態のみ更新（次 Show へ保留）。
    StateOnly,
    /// 結果集合が直前と同値 → 状態書き込みも発行もなし（冪等）。
    Unchanged,
}

/// 表示エントリの面種名前空間（シェル面／バルーン面）。
///
/// [`ScopeStates`] が保持する 2 つの per-scope 表示 map（シェル `scopes`／バルーン `balloon`）に
/// 整合する **surface ID 名前空間の区別**であり、能力の仕切りではない。
/// per-(scope, slot) の [`PatternState`] 表 `pattern_states` のキー成分・`LoopRuntime` 側の再生状態
/// キーと共有し、両 slot は同一コードパスで評価される。`HashMap` キーに用いるため
/// `Copy`＋`Hash`＋`Eq` を導出する。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Slot {
    /// シェル面（`scopes` map・bind ゲート対象）。
    Shell,
    /// バルーン面（`balloon` map・着せ替えは無い）。
    Balloon,
}

/// 表示層からの窓の知らせ。運ぶ口は `SerikoMsg::Stage`（`SerikoSink::send_stage` が送る）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StageNote {
    /// `scope` のバルーンの窓の見える・見えないと、表示層が今確立している面の番号。
    /// `generation` は表示層の出番の世代（隠れていた窓を出すたびに 1 つ進む）。
    Balloon {
        scope: ActorKey,
        open: bool,
        face: u32,
        generation: u64,
    },
}

/// 知らせで覚えたバルーンの窓（開いているか・表示層が確立している面の番号・知った出番の世代）。
#[derive(Clone, Copy, Debug)]
struct BalloonWindow {
    open: bool,
    face: u32,
    generation: u64,
}

/// 窓の知らせで覚えたバルーンの面の番号の動き（[`ScopeStates::note_stage`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageFace {
    /// 前に覚えた窓が無い。
    First,
    /// 前に覚えた面の番号と同じ。
    Same,
    /// 前に覚えた面の番号 `left` から替わった（バルーンの欄は消した）。
    Changed { left: u32 },
    /// seriko 自身がバルーンの面を持っている（知らせの面の番号は使わない）。
    Explicit,
}

/// [`ScopeStates::commit_pattern`] の適用結果（pattern 進行状態変化に応じた表示発行の判定）。
///
/// `ScopeStates::commit_bind` を鏡映した冪等ガード（同値なら書き込まず
/// [`PatternApplyOutcome::Unchanged`]）。面の在る slot（バルーンは窓が閉じていても届く）なら現 surface
/// を新 pattern で再合成させる Show/ShowBalloon を [`PatternApplyOutcome::Changed`] で返す。面の無い
/// slot は非発行（`Unchanged`）で、`apply_bind` の [`BindApplyOutcome::StateOnly`] に相当する区分は無い。
#[derive(Clone, Debug, PartialEq)]
pub enum PatternApplyOutcome {
    /// 面の在る slot（窓が閉じていても届く）での pattern 変化 → 現 surface を新 pattern で再合成させる
    /// Show/ShowBalloon。
    Changed(DisplayCommand),
    /// 同値（冪等）または面の無い slot → 発行なし。
    Unchanged,
}

/// per-scope surface 状態・静的 bind 集合・per-scope 動的 bind 集合の所有者（状態層）。
///
/// `static_binds` は [`ScopeStates::new`] で設定し、シェルの差し替え（[`ScopeStates::rebase_shell`]）
/// でだけ替わる。動的 bind 未適用の scope に対する既定（初期値）集合として機能する
/// （着ている組は [`ScopeStates::worn_binds`] が `dress` の組を優先・不在時 `static_binds`
/// で決める）。動的 bind は `apply_bind` が書き込み、`dress` は空のまま起動する。
pub struct ScopeStates {
    /// 話者スコープごとの現 surface 状態（スコープの昇順に並ぶ・[`ScopeStates::shown_slots`] の順）。
    scopes: BTreeMap<ActorKey, ScopeState>,
    /// 隠れているスコープの、隠れる前に出していた面（出ているスコープの値は使わない・[`ScopeStates::current_lender`]）。
    hidden_from: BTreeMap<ActorKey, u32>,
    /// バルーン面のスコープごとの現 surface 状態。同型 [`ScopeState`] だが `scopes` とは別 map で、
    /// `\b` の適用（`apply_balloon`）とバルーンの切り替え（`rebase_balloon_faces`）が書く
    /// （`apply()` は触らない・`static_binds` はバルーンでは使わない）。
    balloon: BTreeMap<ActorKey, ScopeState>,
    /// 今のバルーンに在る面の集まり。載っていないスコープは「まだ知らない」。
    balloon_faces: BTreeMap<ActorKey, BTreeSet<u32>>,
    /// `\b[番号]` の頼まれ方の控え（最初の `\b[番号]` で作る）。
    balloon_asks: BTreeMap<ActorKey, BalloonAsk>,
    /// 静的 bind 集合（起動時に解決・シェルの差し替え [`ScopeStates::rebase_shell`] でだけ替わる）。
    ///
    /// 動的 bind 未適用の scope に対する既定（初期値）供給源でもある
    /// （[`ScopeStates::worn_binds`] のフォールバック先）。供給元は shell descript の
    /// `default,1`（`build_static_bindset`）。
    static_binds: DefaultBinds,
    /// per-scope の着せ替え。動的な組（[`ScopeDress::worn`]）を持つ scope はその組を、持たない
    /// scope は `static_binds`（既定・初期値）を着ている組とする（[`worn_binds`]）。
    ///
    /// 起動時は空（書き込むのは `apply_bind` と、着せ替えを丸ごと替える `replace_dress`）。
    /// 空である限り [`worn_binds`] は全 scope で `static_binds` を返す。
    ///
    /// [`worn_binds`]: ScopeStates::worn_binds
    dress: HashMap<ActorKey, ScopeDress>,
    /// 名札と、しまった着せ替え（書き換えるのは `state_cast.rs` だけ）。
    cast: Cast,
    /// スコープごとの乗っている名前（乗っていないスコープは無い）。
    hover: BTreeMap<ActorKey, HoverSeat>,
    /// 見た目の組（着ている組 ∪ 乗っている名前に結び付いた組）。着ている組と同じスコープは無い。
    visible: BTreeMap<ActorKey, BindSet>,
    /// 着ている組の写し（`dress` の動的な組と同じ中身・ほかのスレッドが読む）。
    worn: WornBinds,
    /// per-(scope, slot) の pattern 進行状態。エントリを持つ (scope, slot) はその [`PatternState`] を、
    /// 持たない (scope, slot) は空（[`PatternState::default`]）を Show/ShowBalloon の pattern 供給源とする
    /// （[`current_pattern`]）。SERIKO ループ評価が `commit_pattern` 経由で書き込み、surface 切替時に
    /// 当該 slot が空へリセットされる。空である限りループ不活性時は pattern を何も足さない。
    ///
    /// [`current_pattern`]: ScopeStates::current_pattern
    pattern_states: HashMap<(ActorKey, Slot), PatternState>,
    /// 窓の知らせで覚えたバルーンの窓（[`ScopeStates::note_stage`]）。
    balloon_windows: HashMap<ActorKey, BalloonWindow>,
    /// スコープごとの、文字の層の規則での最後の `\s` の答え（`Unresolved` は控えない）。
    text_surfaces: HashMap<ActorKey, SurfaceKeyOutcome>,
    /// 舞台の答え（面・バルーンの面・窓）の世代（[`StageView`] が古さを見る）。
    stage_revision: u64,
}

impl ScopeStates {
    /// 静的 bind 集合を受けて空のスコープ状態を構築する。
    ///
    /// `static_binds` はシェルの bindgroup default 由来の既定の集合で、替わるのはシェルの差し替え
    /// [`ScopeStates::rebase_shell`] だけ。
    pub fn new(static_binds: DefaultBinds) -> Self {
        Self {
            scopes: BTreeMap::new(),
            hidden_from: BTreeMap::new(),
            balloon: BTreeMap::new(),
            balloon_faces: BTreeMap::new(),
            balloon_asks: BTreeMap::new(),
            static_binds,
            // 空で起動。既定 on/off は pre-populate せず worn_binds のフォールバックで実現する。
            dress: HashMap::new(),
            cast: Cast::default(),
            hover: BTreeMap::new(),
            visible: BTreeMap::new(),
            worn: WornBinds::default(),
            // 空で起動。未格納の (scope, slot) は current_pattern が空を返す。
            pattern_states: HashMap::new(),
            balloon_windows: HashMap::new(),
            text_surfaces: HashMap::new(),
            stage_revision: 0,
        }
    }

    /// 舞台の答えの材料（`scopes`・`balloon`・`balloon_windows`）を書き換えたら必ず通す。
    fn touch_stage(&mut self) {
        self.stage_revision += 1;
    }

    /// 舞台の答えの世代。
    #[cfg(test)]
    pub(crate) fn stage_revision(&self) -> u64 {
        self.stage_revision
    }

    /// 文字の層向けの `\s` の答えを控える。`Unresolved` は控えを変えない。
    pub(crate) fn note_text_surface(&mut self, scope: &ActorKey, outcome: SurfaceKeyOutcome) {
        if outcome != SurfaceKeyOutcome::Unresolved {
            self.text_surfaces.insert(scope.clone(), outcome);
        }
    }

    /// 控えた文字の層向けの `\s` の答え。まだ届いていなければ `None`。
    pub(crate) fn text_surface(&self, scope: &ActorKey) -> Option<SurfaceKeyOutcome> {
        self.text_surfaces.get(scope).copied()
    }

    /// 1 つの解決済み surface 指令を対象スコープへ適用する（1 cue = 1 scope）。
    ///
    /// 対象 `scope` のエントリのみ触り、他スコープの状態は変更しない。戻り値で状態変化の有無を返し、
    /// 冪等ガードを呼び手（発行層）へ委ねる。
    ///
    /// - [`SurfaceTarget::Show`]`(id)`:
    ///   - 現状が既に `Shown(id)` → [`ApplyOutcome::Unchanged`]。
    ///   - それ以外（未知 scope・`Hidden`・別 id を表示中）→ 状態を `Shown(id)` に設定（未知 scope
    ///     は新規挿入）し、[`ApplyOutcome::Changed`]`(DisplayCommand::Show { scope, surface_id: id, binds })`
    ///     を返す（scope の現在 bind 集合 [`current_binds`](Self::current_binds) を同梱。動的 bind
    ///     未適用なら `static_binds`）。
    /// - [`SurfaceTarget::Hide`]:
    ///   - 現状が既に `Hidden` → [`ApplyOutcome::Unchanged`]。
    ///   - それ以外（表示中、または未知 scope）→ 状態を `Hidden` に設定し
    ///     [`ApplyOutcome::Changed`]`(DisplayCommand::Hide { scope })` を返す。
    ///     未知 scope への `Hide` は先行 `Hidden` 状態を持たないため「変化」とみなし Hide を発行する
    ///     （明示的な非表示指定は 1 度発行して観測可能にする方が下流にとって安全）。
    /// - [`SurfaceTarget::Unresolved`]: 呼び手が apply 前に skip するのが正規経路。防御的に、
    ///   状態を変更せず [`ApplyOutcome::Unchanged`] を返す。
    pub fn apply(&mut self, scope: &ActorKey, target: SurfaceTarget) -> ApplyOutcome {
        match target {
            SurfaceTarget::Show(id) => {
                if self.scopes.get(scope) == Some(&ScopeState::Shown(id)) {
                    return ApplyOutcome::Unchanged;
                }
                self.scopes.insert(scope.clone(), ScopeState::Shown(id));
                self.publish_last_surface(scope);
                self.touch_stage();
                // surface 切替で当該シェル slot の格納 pattern を空へリセットする。新 surface のコマは
                // 未生成ゆえ空 pattern で発行し、次の commit_pattern の baseline を空にする。
                self.pattern_states.remove(&(scope.clone(), Slot::Shell));
                ApplyOutcome::Changed(DisplayCommand::Show {
                    scope: scope.clone(),
                    surface_id: id,
                    binds: self.current_binds(scope).clone(),
                    // cue 由来 Show は空 pattern（直上でクリア済みと一貫・実 pattern は commit_pattern 経由）。
                    pattern: PatternState::default(),
                })
            }
            SurfaceTarget::Hide => {
                if self.scopes.get(scope) == Some(&ScopeState::Hidden) {
                    return ApplyOutcome::Unchanged;
                }
                if let Some(ScopeState::Shown(id)) =
                    self.scopes.insert(scope.clone(), ScopeState::Hidden)
                {
                    self.hidden_from.insert(scope.clone(), id);
                    self.publish_last_surface(scope);
                }
                self.touch_stage();
                ApplyOutcome::Changed(DisplayCommand::Hide {
                    scope: scope.clone(),
                })
            }
            // 呼び手が先に skip する正規経路。防御的に無変更・無発行。
            SurfaceTarget::Unresolved => ApplyOutcome::Unchanged,
        }
    }

    /// 1 つの解決済みバルーン面指令を対象スコープへ適用する（[`apply`](Self::apply) の鏡映）。
    ///
    /// シェル面 `scopes` とは独立した `balloon` map と頼まれ方の控え `balloon_asks` を触り、
    /// `scopes`・`static_binds` には干渉しない。`Show` は今の面が替わったときだけ、`Hide` は毎回、
    /// 発行すべき [`DisplayCommand`] を [`ApplyOutcome::Changed`] で返す。
    ///
    /// 発行する指令は [`DisplayCommand::ShowBalloon`]／[`DisplayCommand::HideBalloon`] で、シェル面
    /// [`DisplayCommand::Show`] と異なり **bind を同梱しない**（バルーンに着せ替えは無い）。
    ///
    /// - [`SurfaceTarget::Show`]`(id)`（頼んだ面・前の面の控えは、どちらの道でも `id` にする）:
    ///   - 今の面（`balloon` に無ければ窓の知らせの面）が既に `id` → 状態だけ `Shown(id)` に設定し
    ///     [`ApplyOutcome::Unchanged`]（格納 pattern は消さない）。
    ///   - それ以外（未知 scope・`Hidden`・別 id を表示中）→ 状態を `Shown(id)` に設定し
    ///     [`ApplyOutcome::Changed`]`(DisplayCommand::ShowBalloon { scope, surface_id: id })` を返す。
    /// - [`SurfaceTarget::Hide`]:
    ///   - 現状にかかわらず（既に `Hidden` でも）状態を `Hidden` に設定し、毎回
    ///     [`ApplyOutcome::Changed`]`(DisplayCommand::HideBalloon { scope })` を返す。控えは書かない。
    /// - [`SurfaceTarget::Unresolved`]: 呼び手（actor）が `NameForm`／`Invalid` を手前で log＋skip
    ///   するのが正規経路。防御的に、状態を変更せず [`ApplyOutcome::Unchanged`] を返す。
    pub fn apply_balloon(&mut self, scope: &ActorKey, target: SurfaceTarget) -> ApplyOutcome {
        match target {
            SurfaceTarget::Show(id) => {
                self.balloon_asks.insert(
                    scope.clone(),
                    BalloonAsk {
                        requested: id,
                        selected: id,
                    },
                );
                if self.balloon_face(scope) == Some(id) {
                    // 後続の窓の知らせが、この scope は `\b` を受けたものとして扱えるようにする。
                    self.balloon.insert(scope.clone(), ScopeState::Shown(id));
                    self.touch_stage();
                    return ApplyOutcome::Unchanged;
                }
                self.balloon.insert(scope.clone(), ScopeState::Shown(id));
                self.touch_stage();
                // surface 切替でバルーン slot の格納 pattern を空へリセットする。
                self.pattern_states.remove(&(scope.clone(), Slot::Balloon));
                ApplyOutcome::Changed(DisplayCommand::ShowBalloon {
                    scope: scope.clone(),
                    surface_id: id,
                    // cue 由来のバルーン面 Show は空 pattern（直上でクリア済みと一貫）。
                    pattern: PatternState::default(),
                })
            }
            SurfaceTarget::Hide => {
                self.balloon.insert(scope.clone(), ScopeState::Hidden);
                self.touch_stage();
                ApplyOutcome::Changed(DisplayCommand::HideBalloon {
                    scope: scope.clone(),
                })
            }
            // 呼び手が先に skip する正規経路。防御的に無変更・無発行。
            SurfaceTarget::Unresolved => ApplyOutcome::Unchanged,
        }
    }

    /// シェルの定義の差し替え。
    ///
    /// 静的な着せ替えを新しいシェルの既定へ入れ替え、動的な着せ替え・名前の控え・しまった着せ替え・
    /// シェル側のパターンの進行を消す（着せ替えの区分はシェルごとの定義ゆえ持ち越さない）。今の面（`scopes`・
    /// `balloon`）とバルーン側のパターンの進行は保つ。隠れる前の面は新しいシェルの番号へ直す。
    /// 発行はしない（合図は呼び手が出す）。
    pub fn rebase_shell(&mut self, static_binds: DefaultBinds) {
        self.renumber_hidden(&SurfaceRenumber::between(
            self.static_binds.lenders(),
            static_binds.lenders(),
        ));
        self.static_binds = static_binds;
        self.dress.clear();
        self.discard_stowed();
        self.pattern_states
            .retain(|(_, slot), _| *slot != Slot::Shell);
        self.recompute_all_visible();
        self.publish_worn();
    }

    /// シェルの差し替えの戻り先。
    ///
    /// シェルの面で表示中（`Shown(id)`）のスコープだけを見て、今の面が新しいシェルに無ければ
    /// [`SurfaceRenumber::settle`] の答えで `Shown(to)` か `Hidden` に書き換える。非表示・未表示の
    /// スコープは替えない。結果は書き換えたスコープだけをスコープの昇順で返す（記録は呼び手）。
    pub fn fall_back_shell_surfaces(
        &mut self,
        fallback: &ShellSurfaceFallback,
    ) -> Vec<ShellFallbackOutcome> {
        // 面の番号の集合が空＝材料なし（既定値）。どの面も「無い」と読んで全部隠さないよう替えない。
        if fallback.lacks_material() {
            return Vec::new();
        }
        let shown: Vec<(ActorKey, u32)> = self
            .scopes
            .iter()
            .filter_map(|(scope, st)| match st {
                ScopeState::Shown(id) => Some((scope.clone(), *id)),
                ScopeState::Hidden => None,
            })
            .collect();
        let mut outcomes = Vec::new();
        for (scope, missing) in shown {
            match fallback.settle(&scope, missing) {
                SettledSurface::Carried(to) if to == missing => continue,
                SettledSurface::Carried(to) => {
                    self.scopes.insert(scope.clone(), ScopeState::Shown(to));
                    outcomes.push(ShellFallbackOutcome::Renumbered {
                        scope,
                        from: missing,
                        to,
                    });
                }
                SettledSurface::FellBack(to) => {
                    self.scopes.insert(scope.clone(), ScopeState::Shown(to));
                    outcomes.push(ShellFallbackOutcome::FellBack { scope, missing, to });
                }
                SettledSurface::Hidden => {
                    let tried = fallback.candidates_of(&scope).to_vec();
                    self.scopes.insert(scope.clone(), ScopeState::Hidden);
                    self.hidden_from.remove(&scope);
                    outcomes.push(ShellFallbackOutcome::Hidden {
                        scope,
                        missing,
                        tried,
                    });
                }
            }
            self.touch_stage();
        }
        if !outcomes.is_empty() && self.static_binds.lenders().is_composite() {
            self.publish_worn();
        }
        outcomes
    }

    /// シェルの差し替えの戻り先を控えた `\s` の答えへ当てる: 控えの番号が新しいシェルに無ければ、候補の
    /// 最初に在る番号（無ければ非表示）へ替える（文字の層の戻り先と同じ答え）。番号の集合が空なら替えない。
    pub(crate) fn fall_back_text_surfaces(&mut self, fallback: &ShellSurfaceFallback) {
        if fallback.lacks_material() {
            return;
        }
        for (scope, outcome) in &mut self.text_surfaces {
            let SurfaceKeyOutcome::Show(current) = *outcome else {
                continue;
            };
            *outcome = fallback
                .settle(scope, current)
                .surface()
                .map_or(SurfaceKeyOutcome::Hide, SurfaceKeyOutcome::Show);
        }
    }

    /// バルーンの定義の差し替え。
    ///
    /// バルーン側のパターンの進行だけを消す。今の面・着せ替え・シェル側のパターンは保つ。
    pub fn rebase_balloon(&mut self) {
        self.pattern_states
            .retain(|(_, slot), _| *slot != Slot::Balloon);
    }

    /// スコープごとの `slot` 側の今の面。
    ///
    /// シェル面・バルーン面のどちらかに現れたスコープを昇順に並べ、`slot` 側で表示中なら
    /// `Some(id)`、非表示・未知なら `None` を返す純粋な読み取り（差し替えの合図の材料）。
    pub fn current_surfaces(&self, slot: Slot) -> Vec<(ActorKey, Option<u32>)> {
        let map = match slot {
            Slot::Shell => &self.scopes,
            Slot::Balloon => &self.balloon,
        };
        let scopes: std::collections::BTreeSet<&ActorKey> =
            self.scopes.keys().chain(self.balloon.keys()).collect();
        scopes
            .into_iter()
            .map(|scope| {
                let id = match map.get(scope) {
                    Some(ScopeState::Shown(id)) => Some(*id),
                    Some(ScopeState::Hidden) | None => None,
                };
                (scope.clone(), id)
            })
            .collect()
    }

    /// 静的（既定）bind 集合を返す（[`rebase_shell`] でだけ替わる）。
    ///
    /// per-scope 動的 bind の既定フォールバック源（初期値）。per-scope の着ている組は
    /// [`worn_binds`]、見た目の組は [`current_binds`] で引く。
    ///
    /// [`rebase_shell`]: ScopeStates::rebase_shell
    /// [`worn_binds`]: ScopeStates::worn_binds
    /// [`current_binds`]: ScopeStates::current_binds
    pub fn binds(&self) -> &DefaultBinds {
        &self.static_binds
    }

    /// 対象 scope の見た目の組（着ている組 ∪ 乗っている名前に結び付いた組）を返す。
    ///
    /// 乗っていなければ [`worn_binds`](Self::worn_binds) と同じ。Show 発行の bind 供給源は
    /// このアクセサ。
    pub fn current_binds(&self, scope: &ActorKey) -> &BindSet {
        self.visible
            .get(scope)
            .unwrap_or_else(|| self.worn_binds(scope))
    }

    /// 対象 scope の着ている組を返す。
    ///
    /// `dress` に動的な組を持つ scope はその組を、持たない scope は静的既定集合
    /// `static_binds`（起動直後 default on/off を初期値とする）を返す純粋な読み取り。
    pub fn worn_binds(&self, scope: &ActorKey) -> &BindSet {
        match self.dress.get(scope).and_then(|dress| dress.worn.as_ref()) {
            Some(binds) => binds,
            None => self.static_binds.for_scope(scope),
        }
    }

    /// 対象 scope の動的 bind 集合へ 1 件の on/off を積算し、表示発行の要否を判定する。
    ///
    /// 1. 着ている組 [`worn_binds`] に対し `accumulate(id, on)` で新集合を求める（純関数）。
    /// 2. 新集合が着ている組と同値なら状態を書き込まず [`BindApplyOutcome::Unchanged`] を返す。
    ///    `BindSet` は昇順 dedup の正準形ゆえ順序・重複に不感。
    /// 3. 変化があれば `dress` へ新集合を書き込む。
    /// 4. 対象 scope の**シェル面**状態 `scopes` を見て、
    ///    - `Shown(sid)` → [`BindApplyOutcome::Changed`]`(Show{ scope, surface_id: sid, binds: 見た目の組 })`
    ///      （現 surface を新しい見た目の組 [`current_binds`] で再合成させる）。
    ///    - `Hidden` または未知（`None`）→ [`BindApplyOutcome::StateOnly`]（発行せず状態のみ更新。
    ///      非表示 scope へ Show を強制すると `\s[-1]` 意味論を破るため。新集合は次の Show 発行時に
    ///      [`current_binds`] 経由で載る）。
    ///
    /// 書き込むのは `dress` のみで、シェル面 `scopes`・バルーン面 `balloon` の状態機械
    /// （[`apply`]／[`apply_balloon`]）には干渉しない。
    ///
    /// [`worn_binds`]: ScopeStates::worn_binds
    /// [`current_binds`]: ScopeStates::current_binds
    /// [`apply`]: ScopeStates::apply
    /// [`apply_balloon`]: ScopeStates::apply_balloon
    pub fn apply_bind(&mut self, scope: &ActorKey, id: u32, on: bool) -> BindApplyOutcome {
        let new = accumulate(self.worn_binds(scope), id, on);
        self.commit_bind(scope, new)
    }

    /// 排他カテゴリ（mustselect／非宣言既定）の排他置換を対象 scope へ適用する。
    ///
    /// 新集合＝`(現在集合 − category_ids) ∪ {target_id}`。同カテゴリの旧パーツ（`category_ids`）を
    /// すべて外したうえで対象パーツ `target_id` を有効化する（同カテゴリ内は高々 1 パーツ有効・
    /// ukadoc 正典の排他選択挙動）。呼び手（actor）はカテゴリの選択ポリシーが `multiple` 宣言以外
    /// ——mustselect と非宣言の既定——の着衣でこの経路を選ぶ。本メソッド自身はポリシーを解釈せず、
    /// 渡された `category_ids` をそのまま外す。`target_id` 自身が `category_ids` に含まれても、
    /// フィルタで一旦除いた後 `chain` で再付与するため最終的に必ず有効になる。
    ///
    /// 冪等ガード・状態更新・発行判定（Changed/StateOnly/Unchanged）は [`apply_bind`] と同型
    /// （`commit_bind` に集約）。書き込むのは `dress` のみ。同一 target の再適用は結果集合が
    /// 直前と同値になり [`BindApplyOutcome::Unchanged`]。
    /// [`apply_bind`]: ScopeStates::apply_bind
    pub fn apply_bind_exclusive(
        &mut self,
        scope: &ActorKey,
        category_ids: &[u32],
        target_id: u32,
    ) -> BindApplyOutcome {
        let current = self.worn_binds(scope);
        let new = BindSet::from_ids(
            current
                .ids()
                .iter()
                .copied()
                .filter(|id| !category_ids.contains(id))
                .chain(std::iter::once(target_id)),
        );
        self.commit_bind(scope, new)
    }

    /// bind 新集合を対象 scope へコミットし表示発行の要否を判定する共通後段。
    ///
    /// [`apply_bind`]（加算/除去）・[`apply_bind_exclusive`]（排他置換）が算出した `new` 集合を受け、
    /// 次を行う。
    /// - `new` が着ている組と同値なら状態を書き込まず [`BindApplyOutcome::Unchanged`]。
    /// - `dress` へ `new` を書き込み、見た目の組を計算し直す（シェル/バルーン state は不変）。
    /// - `removed = 旧い見た目の組 − 新しい見た目の組` の ID がシェル slot に保持コマ（`-1` 終端を持たないアニメが
    ///   末尾到達後に保つ最終コマ）を持っていれば、**発行を組む前に**取り除く。これが無いと bind 集合を
    ///   正典どおりにしても外れたパーツのコマが Show に乗り続け、表情が固着する。
    /// - `Shown(sid)` → 現 surface を見た目の組で再発行、`Hidden`／未知 → [`BindApplyOutcome::StateOnly`]。
    ///
    /// [`apply_bind`]: ScopeStates::apply_bind
    /// [`apply_bind_exclusive`]: ScopeStates::apply_bind_exclusive
    fn commit_bind(&mut self, scope: &ActorKey, new: BindSet) -> BindApplyOutcome {
        if new == *self.worn_binds(scope) {
            return BindApplyOutcome::Unchanged;
        }
        let before = self.current_binds(scope).clone();
        self.dress.entry(scope.clone()).or_default().worn = Some(new);
        self.recompute_visible(scope);
        self.publish_worn();
        self.show_visible(scope, &before, true)
    }

    /// 見た目の組が `before` から替わった後段: 外れた ID の保持コマを捨て、表示中なら今の面を見た目の組と
    /// 今のコマで出し直す指令を返す（非表示・未知は [`BindApplyOutcome::StateOnly`]）。`logged` が偽なら
    /// 保持コマを捨てた記録を出さない。
    fn show_visible(
        &mut self,
        scope: &ActorKey,
        before: &BindSet,
        logged: bool,
    ) -> BindApplyOutcome {
        // bind 集合の要素は shell descript の bindgroup 由来のみゆえ、純 `random` の `interval` など
        // bind に属さないアニメは構造的に混じらない。
        let removed: Vec<u32> = (before.ids().iter().copied())
            .filter(|id| !self.current_binds(scope).contains(*id))
            .collect();
        self.drop_residual_frames(scope, &removed, logged);

        match self.scopes.get(scope) {
            Some(ScopeState::Shown(sid)) => BindApplyOutcome::Changed(DisplayCommand::Show {
                scope: scope.clone(),
                surface_id: *sid,
                binds: self.current_binds(scope).clone(),
                // 現在コマを保ったまま再合成する（空 default ではない）。
                pattern: self.current_pattern(scope, Slot::Shell).clone(),
            }),
            Some(ScopeState::Hidden) | None => BindApplyOutcome::StateOnly,
        }
    }

    /// bind から外れた鍵 `removed` の指す ID の保持コマをシェル slot から取り除く。
    ///
    /// `-1` 終端を持たないアニメは末尾到達後も最終コマを保持する。その ID が bind 集合から外れたときの
    /// 後始末だけをここで行う。対象は [`Slot::Shell`] のみ（バルーン面 slot は不変）。
    ///
    /// `logged` が真なら、実際にコマを取り除いた ID ごとに `info!` を残す。保持コマを持たない ID は状態が動かないため
    /// 痕跡も残さない。
    /// 保持コマを持たない ID は状態が動かないため痕跡も残さない。
    fn drop_residual_frames(&mut self, scope: &ActorKey, removed: &[u32], logged: bool) {
        if removed.is_empty() {
            return;
        }
        let surface = self.surface_of(scope, Slot::Shell);
        let lenders = self.static_binds.lenders();
        let Some(pattern) = self.pattern_states.get_mut(&(scope.clone(), Slot::Shell)) else {
            return;
        };
        for &gate in removed {
            // 合成シェルで面が隠れていると鍵の指す番号が決まらない。残ったコマは次に面を出すときに消える。
            let animation = match surface {
                Some(sid) => lenders.animation_of(sid, gate),
                None => (!lenders.is_composite()).then_some(gate),
            };
            let Some(id) = animation else {
                continue;
            };
            if !pattern.holds(None, id) {
                continue;
            }
            pattern.remove(id);
            if logged {
                tracing::info!(
                    scope = %scope,
                    id,
                    "seriko: bind から外れた ID の保持コマを除去"
                );
            }
        }
    }

    /// 対象 (scope, slot) の現在の pattern 進行状態を返す。
    ///
    /// `pattern_states` にエントリを持たない (scope, slot) は空（[`PatternState::default`] 相当）を返す
    /// 純粋な読み取り。Show/ShowBalloon 発行の pattern 供給源はこのアクセサ。
    ///
    /// 不在時は静的な空 [`PatternState`]（プロセス共有・`OnceLock`）への参照を返す。
    pub fn current_pattern(&self, scope: &ActorKey, slot: Slot) -> &PatternState {
        match self.pattern_states.get(&(scope.clone(), slot)) {
            Some(pattern) => pattern,
            None => empty_pattern(),
        }
    }

    /// 対象 (scope, slot) の pattern 進行状態を `new` へコミットし表示発行の要否を判定する
    /// （`commit_bind` の鏡映）。
    ///
    /// 1. `new` が現在 pattern（[`current_pattern`]・不在は空）と同値なら状態を書き込まず
    ///    [`PatternApplyOutcome::Unchanged`] を返す。
    /// 2. `pattern_states` へ `new` を書き込む（bind／表示状態機械には干渉しない）。
    /// 3. 対象 slot の面（Shell は `scopes`、Balloon は `balloon_face`＝seriko 自身の面か知らせの面）を
    ///    見て、
    ///    - 面が在る → [`PatternApplyOutcome::Changed`]。Shell は現在 bind 集合を同梱した
    ///      [`DisplayCommand::Show`]、Balloon は binds 非同梱の [`DisplayCommand::ShowBalloon`] を、
    ///      いずれも現 surface id＋新 pattern で構築する。バルーンは窓が閉じていても届く。
    ///    - 面が無い → [`PatternApplyOutcome::Unchanged`]。
    ///
    /// シェル slot・バルーン slot は同一コードパスで扱い、発行指令の型のみ slot で分岐する。
    /// [`current_pattern`]: ScopeStates::current_pattern
    pub fn commit_pattern(
        &mut self,
        scope: &ActorKey,
        slot: Slot,
        new: PatternState,
    ) -> PatternApplyOutcome {
        if *self.current_pattern(scope, slot) == new {
            return PatternApplyOutcome::Unchanged;
        }

        self.pattern_states
            .insert((scope.clone(), slot), new.clone());

        match self.surface_of(scope, slot) {
            Some(sid) => {
                let cmd = match slot {
                    Slot::Shell => DisplayCommand::Show {
                        scope: scope.clone(),
                        surface_id: sid,
                        binds: self.current_binds(scope).clone(),
                        pattern: new,
                    },
                    Slot::Balloon => DisplayCommand::ShowBalloon {
                        scope: scope.clone(),
                        surface_id: sid,
                        pattern: new,
                    },
                };
                PatternApplyOutcome::Changed(cmd)
            }
            // 面の無い slot → 防御的非発行。
            None => PatternApplyOutcome::Unchanged,
        }
    }

    /// `scope` の `slot` 側の今の面の番号（非表示・未知は `None`）。
    ///
    /// バルーンは [`ScopeStates::stage_slots`] と同じ番号（seriko 自身の面が無ければ知らせの面）。
    pub(crate) fn surface_of(&self, scope: &ActorKey, slot: Slot) -> Option<u32> {
        match slot {
            Slot::Shell => match self.scopes.get(scope) {
                Some(&ScopeState::Shown(sid)) => Some(sid),
                Some(ScopeState::Hidden) | None => None,
            },
            Slot::Balloon => self.balloon_face(scope),
        }
    }

    /// `keep` に無いスコープの面・着せ替え・pattern・窓・`\s` の控え・在るバルーンの面の集まり・`\b` の
    /// 控えを捨て、捨てたスコープのうち面か `\b` の控えを持っていたもの（昇順）を返す。
    /// 捨てる前に、居る人の着せ替えをしまって名札を外す。
    pub(crate) fn retain_scopes(&mut self, keep: &BTreeSet<ActorKey>) -> BTreeSet<ActorKey> {
        let forgotten: BTreeSet<ActorKey> = (self.scopes.keys())
            .chain(self.balloon.keys())
            .chain(self.balloon_asks.keys())
            .filter(|scope| !keep.contains(*scope))
            .cloned()
            .collect();
        self.vacate_lost(keep);
        self.scopes.retain(|scope, _| keep.contains(scope));
        self.hidden_from.retain(|scope, _| keep.contains(scope));
        self.balloon.retain(|scope, _| keep.contains(scope));
        self.balloon_faces.retain(|scope, _| keep.contains(scope));
        self.balloon_asks.retain(|scope, _| keep.contains(scope));
        self.dress.retain(|scope, _| keep.contains(scope));
        self.hover.retain(|scope, _| keep.contains(scope));
        self.visible.retain(|scope, _| keep.contains(scope));
        self.publish_worn();
        self.pattern_states
            .retain(|(scope, _), _| keep.contains(scope));
        self.balloon_windows.retain(|scope, _| keep.contains(scope));
        self.text_surfaces.retain(|scope, _| keep.contains(scope));
        self.touch_stage();
        forgotten
    }

    /// `scope` のシェルの面が表示とも非表示とも決まっているか（面の指令を 1 度でも受けたか）。
    pub(crate) fn shell_decided(&self, scope: &ActorKey) -> bool {
        self.scopes.contains_key(scope)
    }

    /// 表示中（`Shown`）の全 (scope, slot, surface_id) を列挙する読み取り専用アクセサ
    /// （`LoopRuntime` の抽選の対象の列挙・進行の対象は [`ScopeStates::stage_slots`]）。
    ///
    /// `Hidden`／未知は除外する。並びは乱数を引く固定順（scope 昇順→Shell→Balloon）で、
    /// [`ScopeStates::stage_slots`] と同じ。
    pub fn shown_slots(&self) -> Vec<ShownSlot> {
        let mut out = Vec::new();
        self.fill_shown_slots(&mut out);
        out
    }

    fn fill_shown_slots(&self, out: &mut Vec<ShownSlot>) {
        out.clear();
        let shown = |(scope, st): (&ActorKey, &ScopeState)| match st {
            ScopeState::Shown(sid) => Some((scope.clone(), *sid)),
            ScopeState::Hidden => None,
        };
        let shell = self.scopes.iter().filter_map(shown);
        out.extend(shell.map(|(scope, sid)| (scope, Slot::Shell, sid)));
        let balloon = self.balloon.iter().filter_map(shown);
        out.extend(balloon.map(|(scope, sid)| (scope, Slot::Balloon, sid)));
        out.sort_unstable_by(|a, b| slot_order(&a.0, a.1).cmp(&slot_order(&b.0, b.1)));
    }

    /// 窓の知らせを覚え、面の番号の動きを返す。窓の開け閉めは
    /// いつも知らせに従い、面の番号は seriko 自身の面が無いスコープでだけ使う
    /// （[`ScopeStates::stage_slots`]）。出番の世代は大きい方を覚える（古い知らせで戻さない）。
    /// 番号が替わったらバルーンの欄を消す（`\b[番号]` で替えたのと同じ）。
    pub fn note_stage(&mut self, note: &StageNote) -> StageFace {
        let StageNote::Balloon {
            scope,
            open,
            face,
            generation,
        } = note;
        let generation = (*generation).max(self.stage_generation(scope));
        let before = self.balloon_windows.insert(
            scope.clone(),
            BalloonWindow {
                open: *open,
                face: *face,
                generation,
            },
        );
        self.touch_stage();
        if self.balloon.contains_key(scope) {
            return StageFace::Explicit;
        }
        match before {
            None => StageFace::First,
            Some(w) if w.face == *face => StageFace::Same,
            Some(w) => {
                self.pattern_states.remove(&(scope.clone(), Slot::Balloon));
                StageFace::Changed { left: w.face }
            }
        }
    }

    /// `scope` のバルーンで覚えている出番の世代（知らせが 1 度も無ければ 0＝表示層の始まりの値）。
    pub fn stage_generation(&self, scope: &ActorKey) -> u64 {
        self.balloon_windows.get(scope).map_or(0, |w| w.generation)
    }

    /// `scope` のバルーンの面の番号: seriko 自身の面（`\b` で出した面か、切り替えで選んだ面。`\b[-1]` なら
    /// 面なし）が在ればそれ、無ければ知らせの面（自身の面が在れば古い知らせで上書きしない）。
    fn balloon_face(&self, scope: &ActorKey) -> Option<u32> {
        match self.balloon.get(scope) {
            Some(ScopeState::Shown(id)) => Some(*id),
            Some(ScopeState::Hidden) => None,
            None => self.balloon_windows.get(scope).map(|w| w.face),
        }
    }

    /// 進行の対象の面。4 つ目は「画面に見えているか」。
    ///
    /// シェルは [`ScopeStates::shown_slots`] と同じ（見えている＝真）。バルーンは面の番号が分かる
    /// スコープの全部で、見えているかは知らせの窓（知らせが 1 度も無ければ、seriko 自身の
    /// 面を開いた窓とみなす）。並びはスコープの昇順 → シェル → バルーン。
    pub fn stage_slots(&self) -> Vec<StageSlot> {
        let mut out = Vec::new();
        self.fill_stage_slots(&mut out);
        out
    }

    fn fill_stage_slots(&self, out: &mut Vec<StageSlot>) {
        out.clear();
        for (scope, st) in &self.scopes {
            if let ScopeState::Shown(sid) = st {
                out.push((scope.clone(), Slot::Shell, *sid, true));
            }
        }
        let noted =
            (self.balloon_windows.keys()).filter(|scope| !self.balloon.contains_key(*scope));
        for scope in self.balloon.keys().chain(noted) {
            if let Some(face) = self.balloon_face(scope) {
                let open = self.balloon_windows.get(scope).is_none_or(|w| w.open);
                out.push((scope.clone(), Slot::Balloon, face, open));
            }
        }
        out.sort_unstable_by(|a, b| slot_order(&a.0, a.1).cmp(&slot_order(&b.0, b.1)));
    }
}

/// 進行の対象の面 1 つ（[`ScopeStates::stage_slots`]）。
pub type StageSlot = (ActorKey, Slot, u32, bool);

/// 表示中の面 1 つ（[`ScopeStates::shown_slots`]）。
pub type ShownSlot = (ActorKey, Slot, u32);

/// 乱数を引く固定順の鍵（スコープの昇順 → シェル → バルーン）。
fn slot_order(scope: &ActorKey, slot: Slot) -> (&ActorKey, bool) {
    (scope, slot == Slot::Balloon)
}

/// 刻みが借りて読む舞台の答え。[`ScopeStates`] の世代が変わった時だけ、入れ物を使い回して作り直す。
#[derive(Default)]
pub(crate) struct StageView {
    revision: Option<u64>,
    stage: Vec<StageSlot>,
    shown: Vec<ShownSlot>,
}

impl StageView {
    /// `states` の世代が前に読んだ時と違えば答えを作り直す。
    pub(crate) fn sync(&mut self, states: &ScopeStates) {
        if self.revision == Some(states.stage_revision) {
            return;
        }
        states.fill_stage_slots(&mut self.stage);
        states.fill_shown_slots(&mut self.shown);
        self.revision = Some(states.stage_revision);
    }

    /// 進行の対象の面（[`ScopeStates::stage_slots`] と同じ）。
    pub(crate) fn stage(&self) -> &[StageSlot] {
        &self.stage
    }

    /// 表示中の面（[`ScopeStates::shown_slots`] と同じ）。
    pub(crate) fn shown(&self) -> &[ShownSlot] {
        &self.shown
    }
}

/// 未格納 (scope, slot) 用の空 [`PatternState`]（プロセス共有・不変）。
///
/// [`ScopeStates::current_pattern`] が不在時に返す既定値。
fn empty_pattern() -> &'static PatternState {
    static EMPTY: std::sync::OnceLock<PatternState> = std::sync::OnceLock::new();
    EMPTY.get_or_init(PatternState::default)
}

#[cfg(test)]
#[path = "state_bind_pattern_tests.rs"]
mod bind_pattern_tests;
#[cfg(test)]
#[path = "state_cast_tests.rs"]
mod cast_tests;
#[cfg(test)]
#[path = "state_hover_tests.rs"]
mod hover_tests;
#[cfg(test)]
#[path = "state_rebase_tests.rs"]
mod rebase_tests;
#[cfg(test)]
#[path = "state_stage_tests.rs"]
mod stage_tests;
#[cfg(test)]
#[path = "state_stage_view_tests.rs"]
mod stage_view_tests;
#[cfg(test)]
#[path = "state_surface_tests.rs"]
mod surface_tests;
#[cfg(test)]
#[path = "state_test_support.rs"]
mod test_support;
#[cfg(test)]
#[path = "state_text_surface_tests.rs"]
mod text_surface_tests;
