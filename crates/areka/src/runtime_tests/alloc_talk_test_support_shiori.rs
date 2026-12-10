//! トークの檻の記録を残さない偽の SHIORI と、足場の組み方の選び。

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use areka_kanade::{ShioriBackend, ShioriUnblock};
use areka_runtime::shell_box_assets::ShellBoxAssets;
use areka_shiori_client::{
    Charset, CharsetPolicy, ExitKind, HelperStatus, Method, RequestError, RequestHeaders,
    ShutdownError, ValueReply, build_request, map_get_reply, parse_response, request_of,
};

use super::ScriptedShioriBackend;

/// イベントの id ごとの決まった応答（`None` は 204）。
pub(super) type CountingTable = BTreeMap<&'static str, Option<String>>;

/// 足場の組み方の選び。既定は表の空の偽の SHIORI と、kanade の送り口の無い席と、検体のシェルの箱。
#[derive(Default)]
pub(super) struct CageWiring {
    pub(super) table: CountingTable,
    /// 席を kanade の送り口つきで据える（バルーンの時間切れを kanade へ届ける）。
    pub(super) seat_with_kanade: bool,
    pub(super) boxes: Option<ShellBoxAssets>,
    /// SHIORI から返ったトークの間は UI のフレームを回さず、出た物を山に積ませてから捌く。
    pub(super) piled_shiori_talks: bool,
}

#[derive(Clone, Default)]
pub(super) struct CountingHandle {
    pub(super) armed: Arc<AtomicBool>,
    pub(super) calls: Arc<AtomicUsize>,
    /// 値つきで答えた GET の数（返った台本のトークの数）。
    pub(super) scripts: Arc<AtomicUsize>,
}

/// 記録を残さない偽の SHIORI。腕を入れる前は起動の台本へ渡し、入れた後は表から答えて数だけを残す。
///
/// 答えるたびに要求を SHIORI/3.0 の形に符号化し、組んだ応答を本番と同じ読みで読む。
pub(super) struct CountingShioriBackend {
    pub(super) inner: ScriptedShioriBackend,
    pub(super) table: CountingTable,
    pub(super) counts: CountingHandle,
}

impl CountingShioriBackend {
    fn armed(&self) -> bool {
        self.counts.armed.load(Ordering::Relaxed)
    }

    fn answer(
        &self,
        method: Method,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<Option<ValueReply>, RequestError> {
        let Some(reply) = self.table.get(id) else {
            panic!("CountingShioriBackend: 表に無い id {id}");
        };
        self.counts.calls.fetch_add(1, Ordering::Relaxed);
        std::hint::black_box(build_request(&request_of(
            method,
            id,
            references,
            status,
            *headers,
            Charset::UTF_8,
        )));
        let response = match (method, reply) {
            (Method::Get, Some(value)) => {
                self.counts.scripts.fetch_add(1, Ordering::Relaxed);
                format!("SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: {value}\r\n\r\n")
            }
            _ => String::from("SHIORI/3.0 204 No Content\r\nCharset: UTF-8\r\n\r\n"),
        };
        let parsed = parse_response(
            response.as_bytes(),
            CharsetPolicy::Negotiate(Charset::UTF_8),
        )
        .expect("組んだ応答は読める");
        map_get_reply(parsed)
    }
}

const SENDER: &str = "areka";

impl ShioriBackend for CountingShioriBackend {
    fn get(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        if !self.armed() {
            return self.inner.get(id, references, status);
        }
        let headers = RequestHeaders::internal(SENDER);
        Ok(self
            .answer(Method::Get, id, references, status, &headers)?
            .map(|reply| reply.value))
    }

    fn notify(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<(), RequestError> {
        if !self.armed() {
            return self.inner.notify(id, references, status);
        }
        let headers = RequestHeaders::internal(SENDER);
        self.answer(Method::Notify, id, references, status, &headers)
            .map(drop)
    }

    fn get_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<Option<ValueReply>, RequestError> {
        if !self.armed() {
            return self.inner.get_with_headers(id, references, status, headers);
        }
        self.answer(Method::Get, id, references, status, headers)
    }

    fn notify_with_headers(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
        headers: &RequestHeaders<'_>,
    ) -> Result<(), RequestError> {
        if !self.armed() {
            return self
                .inner
                .notify_with_headers(id, references, status, headers);
        }
        self.answer(Method::Notify, id, references, status, headers)
            .map(drop)
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        self.inner.unload()
    }

    fn status(&mut self) -> HelperStatus {
        self.inner.status()
    }

    fn unblock_handle(&self) -> Option<ShioriUnblock> {
        self.inner.unblock_handle()
    }
}
