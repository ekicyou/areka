//! looper: SERIKO ループ・ランタイムの統括層（二層時間＝毎秒抽選×サブ秒進行）。
//!
//! [`LoopRuntime`] はアクター本体が単独所有し（スレッド内・ロック不要）、per-(scope, slot) の
//! 再生状態（`SlotPlayback`）と 1 個の [`LotteryBoundary`] を保持する。1 tick ごとに
//! [`LoopRuntime::tick_into`] が (1) 単調性ガードと、抽選の前に引き金と働きのコマを今の時刻まで当てる輪 →
//! (2) 境界跨ぎ時のみ抽選 → (3) 全再生中アニメの進行（[`frame_at`]）→ (4) `commit_pattern` への差分反映、
//! を統括し、発行すべき [`DisplayCommand`] を呼び手の出口へ直に出す（発行自体は actor の `emit_display` 単一点が行う）。
//!
//! # 状態機械（per (scope, slot, animation)）
//!
//! `Idle`/`IdleResidual`（＝playback エントリなし）は抽選対象。境界抽選で fire すると
//! `Playing`（playback エントリあり）へ入り、[`frame_at`] の進行で `Active`/`FinishedResidual`/
//! `Stopped` を辿る。`Stopped`（`-1` 等の負 surface）はコマ除去＋playback 除去でベース復帰、
//! `FinishedResidual`（`-1` なし末尾）は最終コマを残したまま playback のみ除去＝`IdleResidual` で
//! 再抽選対象へ戻る。**再発火の瞬間、残留コマは即時クリアされ**、以降の表示は [`frame_at`] の結果
//! のみで決まる（表示を直前 PatternState に依存させない・`Pending` 中はエントリなし＝
//! ベース露出）。surface 切替／Hide は当該 slot の playback を全除去する（PatternState クリアは
//! ScopeStates 側 apply の責務）。**着せ替えが要る animation（組み合わせと `BindRandom`）の再生中 ID が
//! bind 集合から外れたときは、進行相で停止相当（コマ除去＋playback 除去）へ落とす**。発火ゲートは発火を
//! 止めるだけで進行を止めないため、これが無いと「再生中に外れた」ID のコマが次 tick で復活する。
//!
//! # 抽選の固定消費順
//!
//! scope 昇順（`ActorKey` 辞書順）→ Shell → Balloon → animation id 昇順。注入乱数列の消費順が
//! 一意に定まり、決定論テストが期待値を焼き込める。**bind ゲート不通過（着せ替えが要るのに
//! その bindgroup が OFF）のアニメには [`should_fire`] を呼ばない＝乱数を消費しない**。
//!
//! bind の書込 API（`apply_bind` 等）は一切呼ばない（read-only 参照のみ）。

use std::collections::{BTreeMap, HashMap, HashSet};

use areka_emo_compose::{BindSet, ImportFrame, PatternFrame, PatternState};
use areka_sakura::{ActorKey, TalkCue};
use dola::TimePoint;
use dola::cue::OriginNotice;

use crate::calls::CallOutcome;
use crate::origin::CellHistory;
use crate::output::DisplayCommand;
use crate::pace::Pace;
use crate::parts::{PartClocks, TopOrigin};
use crate::pattern_intern::PatternInterner;
use crate::resolve::SurfaceResolver;
use crate::state::{PatternApplyOutcome, ScopeStates, Slot, StageView};
use crate::table::{AnimationTable, LoopFrame, LoopTrigger, SlotGates};
use crate::talk::{TalkFeed, TextRouting};
use crate::timeline::{
    FrameStatus, LoopRng, LotteryBoundary, elapsed_since, frame_at, seeded_rng, should_fire,
};
use crate::trigger::{Armed, BindsOn, TalkWindow};

// 兄弟のテストが `super::*` で引く名前。
#[cfg(test)]
use crate::{origin::CellClock, stop_log::StopCause};

// 一番上の面の引き金の配線（構える・判定して始める・文字の列と数えの世話）。
#[path = "looper_trigger.rs"]
mod top_trigger;
use top_trigger::{
    arm_slot, fire_top_triggers, glyph_wall, observe_talk_cue, rebase_talk_boxes, revealed_at,
    seed_feeds, settle_talk,
};

// 一番上の面の働きのコマの配線と、描くコマの置き方。
#[path = "looper_calls.rs"]
mod top_calls;
use top_calls::{
    Shifts, StoppedAlways, push_top, put_top_always, put_visible, run_top_calls, start_top_always,
    top_clock,
};

// 台本の合図の後の作り直し（`refresh`）。
#[path = "looper_refresh.rs"]
mod refresh;

// 一番上の再生の進行（刻みと作り直しが通る）。
#[path = "looper_play.rs"]
mod play;
use play::{advance_top_anchors, advance_top_plays, put_top_play};

// 面を離れる・新しい出番・表の差し替え。
#[path = "looper_stage.rs"]
mod stage;

// 着せ替えが有効になった時刻の控えと、有効になり直した animation の後始末。
#[path = "looper_bind.rs"]
mod bind_clock;
use bind_clock::note_binds;

// 乗るたびの始め直し。
#[path = "looper_hover.rs"]
mod hover_renew;

#[path = "looper_exclusive.rs"]
mod exclusive;
use exclusive::{holder_at, settle};

/// SERIKO ループ構成（シェル表 1 面＋scope 別バルーン表＋乱数注入シーム）。boot 時に組み立てて
/// `LoopRuntime` へ値渡しする。
///
/// `shell_table`／`balloon_tables` は **surface ID 名前空間の別**であり能力の仕切りではない
/// （面種非依存）。emo2 は `balloon_tables` が全 scope 空（データ事実）。`rng` は
/// コンストラクタ注入で、評価経路に実 entropy への直接依存を持たない。
///
/// バルーン表だけが scope キーの写像である理由: シェル面は全 scope が同一 `Shell` から build される
/// ゆえ表の内容が scope 非依存（単数で足りる）。対してバルーン面は scope ごとに解決される系列
/// （`balloons*`／`balloonk*` 等）が異なるため、ある scope のバルーンが別 scope の系列由来の定義で
/// 駆動されないことを型で禁じる。
pub struct SerikoLoopConfig {
    /// シェル表示エントリ用のアニメ表（surface ID 名前空間: shell・全 scope 共通）。
    pub shell_table: AnimationTable,
    /// バルーン表示エントリ用の scope 別アニメ表（surface ID 名前空間: balloon）。
    ///
    /// キーは `ActorKey`（boot 側の `u32` scope は転送時に `ActorKey::from(scope.to_string())` で
    /// 変換する＝attach／再追従と同じ写像の語彙）。**不在 scope は空表意味論**（抽選対象ゼロ・
    /// 乱数非消費・panic なし）。emo2 は全 scope 空。
    pub balloon_tables: BTreeMap<ActorKey, AnimationTable>,
    /// 1/N 抽選の乱数注入シーム（本番は `seeded_rng(seed)`・テストは注入列）。
    pub rng: LoopRng,
    /// 呼び出しの選び（`alternative*`）の乱数注入シーム。抽選の `rng` とは別にし、選びが抽選の
    /// 乱数を引かないようにする。
    pub pick_rng: LoopRng,
    /// 待ちの範囲から待ちを選ぶ乱数。範囲を持つ再生の開始時にだけ引く。
    pub wait_rng: LoopRng,
    /// 文字の層と同じ箱の材料（箱の無いシェルでは空）。
    pub text_routing: TextRouting,
    /// 名指しで出す既定の面の候補（空なら名指しで面を出さない）。
    pub naming_defaults: crate::NamingDefaults,
}

impl SerikoLoopConfig {
    /// 空表＋ダミー乱数（ループ完全不活性）。ループを使わないテストと非 emo2 経路の足場。
    ///
    /// シェル表が空・バルーン表の写像も空ゆえ抽選対象アニメが常にゼロ＝`should_fire` は決して
    /// 呼ばれず乱数は消費されない（ダミー種は観測に現れない）。刻みは何も出さない（非退行）。
    pub fn disabled() -> Self {
        Self {
            shell_table: AnimationTable::empty(),
            balloon_tables: BTreeMap::new(),
            rng: seeded_rng(0),
            pick_rng: seeded_rng(0),
            wait_rng: seeded_rng(0),
            text_routing: TextRouting::default(),
            naming_defaults: crate::NamingDefaults::default(),
        }
    }
}

/// 1 本の再生中アニメの再生状態（開始絶対時刻のみ・経過は tick の `now` との差で算出）。
#[derive(Debug, Clone, Copy)]
struct Playback {
    /// 再生開始絶対時刻。`frame_at` へ渡す経過＝`now - started_at`。
    started_at: TimePoint,
    /// 働きのコマを当て終えた時刻（まだなら `None`）。
    acts_through: Option<TimePoint>,
    /// この再生の待ちの選び（範囲つきの `always` は周の錨も）。
    pace: Pace,
}

/// per-slot の再生中アニメ表（animation id → [`Playback`]）。`frame_at` が `Pending`/`Active` のエントリが
/// 再生中（抽選しない）。この刻みで終わったエントリは抽選に戻る。
type SlotPlayback = HashMap<u32, Playback>;

/// 二層時間の統括と per-(scope, slot) 再生状態の所有者（アクター本体が単独所有）。
pub(crate) struct LoopRuntime {
    /// 表 2 面＋乱数注入シーム（spawn 時注入・表は差し替えの語 [`LoopRuntime::replace_shell_table`]／
    /// [`LoopRuntime::replace_balloon_tables`] でだけ替わる＋可変 rng 状態）。
    config: SerikoLoopConfig,
    /// 1000ms 絶対グリッド境界（毎秒抽選の写像・catch-up 1 回）。最初に観測した tick で遅延初期化する
    /// （`starting_at(now)` は now より厳密未来の次境界を起点にするため、起動直後 tick では発火しない）。
    boundary: Option<LotteryBoundary>,
    /// per-(scope, slot) の再生中アニメ表（どのエントリが再生中かは [`SlotPlayback`] のとおり）。
    playback: HashMap<(ActorKey, Slot), SlotPlayback>,
    /// 直前 tick の `now`（単調性ガード用・非単調 tick は無視する）。
    last_seen: Option<TimePoint>,
    /// `-1` 以外の負 surface に対する warn! を (scope, slot, anim id) ごとに 1 回だけ発火するための記録
    /// （初回のみ warn!）。
    warned_negative: HashSet<(ActorKey, Slot, u32)>,
    /// 部品の時計。面の表が
    /// [`AnimationTable::has_animated_parts`] で偽なら 1 度も触らない。
    parts: PartClocks,
    /// 一番上の面の引き金の状態。面に入ったときに
    /// 生まれ、面が替わる・表を差し替えると消える。構える条件（一番上に `runonce`・`periodic`・`talk` が
    /// 在る、または表に `talk` が在る）を満たさない面では生まれない。
    armed: HashMap<(ActorKey, Slot), Armed>,
    /// スコープごとの、文字が現れる時刻の列。表に `talk` が無い間は空のまま。
    feeds: HashMap<ActorKey, TalkFeed>,
    /// シェルかバルーンのどれかの表に `talk` が在るか（文字の cue を写すかの門）。表を
    /// 差し替えるたびに組み直す。
    has_talk: bool,
    /// 呼び出しで止めた一番上の `always`（面を出すまで始め直さない）。
    stopped_always: StoppedAlways,
    /// ずれの持ち主。
    shifts: Shifts,
    /// 入れ物（スコープ×面の種類）ごとの、評価 1 回ぶんの一番上の時計の控え（評価の頭で空にする）。
    histories: HashMap<(ActorKey, Slot), CellHistory>,
    /// 面を離れた後、まだ作り直していない入れ物（次の作り直しが面に入った作り直し）。
    entered_faces: HashSet<(ActorKey, Slot)>,
    /// スコープ → 有効な着せ替えの番号と、有効になった時刻の控え。
    binds_on: HashMap<ActorKey, BindsOn>,
    /// スコープ → 最後に始め直した乗っている名前と乗った時刻。
    hover_seen: hover_renew::HoverSeen,
    /// 刻みごとの面の下ごしらえの積み場（毎刻み確保しないよう使い回す・刻みの外では空）。
    staged_buf: Vec<StagedFace>,
    /// 同じ中身のコマの状態の共有の表（表の差し替えで捨てる）。
    patterns: PatternInterner,
    /// 刻みが借りて読む舞台の答え。
    stage: StageView,
    /// 刻みの作業の入れ物（使うたびに空ける）。
    work: TickWork,
    /// 進行の対象の面ごとの、次の絵を組む作業の表（ほかと共有しない・面の並びの位置で使い回す）。
    drafts: Vec<PatternState>,
}

/// 刻みの作業の入れ物: 再生中の番号・引き金の期限（開始の時刻, 排他のアニメーションでない, animation）・
/// 1 本の次の始まり。
#[derive(Default)]
struct TickWork {
    ids: Vec<u32>,
    due: Vec<(TimePoint, bool, u32)>,
    starts: Vec<TimePoint>,
}

/// 文字の窓の数え: 数え始めた時刻・（数えた字の数, 数え済み）・今現れている数。
type TalkBounds = (TimePoint, (u64, u64), u64);

/// 刻みの下ごしらえ 1 面分（作業の表に次の絵を組みかけたか・当てた働きのコマ・文字の窓の数え）。
type StagedFace = (bool, CallOutcome, Option<TalkBounds>);

/// 表の描くコマ 1 枚を欄へ書く（一番上は `part` が `None`）。絵を指すコマは取り込んだ絵の欄、
/// サーフェスを指すコマは今までの欄。
///
/// 一番上も部品も描くコマ（[`crate::timeline::visible_frame`] の答え・`always` は
/// [`crate::timeline::always_visible`] の答え）だけを渡す（働きのコマの `surface_id` は絵でない）。
pub(crate) fn put_frame(
    pattern: &mut PatternState,
    part: Option<u32>,
    animation_id: u32,
    f: &LoopFrame,
) {
    if let Some(picture) = f.picture {
        let frame = ImportFrame {
            picture,
            x: f.x,
            y: f.y,
        };
        match part {
            None => pattern.set_import(animation_id, frame),
            Some(p) => pattern.set_part_import(p, animation_id, frame),
        }
        return;
    }
    let frame = PatternFrame {
        surface_id: f.surface_id as u32,
        method: f.method.clone(),
        x: f.x,
        y: f.y,
    };
    match part {
        None => pattern.set(animation_id, frame),
        Some(p) => pattern.set_part(p, animation_id, frame),
    }
}

/// `slot` の面の着せ替えの集合（シェルはスコープの今の集合・バルーンの面は空）。
fn slot_binds<'a>(states: &'a ScopeStates, scope: &ActorKey, slot: Slot) -> &'a BindSet {
    static EMPTY: std::sync::OnceLock<BindSet> = std::sync::OnceLock::new();
    match slot {
        Slot::Shell => states.current_binds(scope),
        Slot::Balloon => EMPTY.get_or_init(BindSet::default),
    }
}

/// 一番上の再生の門の材料。乗っている名前はシェルの面にだけ当てる。
fn top_gates<'a>(states: &'a ScopeStates, scope: &ActorKey, slot: Slot) -> SlotGates<'a> {
    SlotGates {
        binds: states.current_binds(scope),
        hover: match slot {
            Slot::Shell => states.hover_region(scope),
            Slot::Balloon => None,
        },
    }
}

/// 部品の門の材料。着せ替えはスロットの種類で決め、乗っている名前は窓（一番上）のものをそのまま当てる。
fn part_gates<'a>(states: &'a ScopeStates, scope: &ActorKey, slot: Slot) -> SlotGates<'a> {
    SlotGates {
        binds: slot_binds(states, scope, slot),
        ..top_gates(states, scope, slot)
    }
}

/// 一番上 `surface_id` が（`always` を持つか, `runonce`・`periodic`・`talk` を持つか）。1 回の走査で
/// 両方を求める（`is_continuous()` が偽の表では走査せず両方偽）。
fn top_kinds(table: &AnimationTable, surface_id: u32) -> (bool, bool) {
    if !table.is_continuous() {
        return (false, false);
    }
    let (mut always, mut trigger) = (false, false);
    for anim in table.animations(surface_id) {
        always |= matches!(anim.trigger, LoopTrigger::Always { .. });
        trigger |= anim.has_word();
    }
    (always, trigger)
}

/// シェルかバルーンのどれかの表に `talk` が在るか（文字の cue を写すかの門）。
fn any_talk(config: &SerikoLoopConfig) -> bool {
    config.shell_table.has_talk() || config.balloon_tables.values().any(AnimationTable::has_talk)
}

/// 引き金の状態 `state` と今現れている字の数から文字の窓の数えを作る（どちらかが無ければ `None`）。
fn talk_bounds(state: Option<&Armed>, now_seen: Option<u64>) -> Option<TalkBounds> {
    let state = state?;
    Some((
        state.visible_since()?,
        state.talk_window_bounds()?,
        now_seen?,
    ))
}

/// 文字の窓の数えと序数 → 壁時刻の写しから窓を組む。
fn talk_window<'a>(
    bounds: Option<TalkBounds>,
    wall: &'a dyn Fn(u64) -> TimePoint,
) -> Option<TalkWindow<'a>> {
    bounds.map(|(since, (counted, prev_seen), now_seen)| TalkWindow {
        since,
        counted,
        prev_seen,
        now_seen,
        wall,
    })
}

/// 再生の終わりの記録。`talk` の再生は文字の到着ごとに起きうるので `debug!`、ほかは `info!`
/// （文言は同じ）。部品の進行も同じ決まりで使う。
macro_rules! log_play_end {
    ($talk:expr, $($arg:tt)+) => {
        if $talk {
            tracing::debug!($($arg)+)
        } else {
            tracing::info!($($arg)+)
        }
    };
}
pub(crate) use log_play_end;

impl LoopRuntime {
    /// ループ構成を受けて再生状態ゼロの統括器を構築する（表・rng は注入済み）。
    pub(crate) fn new(config: SerikoLoopConfig) -> Self {
        let has_talk = any_talk(&config);
        Self {
            config,
            boundary: None,
            playback: HashMap::new(),
            last_seen: None,
            warned_negative: HashSet::new(),
            parts: PartClocks::default(),
            armed: HashMap::new(),
            feeds: HashMap::new(),
            has_talk,
            stopped_always: StoppedAlways::new(),
            shifts: Shifts::default(),
            histories: HashMap::new(),
            entered_faces: HashSet::new(),
            binds_on: HashMap::new(),
            hover_seen: HashMap::new(),
            staged_buf: Vec::new(),
            patterns: PatternInterner::default(),
            stage: StageView::default(),
            work: TickWork::default(),
            drafts: Vec::new(),
        }
    }

    /// 届いた cue を 1 件、字の行き先と文字の時刻の列へ渡す（[`observe_talk_cue`]）。
    ///
    /// どの表にも `talk` が無ければ何もしない（真偽 1 つで戻る）。記録は出さない（文字ごとの記録を
    /// 増やさない）。
    pub(crate) fn observe_cue(&mut self, cue: &TalkCue, resolver: &SurfaceResolver) {
        if !self.has_talk {
            return;
        }
        let routing = &self.config.text_routing;
        observe_talk_cue(&mut self.feeds, &mut self.armed, routing, cue, resolver);
    }

    /// 文字の層と同じ箱の材料。
    pub(crate) fn text_routing(&self) -> &TextRouting {
        &self.config.text_routing
    }

    /// 表の差し替えで門が開いた直後に呼ぶ: 控えた `\s` の答えから各スコープの字の行き先を決め直す。
    pub(crate) fn seed_talk_routes(&mut self, states: &ScopeStates) {
        seed_feeds(&mut self.feeds, &self.config.text_routing, states);
    }

    /// 文字の層が新しい箱の表を受けた時刻 `at` で箱の材料を入れ替え、各スコープの箱の場所の字を切り直す
    /// （[`rebase_talk_boxes`]）。
    pub(crate) fn replace_text_routing(
        &mut self,
        at: TimePoint,
        routing: TextRouting,
        fallback: &crate::ShellSurfaceFallback,
    ) {
        self.config.text_routing = routing;
        let routing = &self.config.text_routing;
        rebase_talk_boxes(&mut self.feeds, &mut self.armed, routing, at, fallback);
    }

    /// 置き直しの知らせを、全部のスコープの文字の列へ当てる（[`TalkFeed::shift_after`]）。数え済みの
    /// 序数・始まった再生・見え始めの時刻は、もう起きた事なので動かさない。最初の起点の知らせ（前の
    /// 起点が無い）では何もしない。
    pub(crate) fn apply_origin_notice(&mut self, notice: &OriginNotice) {
        let Some(delta) = notice.delta() else { return };
        for feed in self.feeds.values_mut() {
            feed.shift_after(notice.effective_at, delta);
        }
    }

    /// [`LoopRuntime::tick_into`] の指令を列に集める。
    #[cfg(test)]
    pub(crate) fn on_tick(
        &mut self,
        now: TimePoint,
        states: &mut ScopeStates,
    ) -> Vec<DisplayCommand> {
        let mut commands = Vec::new();
        self.tick_into(now, states, &mut |command| commands.push(command));
        commands
    }

    /// 1 tick の統括。発行すべき指令（通常 0〜2 件）を `out` へ順に出す。発行自体は actor が行う。
    ///
    /// 進行の対象の面がどれも動かない（再生・引き金・`talk`・一番上の `always`・見える動く部品が無い）うえ、
    /// 抽選の境を跨がないか表示中の面が無い刻みは、面ごとの作業を作らずに抜ける（文字の数えの片付けは
    /// 同じに行う）。
    ///
    /// 手順: (1) 単調性ガード（`now < 前回` → `debug!`＋無視）。その後、進行の対象の面ごとに引き金の判定と
    /// 働きのコマを今の時刻まで当ててから（抽選が呼び出しの始めた・止めた再生を見て引き、今の時刻に始まる
    /// 再生にそれより前の呼び出しを当てない）、(2) 境界跨ぎ時のみ抽選（表示中×非再生中×
    /// bind ゲート通過のアニメへ固定消費順で [`should_fire`]・fire で playback 登録＋`info!`）。(3) 全再生中
    /// アニメへ（`always` を始め、抽選と `always` が今の時刻に始めた再生の働きのコマを当ててから）、まず**進行相の bind 判定**（bind 種かつ現在の bind 集合に非所属なら停止相当＝コマ除去＋
    /// playback 除去）を行い、残ったものへ [`frame_at`] を評価して slot ごとの新
    /// [`PatternState`] を組む（`Pending`→エントリ除去＝再発火残留の即時クリア・`Active`/`FinishedResidual`
    /// →コマ搬送・`Stopped`→除去＋playback 除去・`FinishedResidual`→コマ残留のまま playback 除去）。
    /// (4) slot ごとに `commit_pattern` し `Changed` を集約。
    ///
    /// 部品: 面の表が
    /// [`AnimationTable::has_animated_parts`] で真のときだけ、(3) の後に [`PartClocks::advance`] で
    /// 部品の欄を作り直してから (4) を 1 回行う。部品の抽選は一番上の抽選（全スコープぶん）の後に、
    /// スコープの昇順 → 面の種類 → 繰り返しの回 → 部品の番号 → animation の番号の順で引く。一番上の
    /// 再生が無い slot は、一番上に `always` が在るか見える部品に動くものが在るときだけ通す。偽の表は
    /// 部品の時計に 1 度も触らない。
    ///
    /// 進行の対象は [`ScopeStates::stage_slots`]:
    /// 抽選の輪は `shown_slots`。バルーンの面は窓が閉じていても評価するが、閉じている間は
    /// 時計を作らない（一番上の `always` の再生も部品の時計も・回数つきは捨てる）。
    ///
    /// 引き金: 構える条件（一番上に
    /// `runonce`・`periodic`・`talk` が在る、または表に `talk` が在る）を満たす面は、(2) の前で引き金の
    /// 状態を持つ（無ければこの刻みの時刻で構える・窓の開け閉めを写す）。一番上に 3 語の在る面では
    /// 一番上の再生が無くても通し、`runonce`・`periodic` を乱数なしで判定して、始まるものを判定が返した
    /// 開始の時刻で `playback` に入れる（その後は抽選の再生と同じ進行）。条件を満たさない面には状態が
    /// 生まれない。
    ///
    /// `talk`: 表に `talk` が在り窓が開いている面は、刻み 1 回につき文字の窓（前の刻みまでに
    /// 数えた数・今現れている数・文字が現れた壁時刻の写し）を 1 つ作り、一番上の `talk` を同じ判定に
    /// 掛ける（開始の時刻は区切りの文字が現れた時刻）。数えを進めて文字の列を刈り込むのは、全部の面が
    /// 窓を読み終えた刻みの最後（[`settle_talk`]）。
    pub(crate) fn tick_into(
        &mut self,
        now: TimePoint,
        states: &mut ScopeStates,
        out: &mut impl FnMut(DisplayCommand),
    ) {
        // (1) 単調性ガード（防御・実クロックでは非発生）。非単調 tick は状態を変えず無発行。
        if let Some(last) = self.last_seen
            && now < last
        {
            tracing::debug!(
                %now,
                last_seen = %last,
                "seriko: loop 非単調 tick を無視（防御・実クロックでは非発生）"
            );
            return;
        }
        self.last_seen = Some(now);

        // 境界跨ぎ判定（最初の観測 tick で遅延初期化＝起動直後は発火しない）。boundary の借用はここで閉じる。
        let crossed = {
            let boundary = self
                .boundary
                .get_or_insert_with(|| LotteryBoundary::starting_at(now));
            boundary.poll(now)
        };

        // 以降は config（表・rng）／playback／warned_negative を独立フィールドとして分離借用する
        // （表の不変参照と rng の可変参照が同一 config 借用で衝突しないようにする）。
        let LoopRuntime {
            config,
            playback,
            warned_negative,
            parts,
            armed,
            feeds,
            stopped_always,
            shifts,
            histories,
            binds_on,
            staged_buf,
            stage,
            patterns,
            work,
            drafts,
            ..
        } = self;
        histories.values_mut().for_each(CellHistory::clear);
        let SerikoLoopConfig {
            shell_table,
            balloon_tables,
            rng,
            pick_rng,
            wait_rng,
            text_routing: _,
            naming_defaults: _,
        } = config;
        // 不在 scope へ貸す空表（抽選対象ゼロ・乱数非消費・panic なし＝`disabled()` と同じ不活性）。
        // `BTreeMap::new()` は確保を伴わないため tick ごとの構築コストは無い。
        let empty_balloon_table = AnimationTable::empty();
        // 抽選の前に、面ごとに引き金を判定し、働きのコマを今の時刻まで当てる（抽選と `always` が今の
        // 時刻に始める再生に、それより前の時刻の呼び出しを当てない。抽選は呼び出しが始めた・止めた再生を
        // 見て引く）。結果は面ごとに下の進行へ渡す。
        stage.sync(states);
        let (stage, shown) = (stage.stage(), stage.shown());
        let still = (!crossed || shown.is_empty())
            && stage.iter().all(|(scope, slot, sid, _)| {
                let table: &AnimationTable = match slot {
                    Slot::Shell => &*shell_table,
                    Slot::Balloon => balloon_tables.get(scope).unwrap_or(&empty_balloon_table),
                };
                top_kinds(table, *sid) == (false, false)
                    && !table.has_talk()
                    && !playback
                        .get(&(scope.clone(), *slot))
                        .is_some_and(|pb| !pb.is_empty())
                    && !(table.has_animated_parts()
                        && parts.moving_visible(
                            *sid,
                            slot_binds(states, scope, *slot),
                            table,
                            states.current_pattern(scope, *slot),
                        ))
            });
        if still {
            shifts.drain_into(out);
            settle_talk(feeds, armed, now);
            return;
        }
        let mut staged = std::mem::take(staged_buf);
        staged.clear();
        if drafts.len() < stage.len() {
            drafts.resize_with(stage.len(), PatternState::default);
        }
        for ((scope, slot, sid, open), draft) in stage.iter().zip(drafts.iter_mut()) {
            let key = (scope.clone(), *slot);
            let table: &AnimationTable = match slot {
                Slot::Shell => &*shell_table,
                Slot::Balloon => balloon_tables.get(scope).unwrap_or(&empty_balloon_table),
            };
            let (_, has_trigger) = top_kinds(table, *sid);
            // 文字を数える面（表に `talk` が在り、窓が開いている）の、今現れている文字の数。
            let talks = table.has_talk();
            let now_seen = (talks && *open).then(|| revealed_at(feeds, scope, now));
            // 引き金の状態は、構える条件（一番上に 3 語が在る、または表に `talk` が在る）を満たす面で
            // だけ持つ。無ければこの刻みの時刻で構え（表の差し替えの後の最初の刻み）、窓の開け閉めを写す。
            let state =
                (has_trigger || talks).then(|| arm_slot(armed, &key, *sid, *open, now, now_seen));
            // 文字の窓の数え（面 1 つに刻み 1 回。一番上と部品が同じ窓を読むので、数えを進めるのは刻みの
            // 最後＝先に進めると後で読む側が区切りを見落とす）。
            let bounds = talk_bounds(state.as_deref(), now_seen);
            if !has_trigger && !playback.get(&key).is_some_and(|pb| !pb.is_empty()) {
                staged.push((false, CallOutcome::default(), bounds));
                continue;
            }
            advance_top_anchors(playback, &key, table.animations(*sid), now);
            // 残留（非再生アニメのコマ）を保つため現 PatternState から開始し、再生中アニメのみを更新する。
            draft.copy_from(states.current_pattern(scope, *slot));
            let history = histories.entry(key.clone()).or_default();
            let wall = |glyph| glyph_wall(feeds.get(scope), glyph, now);
            let window = talk_window(bounds, &wall);
            // 一番上の 3 語は抽選を待たずに判定する（一番上に 3 語の在る面でだけ回す）。始まった再生は
            // 下の進行がこの刻みのうちに、開始の時刻からの経過の分だけ進める。
            let mut early = CallOutcome::default();
            if let Some(state) = state.filter(|_| has_trigger) {
                let all = table.animations(*sid);
                let gates = top_gates(states, scope, *slot);
                let anims = all.iter().filter(|a| a.has_word() && a.may_start(&gates));
                (_, early, _) = fire_top_triggers(
                    state,
                    playback,
                    draft,
                    warned_negative,
                    &key,
                    anims,
                    now,
                    window.as_ref(),
                    (binds_on.get(scope), states.hover_since(scope)),
                    (stopped_always, (table, &gates, *sid), pick_rng, wait_rng),
                    history,
                    work,
                );
            }
            let (calls, _) = run_top_calls(
                playback,
                draft,
                stopped_always,
                &key,
                (table, &top_gates(states, scope, *slot), *sid),
                now,
                (pick_rng, wait_rng),
                history,
            );
            staged.push((true, early.then(calls), bounds));
        }

        if crossed {
            // 表示中 slot は固定消費順（scope 昇順→Shell→Balloon）で並ぶ。
            for (scope, slot, sid) in shown {
                let table: &AnimationTable = match slot {
                    Slot::Shell => &*shell_table,
                    // scope キー表引き。不在 scope は空表＝抽選対象ゼロ・乱数非消費。
                    Slot::Balloon => balloon_tables.get(scope).unwrap_or(&empty_balloon_table),
                };
                for anim in table.lottery_order(*sid) {
                    // (a) bind ゲート: 着せ替えが要るもの（組み合わせと BindRandom）は、その bindgroup が ON の
                    //     ときのみ判定。OFF なら should_fire を呼ばず乱数を消費しない（CRITICAL）。
                    let gates = top_gates(states, scope, *slot);
                    if !anim.may_start(&gates) {
                        continue;
                    }
                    let key = (scope.clone(), *slot);
                    let k = match anim.trigger {
                        LoopTrigger::Random { k } => k,
                        LoopTrigger::BindRandom { k } => {
                            if !states.current_binds(scope).contains(anim.id) {
                                continue;
                            }
                            k
                        }
                        // `always` は抽選しない（乱数を引く前に飛ばす。再生は進行の側）。
                        LoopTrigger::Always { .. } => continue,
                        // `runonce`・`periodic`・`talk` も抽選しない（乱数を引く前に飛ばす。始めるかは進行の
                        // 頭の判定が決める）。
                        LoopTrigger::Runonce
                        | LoopTrigger::Periodic { .. }
                        | LoopTrigger::Talk { .. } => continue,
                        // 呼ばれるだけの animation も抽選しない（乱数を引く前に飛ばす）。
                        LoopTrigger::CallOnly => continue,
                    };
                    // (b) 非再生中のみ対象（再生中は再抽選しない・乱数も消費しない）。
                    //     この刻みで `-1` か末尾に着いた再生は再生中と見なさない（働きのコマは上で今の
                    //     時刻まで当て済み・部品と同じ見方）。排他の門に当たる間も引かない。
                    let is_playing = playback.get(&key).is_some_and(|pb| {
                        holder_at(pb, (table, &gates), *sid, anim, now).is_some()
                            || pb.get(&anim.id).is_some_and(|p| {
                                matches!(
                                    frame_at(
                                        &anim.frames,
                                        &p.pace,
                                        elapsed_since(now, p.started_at)
                                    ),
                                    FrameStatus::Pending | FrameStatus::Active(_)
                                )
                            })
                    });
                    if is_playing {
                        continue;
                    }
                    // (c) 1/N 抽選（ここで初めて乱数を消費）。
                    if should_fire(k, rng) {
                        // 前の再生か末尾で保っているコマを置き換える（見る絵はこの刻みの作りかけ）。
                        let pattern = stage
                            .iter()
                            .position(|(s, sl, ..)| s == scope && sl == slot)
                            .filter(|&i| staged[i].0)
                            .map_or_else(|| states.current_pattern(scope, *slot), |i| &drafts[i]);
                        let prev = playback.get(&key).and_then(|pb| pb.get(&anim.id));
                        let prior = top_clock(table.animations(*sid), anim.id, prev, pattern);
                        push_top(
                            histories.entry(key.clone()).or_default(),
                            anim.id,
                            prior,
                            now,
                        );
                        playback.entry(key).or_default().insert(
                            anim.id,
                            Playback {
                                started_at: now,
                                acts_through: None,
                                pace: Pace::start(anim, now, wait_rng),
                            },
                        );
                        tracing::info!(
                            scope = scope.as_str(),
                            slot = ?slot,
                            animation_id = anim.id,
                            k,
                            "seriko: loop 抽選発火（再生開始・先頭コマから）"
                        );
                    }
                }
            }
        }

        // (3)+(4) 進行と commit（進行の対象の面のうち再生中エントリを持つもの・一番上に `always` が在るもの・
        // 部品の経路では動く部品が見えるものだけ）。
        for (((scope, slot, sid, open), (built, early, bounds)), draft) in
            stage.iter().zip(staged.drain(..)).zip(drafts.iter_mut())
        {
            let key = (scope.clone(), *slot);
            // 再生中エントリを持たない slot（Idle/IdleResidual のみ）は残留を保ったまま無評価・無発行。
            let has_playback = playback.get(&key).is_some_and(|pb| !pb.is_empty());
            let table: &AnimationTable = match slot {
                Slot::Shell => &*shell_table,
                // 抽選相と同一の scope キー表引き。不在 scope は空表ゆえ下の
                // 「表に無い」防御腕へ落ち、playback とコマが除去される（panic なし）。
                Slot::Balloon => balloon_tables.get(scope).unwrap_or(&empty_balloon_table),
            };
            // 部品の経路を通す表か（偽なら部品の行を 1 つも通らない）。
            let with_parts = table.has_animated_parts();
            let (has_always, _) = top_kinds(table, *sid);
            // 一番上の再生が無くても、上の輪が引き金と呼び出しを回したか、一番上に `always` が在るか、
            // 見える部品に動くものが在れば通す。
            if !built
                && !has_playback
                && !has_always
                && !(with_parts
                    && parts.moving_visible(
                        *sid,
                        slot_binds(states, scope, *slot),
                        table,
                        states.current_pattern(scope, *slot),
                    ))
            {
                continue;
            }
            // 一番上の `always` は抽選を待たず、再生が無ければこの刻みの時刻で始まる。
            // 窓が閉じている間は作らない。
            let history = histories.entry(key.clone()).or_default();
            if has_always && *open {
                start_top_always(
                    playback,
                    stopped_always,
                    table,
                    (&top_gates(states, scope, *slot), states.hover_since(scope)),
                    scope,
                    *slot,
                    *sid,
                    now,
                    wait_rng,
                    history,
                );
            }
            // 再発火したアニメは playback を持つので下の進行で frame_at のみに従い更新される＝残留の即時クリア。
            if !built {
                draft.copy_from(states.current_pattern(scope, *slot));
            }
            if let Some(plays) = playback.get_mut(&key) {
                let gates = top_gates(states, scope, *slot);
                settle(plays, draft, history, &key, (table, &gates), *sid, now);
            }
            // 部品の `talk` が借りるこの面の文字の窓（上の輪と同じ数え）。
            let wall = |glyph| glyph_wall(feeds.get(scope), glyph, now);
            let window = talk_window(bounds, &wall);

            // 抽選と `always` がこの刻みの時刻に始めた再生の頭の働きのコマを当てる（コマを置く前＝
            // 呼ばれて始まった相手の今のコマもこの刻みに載る）。
            let (calls, _) = run_top_calls(
                playback,
                draft,
                stopped_always,
                &key,
                (table, &top_gates(states, scope, *slot), *sid),
                now,
                (pick_rng, wait_rng),
                history,
            );
            let mut shift = early.then(calls);

            advance_top_plays(
                draft,
                playback,
                warned_negative,
                &key,
                (table.animations(*sid), &top_gates(states, scope, *slot)),
                &[],
                (now, &[]),
                history,
                &mut work.ids,
            );

            // 部品: 一番上の進行を済ませた絵で部品の欄を作り直す（一番上の抽選は全スコープぶん済み）。
            // 部品の `talk` はこの面の文字の窓 `window` を借りる（部品は文字の数えを持たない）。
            if with_parts {
                let plays = playback.get(&key);
                let clock = |id, p: &PatternState| {
                    top_clock(
                        table.animations(*sid),
                        id,
                        plays.and_then(|pb| pb.get(&id)),
                        p,
                    )
                };
                let binds = slot_binds(states, scope, *slot);
                let top = TopOrigin {
                    clock: &clock,
                    binds_on: note_binds(binds_on, armed, &key, binds, now),
                    hovered: states.hover_since(scope),
                    hover_lent: &[],
                };
                shift = shift.then(parts.advance(
                    scope,
                    *slot,
                    *sid,
                    &part_gates(states, scope, *slot),
                    table,
                    now,
                    crossed,
                    *open,
                    window.as_ref(),
                    rng,
                    (pick_rng, wait_rng),
                    &top,
                    history,
                    draft,
                ));
            }

            // 変わった絵は同じ中身の共有の表へ据える（据えた表を受け手の控えと指令が持ち続ける）。
            let current = states.current_pattern(scope, *slot);
            let new_pattern = if draft.same_content(current) {
                current.clone()
            } else {
                patterns.intern(draft)
            };
            // (4) 差分反映: 変化した slot のみ指令を出す（Unchanged は無発行）。
            if let PatternApplyOutcome::Changed(cmd) =
                states.commit_pattern(scope, *slot, new_pattern)
            {
                out(cmd);
            }
            shifts.apply(scope, *slot, shift);
        }
        shifts.drain_into(out);

        // 全部の面が文字の窓を読み終えた: 数えを今現れている数まで進め、数え終えた文字を刈り込む
        // （表に `talk` が無ければ文字の列は空で、何もしない）。
        settle_talk(feeds, armed, now);

        *staged_buf = staged;
    }

    /// 面を出した（変わった・同じ面の出し直し・シェルの差し替え）ときに actor が呼ぶ口。
    /// ずれを 0 へ戻し（0 でなければ (0, 0) の命令を
    /// 積む＝[`LoopRuntime::take_shifts`]）、`scope` の `slot` の止めた `always` の印を消し、消したら
    /// 真を返す（actor は合図の時刻で [`LoopRuntime::refresh`] して始め直す）。
    pub(crate) fn on_surface_shown(&mut self, scope: &ActorKey, slot: Slot) -> bool {
        self.shifts.reset(scope, slot);
        let before = self.stopped_always.len();
        self.stopped_always
            .retain(|(s, sl, _)| !(s == scope && *sl == slot));
        self.parts.on_surface_shown(scope, slot) | (self.stopped_always.len() != before)
    }
}

#[cfg(test)]
#[path = "looper_alloc_tests.rs"]
mod alloc_tests;
#[cfg(test)]
#[path = "looper_always_tests.rs"]
mod always_tests;
#[cfg(test)]
#[path = "looper_balloon_tests.rs"]
mod balloon_tests;
#[cfg(test)]
#[path = "looper_bind_tests.rs"]
mod bind_tests;
#[cfg(test)]
#[path = "looper_bind_top_tests.rs"]
mod bind_top_tests;

#[cfg(test)]
#[path = "looper_bind_part_tests.rs"]
mod bind_part_tests;
#[cfg(test)]
#[path = "looper_blink_tests.rs"]
mod blink_tests;
#[cfg(test)]
#[path = "looper_calls_tests.rs"]
mod calls_tests;
#[cfg(test)]
#[path = "looper_film_count_tests.rs"]
mod film_count_tests;
#[cfg(test)]
#[path = "looper_history_tests.rs"]
mod history_tests;
#[cfg(test)]
#[path = "looper_hover_gate_tests.rs"]
mod hover_gate_tests;
#[cfg(test)]
#[path = "looper_hover_part_tests.rs"]
mod hover_part_tests;
#[cfg(test)]
#[path = "looper_hover_tests.rs"]
mod hover_tests;
#[cfg(test)]
#[path = "looper_import_frame_tests.rs"]
mod import_frame_tests;
#[cfg(test)]
#[path = "looper_import_tests.rs"]
mod import_tests;
#[cfg(test)]
#[path = "looper_lottery_end_tests.rs"]
mod lottery_end_tests;
#[cfg(test)]
#[path = "looper_mouth_tests.rs"]
mod mouth_tests;
#[cfg(test)]
#[path = "looper_order_tests.rs"]
mod order_tests;
#[cfg(test)]
#[path = "looper_origin_tests.rs"]
mod origin_tests;
#[cfg(test)]
#[path = "looper_pace_tests.rs"]
mod pace_tests;
#[cfg(test)]
#[path = "looper_parts_emo2_tests.rs"]
pub(crate) mod parts_emo2_tests;
#[cfg(test)]
#[path = "looper_parts_history_tests.rs"]
mod parts_history_tests;
#[cfg(test)]
#[path = "looper_parts_tests.rs"]
mod parts_tests;
#[cfg(test)]
#[path = "looper_progress_tests.rs"]
mod progress_tests;
#[cfg(test)]
#[path = "looper_replace_tests.rs"]
mod replace_tests;
#[cfg(test)]
#[path = "looper_stage_tests.rs"]
mod stage_tests;
#[cfg(test)]
#[path = "looper_talk_part_tests.rs"]
mod talk_part_tests;
#[cfg(test)]
#[path = "looper_talk_route_tests.rs"]
pub(crate) mod talk_route_tests;
#[cfg(test)]
#[path = "looper_talk_tests.rs"]
mod talk_tests;
#[cfg(test)]
#[path = "looper_test_support.rs"]
mod test_support;
#[cfg(test)]
#[path = "looper_tests.rs"]
pub(crate) mod tests;
#[cfg(test)]
#[path = "looper_trigger_tests.rs"]
mod trigger_tests;
#[cfg(test)]
#[path = "looper_walk_scan_tests.rs"]
mod walk_scan_tests;
#[cfg(test)]
#[path = "zero_delay_tests.rs"]
mod zero_delay_tests;
