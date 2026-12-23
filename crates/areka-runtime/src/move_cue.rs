//! `\![move]`（キャラクタ移動）の型と受け口。
//!
//! 本ファイルは指令の型（[`MoveDirective`]・[`AxisSpec`]・[`MoveBase`]・[`RefPoint`]・線を流れる
//! [`PositionCue`]）と、台本のスレッドの受け口 [`MoveCueSink`] を持つ。引数の読みは兄弟の `move_cue_args.rs`
//! （子モジュール `args`）にあり、[`parse_move_directive`] として再輸出する。移動先の計算と
//! 基準位置の解き手（`BaseposResolver`／`CanonDefaultBasepos`。本体は `areka_placement::basepos`）の再輸出は
//! 兄弟の `move_cue_geometry.rs`（子モジュール `geometry`）に、UI スレッドでの適用（`apply_move_directive`）は兄弟の
//! `move_cue_place.rs`（子モジュール `place`）にある。
//!
//! 名前付きの形と旧い位置の形は同じ [`MoveDirective`] へ読まれ、読めない値・知らない語は
//! SSP 2.9.18 の実測と同じ値へ置き換えて `MoveNote` に記録される（受け口が
//! `move_arg_substituted` の `warn!` で出す）。裸 `base`（ドット無し）≡ `base.base`。

use std::sync::mpsc::{SendError, Sender};

use areka_ghost::sink::{BootCueSink, ParallelId, TalkMeta};
use areka_kanade::talk::{FlowId, ReleaseHandle, ReleaseLine};
use areka_sakura::contract::ScriptOrigin;
use areka_sakura::{EasingChoice, TalkId};
use dola::cue::{CueCommand, TalkCue};
use dola::{TimePoint, TimeSpan};
use tracing::{debug, warn};

use crate::look_cue_args::{
    AlphaDirective, ScalingDirective, parse_alpha_directive, parse_scaling_directive,
};
use crate::talk_clock::TalkClock;
use wintf::ecs::world::TickWaker;

use areka_placement::script_alignment::{AlignmentWord, parse_alignment_word};
use areka_placement::script_balloon::{
    ScriptAlign, ScriptOffset, parse_balloon_align, parse_balloon_offset,
};

#[path = "move_cue_args.rs"]
mod args;
pub use args::{MoveCommand, parse_move_command, parse_move_directive};

#[path = "move_cue_geometry.rs"]
mod geometry;

#[path = "move_cue_place.rs"]
mod place;
pub use place::{
    MoveDestination, MoveLogFields, MoveSkip, apply_move_directive, land_move,
    resolve_move_destination,
};

#[path = "move_cue_other_ghost.rs"]
mod other_ghost;
pub use other_ghost::{OtherGhostBase, resolve_other_ghost_base};

/// 台本から UI スレッドへ運ぶ窓の位置の指令。
///
/// [`MoveCueSink`] が送り、frame 相の move drain が種類ごとに適用する。
#[derive(Debug, PartialEq)]
pub enum PositionCue {
    /// `\![move]`・`\![moveasync]`——1 つの窓を動かす（`apply_move_directive`）。`release` は
    /// `--event=` つきの同期の移動にだけ付く、区切りを解く札。
    Move {
        directive: MoveDirective,
        motion: MotionSpec,
        mode: MoveMode,
        stamp: CueStamp,
        release: Option<ReleaseToken>,
    },
    /// `\![moveasync,cancel]`——実行者のスコープの窓の移動を止める。
    MoveCancel { scope: u32, stamp: CueStamp },
    /// `\![set,scaling,…]`——実行者のスコープのタグの倍率。
    SetScaling {
        directive: ScalingDirective,
        motion: MotionSpec,
        stamp: CueStamp,
    },
    /// `\![set,alpha,…]`——実行者のスコープの透明度。
    SetAlpha {
        directive: AlphaDirective,
        motion: MotionSpec,
        stamp: CueStamp,
    },
    /// `\![execute,resetwindowpos]`——すべての窓を既定の位置へ並べ直す
    /// （`areka_placement::reset_pos::reset_window_positions`・`OnResetWindowPos` は送らない）。
    /// `flow` は運んだ流れ。
    ResetWindowPos { flow: Option<FlowId> },
    /// `\![set,alignmenttodesktop,方向]`／`\![set,alignmentondesktop,方向]`——実行者のスコープの
    /// キャラクターの窓の吸着の向きを変える（`areka_placement::script_alignment`）。
    SetAlignment { scope: u32, word: AlignmentWord },
    /// `\![set,sticky-window,…]`——ID の並びを読まずに運ぶ（読みと拒否は帳簿が持つ）。
    SetSticky { tokens: Vec<String> },
    /// `\![reset,sticky-window]`——台本で作った組を解く。
    ResetSticky,
    /// `\![execute,resetballoonpos]`——すべてのバルーンを標準の位置へ戻す。
    ResetBalloonPos,
    /// `\![lock,balloonmove]`（`locked: true`）／`\![unlock,balloonmove]`（`false`）——実行者のスコープの
    /// バルーンを利用者のドラッグで動かさない指定を当てる・解く（`areka_placement::balloon_lock`）。
    BalloonMoveLock { scope: u32, locked: bool },
    /// `\![set,balloonoffset,x,y]`——実行者のスコープのバルーンの基準点のずらしを台本の値にする
    /// （`areka_placement::script_balloon`）。
    SetBalloonOffset { scope: u32, offset: ScriptOffset },
    /// `\![set,balloonalign,ID]`——実行者のスコープのバルーンの向きを台本の値にする。
    SetBalloonAlign { scope: u32, align: ScriptAlign },
    /// 運んだ流れの印を持たない種類の指令を、パラレルの流れが運んだ形。預かりの判定が受け取った時に中身を取り出す。
    InFlow(ParallelId, Box<PositionCue>),
    /// パラレルの流れの終わり。指令を送った流れの複製が落ちる時に、その流れの指令の後へ 1 件だけ送る。
    ParallelEnded(ParallelId),
}

impl PositionCue {
    /// 指令を運んだ流れ。時刻の印を持つ指令・並べ直し・[`PositionCue::InFlow`] だけが答える。
    pub(crate) fn carrier(&self) -> Option<FlowId> {
        match self {
            PositionCue::Move { stamp, .. }
            | PositionCue::MoveCancel { stamp, .. }
            | PositionCue::SetScaling { stamp, .. }
            | PositionCue::SetAlpha { stamp, .. } => stamp.flow,
            PositionCue::ResetWindowPos { flow } => *flow,
            PositionCue::InFlow(id, _) => Some(FlowId::Parallel(*id)),
            _ => None,
        }
    }

    /// 区切りを解く札を持つ移動なら、札を `reason` で使わずに捨てる（区切りが解ける）。ほかは落とすだけ。
    pub(crate) fn discard_release(self, reason: &'static str) {
        if let PositionCue::Move {
            release: Some(token),
            ..
        } = self
        {
            token.discard(reason);
        }
    }
}

#[cfg(test)]
impl PositionCue {
    /// 時間の無い同期の移動（トークの外・時刻 0）。
    pub(crate) fn instant_move(directive: MoveDirective) -> Self {
        PositionCue::Move {
            directive,
            motion: MotionSpec {
                duration: TimeSpan::ZERO,
                easing: EasingChoice::Linear,
            },
            mode: MoveMode::Sync { event: None },
            stamp: CueStamp {
                fire_time: TimePoint::ZERO,
                flow: None,
            },
            release: None,
        }
    }
}

/// `\![move]` の 1 件の意味。
///
/// 両方の形から [`parse_move_directive`] が読み、置き換え済みの値だけを持つ（どの欄も正典の語彙の中）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveDirective {
    /// 移動対象スコープ（cue.actor 由来・`\0`=0／`\1`=1）。
    pub scope: u32,
    /// X 軸指定（省略/"fix"＝現状維持・数値＝作者基準 px（[`AxisSpec::Px`]））。
    pub x: AxisSpec,
    /// Y 軸指定（同上）。
    pub y: AxisSpec,
    /// 基準（解き方は適用の側 `move_cue_place.rs`）。
    pub base: MoveBase,
    /// 基準側の参照点（省略=left.top）。
    pub base_offset: RefPoint,
    /// 自窓側の参照点（省略=left.top）。
    pub move_offset: RefPoint,
    /// `--option=ignore-sticky-window`。真なら組の相手を連れ動かさない（`move_cue_place.rs`）。
    pub ignore_sticky_window: bool,
}

/// 合図の発火時刻と運んだ流れの印。
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CueStamp {
    pub fire_time: TimePoint,
    pub flow: Option<FlowId>,
}

/// 主のトークの記録の綴りを保つため、流れは主のトークなら `talk`、パラレルなら `flow` の欄で出す。
impl std::fmt::Debug for CueStamp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = f.debug_struct("CueStamp");
        s.field("fire_time", &self.fire_time);
        match self.flow {
            Some(FlowId::Parallel(id)) => s.field("flow", &id),
            flow => s.field("talk", &flow.and_then(FlowId::main_talk)),
        };
        s.finish()
    }
}

/// 動き方（長さと速さの形）。長さ 0 は瞬時。
#[derive(Debug, Clone, PartialEq)]
pub struct MotionSpec {
    pub duration: TimeSpan,
    pub easing: EasingChoice,
}

/// 同期（`\![move]`）か非同期（`\![moveasync]`）か。`event` は着いたときの知らせの ID。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveMode {
    Sync { event: Option<String> },
    Async { event: Option<String> },
}

/// 区切りを解く札。待つ `\![move]` の区切りを解く責めをこの 1 枚が持つ。
///
/// [`hand_over`](Self::hand_over) で kanade へ渡せば落ちても何もしない。使わずに捨てる・落ちれば、その時の
/// 時計の時刻で区切りを解く指示を 1 回送り、`move_release_dropped` を理由つきで 1 行残す（知らせは送らない）。
/// 運んだ流れがもう止まっていれば、送らずに捨てる（`discard_stopped`）。
pub struct ReleaseToken {
    flow: FlowId,
    line: ReleaseLine,
    clock: TalkClock,
    used: bool,
}

impl ReleaseToken {
    /// 区切りを解く責めを kanade へ渡す。渡した札は落ちても何もしない。
    pub fn hand_over(mut self) -> ReleaseHandle {
        self.used = true;
        ReleaseHandle::new(self.flow, self.line.clone())
    }

    /// 使わずに捨てる。今の時刻で区切りを解き、`reason` を記録に残す。
    pub fn discard(mut self, reason: &'static str) {
        self.release_now(reason);
    }

    /// 運んだ流れが止まり、区切りを待つ物が無いので、解く指示を送らずに捨てる。
    pub(crate) fn discard_stopped(mut self) {
        self.used = true;
        debug!(
            event = "move_release_dropped",
            reason = "flow_stopped",
            flow = ?self.flow,
            "止まった流れの区切りの札を、解く指示を送らずに捨てる"
        );
    }

    fn release_now(&mut self, reason: &'static str) {
        self.used = true;
        let at = self.clock.now();
        let sent = self.line.send(self.flow, at).is_ok();
        warn!(
            event = "move_release_dropped",
            talk = self.flow.main_talk().map(|t| t.0),
            reason,
            at = ?at,
            sent,
            flow = self.flow.parallel().map(tracing::field::debug),
            "使われなかった区切りの札で区切りを解く（知らせは送らない）"
        );
    }
}

#[cfg(test)]
impl ReleaseToken {
    /// 受け口を通さずに作る札（相の檻が使う）。
    pub(crate) fn for_test(flow: FlowId, line: ReleaseLine, clock: TalkClock) -> Self {
        Self {
            flow,
            line,
            clock,
            used: false,
        }
    }
}

impl std::fmt::Debug for ReleaseToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = f.debug_struct("ReleaseToken");
        match self.flow {
            FlowId::Main(talk) => s.field("talk", &talk),
            FlowId::Parallel(id) => s.field("flow", &id),
        };
        s.field("used", &self.used).finish_non_exhaustive()
    }
}

impl PartialEq for ReleaseToken {
    fn eq(&self, other: &Self) -> bool {
        self.flow == other.flow
    }
}

impl Drop for ReleaseToken {
    fn drop(&mut self) {
        if !self.used {
            self.release_now("dropped");
        }
    }
}

/// 軸指定（X/Y 共通）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisSpec {
    /// 省略または `"fix"`＝現状維持。
    Fix,
    /// **作者基準 px**（台本に書かれた値そのまま・転記層は解釈しない）。
    ///
    /// 物理 px への換算（k 倍）は移動先の計算（`move_cue_geometry.rs` の `compute_move_target`）の責務である。
    /// `windowposition.x/y` と同種の「作者基準で書かれた画面オフセット」であり、同じ
    /// 写像（`areka_placement::scale_signed`）を通す。差分/座標の解釈は基準解決に委ねる。
    Px(i32),
}

/// 移動基準。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveBase {
    /// 数値スコープの窓（無ければ `screen` へ倒す）。
    Scope(u32),
    /// 動かす窓の中心のモニタの作業領域（省略時既定・外れたら最近傍）。
    Screen,
    /// 主モニタの作業領域。
    PrimaryScreen,
    /// 動かす前の自分の窓。
    Me,
    /// システムの座標の原点（主モニタの左上）。
    Global,
    /// 他のゴーストの窓（本体側名で走っている席を引き、その `scope` 番のキャラクターの窓）。
    OtherGhost { sakura_name: String, scope: u32 },
}

/// 参照点（基準位置／自窓位置）。正典形式 `X基準.Y基準`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefPoint {
    pub x: RefX,
    pub y: RefY,
}

impl RefPoint {
    /// 省略時既定（正典 `left.top`）。
    pub const LEFT_TOP: RefPoint = RefPoint {
        x: RefX::Left,
        y: RefY::Top,
    };
    /// 裸 `base` の展開先（`base.base`）。テストが期待値に使う。
    #[cfg(test)]
    pub const BASE_BASE: RefPoint = RefPoint {
        x: RefX::Base,
        y: RefY::Base,
    };
}

/// X 基準（left/right/base/center）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefX {
    Left,
    Right,
    Base,
    Center,
}

impl RefX {
    fn parse(token: &str) -> Option<RefX> {
        match token.to_ascii_lowercase().as_str() {
            "left" => Some(RefX::Left),
            "right" => Some(RefX::Right),
            "base" => Some(RefX::Base),
            "center" => Some(RefX::Center),
            _ => None,
        }
    }
}

/// Y 基準（top/bottom/base/center）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefY {
    Top,
    Bottom,
    Base,
    Center,
}

impl RefY {
    fn parse(token: &str) -> Option<RefY> {
        match token.to_ascii_lowercase().as_str() {
            "top" => Some(RefY::Top),
            "bottom" => Some(RefY::Bottom),
            "base" => Some(RefY::Base),
            "center" => Some(RefY::Center),
            _ => None,
        }
    }
}

/// 軸の識別（読みの記録・基準の置き換えの記録が使う）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

// =============================================================================
// MoveCueSink（台本のスレッドで解釈だけをする）— `\![move]` 名前選別消費
// =============================================================================

/// 窓の位置の指令（`\![move]`・並べ直し・窓の組・吸着・バルーン位置・バルーンを動かさない指定）の
/// 台本のスレッド側の消費 sink。
///
/// broadcast された全 cue のうち、キャリア正準形（`Custom` の String Array）であり自らの
/// 担当の組を運ぶものを自己選別して解釈し、[`PositionCue`] を mpsc で UI スレッド（frame 相の
/// move drain）へ送出する。それ以外
/// （非キャリア・担当外コマンド名・非数値 scope）は**記録付き良性スキップ**へ
/// 縮退する——無音破棄でも panic でもない（log-first）。
///
/// # 名前自己選別（高々 1 消費者）
///
/// 担当判定は本 sink が自らの（コマンド名, 第 1 引数）の組のリテラルで行う——`move` は名前だけで、
/// ほかは `(execute, resetwindowpos)`・`(execute, resetballoonpos)`・`(set|reset, sticky-window)`・
/// `(set, alignmenttodesktop|alignmentondesktop|balloonoffset|balloonalign)`・`(lock|unlock, balloonmove)` の組で選ぶ。dola は
/// コマンド名の語彙も名前写像 API も持たず、`MoveCueSink` は中央権威表に依存せず自己選別する。
/// 「1 コマンド出現に高々 1 担当」の一意性は結線層（areka）の消費者台帳が保証する
/// （dola の権威表ではない）。
///
/// # duration honor 不変
///
/// 本 sink は cue を**観測**するのみで envelope の `duration` に一切触れない——名前で担当が引けても
/// 引けなくても、duration honor 契約（全演者が任意 cue の `duration` を尊重する）に影響を与えない。
///
/// # 複製と流れの識別
///
/// `Clone` を持たず [`BootCueSink`] を自分で実装する。dispatcher が talk ごとに作る複製は送り口だけを写し、
/// 流れを空にして、`begin_talk` でそのトークの流れを、`begin_flow` でパラレルの流れを持つ。パラレルの流れの
/// 複製は、指令を送っていれば、落ちる時に [`PositionCue::ParallelEnded`] を同じ線へ送る。区切りを解く
/// 指示の送り口は dispatcher が `bind_release_line` で渡し、区切りを解く札がそれと時計を持つ。
pub struct MoveCueSink {
    /// UI スレッド（frame 相 drain）への送出端（全複製は単一受信端へ配送）。
    tx: Sender<PositionCue>,
    clock: TalkClock,
    release_line: Option<ReleaseLine>,
    flow: Option<FlowId>,
    /// この複製が指令を 1 つでも送ったか。
    sent: bool,
}

impl MoveCueSink {
    /// mpsc 送信端（`RuntimeWiring` の `Receiver` と対）と、札が区切りを解く時刻を読む時計から sink を構築する。
    pub fn new(tx: Sender<PositionCue>, clock: TalkClock) -> Self {
        Self {
            tx,
            clock,
            release_line: None,
            flow: None,
            sent: false,
        }
    }
}

impl BootCueSink for MoveCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self {
            tx: self.tx.clone(),
            clock: self.clock.clone(),
            release_line: self.release_line.clone(),
            flow: None,
            sent: false,
        })
    }

    fn begin_talk(&mut self, talk_id: TalkId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.flow = Some(FlowId::Main(talk_id));
    }

    fn begin_flow(&mut self, flow: ParallelId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.flow = Some(FlowId::Parallel(flow));
    }

    fn bind_release_line(&mut self, line: &ReleaseLine) {
        self.release_line = Some(line.clone());
    }
}

impl Drop for MoveCueSink {
    fn drop(&mut self) {
        if self.sent
            && let Some(id) = self.flow.and_then(FlowId::parallel)
        {
            // ゴーストを降ろす時は受信端が先に落ちる決まりなので、送れなくても `warn!` にしない。
            match self.tx.send(PositionCue::ParallelEnded(id)) {
                Ok(()) => TickWaker::new().wake(),
                Err(_) => debug!(
                    event = "move_cue_flow_end_unsent",
                    flow = ?id,
                    "MoveCueSink: 受信端が先に落ちたので流れの終わりを送らない"
                ),
            }
        }
    }
}

/// 演者非依存の単一出力契約 [`dola::cue::CueSink`] を実装する（`GhostBootOptions.sinks` の
/// broadcast 登録先が要求する形）。broadcast 下では担当外 cue（`Text`／`Emote`／
/// 他コマンド名のキャリア等）も本 sink へ届くが、担当の組以外は記録付き良性スキップへ縮退する。
impl dola::cue::CueSink for MoveCueSink {
    fn emit(&mut self, cue: TalkCue) {
        // Custom なのに非正準 params のときの severity は**宛名規律**で分ける:
        // 宛名（`Custom{command}` フィールド・params 非正準でも読める）が "move"・"lock"・"unlock"
        // （どれも担当は本 sink だけ）＝自分宛の壊れ物ゆえ warn・他人宛/未知名＝担当外ゆえ debug
        // （報告責任は宛名の担当者）。"set"／"reset" は他の sink と分け合う名前ゆえ debug。
        // "execute" 宛も debug——第 1 引数が読めず resetwindowpos か分からないうえ、execute 宛の
        // 壊れ物の warn は InstallCueSink が持つ（同じ荷物に warn を 2 行出さない）。
        let Some((name, tokens)) = cue.command.as_command_carrier() else {
            match &cue.command {
                CueCommand::Custom { command, .. }
                    if matches!(command.as_str(), "move" | "moveasync" | "lock" | "unlock") =>
                {
                    warn!(
                        event = "move_cue_unopenable",
                        command = ?cue.command,
                        "MoveCueSink: 自分宛の非正準 Custom params を良性スキップ"
                    );
                }
                CueCommand::Custom { .. } => debug!(
                    command = ?cue.command,
                    "MoveCueSink: 他人宛/未知名の非正準 Custom params を良性スキップ（担当外）"
                ),
                _ => debug!(
                    command = ?cue.command,
                    "MoveCueSink: 非キャリア cue を良性スキップ（担当外）"
                ),
            }
            return;
        };

        // 並べ直しは残りの引数を読まず、scope も使わない（全スコープが対象）。
        // 窓の組・吸着・バルーン位置・バルーンを動かさない指定も同じ線で選び、台本の並びを保つ。
        // 組と初期化は実行者を読まない。吸着とバルーンを動かさない指定は実行者のスコープへ当てる
        // （`move` と同じ読み）。
        match (name, tokens.first().copied()) {
            ("execute", Some("resetwindowpos")) => {
                self.send(PositionCue::ResetWindowPos { flow: self.flow });
                return;
            }
            ("execute", Some("resetballoonpos")) => {
                self.send(PositionCue::ResetBalloonPos);
                return;
            }
            ("set", Some("sticky-window")) => {
                let tokens = tokens[1..].iter().map(|s| s.to_string()).collect();
                self.send(PositionCue::SetSticky { tokens });
                return;
            }
            ("reset", Some("sticky-window")) => {
                self.send(PositionCue::ResetSticky);
                return;
            }
            ("set", Some(selector @ ("alignmenttodesktop" | "alignmentondesktop"))) => {
                if let Some(scope) = actor_scope(&cue, &format!("set,{selector}")) {
                    let word = parse_alignment_word(&tokens[1..]);
                    self.send(PositionCue::SetAlignment { scope, word });
                }
                return;
            }
            ("set", Some("balloonoffset")) => {
                if let Some(scope) = actor_scope(&cue, "set,balloonoffset") {
                    match parse_balloon_offset(&tokens[1..]) {
                        Ok(offset) => self.send(PositionCue::SetBalloonOffset { scope, offset }),
                        Err(e) => warn!(
                            event = "script_balloon_rejected",
                            scope,
                            command = "set,balloonoffset",
                            raw = ?e.raw,
                            reason = ?e.reason,
                            "MoveCueSink: 読めないずらしは送らない（両軸とも今のまま）"
                        ),
                    }
                }
                return;
            }
            ("set", Some("balloonalign")) => {
                if let Some(scope) = actor_scope(&cue, "set,balloonalign") {
                    match parse_balloon_align(&tokens[1..]) {
                        Some(align) => self.send(PositionCue::SetBalloonAlign { scope, align }),
                        None => warn!(
                            event = "script_balloon_rejected",
                            scope,
                            command = "set,balloonalign",
                            raw = ?&tokens[1..],
                            reason = "missing_id",
                            "MoveCueSink: ID の無い向きの命令は送らない"
                        ),
                    }
                }
                return;
            }
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5block_2cballoonmove_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bunlock_2cballoonmove_5d:1
            // 余分な引数は読まない（SSP 2.9 も誤りにしない）。
            (cmd @ ("lock" | "unlock"), Some("balloonmove")) => {
                if let Some(scope) = actor_scope(&cue, &format!("{cmd},balloonmove")) {
                    self.send(PositionCue::BalloonMoveLock {
                        scope,
                        locked: cmd == "lock",
                    });
                }
                return;
            }
            ("set", Some(look @ ("scaling" | "alpha"))) => {
                let command = format!("set,{look}");
                if let Some(scope) = actor_scope(&cue, &command) {
                    let args: Vec<String> = tokens.iter().map(|s| s.to_string()).collect();
                    let stamp = self.stamp(&cue);
                    let sent = if look == "scaling" {
                        let p = parse_scaling_directive(scope, &args);
                        log_look_notes(scope, &command, &p.notes, &p.timing_notes);
                        PositionCue::SetScaling {
                            directive: p.directive,
                            motion: p.motion,
                            stamp,
                        }
                    } else {
                        let p = parse_alpha_directive(scope, &args);
                        log_look_notes(scope, &command, &p.notes, &p.timing_notes);
                        PositionCue::SetAlpha {
                            directive: p.directive,
                            motion: p.motion,
                            stamp,
                        }
                    };
                    self.send(sent);
                }
                return;
            }
            _ => {}
        }
        if !matches!(name, "move" | "moveasync") {
            debug!(
                name,
                "MoveCueSink: 担当外コマンド名を良性スキップ（名前自己選別）"
            );
            return;
        }

        let Some(scope) = actor_scope(&cue, name) else {
            return;
        };

        let tokens: Vec<String> = tokens.iter().map(|s| s.to_string()).collect();
        let stamp = self.stamp(&cue);
        let (parsed, sync) = match parse_move_command(name, scope, &tokens) {
            Some(MoveCommand::Move(p)) => (p, true),
            Some(MoveCommand::MoveAsync(p)) => (p, false),
            Some(MoveCommand::Cancel) => {
                self.send(PositionCue::MoveCancel { scope, stamp });
                return;
            }
            None => return,
        };
        for note in &parsed.notes {
            warn!(
                event = "move_arg_substituted",
                scope,
                ?note,
                "MoveCueSink: \\![move] の引数を置き換えて受理"
            );
        }
        let release = if sync && parsed.event.is_some() {
            self.release_token()
        } else {
            None
        };
        let mode = if sync {
            MoveMode::Sync {
                event: parsed.event,
            }
        } else {
            MoveMode::Async {
                event: parsed.event,
            }
        };
        self.send(PositionCue::Move {
            directive: parsed.directive,
            motion: parsed.motion,
            mode,
            stamp,
            release,
        });
    }
}

/// 倍率・透明度の読みの記録を 1 つにつき 1 行残す。
fn log_look_notes(
    scope: u32,
    command: &str,
    notes: &[crate::look_cue_args::LookNote],
    timing: &[areka_sakura::TimedNote],
) {
    for note in notes {
        warn!(
            event = "look_arg_substituted",
            scope,
            command,
            ?note,
            "MoveCueSink: 値を置き換えて受理"
        );
    }
    for note in timing {
        warn!(
            event = "look_arg_substituted",
            scope,
            command,
            ?note,
            "MoveCueSink: 時間を置き換えて受理"
        );
    }
}

/// 実行者（`cue.actor` の `"0"`/`"1"`）をスコープの数として読む。数でなければ `warn!` で捨てる。
/// `tag` は記録に出す指令の名前。
fn actor_scope(cue: &TalkCue, tag: &str) -> Option<u32> {
    let scope = cue.actor.as_str().parse::<u32>().ok();
    if scope.is_none() {
        warn!(
            event = "move_cue_bad_actor",
            actor = cue.actor.as_str(),
            tag,
            "MoveCueSink: cue.actor が非数値 scope のため指令をスキップ"
        );
    }
    scope
}

impl MoveCueSink {
    fn stamp(&self, cue: &TalkCue) -> CueStamp {
        CueStamp {
            fire_time: cue.fire_time,
            flow: self.flow,
        }
    }

    /// 区切りを解く札。流れか送り口が無ければ作れないので記録して `None`。
    fn release_token(&self) -> Option<ReleaseToken> {
        let (Some(flow), Some(line)) = (self.flow, &self.release_line) else {
            warn!(
                event = "move_release_unwired",
                talk = ?self.flow.and_then(FlowId::main_talk),
                line = self.release_line.is_some(),
                flow = self.flow.and_then(FlowId::parallel).map(tracing::field::debug),
                "MoveCueSink: トークの番号か区切りを解く送り口が無いので区切りを解く札を付けられない"
            );
            return None;
        };
        Some(ReleaseToken {
            flow,
            line: line.clone(),
            clock: self.clock.clone(),
            used: false,
        })
    }

    /// 線へ 1 件送り、次の画面更新を起こす。
    fn send(&mut self, cue: PositionCue) {
        let cue = match self.flow {
            Some(FlowId::Parallel(id)) if cue.carrier().is_none() => {
                PositionCue::InFlow(id, Box::new(cue))
            }
            _ => cue,
        };
        if let Err(SendError(cue)) = self.tx.send(cue) {
            // 受信端（RuntimeWiring）切断は talk を殺さない（log-first・非 panic）。
            warn!(
                event = "move_cue_send_failed",
                "MoveCueSink: PositionCue の送出に失敗（受信端切断）"
            );
            cue.discard_release("send_failed");
        } else {
            self.sent = true;
        }
        // 窓を動かす指令が UI へ届いた＝次の画面更新に仕事がある。送出の後に立てる理由は
        // `PresentBridge::deliver` と同じ。
        TickWaker::new().wake();
    }
}

#[cfg(test)]
#[path = "move_cue_move_sink_tests.rs"]
mod move_sink_tests;

#[cfg(test)]
#[path = "move_cue_apply_move_tests.rs"]
mod apply_move_tests;

#[cfg(test)]
#[path = "move_cue_apply_move_sticky_tests.rs"]
mod apply_move_sticky_tests;

#[cfg(test)]
#[path = "move_cue_move_severity_log_tests.rs"]
mod move_severity_log_tests;

#[cfg(test)]
#[path = "move_cue_balloon_lock_tests.rs"]
mod balloon_lock_tests;

#[cfg(test)]
#[path = "move_cue_balloon_script_tests.rs"]
mod balloon_script_tests;

#[cfg(test)]
#[path = "move_cue_timed_sink_tests.rs"]
mod timed_sink_tests;

#[cfg(test)]
#[path = "move_cue_parallel_tests.rs"]
mod parallel_tests;
