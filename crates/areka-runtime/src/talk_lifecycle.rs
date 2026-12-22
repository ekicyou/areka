//! 会話の**表示終了時刻**（待機を含む占有区間の終端）を UI スレッドへ届ける観測。
//!
//! # 何を観測するか
//!
//! バルーンのタイムアウト計測は「スクリプトの表示が終わってから」を起点とする。
//! ここでいう表示終了は**待機（`\w` 等）を含む台本の占有区間の終端**であって、最後の文字が
//! 現れた時刻ではない。[`BalloonLifecycleSink`] は broadcast される全 cue の
//! `fire_time + duration`（絶対の時刻）の最大値を集約し、その**既知最大が更新されたときだけ** UI へ送る。
//!
//! # なぜ sink を 1 本足すのか
//!
//! `TalkDone` を配線する案は `spawn_dispatcher` のすべての呼び出し箇所へ波及し、「会話進行の管理層の
//! 既存の通知先は変えない」という制約に反する。sink 案は `GhostBootOptions.sinks` へ 1 本足すだけで
//! 上流（ghost / kanade / dola）の署名を一切変えない。
//!
//! sink 案の弱点は別の合図が吸収する——sink は `Barrier` を受け取らないため
//! 選択肢バリア中の horizon は過小になりうる。そこで選択肢の合図（`CueCommand::Choice`）を
//! 初めて見たときに [`TalkLifecycleSignal::ChoiceShown`] を 1 回送り、判断の側がそのトークを
//! 選択肢つきと覚えられるようにする。バリア中はトークの終わりが届かないので計測は立たない。
//! 中断では起点を占有終端と止まった時刻の早い方にするため（`balloon_visibility.rs` の表）、
//! 受け口は落ちる瞬間の時計の読みを [`TalkLifecycleSignal::TalkEnded`] で送る
//! （判断の側の採り方は `balloon_visibility_wait.rs`）。
//!
//! # 追記と待ちの始まり
//!
//! 追記の合図（[`APPEND_TAG_CARRIER`]）で始まるトークでは、[`TalkLifecycleSignal::TalkStarted`] の代わりに
//! [`TalkLifecycleSignal::TalkAppended`] を送る。引き継いだ
//! 選択肢の待ちで終わるトークには選択肢の合図が無いことがあるので、待ちの始まりでも
//! [`TalkLifecycleSignal::ChoiceShown`] を送る（合図の分と合わせて 1 トークに 1 回）。
//!
//! # 知らせの時刻
//!
//! どの知らせも、効く絶対の時刻を運ぶ。合図から作る知らせは、その合図の発火時刻。待ちの始まりと
//! トークの終わりと利用者の中断は、それが起きた時の時計の読み。置き直しの知らせ（前の起点が在り、そのトークの
//! 最初の合図より後の物）は、効く時刻。可視性の相は、届いた順のまま列に持ち、フレームの時刻が
//! その時刻に届いたフレームで当てる。
//!
//! # 会話境界の自己検出
//!
//! dispatcher は talk 起動ごとに登録 sink を 1 回だけ複製し、直後に
//! [`BootCueSink::begin_talk`] でそのトークの番号を渡す。
//! 本 sink はこの複製を会話境界そのものとして使い、複製後の初回 `emit` で番号つきの
//! [`TalkLifecycleSignal::TalkStarted`] を、落ちるときに [`TalkLifecycleSignal::TalkEnded`] を
//! 送る——上流へ「talk が始まった・終わった」を問い合わせる口を新設しない。
//!
//! # 待ち時間の指定
//!
//! `\![set,balloontimeout,時間]` の cue だけを拾い、時間の欄を `parse_balloon_timeout` で読んで
//! [`TalkLifecycleSignal::BalloonTimeout`] を送る。他の `\![set,…]` は
//! 読み飛ばす。台本の順に配られた cue だけが届くので、指定に達する前に止まったトークでは
//! 効かない。

use std::sync::mpsc::Sender;

use areka_ghost::sink::{BootCueSink, TalkMeta};
use areka_sakura::TalkId;
use areka_sakura::contract::{APPEND_TAG_CARRIER, ScriptOrigin};
use dola::cue::{CueCommand, OriginNotice, TalkCue};
use dola::{TimePoint, TimeSpan};
use tracing::{info, warn};
use wintf::ecs::world::TickWaker;

use super::talk_clock::TalkClock;

/// UI スレッドの可視性コントローラへ流れる表示ライフサイクル信号。
///
/// 送り手は 2 つある——talk スレッドの受け口 [`BalloonLifecycleSink`]（会話の開始・占有終端・
/// 待ち時間の指定・追記・選択肢・会話の終わり）と、UI スレッドの押下ハンドラ（利用者の中断）。どちらも同じ
/// 1 本の線へ流す。1 つのトークの中の順は `TalkStarted`（追記のトークは `TalkAppended`）→（`DisplayEndAt`・`BalloonTimeout`・`ChoiceShown` が
/// 台本の順）→ `TalkEnded`。次のトークの始まりは必ず前のトークの `TalkEnded` の後に届く
/// （talk スレッドは受け口を落としてから完了を知らせる）。
///
/// どの知らせも、効く絶対の時刻（[`Self::at`]）を運ぶ（モジュールの「知らせの時刻」）。
///
/// 受信側はトークの始まりで計測をリセットし、以降の
/// [`DisplayEndAt`](Self::DisplayEndAt) を max 集約する（重複・順不同の値に対して単調）。
// channel は `wire_runtime` が作り、送出端は `runtime_sinks` が載せる `BalloonLifecycleSink`、受信端は `RuntimeWiring::lifecycle_rx` を経て `balloon_visibility_phase` が毎フレーム取り出す。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TalkLifecycleSignal {
    /// この talk の観測が始まった（複製後の初回 `emit` で 1 回だけ・全 `DisplayEndAt` に先行）。
    ///
    /// 受信側はこれを進行中のタイムアウト計測の破棄契機として使う。`at` はそのトークの最初の
    /// 合図の発火時刻。`talk_id` は配送から受け取った番号（受け取っていなければ `None`）。
    TalkStarted {
        at: TimePoint,
        talk_id: Option<TalkId>,
    },
    /// 待機を含む占有区間の終端 `end`（発火時刻＋長さ）。既知最大が更新されたときだけ届く。
    /// `at` は上げた合図の発火時刻。
    DisplayEndAt { at: TimePoint, end: TimePoint },
    /// `\![set,balloontimeout,時間]` が配られた（このトークの待ち時間の指定）。`at` はその合図の
    /// 発火時刻。
    BalloonTimeout { at: TimePoint, timeout: TalkTimeout },
    /// このトークで選択肢を出した（選択肢の合図を初めて見たときか、選択待ちの始まりの早い方で 1 回だけ・
    /// アンカーは数えない・場所とスコープを問わない）。`at` はその合図の発火時刻か、待ちの始まりを
    /// 受けた時の時計の読み。
    ChoiceShown { at: TimePoint },
    /// 前の台詞へ追記するトークの観測が始まった（最初の合図が追記の合図・`TalkStarted` の代わりに送る）。
    ///
    /// 2 つの知らせに分けると、その間で受信が区切られたフレームが、追記をふつうの台詞と取り違える。
    TalkAppended {
        at: TimePoint,
        talk_id: Option<TalkId>,
    },
    /// 置き直しの知らせ（前の起点が在り、そのトークの最初の合図より後の物だけ）。
    OriginMoved(OriginNotice),
    /// このトークの受け口が落ちた（最後まで・中断・置き換えのどれでも）。`at` は落ちた瞬間の
    /// 時計の読み。合図を 1 つでも送った複製だけが送る。
    TalkEnded { at: TimePoint },
    /// 利用者がバルーンを左ダブルクリックして再生を中断した。`at` は押下を受けた時の時計の読み。
    ///
    /// 送り手は UI スレッドの押下ハンドラで、この信号は `BalloonLifecycleSink` を経由しない。
    /// 受信側は現に出ているバルーンをすべて隠し、次の会話が始まるまで内容では出し直さない。
    UserBreak { at: TimePoint },
}

impl TalkLifecycleSignal {
    /// 列に入れる時刻（この知らせが効く絶対の時刻。`OriginMoved` は効く時刻）。
    pub fn at(&self) -> TimePoint {
        match *self {
            Self::TalkStarted { at, .. }
            | Self::TalkAppended { at, .. }
            | Self::DisplayEndAt { at, .. }
            | Self::BalloonTimeout { at, .. }
            | Self::ChoiceShown { at }
            | Self::TalkEnded { at }
            | Self::UserBreak { at } => at,
            Self::OriginMoved(notice) => notice.effective_at,
        }
    }
}

/// 置き直しの知らせで、持っている時刻 `t` が動く先。効く時刻以前は動かさず、後なら動いた長さだけ
/// 動かし、効く時刻より前になるなら効く時刻にする（最初の起点の知らせでは動かさない）。
pub(crate) fn moved_time(notice: &OriginNotice, t: TimePoint) -> TimePoint {
    match notice.delta() {
        Some(delta) if t > notice.effective_at => (t + delta).max(notice.effective_at),
        _ => t,
    }
}

/// そのトークの時間切れまでの待ち時間（`\![set,balloontimeout,時間]` の読み）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TalkTimeout {
    /// 既定の待ち時間（30 秒か環境変数。決め方は判断の側が持つ）。
    #[default]
    Default,
    /// その長さ。
    After(TimeSpan),
    /// 時間切れで隠さない。
    Never,
}

/// 時間の欄の読みの結果。`unreadable` は「整数として読めず既定にした」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParsedTimeout {
    pub(crate) timeout: TalkTimeout,
    pub(crate) unreadable: bool,
}

/// 時間の欄を読む。省略・空は既定、正の整数はそのミリ秒の長さ、0 と負の整数は
/// 時間切れなし、整数として読めない値（文字・小数・桁あふれ・長さの型に収まらない値）は既定で `unreadable`。
/// 前後の空白は落として読む。
pub(crate) fn parse_balloon_timeout(value: Option<&str>) -> ParsedTimeout {
    let value = value.map(str::trim).unwrap_or_default();
    let (timeout, unreadable) = if value.is_empty() {
        (TalkTimeout::Default, false)
    } else {
        match value.parse::<i64>() {
            Ok(ms) if ms > 0 => match TimeSpan::try_from_millis(ms.unsigned_abs()) {
                Ok(span) => (TalkTimeout::After(span), false),
                Err(_) => (TalkTimeout::Default, true),
            },
            Ok(_) => (TalkTimeout::Never, false),
            Err(_) => (TalkTimeout::Default, true),
        }
    };
    ParsedTimeout {
        timeout,
        unreadable,
    }
}

/// 会話の表示終了時刻を UI へ届ける broadcast sink（`runtime_sinks` が `GhostBootOptions.sinks` に載せる受け口の 1 本）。
///
/// broadcast 下では担当外の cue も全て届くが、占有終端の集約は**コマンド名で選別しない**——占有区間の
/// 終端は台本上の全 cue（`Text` / `Wait` / `ClearAll` / キャリア……）の `fire_time + duration` の最大値
/// として定義されるため、種別に依らず全件を集約対象にするのが正しい（名前で拾うのは
/// `\![set,balloontimeout,…]` の待ち時間の指定だけ）。cue を**観測するのみ**で
/// `duration` にも会話進行にも触れないため、duration honor 契約へ影響しない。
///
/// # 送出契約
///
/// - Ordering: 単一 `emit` 内で [`TalkLifecycleSignal::TalkStarted`] を先に送るため、FIFO の
///   `mpsc` 上でこの talk の全 `DisplayEndAt` に必ず先行する。
/// - Idempotency: `DisplayEndAt` は既知最大を**狭義に超えた**ときだけ送るので、置き直しの知らせを
///   挟まない間の受信列は狭義単調増加になる（同値・後退値は送らない）。
/// - Delivery: 非ブロックの `std::sync::mpsc`。attach 前・受信前はチャネル自身が保留バッファを
///   兼ねる。送信失敗（受信端切断）は `warn!` ＋ talk 非破壊——`MoveCueSink` と同一規律で、
///   無音破棄でも panic でもない（log-first）。
pub struct BalloonLifecycleSink {
    /// UI スレッド（frame 相 drain）への送出端。全 clone は単一受信端へ配送する。
    tx: Sender<TalkLifecycleSignal>,
    /// 落ちた瞬間の時計の読みを付ける時計。
    clock: TalkClock,
    /// この複製が受け持つトークの番号（配送が `begin_talk` で渡す・複製ごとに `None` から）。
    talk_id: Option<TalkId>,
    /// この talk で [`TalkLifecycleSignal::TalkStarted`] を送出済みか（複製ごとに `false` から）。
    /// 立っていれば合図を 1 つ以上送っている＝落ちるときに `TalkEnded` を送る。
    started: bool,
    /// 既知最大の占有終端。未観測は `None` ゆえ、最初の値は必ず送出される。
    horizon: Option<TimePoint>,
    /// この talk で [`TalkLifecycleSignal::ChoiceShown`] を送出済みか（複製ごとに `false` から）。
    choice_sent: bool,
}

impl BalloonLifecycleSink {
    /// mpsc 送信端（コントローラ側の `Receiver` と対・`wire_runtime` が生成）と時刻源から
    /// sink を構築する。
    pub fn new(tx: Sender<TalkLifecycleSignal>, clock: TalkClock) -> Self {
        Self {
            tx,
            clock,
            talk_id: None,
            started: false,
            horizon: None,
            choice_sent: false,
        }
    }

    /// `\![set,balloontimeout,時間]` なら読んで待ち時間の指定を送る。他の cue は何もしない。
    fn pick_balloon_timeout(&self, cue: &TalkCue) {
        let Some(("set", params)) = cue.command.as_command_carrier() else {
            return;
        };
        if params.first().copied() != Some("balloontimeout") {
            return;
        }
        let raw = params.get(1).copied();
        let parsed = parse_balloon_timeout(raw);
        if parsed.unreadable {
            warn!(
                event = "balloon_timeout_set",
                timeout = ?parsed.timeout,
                unreadable = raw.unwrap_or_default(),
                "BalloonLifecycleSink: 待ち時間の指定が整数として読めないので既定にする"
            );
        } else {
            info!(
                event = "balloon_timeout_set",
                timeout = ?parsed.timeout,
                "BalloonLifecycleSink: 待ち時間の指定を読んだ"
            );
        }
        self.send(TalkLifecycleSignal::BalloonTimeout {
            at: cue.fire_time,
            timeout: parsed.timeout,
        });
    }

    /// [`TalkLifecycleSignal::ChoiceShown`] を 1 トークに 1 回だけ送る。
    fn show_choice(&mut self, at: TimePoint) {
        // 選択肢の印も `started` と同じ理由で送出の成否に依らず立てる。
        if !self.choice_sent {
            self.choice_sent = true;
            self.send(TalkLifecycleSignal::ChoiceShown { at });
        }
    }

    /// 1 信号を非ブロックで送る。受信端切断は `warn!` ＋継続——talk を殺さない
    /// （log-first・`MoveCueSink::emit` と同一規律）。
    fn send(&self, signal: TalkLifecycleSignal) {
        if self.tx.send(signal).is_err() {
            warn!(
                ?signal,
                "BalloonLifecycleSink: 表示ライフサイクル信号の送出に失敗（受信端切断）——talk は継続する"
            );
        }
        // 表示ライフサイクルの信号が UI へ届いた＝次の画面更新に仕事がある。送出の後に立てる理由は
        // `PresentBridge::deliver` と同じ。
        TickWaker::new().wake();
    }
}

/// **状態を引き継がない複製**——`Clone` を持たず、`BootCueSink` を自分で実装してある
/// （一括の実装に乗らないので、配送から番号を受け取る `begin_talk` を上書きできる）。
///
/// dispatcher は talk 起動ごとに登録 sink を 1 回だけ複製し、その複製が当該 talk 専用
/// インスタンスになる。複製で `talk_id` / `started` / `horizon` / `choice_sent` を初期状態へ戻すことで、
/// 「複製＝会話境界」を型の側で構造的に保証する——「登録 sink 自身は決して `emit` されない」と
/// いう上流の暗黙不変条件に依存しない。前の talk の horizon を持ち越すと、次の会話の表示終了
/// 時刻が**過大**に見えて非表示が遅れる（あるいは永久に来ない）ため、複製時のリセットは
/// 保持側ではなく誤動作側へ倒れる欠陥を構造遮断する意味を持つ。
///
/// talk 進行中に再複製されると `TalkStarted` が再送されるが、dispatcher の複製は talk 起動時の
/// 1 回のみで、複製後の `Box<dyn CueSink + Send>` は複製の口を持たないため、その経路は存在しない。
impl BootCueSink for BalloonLifecycleSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self::new(self.tx.clone(), self.clock.clone()))
    }

    // 出どころは使わない。
    fn begin_talk(&mut self, talk_id: TalkId, _origin: ScriptOrigin, _meta: &TalkMeta) {
        self.talk_id = Some(talk_id);
    }
}

/// 落ちる＝このトークが終わった（最後まで・中断・置き換えのどれでも）。合図を 1 つでも送った
/// 複製だけが、落ちた瞬間の時計の読みつきで `TalkEnded` を 1 回送る（登録の原本と cue の
/// 来なかった複製は何も送らない・`NoUserBreakCueSink` の `Drop` と同じ型）。時刻はフレームに
/// 丸めない。
impl Drop for BalloonLifecycleSink {
    fn drop(&mut self) {
        if self.started {
            self.send(TalkLifecycleSignal::TalkEnded {
                at: self.clock.now(),
            });
        }
    }
}

impl dola::cue::CueSink for BalloonLifecycleSink {
    fn emit(&mut self, cue: TalkCue) {
        // 送出の成否に依らず `started` を立てる——「talk につき 1 回」は受信側の都合ではなく
        // 本 sink の契約であり、切断時に毎 cue 再送するのは無意味なノイズになる。
        if !self.started {
            self.started = true;
            let (at, talk_id) = (cue.fire_time, self.talk_id);
            // 追記の合図は台本の先頭にだけ在る。
            let append = matches!(
                cue.command.as_command_carrier(),
                Some((APPEND_TAG_CARRIER, _))
            );
            self.send(if append {
                TalkLifecycleSignal::TalkAppended { at, talk_id }
            } else {
                TalkLifecycleSignal::TalkStarted { at, talk_id }
            });
        }

        self.pick_balloon_timeout(&cue);

        if matches!(cue.command, CueCommand::Choice { .. }) {
            self.show_choice(cue.fire_time);
        }

        // 待機 cue も duration を運ぶ第一級 cue ゆえ、この式のまま horizon へ算入される。
        let end = cue.fire_time + cue.duration;

        if self.horizon.is_none_or(|horizon| end > horizon) {
            self.horizon = Some(end);
            self.send(TalkLifecycleSignal::DisplayEndAt {
                at: cue.fire_time,
                end,
            });
        }
    }

    fn choice_wait_began(&mut self) {
        self.show_choice(self.clock.now());
    }

    /// 前の起点が在り、このトークの最初の合図より後の置き直しの知らせだけを送る（最初の合図より前は、
    /// 受け手がそのトークの物を何も持っていない）。覚えている最大も同じ決まりで動かす——動かさないと、
    /// 前へ動いた後の合図の終わりが最大を越えないと判定されて送られない。
    fn origin_set(&mut self, notice: OriginNotice) {
        if notice.previous.is_none() || !self.started {
            return;
        }
        self.horizon = self.horizon.map(|horizon| moved_time(&notice, horizon));
        self.send(TalkLifecycleSignal::OriginMoved(notice));
    }
}

#[cfg(test)]
#[path = "talk_lifecycle_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "talk_lifecycle_signals_tests.rs"]
mod signals_tests;

#[cfg(test)]
#[path = "talk_lifecycle_choice_tests.rs"]
mod choice_tests;

#[cfg(test)]
#[path = "talk_lifecycle_origin_tests.rs"]
mod origin_tests;
