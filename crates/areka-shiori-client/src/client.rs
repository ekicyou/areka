//! `Shiori3Client`: host-32 SHIORI 出口 API。「イベント（ID＋References）→ Value」の単一 request
//! 経路を提供し、codec / wire / HGLOBAL の内部型を一切露出しない。
//!
//! # 責務
//! - [`Shiori3Client::get`] — 応答を要するイベント。前半（`encode_for`）→ `send_request`
//!   → 後半（`parse_for`）を結線し、200 は `Some(Value)`／204 は `None`／400・500 は
//!   `Err(RequestError::Shiori)` を返す。`ErrorLevel` つきは、204 を除く 200 番台に値が在れば
//!   値を返して記録を 1 行書き（初めての中身は警告）、ほかは `Err` にする。
//! - [`Shiori3Client::notify`] — 片道イベント。前半だけを通して**同期 `request()` 往復**で
//!   送出し、返却 response（例 204）は `ErrorLevel` だけを
//!   読んで記録し、ほかは捨てて `Ok(())` を返す（片道 IPC 化しない）。
//!
//! # 文字コードの交渉
//! 交渉の判断は 1 往復の前半 `encode_for`（現在の文字コードで符号化し置換を記録）と
//! 後半 `parse_for`（方針で解析しヘッダと置換有無を記録）の 2 つに閉じており（版で分かれるのも
//! この 2 つの中だけ）、規則そのものは [`CharsetNegotiator`] が持つ。前半は GET／NOTIFY の双方が、後半は **GET だけ**が
//! 通る（片道イベントの応答からは採用しない）。交渉状態は本 client が持たず借りる
//! ——本 client は 1 往復ごとに作り捨てられるためで、状態は接続の値が持ち続ける。
//! 符号化したバイト列は helper・IPC へそのまま渡す（解釈を挟まない）。
//!
//! # GET/NOTIFY の合流
//! GET と NOTIFY は `areka-shiori-host-ipc` の wire 上で単一 request 経路（同一 codec build ＋ 同一
//! `send_request(MsgTag::Request, ..)`）へ合流する。相違は **request line**（`GET` /
//! `NOTIFY SHIORI/3.0`＝`Method`）と、**応答 `Value` を呼び手へ返すか否か**のみ。wire tag は
//! 両者とも [`MsgTag::Request`] であり、NOTIFY 専用の wire tag は設けない。
//!
//! # スレッド前提
//! 本 client は [`ParentMessageWindow`] を `&'a` で借用する。`ParentMessageWindow`（内部に
//! Win32 の窓ハンドルを持つ）は `!Send` ゆえ client 自身も `!Send` だが、これは意図通りで
//! ある: client は窓を所有する専用スレッド上で駆動する。一方、出口 API の**引数・戻り値**は
//! すべて `Send` な所有データ（`&str`／`&[String]` in、`Option<String>`／`RequestError` out）で
//! あり、下流 `kanade` が channel で結果を別スレッドへ渡せる。同期ブロッキングは
//! 許容される（`SMTO_ABORTIFHUNG` ＋ 実効 timeout で有限復帰）。
//!
//! # 版で分かれる所
//! 版で分かれるのは `encode_for`／`parse_for` の 2 か所で、v4 は `shiori4.rs` の枠を使う。
//! kanade は `ShioriBackend` 越しに版を知らずに呼ぶ。
//!
//! # 失敗経路のログ規律
//! 失敗は握り潰さず必ず `Err(RequestError::..)` として surface する。transport／parse の
//! 失敗で `unwrap()`／`panic!` しない。SHIORI エラー応答（400・500 と、値を使わない
//! `ErrorLevel` つき）も panic せず `Err(RequestError::Shiori(..))` を返す。

use std::time::Duration;

use areka_shiori_host_ipc::MsgTag;

use crate::charset::{CharsetNegotiator, warn_then_debug};
use crate::error::{RequestError, ShioriError};
use crate::parent_window::{ParentMessageWindow, SendError};
use crate::process_host::request_timeout_from_env;
use crate::request_headers::{RequestHeaders, ValueReply, request_of};
use crate::shiori2::{self, ShioriVersion, VersionVerdict};
use crate::shiori3::{Method, ParsedResponse, ShioriRequest, build_request, parse_response};
use crate::shiori4;

/// 送出ヘッダ `Sender` の既定値。
///
/// 単一差替点: areka は SSP を詐称せず、自身を `"areka"` として正直に名乗る。値の差替は
/// [`Shiori3Client::with_sender`] のみで行い、それ以外の箇所にハードコードした `"SSP"` 等を
/// 撒かない。
const DEFAULT_SENDER: &str = "areka";

/// 応答が読めた GET の事実（状態の番号・運ぶ見出し・判定）。
///
/// `result` の判定は [`map_get_reply`] だけが行う。
#[derive(Debug)]
pub struct CarriedReply {
    /// 応答の状態の番号（エラー応答でも応答のまま）。
    pub status: u16,
    /// 応答に現れた順の、運ぶ見出しの名前と値（[`ParsedResponse::pass_thru`]）。
    pub pass_thru: Vec<(String, String)>,
    /// [`Shiori3Client::get_with_headers`] と同じ判定の結果。
    pub result: Result<Option<ValueReply>, RequestError>,
}

/// host-32 SHIORI 出口 API（downstream `kanade` が消費）。
///
/// 「イベント→Value」の単一 request 出口 API であり、codec / wire / HGLOBAL の内部型を露出
/// しない。GET＝応答待ち・NOTIFY＝投げきり（同期往復・応答は
/// `ErrorLevel` だけを読んで記録し、ほかは捨てる）。
///
/// # 借用と `!Send`
/// `&'a ParentMessageWindow` を借用する。窓は `!Send` ゆえ client も `!Send`（専用スレッド駆動
/// 前提）。ただし `get`／`notify` の引数・戻り値はすべて `Send`。
pub struct Shiori3Client<'a> {
    /// HELLO ハンドシェイク済みの親メッセージ窓（送信経路）。窓所有スレッド上で借用する。
    window: &'a ParentMessageWindow,
    /// `Sender` ヘッダ値（単一差替点・既定 [`DEFAULT_SENDER`]＝`"areka"`）。
    sender: &'a str,
    /// 文字コードの交渉状態（接続が所有・1 往復ごとに可変借用する）。
    ///
    /// 本 client は 1 往復ごとに作り捨てられるため、交渉状態を**持たず借りる**。採用結果が
    /// イベントをまたいで保たれるのは、接続の値（`areka-kanade` の `ShioriConnection`）が
    /// フィールドとして 1 つだけ持ち続けるからである。
    negotiator: &'a mut CharsetNegotiator,
    /// 相手の SHIORI の版（接続が持つ値の写し・既定は 3.0）。
    version: ShioriVersion,
    /// この往復が資源の問い合わせか（2.x では `GET String` で送る・3.0 では何も変えない）。
    is_resource: bool,
}

impl<'a> Shiori3Client<'a> {
    /// `Sender` を既定（`"areka"`）とする client を構築する。
    ///
    /// 文字コードは `negotiator` が決める（本 client は規則を持たない）。`window` は
    /// ハンドシェイク完了済みであることを前提とする（LOAD は request に構造的に先立つため、
    /// 未準備ガードは設けない）。
    #[must_use]
    pub fn new(window: &'a ParentMessageWindow, negotiator: &'a mut CharsetNegotiator) -> Self {
        Self::with_sender(window, negotiator, DEFAULT_SENDER)
    }

    /// `Sender` を明示指定して client を構築する（単一差替点）。
    ///
    /// 通常は [`Shiori3Client::new`]（`"areka"` 既定）で足りる。互換ベースウェアの名乗りを
    /// 差し替えたい場合のみ本関数を使う。
    #[must_use]
    pub fn with_sender(
        window: &'a ParentMessageWindow,
        negotiator: &'a mut CharsetNegotiator,
        sender: &'a str,
    ) -> Self {
        Self {
            window,
            sender,
            negotiator,
            version: ShioriVersion::Shiori3,
            is_resource: false,
        }
    }

    /// 版を指定する（既定は [`Shiori3Client::new`]／[`Shiori3Client::with_sender`] の 3.0）。
    #[must_use]
    pub fn with_version(self, version: ShioriVersion) -> Self {
        Self { version, ..self }
    }

    /// この往復が資源の問い合わせであると印を付ける（2.x では `GET String` で送る）。
    /// 3.0 では何も変えない。既定は印なし。
    #[must_use]
    pub fn for_resource(self) -> Self {
        Self {
            is_resource: true,
            ..self
        }
    }

    /// `GET Version SHIORI/2.6` を 1 本送り、答えから版を決める。
    /// 符号化は今の文字コード。答えは文字コードの採用の根拠にしない。
    pub fn probe_version(&mut self) -> VersionVerdict {
        let req = shiori2::version_probe_request(self.negotiator.current(), self.sender);
        let timeout = self.effective_timeout();
        verdict_of_probe(self.window.send_request(MsgTag::Request, &req, timeout))
    }

    /// 応答を要するイベントを送り、Value を取り出す。
    ///
    /// build（`GET SHIORI/3.0`＋ID＋References＋任意 `Status`）→ `send_request(Request, bytes, 実効 timeout)` →
    /// `parse_response` を結線する。結果は [`map_get_result`] の意味論に従い:
    /// - 200（＋その他の非エラー status）→ `Ok(Some(Value))`／Value 欠落なら `Ok(None)`
    /// - 204 → `Ok(None)`（成功・スクリプト無し）
    /// - 400 / 500、値を使わない `ErrorLevel` つき → `Err(RequestError::Shiori(ShioriError::Status{..}))`
    /// - 値の在る 200 番台（204 を除く）の `ErrorLevel` つき → 値を返し、記録を 1 行書く
    /// - 311 / 312 等の許容 status → `Ok(value)`（drop せず区別可能）
    ///
    /// `status` は `Status` ヘッダの wire 値（`None`⇒行を出さない）であり、codec へ verbatim に透過する
    /// （中身は解釈しない・語彙は kanade が所有）。
    ///
    /// # Errors
    /// - wire timeout → [`RequestError::Timeout`]
    /// - transport 送出失敗（helper 応答不能）→ [`RequestError::Ipc`]
    /// - 未ハンドシェイク → [`RequestError::Handshake`]（構造上通常起きない）
    /// - malformed 応答 → [`RequestError::Shiori`]（`ShioriError::Parse`）
    /// - SHIORI エラー応答（400・500 と、値を使わない `ErrorLevel` つき）→ [`RequestError::Shiori`]（`ShioriError::Status`）
    pub fn get(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        let headers = RequestHeaders::internal(self.sender);
        Ok(self
            .get_with_headers(id, references, status, &headers)?
            .map(|reply| reply.value))
    }

    /// [`Shiori3Client::get`] の追加のヘッダつき版。値と、応答の `SecurityLevel` の生の値を返す。
    /// 結果の判定と誤りは `get` と同じ。
    ///
    /// # Errors
    /// [`Shiori3Client::get`] と同じ。
    pub fn get_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<Option<ValueReply>, RequestError> {
        match self.exchange_get(id, references, status, headers)? {
            Some(parsed) => map_get_reply(parsed),
            None => Ok(None),
        }
    }

    /// [`Shiori3Client::get_with_headers`] と同じ GET を送り、状態と運ぶ見出しも返す。
    ///
    /// # Errors
    /// 応答が読めなかったとき（通信の失敗・`ShioriError::Parse`・`ShioriError::Abi`）だけ。
    /// SHIORI のエラー応答は [`CarriedReply::result`] に入る。
    pub fn get_carrying(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<CarriedReply, RequestError> {
        Ok(match self.exchange_get(id, references, status, headers)? {
            Some(parsed) => carried_reply(parsed),
            None => CarriedReply {
                status: 204,
                pass_thru: Vec::new(),
                result: Ok(None),
            },
        })
    }

    /// GET を送り、応答を読むまで。`None` は「2.x の相手へは送らない」。
    fn exchange_get(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<Option<ParsedResponse>, RequestError> {
        let timeout = self.effective_timeout();
        // 現在の文字コードを先に取り出す（交渉状態の可変借用と読みを同時に持たない）。
        let charset = self.negotiator.current();
        let req = request_of(Method::Get, id, references, status, *headers, charset);
        let Some(bytes) = encode_for(self.version, self.negotiator, &req, self.is_resource) else {
            return Ok(None);
        };
        let resp = self
            .window
            .send_request(MsgTag::Request, &bytes, timeout)
            .map_err(map_send_error)?;
        // 採用と記録は `map_get_result` より前（応答が 204／400／500 でも `Charset` ヘッダは
        // 採用対象）。
        let parsed = parse_for(self.version, self.negotiator, &req, &resp, self.is_resource)?;
        Ok(Some(parsed))
    }

    /// 片道イベントを送る（同期 `request()` 往復・応答は `ErrorLevel` だけを読んで記録し、ほかは捨てる）。
    ///
    /// NOTIFY も GET と同一の `send_request(Request, ..)` 同期往復で送出する（**片道 IPC 化しない**）。DLL は NOTIFY でも常に response（例 204）を返し、その応答 HGLOBAL の caller-free は
    /// helper 側で処理済ゆえ、本 API は `ErrorLevel` だけを読んで記録し、ほかは捨てる（成否と文字コードには
    /// 使わない）。片道化すると応答 HGLOBAL の解放漏れを招くため、GET と同一契約に統一する。
    ///
    /// `status` は GET と同じく `Status` ヘッダの wire 値を codec へ verbatim に透過する（中身は解釈しない・
    /// `None`⇒行を出さない）。
    ///
    /// # Errors
    /// transport 失敗の写像は [`Shiori3Client::get`] と同一（[`map_send_error`] 経由）。SHIORI 応答の
    /// status は破棄するため、NOTIFY はエラー status を `Err` にしない（応答を surface しない）。
    pub fn notify(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<(), RequestError> {
        let headers = RequestHeaders::internal(self.sender);
        self.notify_with_headers(id, references, status, &headers)
    }

    /// [`Shiori3Client::notify`] の追加のヘッダつき版。
    /// 応答は `notify` と同じく、`ErrorLevel` だけを読んで記録し、ほかは捨てる。
    ///
    /// # Errors
    /// [`Shiori3Client::notify`] と同じ。
    pub fn notify_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        let timeout = self.effective_timeout();
        // 現在の文字コードを先に取り出す（交渉状態の可変借用と読みを同時に持たない）。
        let charset = self.negotiator.current();
        let req = request_of(Method::Notify, id, references, status, *headers, charset);
        let Some(bytes) = encode_for(self.version, self.negotiator, &req, self.is_resource) else {
            return Ok(());
        };
        let resp = self
            .window
            .send_request(MsgTag::Request, &bytes, timeout)
            .map_err(map_send_error)?;
        // 片道イベントの応答は採用の根拠に用いないため、1 往復の後半をここでは通らない。
        warn_notify_error_level(self.version, self.negotiator, &req, &resp, self.is_resource);
        Ok(())
    }

    /// 片道イベントを送り、応答の状態だけを判定する（他のゴーストへの NOTIFY 用）。
    ///
    /// Value は捨てる。`ErrorLevel` の扱いは GET と同じ。応答の `Charset` は交渉の状態へ採らない。
    /// 読めない応答は警告を 1 行書いて成功として扱う。
    ///
    /// # Errors
    /// transport 失敗は [`Shiori3Client::get`] と同じ。400 番台・500 番台と、値を使わない `ErrorLevel` つきの
    /// 応答は [`RequestError::Shiori`]（`ShioriError::Status`）。GET なら値を使う応答は成功にする。
    pub fn notify_reading_status_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        let timeout = self.effective_timeout();
        let charset = self.negotiator.current();
        let req = request_of(Method::Notify, id, references, status, *headers, charset);
        let Some(bytes) = encode_for(self.version, self.negotiator, &req, self.is_resource) else {
            return Ok(());
        };
        let resp = self
            .window
            .send_request(MsgTag::Request, &bytes, timeout)
            .map_err(map_send_error)?;
        read_notify_status(self.version, self.negotiator, &req, &resp, self.is_resource)
    }

    /// env シーム（`AREKA_SHIORI_REQUEST_TIMEOUT_MS`）から実効 timeout を解決する。
    ///
    /// [`request_timeout_from_env`] の `Option<Duration>` を `send_request` の `Duration` 引数へ写す:
    /// - env 不在 → `Some(REQUEST_TIMEOUT)`＝既定 60s（有限 timeout）。
    /// - env `"0"` → `None`＝**無限待ち**（デバッグ opt-in）を [`Duration::MAX`] に写す。凍結 ipc の
    ///   `timeout_millis` が `Duration::MAX` を `u32::MAX` ミリ秒（≈49.7 日 ≈ 実質無限）へクランプ
    ///   するため、無限待ちが有限復帰機構を壊さずに表現できる。
    fn effective_timeout(&self) -> Duration {
        match request_timeout_from_env() {
            Some(d) => d,
            None => Duration::MAX,
        }
    }
}

/// 1 往復の**前半**: 版の符号化器で要求を組み、置換を記録する。
///
/// GET／NOTIFY の双方が通る（同じ交渉状態＝同じ文字コードで送る）。戻り値は
/// そのまま helper・IPC へ渡すバイト列で、ここから先はバイト列に触れない。
/// `None` は「2.x の相手へは送らない」で、そのとき DEBUG を 1 行出す（2.x だけ）。
fn encode_for(
    version: ShioriVersion,
    negotiator: &mut CharsetNegotiator,
    req: &ShioriRequest<'_>,
    is_resource: bool,
) -> Option<Vec<u8>> {
    let encoded = match version {
        ShioriVersion::Shiori3 => build_request(req),
        ShioriVersion::Shiori2 => {
            let Some(encoded) = shiori2::build_request(req, is_resource) else {
                tracing::debug!(
                    target: "shiori2",
                    event = "shiori2_event_not_sent",
                    id = req.id,
                    "SHIORI/2.x の相手へは送らないイベント"
                );
                return None;
            };
            encoded
        }
        ShioriVersion::Shiori4 => shiori4::build_request(req),
    };
    negotiator.note_request(req.id, encoded.replaced);
    Some(encoded.bytes)
}

/// 1 往復の**後半**: 版の読み手で応答を解析し、応答ヘッダと置換の有無を記録する。
///
/// **GET だけが呼ぶ**（片道イベントの応答からは採用しない）。記録は `map_get_result`
/// より前に行う——応答の status が 204／400／500 であっても `Charset` ヘッダは採用対象である。
/// `ErrorLevel` つきで値を使う応答には、記録を 1 行書く（初めての中身は警告）。
/// `note_response` が記録する文字コード名は「採用後の現在値」であり、
/// 読み手が実際に復号に使った文字コードと一致する。2.x の値の見出しは要求の種類と資源の印で選ぶ。
/// 読めない応答は長さと 1 行目（先頭 80 バイトまで）を `error!` で書いてから返す
/// （ふつうの SHIORI のエラー応答と見分けるため）。
fn parse_for(
    version: ShioriVersion,
    negotiator: &mut CharsetNegotiator,
    req: &ShioriRequest<'_>,
    resp: &[u8],
    is_resource: bool,
) -> Result<ParsedResponse, ShioriError> {
    let parsed =
        parse_by_version(version, negotiator, req, resp, is_resource).inspect_err(|e| {
            // v4 の負の状態は helper がすでに記録している。
            if !matches!(e, ShioriError::Parse) {
                return;
            }
            tracing::error!(
                target: "areka-shiori-host",
                event = "shiori_response_unreadable",
                len = resp.len(),
                first_line = first_line_of(resp).as_ref(),
                id = req.id,
                "SHIORI の応答が読めない"
            );
        })?;
    negotiator.note_response(parsed.charset_header.as_deref(), parsed.decode_had_errors);
    warn_kept_value(negotiator, req, &parsed);
    Ok(parsed)
}

/// 版の読み手で応答を解析する（記録も採用もしない）。
fn parse_by_version(
    version: ShioriVersion,
    negotiator: &CharsetNegotiator,
    req: &ShioriRequest<'_>,
    resp: &[u8],
    is_resource: bool,
) -> Result<ParsedResponse, ShioriError> {
    let policy = negotiator.policy();
    match version {
        ShioriVersion::Shiori3 => parse_response(resp, policy),
        ShioriVersion::Shiori2 => {
            shiori2::parse_response(resp, policy, req.method, req.id, is_resource)
        }
        ShioriVersion::Shiori4 => shiori4::parse_response(resp),
    }
}

/// 応答の 1 行目（先頭 80 バイトまで）。
fn first_line_of(resp: &[u8]) -> std::borrow::Cow<'_, str> {
    let line = resp
        .split(|&b| b == b'\r' || b == b'\n')
        .next()
        .unwrap_or(&[]);
    String::from_utf8_lossy(&line[..line.len().min(80)])
}

/// 他のゴーストへの NOTIFY の応答の状態を判定する。
///
/// 400 番台・500 番台と、値を使わない（[`keeps_value`] でない）`ErrorLevel` つきを
/// 状態の番号つきのエラーにし、ほかは成功にする。
/// 値を使う `ErrorLevel` つきの応答は、記録を 1 行書く（初めての中身は警告）。
/// 交渉の状態は読むだけで採らない。読めない応答は `other_ghost_notify_unreadable` を
/// 警告で 1 行書いて `Ok(())` にする。
fn read_notify_status(
    version: ShioriVersion,
    negotiator: &mut CharsetNegotiator,
    req: &ShioriRequest<'_>,
    resp: &[u8],
    is_resource: bool,
) -> Result<(), RequestError> {
    match parse_by_version(version, negotiator, req, resp, is_resource) {
        Ok(parsed)
            if (400..600).contains(&parsed.status)
                || (parsed.error_level.is_some() && !keeps_value(&parsed)) =>
        {
            Err(RequestError::Shiori(ShioriError::Status {
                status: parsed.status,
                error_level: parsed.error_level,
                error_description: parsed.error_description,
            }))
        }
        Ok(parsed) => {
            warn_kept_value(negotiator, req, &parsed);
            Ok(())
        }
        Err(ShioriError::Parse) => {
            tracing::warn!(
                target: "areka-shiori-host",
                event = "other_ghost_notify_unreadable",
                len = resp.len(),
                first_line = first_line_of(resp).as_ref(),
                id = req.id,
                "他のゴーストへの NOTIFY の応答が読めない"
            );
            Ok(())
        }
        Err(e) => Err(RequestError::Shiori(e)),
    }
}

/// 確かめの往復の**後半**: 送受の結果から版を決める。往復の失敗は決められない（理由は失敗の表示）。
fn verdict_of_probe(result: Result<Vec<u8>, SendError>) -> VersionVerdict {
    match result {
        Ok(reply) => shiori2::decide_version(&reply),
        Err(err) => VersionVerdict::Undecided {
            reason: err.to_string(),
        },
    }
}

/// [`SendError`]（transport/handshake）を [`RequestError`]（統合語彙）へ写像する純関数。
///
/// **load-bearing な区別**: [`areka_shiori_host_ipc::IpcError::Timeout`] は [`RequestError::Timeout`] へ
/// 振り分け、`RequestError::Ipc` へは**含めない**。`RequestError::Ipc` が意図的に
/// `#[from]` を持たないのはこのためで、素の `IpcError` を自動変換で一律 `Ipc` へ流すと timeout 経路が
/// 潰れる。ここで手動で振り分ける:
/// - `SendError::Handshake(h)` → `RequestError::Handshake(h)`（未ハンドシェイク）
/// - `SendError::Ipc(IpcError::Timeout)` → `RequestError::Timeout`（wire timeout）
/// - `SendError::Ipc(其他)`（`SendFailed`／`CorruptFrame`）→ `RequestError::Ipc`（helper 死活の一態様）
fn map_send_error(err: SendError) -> RequestError {
    match err {
        // Handshake は #[from] を持つが、写像点の網羅を明示するため明示 variant で写す。
        SendError::Handshake(h) => RequestError::Handshake(h),
        // CRITICAL: Timeout は Timeout へ。Ipc へ潰さない。
        SendError::Ipc(areka_shiori_host_ipc::IpcError::Timeout) => RequestError::Timeout,
        SendError::Ipc(other) => RequestError::Ipc(other),
    }
}

/// `ErrorLevel` が付いていても値を使う応答か（204 を除く 200 番台で、値の見出しが在る）。
fn keeps_value(parsed: &ParsedResponse) -> bool {
    (200..300).contains(&parsed.status) && parsed.status != 204 && parsed.value.is_some()
}

/// `ErrorLevel` が付いていても値を使う応答を 1 行記録する（当たらない応答では何もしない）。
fn warn_kept_value(
    negotiator: &mut CharsetNegotiator,
    req: &ShioriRequest<'_>,
    parsed: &ParsedResponse,
) {
    if keeps_value(parsed) {
        record_error_level(negotiator, req, parsed);
    }
}

/// ふつうの NOTIFY の応答に `ErrorLevel` が在れば 1 行記録する（成否も文字コードも変えない）。
fn warn_notify_error_level(
    version: ShioriVersion,
    negotiator: &mut CharsetNegotiator,
    req: &ShioriRequest<'_>,
    resp: &[u8],
    is_resource: bool,
) {
    if let Ok(parsed) = parse_by_version(version, negotiator, req, resp, is_resource) {
        record_error_level(negotiator, req, &parsed);
    }
}

/// 応答の `ErrorLevel` を 1 行記録する（無ければ何もしない。同じ接続での同じ中身は DEBUG）。
fn record_error_level(
    negotiator: &mut CharsetNegotiator,
    req: &ShioriRequest<'_>,
    parsed: &ParsedResponse,
) {
    let Some(level) = parsed.error_level.as_deref() else {
        return;
    };
    let description = parsed.error_description.as_deref();
    warn_then_debug!(
        target: "areka-shiori-host",
        negotiator.first_error_level(req.id, level, description),
        event = "shiori_reply_with_error_level",
        method = match req.method {
            Method::Get => "GET",
            Method::Notify => "NOTIFY",
        },
        id = req.id,
        status = parsed.status,
        error_level = ?level,
        error_description = description.map(tracing::field::debug),
        "SHIORI の応答に ErrorLevel が付いている"
    );
}

/// [`ParsedResponse`] を GET の結果 `Result<Option<String>, RequestError>` へ写す純関数。
///
/// 意味論（順序が load-bearing）:
/// 1. **エラー条件を先に判定**: 400・500 と、値を使わない（[`keeps_value`] でない）
///    `ErrorLevel` つきは [`RequestError::Shiori`]（`ShioriError::Status{..}`）。204 より先に見るのは、
///    `ErrorLevel` の付いた 204 を黙って成功にしないため。
/// 2. `status == 204` → `Ok(None)`（成功・スクリプト無し）。
/// 3. それ以外（200・311・312・その他の許容 status）→ `Ok(parsed.value)`（200→Some(Value) or None・
///    311・312 は drop せず区別可能）。
///
/// 窓に依存しない純関数ゆえ単体テスト可能。
fn map_get_result(parsed: ParsedResponse) -> Result<Option<String>, RequestError> {
    if parsed.status == 400
        || parsed.status == 500
        || (parsed.error_level.is_some() && !keeps_value(&parsed))
    {
        return Err(RequestError::Shiori(ShioriError::Status {
            status: parsed.status,
            error_level: parsed.error_level,
            error_description: parsed.error_description,
        }));
    }
    if parsed.status == 204 {
        return Ok(None);
    }
    Ok(parsed.value)
}

/// [`map_get_result`] の値に、応答の `SecurityLevel` の生の値を添える（判定の順は変えない）。
pub fn map_get_reply(parsed: ParsedResponse) -> Result<Option<ValueReply>, RequestError> {
    let security_level = parsed.security_level.clone();
    Ok(map_get_result(parsed)?.map(|value| ValueReply {
        value,
        security_level,
    }))
}

/// 読めた応答を、状態・運ぶ見出し・判定に分ける純関数。
fn carried_reply(mut parsed: ParsedResponse) -> CarriedReply {
    CarriedReply {
        status: parsed.status,
        pass_thru: std::mem::take(&mut parsed.pass_thru),
        result: map_get_reply(parsed),
    }
}

#[cfg(test)]
#[path = "client_error_level_tests.rs"]
mod error_level_tests;

#[cfg(test)]
#[path = "client_shiori2_tests.rs"]
mod shiori2_tests;

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;
