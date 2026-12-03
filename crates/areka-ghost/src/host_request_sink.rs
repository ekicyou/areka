//! SHIORI からの問い合わせ・post・log を受ける本体の受け側。

use std::sync::Mutex;
use std::sync::mpsc::Sender;

use areka_kanade::KanadeMsg;
use areka_shiori_client::HostAnswer;
use areka_shiori_client::host_protocol::{
    Headers, ID_GETPROPERTY, ID_SETPROPERTY, REASON_FORBIDDEN, getproperty_response,
    rejection_response,
};
use areka_sylphya::{
    AskerContext, AskerId, DottedResolution, Kvs, PersistScope, SylphyaReader, WriteOutcome,
};

const LOG_TARGET: &str = "shiori4-host";

/// SHIORI からの問い合わせ・post・log を受ける本体の受け側。
///
/// 持つのは複製できる口だけで、錠はメソッドの中でだけ取る。
#[allow(dead_code)]
pub(crate) struct GhostHostSink {
    reader: SylphyaReader,
    asker: AskerContext,
    kvs: Kvs,
    kanade: Mutex<Option<Sender<KanadeMsg>>>,
}

#[allow(dead_code)]
impl GhostHostSink {
    /// 書き口は読み口から問い手で作る。
    pub(crate) fn new(reader: SylphyaReader, asker: AskerId, kanade: Sender<KanadeMsg>) -> Self {
        Self {
            kvs: reader.kvs(asker.clone()),
            reader,
            asker: AskerContext { asker },
            kanade: Mutex::new(Some(kanade)),
        }
    }

    /// 同期の問い合わせ（原文のヘッダ部分）に答える。sylphya だけを呼ぶ。
    pub(crate) fn answer(&self, request: &str) -> HostAnswer {
        let headers = Headers::parse(request);
        let id = headers.id();
        match id {
            Some(ID_GETPROPERTY) => match headers.reference(0) {
                Some(name) => self.get_property(name),
                None => invalid(id, None, "Reference0 is missing"),
            },
            Some(ID_SETPROPERTY) => match (headers.reference(0), headers.reference(1)) {
                (Some(name), Some(value)) => self.set_property(name, value),
                (name, _) => invalid(id, name, "Reference0 or Reference1 is missing"),
            },
            _ => invalid(id, None, "unknown ID"),
        }
    }

    fn get_property(&self, name: &str) -> HostAnswer {
        let value = match self.reader.resolve_dotted_str(&self.asker, name) {
            DottedResolution::Value(v) => Some(v),
            DottedResolution::NotFound => None,
        };
        getproperty_response(value.as_deref()).into()
    }

    fn set_property(&self, name: &str, value: &str) -> HostAnswer {
        write_answer(self.kvs.set(PersistScope::Ghost, name, value), name)
    }
}

fn write_answer(outcome: WriteOutcome, name: &str) -> HostAnswer {
    match outcome {
        WriteOutcome::Written => getproperty_response(None).into(),
        WriteOutcome::Refused => {
            tracing::info!(
                target: LOG_TARGET,
                event = "host_request_refused",
                id = ID_SETPROPERTY,
                name,
                "the property cannot be written by name"
            );
            rejection_response(Some(REASON_FORBIDDEN)).into()
        }
        WriteOutcome::Withheld => {
            tracing::info!(
                target: LOG_TARGET,
                event = "host_request_withheld",
                id = ID_SETPROPERTY,
                name,
                "read-only run; the property was not written"
            );
            rejection_response(Some(REASON_FORBIDDEN)).into()
        }
        WriteOutcome::Failed(failure) => {
            tracing::error!(
                target: LOG_TARGET,
                event = "host_request_failed",
                id = ID_SETPROPERTY,
                name,
                failure = ?failure,
                "failed to write the property"
            );
            HostAnswer {
                status: 500,
                body: String::new(),
            }
        }
    }
}

fn invalid(id: Option<&str>, name: Option<&str>, reason: &'static str) -> HostAnswer {
    tracing::warn!(
        target: LOG_TARGET,
        event = "host_request_invalid",
        id,
        name,
        reason,
        "invalid host request"
    );
    rejection_response(None).into()
}

#[cfg(test)]
#[path = "host_request_sink_tests.rs"]
mod tests;
