//! kanade inbox・shiori 呼出境界の全メッセージ型と運行構成型（`src/msg.rs`）。
//!
//! 本モジュールは kanade アクター inbox（[`KanadeMsg`]）と shiori 呼出境界
//! （[`ShioriMsg`] / [`ShioriCall`] / [`ShioriOutcome`]）、および運行構成
//! （[`KanadeConfig`]）を定義する。すべて `Send + 'static` な所有データのみで
//! 構成される（envelope 規約）。
//!
//! # 依存規律（Allowed Dependencies）
//! 本ファイルが依存するのは `std`・`areka_actor::ReplySender`・`areka_talk` の型・
//! `dola::time` の型・
//! `thiserror`（[`ShioriFailure`] の導出）と、クレート内の語彙
//! （[`crate::change`]・[`crate::online`]・[`crate::status`]・
//! [`crate::sstp`]・[`crate::anchor_input`]・[`crate::request_origin`]・
//! `schedule::resources::ResourceOutcome`）だけである。`areka-shiori-client`（`RequestError` 等）は一切 import しない
//! ——[`ShioriFailure`] は areka-shiori-client 非依存の**再表現**（`String` 保持）であり
//! `RequestError` の re-export ではない。areka-shiori-client 型は `shiori/real.rs` に
//! 封じ込め、この境界型は差し替え可能な mock/real の共通面となる。
//!
//! # GET／NOTIFY の型区別
//! [`ShioriCall`] が GET と NOTIFY を型で区別し、[`ShioriOutcome`] は NOTIFY
//! 完了を [`ShioriOutcome::Notified`] として表す——ここに `Value` を運ぶ経路が
//! 存在しないため、NOTIFY 応答から talk を生成できないことが構造的に保証される。

use crate::change::BootOrigin;
use crate::online::{self, OnlineCounter};
use crate::schedule::resources::ResourceOutcome;
use crate::status::ExecutionStatus;
use dola::{TimeDelta, TimePoint, TimeSpan};

/// Reference つきのリソース 1 件の照会。
pub struct ReferencedResourceQuery {
    pub id: crate::schedule::resource_id::ResourceId,
    /// Reference0 から順（空の文字も位置を保つ）。
    pub references: Vec<String>,
    /// `None` は、答えられる状態でないので SHIORI へ送らなかった。
    pub reply: areka_actor::ReplySender<Option<ResourceOutcome>>,
}

/// close 指示の理由（ukadoc OnClose Ref0 への写像: User→"user"・System→"system"）。
///
/// `User` は終了操作を受けた窓のスコープ番号（本体 0／相方 1）を運び、通常握手の `OnClose` の
/// Ref1／Ref2 へ載る（[`crate::events::on_close`]）。`System` はスコープを持たない。
#[derive(Debug, Clone, Copy)]
pub enum CloseReason {
    User {
        scope: u32,
    },
    System,
    /// 最後の 1 体の「終了」・「すべて終了」（`OnCloseAll`・Ref0＝user を先に送る）。
    UserAll {
        scope: u32,
    },
    /// OS のセッションの終了（`OnCloseAll`・Ref0＝system の通知を先に送る）。
    SystemAll,
}

impl CloseReason {
    /// ukadoc OnClose Ref0 への写像文字列（`User`／`UserAll`→`"user"`・`System`／`SystemAll`→`"system"`）。
    pub fn as_ref_str(self) -> &'static str {
        match self {
            CloseReason::User { .. } | CloseReason::UserAll { .. } => "user",
            CloseReason::System | CloseReason::SystemAll => "system",
        }
    }

    /// 「すべて」の値（`UserAll`・`SystemAll`）か。
    pub fn is_all(self) -> bool {
        matches!(self, CloseReason::UserAll { .. } | CloseReason::SystemAll)
    }

    /// 「すべて」の値を対応する「1 体」の値へ直す（「1 体」の値はそのまま）。
    pub fn one(self) -> CloseReason {
        match self {
            CloseReason::UserAll { scope } => CloseReason::User { scope },
            CloseReason::SystemAll => CloseReason::System,
            r => r,
        }
    }
}

/// kanade の終了系列がどの起因で走ったか（UI へ渡す公開語彙）。
///
/// 運行状態機械が内部に持つ `TermCause`（`schedule/types.rs`・`Unloading{cause}` が運ぶ）の**公開面への
/// 写し**である。内部型をそのまま公開すると運行状態機械の内部（`Phase`／`Action`／`step`）まで
/// 公開面へ引きずり出されるため、5 値だけを持つ独立の enum を置く。
/// 値の対応は 1 対 1 で、写す点は停止通知の投函（`actor_stop.rs`）だけである。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KanadeStopCause {
    /// 終了挨拶が終了指令（`\-`）で終わった正規の終了。
    Quit,
    /// 強制終了（`ForceQuit`・OS シャットダウン・デバッグ）。
    Forced,
    /// `OnClose` が応答なし（204）の無言終了。
    CloseSilent,
    /// 終了挨拶の再生完了待ちが期限を超えた。
    DeadlineExceeded,
    /// SHIORI 呼出失敗・死活異常による終了（失敗の種類と理由を運ぶ）。
    Fault(ShioriFault),
}

/// kanade の終了系列が完了したことの UI への通知。
///
/// `Action::StopSelf` の実行点（[`crate::actor`] から `actor_stop.rs` の投函）で運行の通知の「停止」
/// （[`crate::change::KanadeNotice::Stopped`]）に包んで**非ブロッキングに 1 度だけ**送る。
/// 受け手（UI スレッドの毎フレーム結線）はこれを合図に全ゴースト窓を閉じる。原因を問わず
/// 送る——終了挨拶を終えた正規終了も、期限超過も、強制終了も、窓を閉じる点では同じ扱いである。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KanadeStopped {
    /// 終了系列の起因（記録の語彙・受け手は分岐しない）。
    pub cause: KanadeStopCause,
    /// 切替の相を経て止まったときの切替の中身（それ以外の停止は `None`）。
    pub handoff: Option<crate::change::ChangeHandoff>,
    /// 閉じるきっかけになった台本（`OnClose` の返した台本か `\-` を含む台本。強制・失敗・無ければ `None`）。
    pub closing_script: Option<String>,
}

/// マウス入力（UI 配線層 → kanade の境界メッセージ）。
///
/// UI 配線層が collision resolver の `HitRegion { scope, region, surface_point }` を destructure して
/// 詰める値オブジェクト（同一性なし）。kanade は `region` を意味解釈せず不透明転写する
/// （[[areka-surface-args-opaque-string-downstream-resolve]] と同精神）。
///
/// # 座標空間
///
/// `x`/`y` は **縮約後のサーフェス px**（作者定義の合成座標系）であり、`region` が解決された空間と
/// **同一**である（同じ判定 1 回から生まれた対）。窓 client 物理 px ではない——÷k（実適用の表示
/// スケール）は `areka-emo-present` の `EmoPresenter::hit_region_client` ただ 1 箇所が吸収し、UI 配線層は
/// その結果 `HitRegion::surface_point` をそのまま本型へ詰める。**kanade は受け取った値を無変換で
/// Reference0/1 へ転写するだけ**であり、縮約の式も k も持たない。
///
/// 座標契約の正本（受領空間・吸収点・配信空間・shell 窓限定の旨）は `areka_runtime::hit_region`
/// モジュール冒頭 doc である。なお正典（ukadoc）の `OnMouseMove`
/// Reference0/1 は「ローカル座標」としか規定しておらず空間を定義していない（SSP は k=1.0 恒等ゆえ
/// 二義性が生じない）ため、サーフェス px を採ることは **areka 側の裁定**である。k=1.0 では
/// 縮約が恒等ゆえ従前の配信値と完全に一致する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MouseInput {
    /// 対象スコープ（本体 0／相方 1・Ref3 へ転写）。
    pub scope: u32,
    /// ローカル x 座標（Ref0・縮約後サーフェス px・型 doc「座標空間」節を参照）。
    pub x: i64,
    /// ローカル y 座標（Ref1・同上）。
    pub y: i64,
    /// 当たり判定名（Ref4・不透明転写・`None`＝判定外）。
    pub region: Option<String>,
    /// イベント種別（移動・ダブルクリック・ドラッグ・ボタンの解放・ホイール・出入りの 7 種）。
    pub kind: MouseEventKind,
}

/// マウスイベント種別（7 種・OnMouseMove／OnMouseDoubleClick／OnMouseDragStart／OnMouseDragEnd／
/// OnMouseUp 系／OnMouseWheel／OnMouseEnter 系に対応）。
///
/// ドラッグの 2 つはボタンも取り消しの印も持たない: 窓のドラッグは左ボタンでだけ始まり Ref5 は
/// 常に "0"、取り消しを区別する値は Reference に足さない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEventKind {
    /// マウス移動（OnMouseMove・Ref5 は常に "0"）。
    Move,
    /// ダブルクリック（OnMouseDoubleClick・Ref5 は左右で分岐）。
    DoubleClick { button: MouseButton },
    /// ドラッグの開始（OnMouseDragStart）。x／y は押した位置。
    DragStart,
    /// ドラッグの終了（OnMouseDragEnd）。x／y は終わった位置（取り消しは押した位置）。
    DragEnd,
    /// クリックにすると入力の層が決めたボタンの解放（OnMouseUp／OnMouseUpEx から始まる段の列）。
    /// `second_of_double`＝ダブルクリックとして届いた押下の解放（1 段目の系だけを送る）。
    ButtonUp {
        button: ClickButton,
        second_of_double: bool,
    },
    /// 縦のホイール（OnMouseWheel）。足し合わせた回転量（1 目盛り 120・上が正）。0 は来ない
    /// （入力の層が捨てる）。
    Wheel { delta: i32 },
    /// 当たり判定・窓の出入り・止まり（OnMouseEnter／Leave／EnterAll／LeaveAll／Hover）。
    Hover(HoverEdge),
}

/// クリックのボタン（Ref5 の 5 通り）。[`MouseButton`]（左右だけ・ダブルクリック用）とは分ける。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClickButton {
    Left,
    Right,
    Middle,
    XButton1,
    XButton2,
}

/// 出入り・止まりの 5 語（OnMouseEnter／OnMouseLeave／OnMouseEnterAll／OnMouseLeaveAll／OnMouseHover）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverEdge {
    Enter,
    Leave,
    EnterAll,
    LeaveAll,
    /// 当たり判定の上でポインターが止まった（OnMouseHover）。
    Rest,
}

/// マウスボタン識別（Ref5: 左 "0"／右 "1"）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

/// 選択確定入力（UI 配線層 → kanade の境界メッセージ・[`MouseInput`] と同型の値オブジェクト）。
///
/// UI 配線層が選択確定通知を destructure して詰める値オブジェクト（同一性なし）。kanade は
/// `id` / `label` / `references` を意味解釈せず**不透明転写**する（
/// [[areka-surface-args-opaque-string-downstream-resolve]] と同精神）。参照列は記述順を保存する。
///
/// # `scope` の用途限定
/// `scope` は**検証・ログにのみ**用い、SHIORI の Reference には載せない。M1 の talk は単一 slot
/// ゆえ解決対象を特定する実需はないが、将来の per-scope 化のシームとして搬送のみ維持する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceInput {
    /// 選択肢 ID（不透明・`On` 始まりならその名の任意名イベントを指す）。
    pub id: String,
    /// 表示ラベル（不透明・`OnChoiceSelectEx` Ref0 へ転写される）。
    pub label: String,
    /// 発生元 scope（本体 0／相方 1）。検証・ログのみ・Reference 非搬送。
    pub scope: u32,
    /// 付随参照列（不透明・記述順を保存）。
    pub references: Vec<String>,
}

/// kanade アクター inbox（inbox 規約: 1 アクター 1 enum）。
/// shiori 応答は inbox を経由しない（oneshot 往復）ため variant を持たない＝
/// 外部から偽の SHIORI 応答を注入できない構造。
pub enum KanadeMsg {
    /// boot 運行の開始指示（Idle 以外では warn!＋無視）。
    Boot,
    /// 1 秒相当の Tick（時刻同梱）。pump 駆動と close 期限判定を兼ねる。
    Tick { now: TimePoint },
    /// 選択待ちの期限の知らせ。刻み役が選択待ちの期限で 1 回だけ送る。`Tick` と違い
    /// OnSecondChange を出さない（`last_now` も pump も動かさない）。
    ChoiceTimeoutDue { now: TimePoint },
    /// sakura（mock sink 含む）からの再生完了通知。
    TalkDone(areka_talk::TalkDone),
    /// パラレルの 1 本の流れの終わりの通知（区間では届かない）。
    ParallelDone(areka_talk::ParallelDone),
    /// 通常 close 指示（OnClose 握手を開始・終了権限は SHIORI 側）。
    CloseRequest { reason: CloseReason },
    /// 強制終了指示（OS シャットダウン・デバッグ）。quit ゲートを迂回し終了系列へ直行。
    ForceQuit { reason: CloseReason },
    /// SHIORI 死活の報告（shiori/real.rs が送る）。種類は型で運ぶ（理由の綴りで判別しない）。
    ShioriDown {
        kind: ShioriDownKind,
        reason: String,
    },
    /// マウス入力（[`MouseEventKind`] の 7 種）。Steady でのみ受理され、他フェーズでは安全に
    /// 無視される（横断ルーティングは schedule 層）。additive 増分。
    Mouse(MouseInput),
    /// 停止規約の Close（即時停止・非常口。正規終了は運行表経由）。
    Close,
    /// 選択確定（UI 配線層 → kanade）。additive 増分。
    Choice(ChoiceInput),
    /// アンカーの選択（UI 配線層 → kanade）。定常でだけ受理し、選択待ちの帳簿とは照合しない。
    Anchor(crate::anchor_input::AnchorInput),
    /// 選択待ち成立の通知（talk → dispatcher → kanade）。additive 増分。
    ///
    /// 真実源は再生層（duration 権威直結）で、表示の終わりは刻みと同じ物差しの時刻で届く
    /// （時間基準を新設しない）。deadline 写像（`timeout_directive` の 3 値語彙 → 期限）は
    /// kanade の領分であり、この境界では行わない。
    ChoiceWaiting {
        /// 選択待ちに入った talk（stale ガード用）。
        talk_id: areka_talk::TalkId,
        /// 候補選択肢 ID 列（照合用・表示順を保存する）。
        choice_ids: Vec<String>,
        /// トーク表示完了の時刻（刻みと同じ物差し）。
        display_end: TimePoint,
        /// バリアのタイムアウト指令（3 値語彙）。`None`＝未指定（既定値へ委譲）・
        /// `Some(d <= 0)`＝無効化・`Some(d > 0)`＝明示の長さ指定。写像は kanade。
        timeout_directive: Option<TimeDelta>,
    },
    /// 利用者の中断（バルーンの左ダブルクリック・UI 配線層 → kanade）。additive 増分。
    ///
    /// `scope` は「どのバルーンで起きたか」を運ぶだけで、受理の判断には使わない。
    /// 止めるのは再生中のトークが `talk_id` と食い違わないときだけ（`None` は今のトークを止める）。
    UserBreak {
        /// ダブルクリックされたバルーンのスコープ番号。
        scope: u32,
        /// 押されたバルーンに出ていた台詞のトーク（表示の側が観測できなければ `None`）。
        talk_id: Option<areka_talk::TalkId>,
    },
    /// SHIORI リソースの複数件照会（UI → kanade）。additive 増分。
    ///
    /// 状態機械を経ず殻がその場で答える（`actor_resources`）。応答は `ids` と同じ順・同じ長さで
    /// 1 回だけ返る。会話できる状態でなければ SHIORI へ送らず全件 `NoContent`。
    ResourceQuery {
        /// 照会するリソース ID の列（許可表の要素・許可外はその id だけ `Failed`）。
        ids: Vec<crate::schedule::resource_id::ResourceId>,
        /// 返信端（oneshot・[`ShioriMsg::Request`] と同じ envelope 規約）。
        reply: areka_actor::ReplySender<
            Vec<(crate::schedule::resource_id::ResourceId, ResourceOutcome)>,
        >,
    },
    /// Reference つきのリソース 1 件の照会（UI → kanade）。状態機械を経ず殻がその場で答える。
    ReferencedResourceQuery(ReferencedResourceQuery),
    /// ゴーストの切替の要求（UI → kanade）。名前の突き合わせは UI 側で済んでいる。
    /// 受理しなかったときは運行の通知で「切替の中止（受理しなかった）」が返る。
    ChangeGhost(crate::change::ChangeRequest),
    /// 汎用の通知の入口（UI → kanade）。許可表にあるイベントを渡した Reference 列のまま送る。
    /// 定常でだけ送り、許可表に無い・定常以外は `warn!` で捨てる（待ち行列に積まない）。
    RaiseEvent {
        /// イベント名（許可表 `ALLOWED_EVENT_IDS` の要素）。
        id: String,
        /// Ref0〜Ref n（欠番は空文字列・詰めない）。
        references: Vec<String>,
        /// GET か NOTIFY か。
        method: crate::change::ShioriMethod,
        /// 結果の返信端（要らなければ None）。`Some` なら、その依頼の処理を済ませてから
        /// ちょうど 1 回返す（kanade が止まって落ちれば送り手には `ReplyError::Dropped`）。
        reply: Option<areka_actor::ReplySender<crate::change::RaiseOutcome>>,
    },
    /// 台詞の切れ目の口（UI → kanade）。切れ目に達した／達しないと決まった時点で、結果を
    /// `reply` へちょうど 1 回返す（kanade が止まって落ちれば受け手には `ReplyError::Dropped`）。
    /// 見張るのは高々 1 つで、見張りの最中に次の依頼が来たら古い返信端は捨てる。
    AwaitTalkGap {
        /// 先に送る印のイベント（要らなければ None）。
        raise: Option<crate::change::GapRaise>,
        /// 結果の返信端。
        reply: areka_actor::ReplySender<crate::change::TalkGap>,
    },
    /// 外から届いた実行状態の知らせ（UI → kanade）。状態の写しを更新するだけで運行は変えない。
    ExecutionState(crate::status::ExecutionStateUpdate),
    /// 今の実行の状態の問い合わせ（UI → kanade）。additive 増分。状態機械を経ず殻がその場で答える。
    /// 返るのは、この知らせを処理した時点で SHIORI への要求に載せる `Status` と同じ集合と、
    /// 台本が忙しいか。
    StatusQuery {
        /// 返信端（1 回だけ・`ResourceQuery` と同じ規約）。
        reply: areka_actor::ReplySender<crate::status_query::StatusQueryReply>,
    },
    /// 時間切れでバルーンを隠した知らせ（表示の側の可視性の相 → kanade）。additive 増分。
    ///
    /// 殻は `Input::BalloonTimeout` へそのまま写し、送るかどうかは運行表がトークの番号の照合で決める。
    BalloonTimeout {
        /// 時間切れで隠れたバルーンに出ていたトークの番号（表示の側が再生の開始で受けた番号）。
        talk_id: areka_talk::TalkId,
    },
    /// 外からの台本（Owned SSTP の SEND 相当）。普段の状態なら新しいトークとして再生し、
    /// 処理の後に結果をちょうど 1 回返す（kanade が落ちれば受け手には `ReplyError::Dropped`）。
    SstpSend {
        script: String,
        /// 呼び手の strict（真・偽・省略）。始めたトークの番号と結んで運行状態に控える。
        strict: Option<bool>,
        reply: areka_actor::ReplySender<crate::sstp::SstpSendOutcome>,
    },
    /// 外から頼まれた任意の名前のイベント（SSTP NOTIFY の Event 相当・GET）。許可の表を通さない。
    /// 名前と Reference は呼び手が `sstp::validate_notify` で検査しておく（運行表の腕も同じ検査をもう一度行い、破れていれば送らない）。
    SstpNotify {
        event: String,
        references: Vec<String>,
        strict: Option<bool>,
        reply: areka_actor::ReplySender<crate::sstp::SstpNotifyOutcome>,
    },
    /// 組を添えて外から頼まれたイベント（MCP の `query_shiori`・GET）。許可の表を通さない。
    SstpQuery(SstpQuery),
    /// SHIORI からの post（返信端なし）。殻は入力へ写すだけで返事を送らない。
    HostPost(crate::host_post::HostPost),
    /// `\![get,property]` の返しのイベント（台本のスレッド → kanade）。定常でだけ送る。
    /// 名前と Reference は運行表の腕が `sstp::validate_notify` で検査し、破れていれば送らない。
    PropertyEvent {
        /// 逐語のイベント名（`On` で始まらなくてよい）。
        id: String,
        /// 値の列（欠番は空文字列・詰めない）。
        references: Vec<String>,
    },
    /// 台本が名前を書いたイベント（台本のスレッド → kanade・返信端なし）。
    ScriptRaise(ScriptRaise),
    /// 他のゴーストから届いたイベント（UI のスレッド → kanade）。結果は返信端へ 1 回返す。
    OtherGhostEvent(crate::other_ghost::OtherGhostEvent),
    /// ID つきの移動が終わった知らせ（UI → kanade）。
    MoveFinished(MoveFinished),
}

/// 組を添えて外から頼まれたイベントの頼み（応答の事実と台本を 1 つの返事で返す）。
///
/// 名前と Reference は呼び手が `sstp::validate_notify` で検査しておく（`KanadeMsg::SstpNotify` と同じ）。
pub struct SstpQuery {
    pub event: String,
    pub references: Vec<String>,
    /// 要求に付ける組（空でもよい）。
    pub pass_thru: crate::pass_thru::PassThru,
    pub reply: areka_actor::ReplySender<crate::sstp::SstpQueryOutcome>,
}

/// 移動の終わり方（`OnMoveComplete` の Reference2 の `complete`／`canceled`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveResult {
    Complete,
    Canceled,
}

/// 移動の終わりの知らせの中身（`OnMoveComplete` の Reference の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveCompleteNotice {
    /// `--event=` に書いた ID。
    pub id: String,
    pub scope: u32,
    pub result: MoveResult,
    /// 窓の左上（物理の座標）。窓が無ければ `None`。
    pub position: Option<(i32, i32)>,
    /// 始まりに決めた行き先から実際の位置を引いた残り。窓が無ければ `None`。
    pub remaining: Option<(i32, i32)>,
    /// 合図の発火時刻から終わった時刻までのミリ秒（切り捨て）。
    pub elapsed_ms: u64,
}

impl MoveCompleteNotice {
    /// 送るイベントの名前: ID が `On` で始まればその ID、ほかは `OnMoveComplete`。
    pub fn event_name(&self) -> &str {
        if crate::schedule::events::is_allowed_choice_event(&self.id) {
            &self.id
        } else {
            MOVE_COMPLETE_EVENT
        }
    }
}

/// 移動の終わりの知らせの既定の名前。
pub const MOVE_COMPLETE_EVENT: &str = "OnMoveComplete";

/// 移動が終わった知らせ（運んだ流れ・知らせの中身・区切りを解く取っ手）。
///
/// `release` が無いのは区切りを置かない移動（非同期の移動）。取っ手は落としても区切りを解かないので、
/// 受けた kanade が送った後（送らなかったときも）に必ず解く。
#[derive(Debug)]
pub struct MoveFinished {
    pub flow: Option<areka_talk::FlowId>,
    pub notice: MoveCompleteNotice,
    pub release: Option<areka_talk::ReleaseHandle>,
}

/// 台本が名前を書いたイベントの頼み（`\![raise]`・`\![notify]`）。
///
/// 送るか（相・保留・置き換え）は運行表が決める。名前と Reference は運行表でも検査し直す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptRaise {
    /// 逐語のイベント名（`On` で始まらなくてよい）。
    pub id: String,
    /// 値の列（空の引数も 1 つ・詰めない）。
    pub references: Vec<String>,
    pub method: crate::change::ShioriMethod,
    /// 台本を流していたトークの番号（置き換えられていたら送らない）。
    pub talk_id: areka_talk::TalkId,
    /// 台本の安全度（外からと扱う台本なら `External`）。
    pub level: areka_talk::SecurityLevel,
}

/// shiori アクター inbox（real／mock が同一型を受ける＝差し替え面）。
/// envelope 規約どおり返信端（oneshot）を同梱する。受信側は 1 度だけ応答を送る。
pub enum ShioriMsg {
    /// GET／NOTIFY の 1 呼出。
    Request {
        call: ShioriCall,
        reply: areka_actor::ReplySender<ShioriOutcome>,
    },
    /// 正規終了経路（unload）の起動。完了で `Unloaded`（失敗は `Failed`）を返す。
    Unload {
        reply: areka_actor::ReplySender<ShioriOutcome>,
    },
    /// 停止規約の Close（即時停止）。
    Close,
}

/// 送出イベント ID（出所カテゴリを型で保持）。
///
/// SHIORI へ渡る文字列表現（wire 形）は [`EventId::as_str`]（と同値の [`std::fmt::Display`]）
/// のみが与え、出所カテゴリによって変わらない——カテゴリは egress チョークポイントが
/// **出所別の受理規則**を適用するためだけに存在する。
///
/// - [`EventId::Static`]: スケジューラ起源の固定 ID。`schedule/events.rs`／`schedule/resources.rs`
///   の構築関数のみが構成し、固定表（`ALLOWED_EVENT_IDS`／`ALLOWED_RESOURCE_IDS`）で検証される。
/// - [`EventId::Choice`]: 選択起源の任意名イベント（`\q` と `\_a` の `On` 始まり ID）。ゴースト作者が
///   書いた名前を逐語で運ぶ（事前の固定登録を要さない）。
///
/// # 不変条件
/// [`EventId::Choice`] を構成するのは `schedule::events::on_choice_named` だけである（`On` 始まり
/// 保証の発生源を 1 点に閉じる）。スケジューラ起源の経路が `Choice` を作ることはない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventId {
    /// スケジューラ起源の固定 ID（構築関数のみが構成・固定表で検証）。
    Static(&'static str),
    /// 作者が ID に書いた任意の名前（選択肢・アンカー）のイベント（逐語・カテゴリ規則で検証）。
    Choice(String),
    /// 外から頼まれた任意の名前と、頼んだ者の出どころ（`schedule::events::sstp_notify` だけが作る・逐語）。
    Sstp(String, crate::request_origin::RequestOrigin),
    /// 翻訳の要求（`OnTranslate`）。元の要求の出どころを抱える（`schedule::events` の
    /// `on_translate`・`on_translate_sstp` だけが作る）。受理の判定・欠番の印・記録の名札は
    /// `Static("OnTranslate")` と同じに扱う。
    Translate(crate::request_origin::RequestOrigin),
    /// `\![get,property]` の返しのイベント（`schedule::events::property_event` だけが作る・逐語）。
    Property(String),
    /// 台本が名前を書いたイベントと台本の安全度（`schedule::script_raise` だけが作る・逐語）。
    ScriptRaise(String, areka_talk::SecurityLevel),
    /// post の完了の知らせ（`OnHostComplete`）。`ID` の直後に書く追加のヘッダ（名前と値）を運ぶ。
    HostComplete(Vec<(String, String)>),
    /// 番号つきの資源名（`schedule::resource_id` の構築関数だけが作る）。
    NumberedResource(crate::schedule::resource_id::NumberedResource),
    /// 他のゴーストから届いたイベント（名前は逐語・許可表を引かない）。
    OtherGhost(crate::other_ghost::OtherGhostId),
    /// 移動の終わりの知らせ（`OnMoveComplete` か `On` で始まる ID・`schedule::move_complete` だけが作る・逐語）。
    MoveComplete(String),
    /// 外から頼まれた、運ぶ見出しの組つきのイベント（名前は逐語）。
    PassThru(crate::pass_thru::PassThruId),
}

impl EventId {
    /// wire 形（SHIORI へ渡る文字列）を返す。出所カテゴリで表現は変わらない。
    pub fn as_str(&self) -> &str {
        match self {
            EventId::Static(id) => id,
            EventId::Choice(name) => name.as_str(),
            EventId::Sstp(name, _) => name.as_str(),
            EventId::Translate(_) => "OnTranslate",
            EventId::Property(name) => name.as_str(),
            EventId::ScriptRaise(name, _) => name.as_str(),
            EventId::HostComplete(_) => crate::host_post::COMPLETE_EVENT,
            EventId::NumberedResource(numbered) => numbered.as_str(),
            EventId::OtherGhost(id) => id.name.as_str(),
            EventId::MoveComplete(name) => name.as_str(),
            EventId::PassThru(id) => id.name.as_str(),
        }
    }

    /// `ID` の直後に書く追加のヘッダ（[`EventId::HostComplete`] と [`EventId::PassThru`] のほかは空）。
    pub fn extra_headers(&self) -> &[(String, String)] {
        match self {
            EventId::HostComplete(extra) => extra,
            EventId::PassThru(id) => id.pass_thru.headers(),
            _ => &[],
        }
    }
}

impl std::fmt::Display for EventId {
    /// [`EventId::as_str`] と同一の逐語表現（wire 形）を書き出す。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// GET と NOTIFY の別を境界越しに保持する。
///
/// `status` は全構築点が明示する共通ヘッダ（`Status` 実行状態集合の送出値）である。
/// 構築点が Status を忘れられない構造（events.rs の各構築関数が snapshot から自ら導出する）
/// にすることで、Ref3 と `Status` の不整合を発生源で排除する。
///
/// `id` は出所カテゴリを型で保持する [`EventId`]。SHIORI へ渡る文字列は
/// [`EventId::as_str`] が与える逐語表現のみで、カテゴリは送出可否の判定にのみ用いる。
pub enum ShioriCall {
    Get {
        id: EventId,
        references: Vec<String>,
        status: ExecutionStatus,
    },
    Notify {
        id: EventId,
        references: Vec<String>,
        status: ExecutionStatus,
    },
}

/// shiori 呼出の結果（NOTIFY は Value を運べない＝talk 非生成の構造的保証）。
pub enum ShioriOutcome {
    /// GET 200: Value（スクリプト文字列・不透明）と、応答から導いた実効のセキュリティレベル。
    Value(String, areka_talk::SecurityLevel),
    /// GET 204: Value なし。
    NoContent,
    /// NOTIFY 完了（応答は破棄済み）。
    Notified,
    /// Unload 完了。
    Unloaded,
    /// 呼出失敗（区別語彙保持）。
    Failed(ShioriFailure),
}

impl ShioriOutcome {
    /// 記録に載せる答えの種類の 1 語（台本の中身は載せない）。
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Value(..) => "value",
            Self::NoContent => "no_content",
            Self::Notified => "notified",
            Self::Unloaded => "unloaded",
            Self::Failed(_) => "failed",
        }
    }
}

/// 呼出失敗の区別語彙（areka-shiori-client 非依存の再表現・thiserror）。
///
/// 既存4語彙（`Handshake`／`Timeout`／`Ipc`／`Shiori`）は輸送路の失敗を表す。shiori 側
/// （`shiori/real.rs`: `RequestError` の境界写像 `map_error` と、接続・応答の失敗）と、actor の
/// 送受の失敗（`actor.rs`: SHIORI への通路の切断・応答の喪失＝`Ipc`）で構成される。`Internal` は
/// これらの経路から**決して生成されない**——kanade 内部で検出した内部規律違反（許可集合外 ID の送出企図等）に
/// 対してのみ kanade 自身が構成する。
#[derive(Debug, thiserror::Error)]
pub enum ShioriFailure {
    /// 接続確立失敗。
    #[error("shiori handshake failure: {0}")]
    Handshake(String),
    /// タイムアウト。
    #[error("shiori request timeout: {0}")]
    Timeout(String),
    /// helper 死活の一態様。
    #[error("shiori ipc failure: {0}")]
    Ipc(String),
    /// SHIORI エラー（状態の番号を持たないもの）。
    #[error("shiori error response: {0}")]
    Shiori(String),
    /// 状態の番号つきの SHIORI のエラー応答（400・500 と、値を使わない `ErrorLevel` つきなど）。
    #[error("shiori error response: {detail}")]
    Status { status: u16, detail: String },
    /// kanade 内部規律違反（境界写像では生成されない・kanade 内部でのみ構成）。
    #[error("kanade internal violation: {0}")]
    Internal(String),
}

/// SHIORI が動かなくなったときの失敗の種類（5 値・記録の語彙）。
///
/// 利用者へ見せる平易な文面は持たない（文面は areka 側の告知が決める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShioriFaultKind {
    /// 接続できなかった。
    ConnectFailed,
    /// 応答が期限内に返らなかった。
    Timeout,
    /// 通信が切れた。
    Disconnected,
    /// areka 側の内部の失敗。
    Internal,
    /// 原因不明（停止の原因を控えられなかった）。
    Unknown,
}

/// 失敗の種類と理由の一行（値オブジェクト）。
///
/// `reason` は対応する `error!` の記録と同じ文言（呼出失敗は `Display`、死活報告は理由そのもの）。
/// 種類への写しはこの型の関連関数だけが持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShioriFault {
    pub kind: ShioriFaultKind,
    pub reason: String,
}

/// 死活報告の種類（2 値・理由の綴りで判別しないための型）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShioriDownKind {
    /// helper へ接続できなかった。
    ConnectFailed,
    /// helper が終了した。
    HelperExited,
}

impl ShioriFault {
    /// 呼出失敗から種類と理由へ写す（wildcard なし）。
    pub fn from_failure(failure: &ShioriFailure) -> ShioriFault {
        let kind = match failure {
            ShioriFailure::Handshake(_) => ShioriFaultKind::ConnectFailed,
            ShioriFailure::Timeout(_) => ShioriFaultKind::Timeout,
            ShioriFailure::Ipc(_) => ShioriFaultKind::Disconnected,
            // エラー応答は送出点で「返事なし」へ写すので、ここへは届かない契約。
            // 届いたら契約が破れているので、内部の失敗として記録に残す。
            ShioriFailure::Shiori(_) | ShioriFailure::Status { .. } => ShioriFaultKind::Internal,
            ShioriFailure::Internal(_) => ShioriFaultKind::Internal,
        };
        ShioriFault {
            kind,
            reason: failure.to_string(),
        }
    }

    /// 死活報告から種類と理由へ写す（理由はそのまま運ぶ）。
    pub fn from_down(kind: ShioriDownKind, reason: String) -> ShioriFault {
        let kind = match kind {
            ShioriDownKind::ConnectFailed => ShioriFaultKind::ConnectFailed,
            ShioriDownKind::HelperExited => ShioriFaultKind::Disconnected,
        };
        ShioriFault { kind, reason }
    }

    /// 停止の原因を控えられなかったときの値。
    pub fn unknown() -> ShioriFault {
        ShioriFault {
            kind: ShioriFaultKind::Unknown,
            reason: "stop cause unknown".to_string(),
        }
    }
}

/// 運行構成（結線側が供給。既定値は [`KanadeConfig::new`] で提供）。
pub struct KanadeConfig {
    /// OnBoot Ref0（package-mount 由来・ハーネスは "master"）。
    pub shell_name: String,
    /// basewareversion Ref0。
    pub baseware_version: String,
    /// basewareversion Ref1（既定 "areka"）。
    pub baseware_name: String,
    /// close talk 再生完了待ち上限（既定 30 秒・DD 表参照）。
    pub close_talk_deadline: TimeSpan,
    /// 初回起動ゲート（既定 true＝現行挙動不変・値源は ghost boot の BootCount 存在判定）。
    pub first_boot: bool,
    /// OnFirstBoot Reference0 に渡す永続 vanish 回数（既定 0）。
    pub vanish_count: u32,
    /// 選択肢タイムアウト既定値（既定 30 秒）。
    ///
    /// バリアの `timeout_directive` が `None`（未指定）のときに委譲される単一の既定値。
    /// 正典（ukadoc）は数値を規定していないため areka 裁量で定め、対応表へ記録する。
    pub choice_timeout_default: TimeSpan,
    /// 起動の由来（既定 `Plain`＝ふつうの起動）。起動の根と `OnBoot` の Ref6/7 を決める。
    pub boot_origin: BootOrigin,
    /// シェルのフォルダ名（`OnGhostChanged` の Ref7・既定は `shell_name` の写し）。
    pub shell_folder: String,
    /// 殻が毎メッセージ読む通信中の数（既定 `&online::PROCESS`・テストは関数内の `static` へ差し替える）。
    pub online: &'static OnlineCounter,
    /// script 種別の記録の名（`get_active_ghost_list` と同じ値）。既定は空文字。結線は
    /// `areka-ghost` の `resolve_kanade_config` が入れる。
    pub ghost_name: String,
    /// 実行するゴーストの置き場（既定 `None`。結線は `areka-ghost` の `resolve_kanade_config` が入れる）。
    pub ghost_place: Option<areka_talk::GhostPlace>,
    /// 選択待ちの期限で 1 回だけ起こしてもらう頼みの線（既定 `None`）。`Some` なら殻が期限の
    /// 時刻を送り、刻み役がその時刻に [`KanadeMsg::ChoiceTimeoutDue`] を返す。`None` なら毎秒の
    /// `Tick` が期限を拾う。結線は `areka-ghost` の runtime が刻み役の本物のときだけ入れる。
    pub choice_wake: Option<std::sync::mpsc::Sender<TimePoint>>,
    /// 起動の記録の書き手（既定 `None`＝書かない）。殻が [`BootRecordSink`] を同期に 1 回呼ぶ。
    pub boot_record: Option<BootRecordSink>,
    /// 追記の台本の頭を読む関数（既定は常に `None`＝選択肢の待ちを引き継がない）。
    pub read_append: fn(&str) -> Option<areka_talk::AppendHead>,
}

/// 起動の記録の書き手（初回起動の挨拶が終わった時点に、殻が kanade の糸で呼ぶ）。
pub type BootRecordSink = Box<dyn Fn() + Send>;

impl KanadeConfig {
    /// 既定値つき構成を生成する。
    ///
    /// `baseware_name` は `"areka"`・`close_talk_deadline` は 30 秒（DD 表）・
    /// `choice_timeout_default` は 30 秒。
    /// `shell_name` / `baseware_version` は結線側固有ゆえ引数で受ける。
    pub fn new(shell_name: impl Into<String>, baseware_version: impl Into<String>) -> Self {
        let shell_name = shell_name.into();
        KanadeConfig {
            shell_folder: shell_name.clone(),
            shell_name,
            baseware_version: baseware_version.into(),
            baseware_name: "areka".to_string(),
            close_talk_deadline: TimeSpan::from_millis(30_000),
            first_boot: true,
            vanish_count: 0,
            choice_timeout_default: TimeSpan::from_millis(30_000),
            boot_origin: BootOrigin::Plain,
            online: &online::PROCESS,
            ghost_name: String::new(),
            ghost_place: None,
            choice_wake: None,
            boot_record: None,
            read_append: |_| None,
        }
    }
}

#[cfg(test)]
#[path = "msg_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "msg_fault_tests.rs"]
mod fault_tests;
