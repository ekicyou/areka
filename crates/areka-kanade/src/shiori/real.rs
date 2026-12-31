//! real shiori アクター: 既存 SHIORI 出口 API
//! （`areka-shiori-client` の [`Shiori3Client`]）を専有スレッドで包む。
//!
//! **本ファイルは areka-kanade 内で areka-shiori-client 型（[`Shiori3Client`] / [`RequestError`] /
//! [`ParentMessageWindow`] / [`HelperLifecycle`]）を import してよい唯一の場所である**。
//! 呼出結果と区別失敗語彙は既存 API の戻り値をそのまま機械的に
//! 写像して [`ShioriOutcome`] へ載せる（status 判定・区別語彙の再実装をしない）。
//!
//! # 構造（backend 抽象）
//!
//! `ShioriMsg` の dispatch／写像ロジックは backend 抽象（[`ShioriBackend`]）越しに書かれ、
//! [`run_shiori_loop`] が唯一の受信ループとして所有する。本番は [`ShioriConnection`]（実
//! `Shiori3Client`／`HelperLifecycle` を呼ぶ）を、テストはスクリプト化した fake backend を
//! **同一の runner**へ結線する——mapping と往復は本番と同一コードパス上で検証される
//! （実 32bit helper を要さない）。backend は窓所有スレッド上でのみ生きるため `Send` を
//! 要求しない（`spawn_shiori_actor` の connect closure が返す `Box<dyn ShioriBackend>` が
//! 純 x64 の偽装注入シームになる）。
//!
//! アクター境界の受理規約（envelope・停止・on_down の寿命）は親モジュール
//! [`crate::shiori`] の rustdoc に記す。

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use areka_actor::{ActorHandle, spawn_actor};
use areka_shiori_client::pass_thru::has_prefix;
use areka_shiori_client::{
    CarriedReply, CharsetNegotiator, ExitKind, HelperLifecycle, HelperStatus, HostInbox,
    ParentMessageWindow, RequestError, RequestHeaders, Shiori3Client, ShioriError, ShioriVersion,
    ShutdownError, ValueReply,
};

use super::probe::{ShioriBusy, ShioriProbe, ShioriUnblock};
use crate::msg::{
    EventId, KanadeMsg, ShioriCall, ShioriDownKind, ShioriFailure, ShioriMsg, ShioriOutcome,
};
use crate::pass_thru::{AnswerFacts, PassThru};
use crate::request_origin::{OriginWire, RequestOrigin, read_response_level};
use crate::schedule::resources::is_allowed_resource_id;

/// Reference の欠番の印（線の層の定義をクレートの中だけの名前として出す）。areka-shiori-client の名前を運行表
/// （`schedule/events.rs`）と kanade の殻（`actor.rs`）が直接 import しないためである（`OnTranslate` の Reference1）。
pub(crate) use areka_shiori_client::shiori3::ABSENT_REFERENCE;

/// 接続済み SHIORI 一式（`!Send` 資材はスレッド内で connect が生成する）。
///
/// `window`（[`ParentMessageWindow`]・`!Send`）と `helper`（[`HelperLifecycle`]）を所有し、
/// アクタースレッド終了時（Close／全 Sender drop）の drop で RAII teardown される。
/// # 文字コードの交渉状態
/// [`CharsetNegotiator`] は**接続の持ち物**である。[`Shiori3Client`] は 1 往復ごとに作り捨て
/// られるため、そちらに置くと採用結果がイベントをまたいで保たれない。接続 1 つ（＝SHIORI の
/// load から unload まで）につき交渉状態は 1 つで、応答待ちのイベント（GET）と片道のイベント
/// （NOTIFY）が同じものを共有する。初期値の決定は結線層（`areka-ghost` の `shiori_wiring`）が
/// 行い、本層は**規則を持たない**（受け取って持ち、結線へ貸すだけ）。
pub struct ShioriConnection {
    /// HELLO ハンドシェイク済みの親メッセージ窓（`Shiori3Client` が借用する送信経路）。
    pub window: ParentMessageWindow,
    /// helper ライフサイクル監視の器（正規 clean shutdown／死活監視を担う）。
    pub helper: HelperLifecycle,
    /// 文字コードの交渉状態（接続と同寿命・GET/NOTIFY 共通）。
    pub negotiator: CharsetNegotiator,
    /// 読み込みの直後に結線が確かめて決めた SHIORI の版（接続と同寿命・要求のたびに確かめ
    /// 直さない）。読み直しは新しい接続を作るので前の版は残らない。
    pub version: ShioriVersion,
    /// SHIORI からの札の受信窓（宣言順の drop で最後に落ちる＝他の持ち物より長生きする。置き換えるときは最後尾を守る）。
    pub host_inbox: Option<HostInbox>,
}

/// `ShioriMsg` dispatch の背後にある呼出面（本番＝[`ShioriConnection`]・テスト＝scripted fake）。
///
/// 窓所有スレッド上でのみ生きるため `Send` を要求しない（thread-local）。呼出ごとに
/// sticky 状態（helper 死活キャッシュ）を更新し得るため各メソッドは `&mut self` を取る。
pub trait ShioriBackend {
    /// 応答を要するイベント（GET）。`Ok(Some)`＝Value・`Ok(None)`＝204・`Err`＝失敗。
    ///
    /// `status` は `ExecutionStatus::render()` 済みの wire 値（`None`＝`Status` ヘッダ行なし）。
    /// 語彙は kanade が所有し、backend は解釈せず areka-shiori-client へそのまま転記する。
    fn get(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<Option<String>, RequestError>;
    /// 片道イベント（NOTIFY）。`Ok(())`＝完了・`Err`＝失敗。
    ///
    /// `status` は GET と同じく render 済みの wire 値（`None`＝ヘッダ行なし）——backend は解釈せず
    /// areka-shiori-client へそのまま転記する。
    fn notify(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<(), RequestError>;
    /// ヘッダつきの GET（追加のヘッダを渡し、応答の `SecurityLevel` の生の値を受け取る）。
    ///
    /// 既定はヘッダを使わず [`Self::get`] を呼び、応答のレベルは無し（テストの偽物・中身なしの
    /// 受け手は既定のまま今と同じに動く）。ヘッダを線へ載せる受け手だけが上書きする。
    fn get_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        _headers: &RequestHeaders<'_>,
    ) -> Result<Option<ValueReply>, RequestError> {
        Ok(self.get(id, references, status)?.map(|value| ValueReply {
            value,
            security_level: None,
        }))
    }
    /// 組つきの GET（応答の状態の番号と、運ぶ見出しも受け取る）。
    ///
    /// 既定は [`Self::get_with_headers`] を呼び、値が在れば 200、無ければ 204、
    /// [`ShioriError::Status`] ならその番号とし、見出しは空にする。
    fn get_carrying(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<CarriedReply, RequestError> {
        let (status, result) = match self.get_with_headers(id, references, status, headers) {
            Ok(Some(reply)) => (200, Ok(Some(reply))),
            Ok(None) => (204, Ok(None)),
            Err(RequestError::Shiori(e @ ShioriError::Status { status, .. })) => {
                (status, Err(RequestError::Shiori(e)))
            }
            Err(e) => return Err(e),
        };
        Ok(CarriedReply {
            status,
            pass_thru: Vec::new(),
            result,
        })
    }
    /// ヘッダつきの NOTIFY。既定はヘッダを使わず [`Self::notify`] を呼ぶ。
    fn notify_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        _headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        self.notify(id, references, status)
    }
    /// 応答の状態を読むヘッダつきの NOTIFY（400・500 番台と、値を使わない `ErrorLevel` つきを `Err` にする）。
    ///
    /// 既定は [`Self::notify_with_headers`] を呼ぶ（応答を読まない受け手は今と同じに動く）。
    fn notify_reading_status_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        self.notify_with_headers(id, references, status, headers)
    }
    /// 正規 clean shutdown（unload → helper 正常終了観測）。
    fn unload(&mut self) -> Result<ExitKind, ShutdownError>;
    /// 非ブロッキング死活問い合わせ（sticky）。
    fn status(&mut self) -> HelperStatus;
    /// 終わっていなければ `grace` まで終わりを待ってから死活を返す（sticky）。
    ///
    /// 往復（`get`／`notify`／`unload`）の内側からは呼ばれない。既定は待たずに [`Self::status`] を返す。
    fn status_within(&mut self, _grace: Duration) -> HelperStatus {
        self.status()
    }
    /// アクターが手空き（inbox が [`IDLE_INTERVAL`] の間空）のたびに呼ばれる保守の機会。
    ///
    /// backend が自分のスレッド上で周期的に行うべき軽い仕事（例: 自分が所有する資材の
    /// 応答性の維持）に使う。ブロックしない・失敗を返さない・異常は [`Self::status`] で報告する
    /// （直後に必ず確認される）。往復（`get`／`notify`／`unload`）の内側からは呼ばれない。
    /// 既定は何もしない。
    fn on_idle(&mut self) {}
    /// 往復の外から待ちを解く手（別スレッドから呼ぶ）。無ければ `None`（既定・多くの偽物）。
    ///
    /// 接続の成功後にアクターのスレッド上で一度だけ呼ばれ、[`ShioriProbe`] へ据えられる。
    fn unblock_handle(&self) -> Option<ShioriUnblock> {
        None
    }
}

/// backend の保守周期（手空きを検出する受信待ちの上限）。
///
/// 値の根拠: backend が外から見て応答可能でいるために要する保守の間隔の、現状で最も厳しい
/// 要求は areka-shiori-client backend の「資材を所有するスレッドが 5 秒以上処理を止めると OS が応答なしと
/// 判定しうる」である。その 1/10 を取り、負荷やスケジューラの遅れに対する余裕と、速い決定論
/// テストの上限（4 倍＝2 秒・全体 5 秒以内）を同時に満たす。往復の所要には影響しない（inbox
/// 到達は送信で即起きる）。正常時の手空きはログを出さないので、この周期を短くしてもログは
/// 増えない。
pub const IDLE_INTERVAL: Duration = Duration::from_millis(500);

/// 往復が輸送の失敗で終わった直後に、手伝いのプロセスの終わりを待つ上限。
pub const HELPER_EXIT_GRACE: Duration = Duration::from_millis(100);

impl ShioriConnection {
    /// 往復の手が共通に使う client の組み立て: 接続の版を渡し、`resource`（GET の手）のときに
    /// 限り資源の印を付ける。版と印をここ 1 か所で決めるので、手ごとに食い違わない。
    fn client(&mut self, id: &str, resource: bool) -> Shiori3Client<'_> {
        // フィールド別借用（窓は共有・交渉状態は可変で、別フィールドゆえ同時に借りられる）。
        // GET と NOTIFY に同じ交渉状態を渡す——双方のイベントが同じ文字コードで送る。
        // 文字コードの規則は結線側が持ち、本層には書かない。
        let client =
            Shiori3Client::new(&self.window, &mut self.negotiator).with_version(self.version);
        // 資源かどうかは送出の関門と同じ正本の一覧で決める（名前の形では決めない）。
        if resource && is_allowed_resource_id(id) {
            client.for_resource()
        } else {
            client
        }
    }
}

impl ShioriBackend for ShioriConnection {
    fn get(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        self.client(id, true).get(id, references, status)
    }

    fn notify(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<(), RequestError> {
        // NOTIFY は資源の問い合わせではないので印を付けない。
        self.client(id, false).notify(id, references, status)
    }

    fn get_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<Option<ValueReply>, RequestError> {
        // ヘッダを線へ渡し、応答のレベルは解釈せず生のまま返す（判定は kanade）。
        self.client(id, true)
            .get_with_headers(id, references, status, headers)
    }

    fn get_carrying(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<CarriedReply, RequestError> {
        self.client(id, true)
            .get_carrying(id, references, status, headers)
    }

    fn notify_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        self.client(id, false)
            .notify_with_headers(id, references, status, headers)
    }

    fn notify_reading_status_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        self.client(id, false)
            .notify_reading_status_with_headers(id, references, status, headers)
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        self.helper.request_clean_shutdown(&self.window)
    }

    fn status(&mut self) -> HelperStatus {
        self.helper.status()
    }

    fn status_within(&mut self, grace: Duration) -> HelperStatus {
        self.helper.status_within(grace)
    }

    fn on_idle(&mut self) {
        // 手空きの間も窓を所有するこのスレッドがメッセージを取り出し続け、OS の応答なし判定に
        // 落ちないようにする（往復の外でしか呼ばれない契約ゆえ `clear→store→take` は崩れない）。
        self.window.pump_pending_messages();
    }

    fn unblock_handle(&self) -> Option<ShioriUnblock> {
        match self.helper.terminator() {
            Ok(terminator) => Some(Arc::new(move || {
                terminator.terminate().map_err(|error| error.to_string())
            })),
            Err(error) => {
                tracing::error!(
                    target: "shiori-actor",
                    event = "shiori_unblock_handle_unavailable",
                    error = %error,
                    "補助プロセスの取っ手を複製できなかった——外から待ちを解く手は無い"
                );
                None
            }
        }
    }
}

/// [`RequestError`] を区別語彙を保った [`ShioriFailure`] へ**機械的に写像**する純関数。
///
/// areka-shiori-client の status 分類（`map_send_error`／`map_get_result`）は再実装せず、戻り値の variant を
/// そのまま写す。詳細文字列は各エラーの [`std::fmt::Display`] を carry する
/// （areka-shiori-client 型は境界を跨がない——`String` へ落とす）。
///
/// - [`RequestError::Handshake`] → [`ShioriFailure::Handshake`]（接続確立失敗）
/// - [`RequestError::Timeout`] → [`ShioriFailure::Timeout`]（wire timeout）
/// - [`RequestError::Ipc`] → [`ShioriFailure::Ipc`]（helper 死活の一態様）
/// - [`RequestError::Shiori`] の [`ShioriError::Status`] → [`ShioriFailure::Status`]（状態の番号つき）
/// - それ以外の [`RequestError::Shiori`] → [`ShioriFailure::Shiori`]（SHIORI エラー応答）
fn map_error(err: RequestError) -> ShioriFailure {
    match err {
        RequestError::Handshake(h) => ShioriFailure::Handshake(h.to_string()),
        RequestError::Timeout => ShioriFailure::Timeout(RequestError::Timeout.to_string()),
        RequestError::Ipc(e) => ShioriFailure::Ipc(RequestError::Ipc(e).to_string()),
        RequestError::Shiori(e) => {
            let status = match &e {
                ShioriError::Status { status, .. } => Some(*status),
                _ => None,
            };
            let detail = RequestError::Shiori(e).to_string();
            match status {
                Some(status) => ShioriFailure::Status { status, detail },
                None => ShioriFailure::Shiori(detail),
            }
        }
    }
}

/// 4 つのヘッダの文字列と追加のヘッダを入れ物へ詰める（areka-shiori-client の型はこのファイルの中だけで使う）。
fn headers_of<'a>(wire: &'a OriginWire, extra: &'a [(String, String)]) -> RequestHeaders<'a> {
    RequestHeaders {
        security_level: wire.security_level,
        security_origin: wire.security_origin,
        sender: &wire.sender,
        sender_type: &wire.sender_type,
        extra,
    }
}

/// GET の結果を [`ShioriOutcome`] へ写す（組の有無によらず同じ）。
fn outcome_of_get(id: &EventId, result: Result<Option<ValueReply>, RequestError>) -> ShioriOutcome {
    match result {
        Ok(Some(reply)) => {
            let level = read_response_level(reply.security_level.as_deref(), id.as_str());
            ShioriOutcome::Value(reply.value, level)
        }
        Ok(None) => ShioriOutcome::NoContent,
        Err(e) => ShioriOutcome::Failed(map_error(e)),
    }
}

/// 組つきの GET を 1 件送り、応答の事実を置き場へ書いてから、ふつうの GET と同じ結果を返す。
///
/// 事実の無い失敗（通信の失敗）でも `None` で上書きし、前の問いの事実を残さない。
/// `pass_thru` と別の経路の見出しは事実に入れず、名前だけを DEBUG に 1 件残す。
fn carry_call(
    backend: &mut dyn ShioriBackend,
    id: &EventId,
    pass_thru: &PassThru,
    references: &[String],
    status: Option<&str>,
    probe: &ShioriProbe,
) -> ShioriOutcome {
    let wire = RequestOrigin::of_event(id).wire();
    let headers = headers_of(&wire, pass_thru.headers());
    let (facts, result) = match backend.get_carrying(id.as_str(), references, status, &headers) {
        Ok(reply) => {
            let (headers, others): (Vec<_>, Vec<_>) = reply
                .pass_thru
                .into_iter()
                .partition(|(name, _)| has_prefix(name, pass_thru.prefix()));
            if !others.is_empty() {
                let names: Vec<&str> = others.iter().map(|(name, _)| name.as_str()).collect();
                tracing::debug!(
                    target: "shiori-actor",
                    event = "pass_thru_other_route",
                    id = id.as_str(),
                    names = ?names,
                    "応答に別の経路の見出しが在る——答えに入れない"
                );
            }
            let facts = AnswerFacts::Answered {
                status: i32::from(reply.status),
                headers,
                is_error: reply.result.is_err(),
            };
            (Some(facts), reply.result)
        }
        Err(e) => {
            let facts = match &e {
                RequestError::Shiori(ShioriError::Abi { status }) => Some(AnswerFacts::Answered {
                    status: *status,
                    headers: Vec::new(),
                    is_error: true,
                }),
                RequestError::Shiori(ShioriError::Parse) => Some(AnswerFacts::Unreadable),
                _ => None,
            };
            (facts, Err(e))
        }
    };
    probe.set_answer(facts);
    outcome_of_get(id, result)
}

/// 1 件の [`ShioriCall`] を backend へ dispatch し [`ShioriOutcome`] へ写す（本番・テスト共通）。
///
/// GET・NOTIFY とも要求の出どころの規則（[`RequestOrigin::of_event`]）から入れ物を作り、
/// ヘッダつきのメソッドだけを呼ぶ。組つきの GET だけは [`carry_call`] へ回し、ほかは `probe` に触らない。
///
/// GET: `Ok(Some)`→`Value`（応答の生のレベルを [`read_response_level`] で読んで載せる）
/// ・`Ok(None)`→`NoContent`・`Err`→`Failed(map_error(..))`。
/// NOTIFY: `Ok(())`→`Notified`・`Err`→`Failed(map_error(..))`（NOTIFY は Value を運ばない）。
///
/// `status`（[`crate::status::ExecutionStatus`]）は呼出直前に `render()` して wire 値
/// （`Option<&str>`・`None`＝ヘッダ行なし）へ落とし、そのまま backend へ渡す
/// （語彙は kanade 所有）。
fn handle_call(
    backend: &mut dyn ShioriBackend,
    call: ShioriCall,
    probe: &ShioriProbe,
) -> ShioriOutcome {
    match call {
        ShioriCall::Get {
            id,
            references,
            status,
        } => {
            let status_wire = status.render();
            if let EventId::PassThru(carried) = &id {
                return carry_call(
                    backend,
                    &id,
                    &carried.pass_thru,
                    &references,
                    status_wire.as_deref(),
                    probe,
                );
            }
            let wire = RequestOrigin::of_event(&id).wire();
            // wire 形（`as_str()`）のみを backend へ渡す——出所カテゴリは境界を跨がない。
            let result = backend.get_with_headers(
                id.as_str(),
                &references,
                status_wire.as_deref(),
                &headers_of(&wire, id.extra_headers()),
            );
            outcome_of_get(&id, result)
        }
        ShioriCall::Notify {
            id,
            references,
            status,
        } => {
            let status_wire = status.render();
            let wire = RequestOrigin::of_event(&id).wire();
            // GET と同じく wire 形のみを渡す。応答の状態を読むのは他のゴーストから届いたイベントだけ。
            let headers = headers_of(&wire, id.extra_headers());
            let sent = if matches!(id, EventId::OtherGhost(_)) {
                backend.notify_reading_status_with_headers(
                    id.as_str(),
                    &references,
                    status_wire.as_deref(),
                    &headers,
                )
            } else {
                backend.notify_with_headers(
                    id.as_str(),
                    &references,
                    status_wire.as_deref(),
                    &headers,
                )
            };
            match sent {
                Ok(()) => ShioriOutcome::Notified,
                Err(e) => ShioriOutcome::Failed(map_error(e)),
            }
        }
    }
}

/// 死活監視の本体: `backend.status()` が `Exited(kind)` を初めて返したとき、置き場の旗を立て、
/// `error!` 記録と `on_down` への [`KanadeMsg::ShioriDown`] 送出を**一度だけ**行う。
///
/// `unloaded`（正規終了の確定後）または `*down_reported`（報告済み）なら何もしない（sticky）。
/// 毎回呼んでよい。
fn report_exit_once(
    backend: &mut dyn ShioriBackend,
    unloaded: bool,
    down_reported: &mut bool,
    on_down: &Sender<KanadeMsg>,
    probe: &ShioriProbe,
) {
    if !unloaded
        && !*down_reported
        && let HelperStatus::Exited(kind) = backend.status()
    {
        *down_reported = true;
        probe.note_helper_exited();
        tracing::error!(
            target: "shiori-actor",
            event = "helper_exited",
            exit = ?kind,
            "helper の異常終了を検出——死活報告（ShioriDown）を送出（以後は再報告しない）"
        );
        let _ = on_down.send(KanadeMsg::ShioriDown {
            kind: ShioriDownKind::HelperExited,
            reason: format!("helper exited unexpectedly: {kind:?}"),
        });
    }
}

/// shiori アクターの受信ループ（本番・テスト共通の唯一の dispatch 経路）。
///
/// `ShioriMsg` を `idle_interval`（本番は [`IDLE_INTERVAL`]）を上限とする有限待ち（`recv_timeout`）で受け、
/// [`handle_call`] の結果を同梱 `reply` へちょうど 1 回送る。`Unload` は `backend.unload()`
/// （正規 clean shutdown）へ委譲し、成功／異常終了／失敗をそれぞれログ区分した上で応答する。
/// `Close` は即時停止する。全 `Sender<ShioriMsg>` drop（`Disconnected`）でも正常終了する。
///
/// # 手空き
/// 待ちが `idle_interval` の間メッセージなしで明けるたび（`Timeout`）、
/// [`ShioriBackend::on_idle`] を呼び、続けて死活監視を行ってから待ち直す。ログは出さない。
/// 手空きの処理は待ちの腕の中だけで行い、往復（`get`／`notify`／`unload`）の内側からは呼ばない。
///
/// # 死活監視
/// メッセージ到達のたびに冒頭で、また手空きのたびに `backend.status()` を確認する。
/// `Exited(kind)` を初回観測したら `error!`＋`on_down` へ `ShioriDown` を**一度だけ**送る
/// （sticky）。unload 成功後（`unloaded` フラグ確定後）は死活報告を発火しない（正規終了は
/// 死ではない）。`on_down` は受信ループの生存期間中保持し、ループを抜ける（関数から return
/// する）際に自然に drop される。
///
/// 往復が輸送の失敗（`Ipc`・`Timeout`・`Handshake`）で終わったときは、手空きを書いた後、返事を
/// 送る前に [`ShioriBackend::status_within`] で [`HELPER_EXIT_GRACE`] まで終わりを確かめる。
/// SHIORI のエラー応答と成功の往復では待たない。
///
/// # 今の呼び出しの記録
/// 往復の直前に [`ShioriBusy::Request`]（イベント名と GET か NOTIFY か）、直後（応答を送る前）に
/// [`ShioriBusy::Idle`] を `probe` へ書く。`Unload` の直前に [`ShioriBusy::Unload`]、`unload` が
/// 戻ったら成否を問わず [`ShioriBusy::Unloaded`] を書く。読むのは上限の見張りだけ。
fn run_shiori_loop(
    rx: Receiver<ShioriMsg>,
    mut backend: Box<dyn ShioriBackend>,
    on_down: Sender<KanadeMsg>,
    probe: ShioriProbe,
    idle_interval: Duration,
) {
    let mut unloaded = false;
    let mut down_reported = false;
    loop {
        let msg = match rx.recv_timeout(idle_interval) {
            Ok(msg) => msg,
            Err(RecvTimeoutError::Timeout) => {
                backend.on_idle();
                report_exit_once(
                    backend.as_mut(),
                    unloaded,
                    &mut down_reported,
                    &on_down,
                    &probe,
                );
                continue;
            }
            // 全 Sender<ShioriMsg> drop: 正常終了（on_down もここで自然に drop される）。
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // 死活監視: 正規終了が確定するまで、メッセージ到達のたびに sticky 状態を確認する。
        report_exit_once(
            backend.as_mut(),
            unloaded,
            &mut down_reported,
            &on_down,
            &probe,
        );
        match msg {
            ShioriMsg::Request { call, reply } => {
                let (id, notify) = match &call {
                    ShioriCall::Get { id, .. } => (id, false),
                    ShioriCall::Notify { id, .. } => (id, true),
                };
                probe.set_busy(ShioriBusy::Request {
                    id: id.to_string(),
                    notify,
                });
                let outcome = handle_call(backend.as_mut(), call, &probe);
                // 応答より先に書く（応答を受け取った側が見る値を往復の後の値に揃える）。
                probe.set_busy(ShioriBusy::Idle);
                // 返事より先に旗を立て、殻が失敗を入れ直す時点で手伝いの死を知れるようにする。
                // SHIORI のエラー応答は手伝いが生きて返した証なので待たない。
                if let ShioriOutcome::Failed(
                    ShioriFailure::Ipc(_) | ShioriFailure::Timeout(_) | ShioriFailure::Handshake(_),
                ) = &outcome
                {
                    backend.status_within(HELPER_EXIT_GRACE);
                    report_exit_once(
                        backend.as_mut(),
                        unloaded,
                        &mut down_reported,
                        &on_down,
                        &probe,
                    );
                }
                // envelope 規約: ちょうど 1 回応答する。要求側の取消／切断による send Err は無視。
                let _ = reply.send(outcome);
            }
            ShioriMsg::Unload { reply } => {
                probe.set_busy(ShioriBusy::Unload);
                let result = backend.unload();
                // 成否を問わず SHIORI の待ちは終わっている（見張りはこの後では切らない）。
                probe.set_busy(ShioriBusy::Unloaded);
                match result {
                    Ok(ExitKind::Clean) => {
                        unloaded = true;
                        tracing::info!(
                            target: "shiori-actor",
                            event = "unload_clean",
                            "正規 clean shutdown 完了（unload が正常終了を返した）"
                        );
                        let _ = reply.send(ShioriOutcome::Unloaded);
                    }
                    Ok(other_kind) => {
                        unloaded = true;
                        tracing::warn!(
                            target: "shiori-actor",
                            event = "unload_non_clean",
                            exit = ?other_kind,
                            "unload は完了したが終了種別が Clean でない"
                        );
                        let _ = reply.send(ShioriOutcome::Unloaded);
                    }
                    Err(shutdown_error) => {
                        tracing::error!(
                            target: "shiori-actor",
                            event = "unload_failed",
                            error = %shutdown_error,
                            "正規 clean shutdown に失敗"
                        );
                        let _ = reply.send(ShioriOutcome::Failed(ShioriFailure::Ipc(
                            shutdown_error.to_string(),
                        )));
                    }
                }
            }
            ShioriMsg::Close => {
                tracing::info!(
                    target: "shiori-actor",
                    event = "close",
                    "停止指示（Close）を受領——即時停止（接続資材を RAII teardown）"
                );
                // Break: backend（＝接続資材）は関数終了で drop され RAII teardown される。
                // on_down もここで自然に drop される。
                return;
            }
        }
    }
}

/// 接続確立に失敗したあとの受け答え（接続が無いので backend は持たない）。
///
/// 死活報告（`ShioriDown`）より先に kanade が要求を送ることがある（起動の `Boot` が先に届く
/// ときがそう）。受信端を捨てると、その要求は「通信が切れた」に化けて接続の失敗が消える。
/// そこで要求には同じ理由の [`ShioriFailure::Handshake`]（＝「接続できなかった」）で答え、
/// どちらが先に届いても停止通知の種類が変わらないようにする。
/// `Unload` は何も読み込んでいないので `Unloaded` で答える。`Close` か全送信端の drop で終わる。
fn answer_after_connect_failure(rx: Receiver<ShioriMsg>, reason: &str) {
    while let Ok(msg) = rx.recv() {
        match msg {
            ShioriMsg::Request { reply, .. } => {
                let _ = reply.send(ShioriOutcome::Failed(ShioriFailure::Handshake(
                    reason.to_string(),
                )));
            }
            ShioriMsg::Unload { reply } => {
                let _ = reply.send(ShioriOutcome::Unloaded);
            }
            ShioriMsg::Close => return,
        }
    }
}

/// real shiori アクターを起動する（areka-actor 規約: スレッド名 "shiori"）。
///
/// `connect` はアクタースレッド上で**一度だけ**実行される（[`ParentMessageWindow`] が `!Send`
/// のため spawn 前に実行できない）。接続確立に失敗した場合
/// （`connect` が `Err(reason)`）は [`KanadeMsg::ShioriDown`] を `on_down` へ送って死活報告と
/// し、`on_down` を手放したうえで、以後の要求に同じ理由の接続の失敗
/// （[`ShioriFailure::Handshake`]）で答える。`Close` 受領か全送信端の drop で終わる。
///
/// `on_down`（kanade inbox の送信端）は接続確立成功後も**受信ループの生存期間中保持する**
/// （死活監視の届け先）。この保持は kanade→shiori→on_down の Sender 環を作るが、
/// ループは Close 受領または全 `Sender<ShioriMsg>` drop で終了し、その時点で `on_down` は
/// 自然に drop される。
///
/// `connect` は本番では実 [`ShioriConnection`] を返すが、純 x64 の偽装注入シームとして
/// `Box<dyn ShioriBackend>` へ一般化されている。
///
/// inbox の送信端（[`Sender<ShioriMsg>`]）・[`ActorHandle`]・[`ShioriProbe`] を返す。
/// [`ShioriProbe`] にはアクターが今の呼び出しを書き、接続の成功後に backend の解く手
/// （[`ShioriBackend::unblock_handle`]）を据える（接続の失敗なら「解く手なし」を据える）。
pub fn spawn_shiori_actor(
    connect: impl FnOnce() -> Result<Box<dyn ShioriBackend>, String> + Send + 'static,
    on_down: Sender<KanadeMsg>,
) -> (Sender<ShioriMsg>, ActorHandle, ShioriProbe) {
    let probe = ShioriProbe::default();
    let actor_probe = probe.clone();
    let (tx, handle) = spawn_actor("shiori", move |rx| {
        // 接続はアクタースレッド上で一度だけ実行（!Send window）。
        match connect() {
            Ok(backend) => {
                // 外から待ちを解く手は接続の成功後に一度だけ据える（受信ループより前）。
                actor_probe.install_unblock(backend.unblock_handle());
                // on_down は受信ループの生存期間中保持する（死活報告の届け先）。
                run_shiori_loop(rx, backend, on_down, actor_probe, IDLE_INTERVAL);
            }
            Err(reason) => {
                // 接続が無いので解く手も無い（死活報告より前に据える）。
                actor_probe.install_unblock(None);
                tracing::error!(
                    target: "shiori-actor",
                    event = "connect_failed",
                    reason = %reason,
                    "SHIORI 接続確立に失敗——死活報告（ShioriDown）し、以後の要求には接続の失敗で答える"
                );
                let _ = on_down.send(KanadeMsg::ShioriDown {
                    kind: ShioriDownKind::ConnectFailed,
                    reason: reason.clone(),
                });
                // 死活報告後、on_down は保持しない（Sender 環を作らない）。
                drop(on_down);
                answer_after_connect_failure(rx, &reason);
            }
        }
    });
    (tx, handle, probe)
}

#[cfg(test)]
#[path = "real_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "real_idle_tests.rs"]
mod idle_tests;

#[cfg(test)]
#[path = "real_probe_tests.rs"]
mod probe_tests;

#[cfg(test)]
#[path = "real_headers_tests.rs"]
mod headers_tests;

#[cfg(test)]
#[path = "real_carry_tests.rs"]
mod carry_tests;

#[cfg(test)]
#[path = "real_resource_mark_tests.rs"]
mod resource_mark_tests;

#[cfg(test)]
#[path = "real_host_post_tests.rs"]
mod host_post_tests;

#[cfg(test)]
#[path = "real_shutdown_bound_tests.rs"]
mod shutdown_bound_tests;

#[cfg(test)]
#[path = "real_liveness_tests.rs"]
mod liveness_tests;
