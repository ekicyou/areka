//! 殻の SSTP の 3 つの入口の返事（返事の控え・最初の往復の写し・返事の組み立てと送り）。
//!
//! 振り分けの腕が運行表へ渡す前の状態で受け付けの判定と返信端を控え（[`SstpReply`]）、一括の処理の
//! 後に [`answer`] で 1 回だけ送る。最初の往復の写し（[`FirstReply`]）は汎用の通知の入口の返事
//! （[`RaiseOutcome`]）にも使う。エラー応答を返事なしへ畳む写し（[`fold_error_response`]）もここに置く。

use areka_actor::ReplySender;

use crate::change::RaiseOutcome;
use crate::msg::{EventId, ShioriFailure, ShioriOutcome, SstpQuery};
use crate::pass_thru::AnswerFacts;
use crate::schedule::sstp::SstpAsk;
use crate::schedule::{Input, State};
use crate::shiori::ShioriProbe;
use crate::sstp::{QueryAnswer, SstpNotifyOutcome, SstpQueryOutcome, SstpSendOutcome};

/// 送出点がエラー応答を返事なしへ畳んだ印（`status` は状態の番号つきの失敗のときだけ `Some`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Folded {
    pub(crate) status: Option<u16>,
}

/// エラー応答だけを返事なしへ写し、畳んだ印を添える（ほかの結果はそのまま返す）。
pub(crate) fn fold_error_response(
    method: &'static str,
    id: &EventId,
    outcome: ShioriOutcome,
) -> (ShioriOutcome, Option<Folded>) {
    // エラー応答（400・500 など）は致命の失敗にせず「返事なし」に写す。
    // GET は 204 相当の NoContent、NOTIFY は Notified として再投入する。
    // 運行表は応答が GET か NOTIFY かを知らないので、種別を知るここで写す。回数の閾値は置かない。
    // 他の 4 種（接続・期限切れ・通信・内部）は Failed のまま（Fault の判断は運行表のまま）。
    let (e, status) = match outcome {
        ShioriOutcome::Failed(ShioriFailure::Shiori(e)) => (e, None),
        ShioriOutcome::Failed(ShioriFailure::Status { status, detail }) => (detail, Some(status)),
        other => return (other, None),
    };
    tracing::warn!(
        target: "kanade",
        event = "shiori_error_response",
        method,
        id = %id.as_str(),
        error = %e,
        "SHIORI がエラー応答——返事なし（204）と同じ扱いで会話を続ける"
    );
    let folded = if method == "GET" {
        ShioriOutcome::NoContent
    } else {
        ShioriOutcome::Notified
    };
    (folded, Some(Folded { status }))
}

/// 最初の一括の往復の結果（`ShioriOutcome` は複製できないので殻が写す）。
#[derive(Debug)]
pub(crate) enum FirstReply {
    Script(String),
    /// `folded` はエラー応答を畳んだ返事なしのときだけ `Some`。
    NoReply {
        folded: Option<Folded>,
    },
    Failed,
}

/// 空でない（空白だけも含む・[`crate::schedule::has_script`]）`Value` → Script、空の `Value`・`NoContent`・
/// `Notified`・`Unloaded` → NoReply（送出点の畳んだ印 `folded` を持つ）、`Failed` → Failed。
///
/// エラー応答は送出点（`round_trip_folding`）で既に 204／NOTIFY の完了へ写っているので返事なしになる。
/// `Unloaded` は通知の入口の往復からは生じないが、写しの表を閉じるため返事なしに置く。
pub(crate) fn first_reply_of(outcome: &ShioriOutcome, folded: Option<Folded>) -> FirstReply {
    match outcome {
        ShioriOutcome::Value(script, _) if crate::schedule::has_script(script) => {
            FirstReply::Script(script.clone())
        }
        ShioriOutcome::Value(_, _)
        | ShioriOutcome::NoContent
        | ShioriOutcome::Notified
        | ShioriOutcome::Unloaded => FirstReply::NoReply { folded },
        ShioriOutcome::Failed(_) => FirstReply::Failed,
    }
}

impl FirstReply {
    /// `RaiseEvent` の返事への写し（空でない台本 → Script・返事なし → NoReply・失敗 → Failed）。
    pub(crate) fn raise_outcome(&self) -> RaiseOutcome {
        match self {
            FirstReply::Script(_) => RaiseOutcome::Script,
            FirstReply::NoReply { .. } => RaiseOutcome::NoReply,
            FirstReply::Failed => RaiseOutcome::Failed,
        }
    }
}

/// 外から頼まれたイベントの「受け付けた」の控え: 普段の状態（運行表の腕と同じ
/// [`crate::schedule::sstp::accepts`]）で、かつ名前と Reference が検査を満たすときだけ真。
///
/// 検査を破った知らせは運行表の腕が `warn!` 1 件だけ残して送らないので、受け付けなかったと控え、
/// 殻の「受け付けたのに往復が無い」の `warn!` を重ねない。
pub(crate) fn notify_accepted(state: &State, event: &str, references: &[String]) -> bool {
    crate::schedule::sstp::accepts(state) && crate::sstp::validate_notify(event, references).is_ok()
}

/// 返事の控え（運行表へ渡す前の状態での受け付けの判定と返信端）。
pub(crate) enum SstpReply {
    Send {
        reply: ReplySender<SstpSendOutcome>,
        accepted: bool,
    },
    Notify {
        reply: ReplySender<SstpNotifyOutcome>,
        accepted: bool,
    },
    Query {
        reply: ReplySender<SstpQueryOutcome>,
        accepted: bool,
        /// 回り役が応答の事実を書く置き場。
        probe: ShioriProbe,
    },
}

/// 組つきの問い合わせを運行表の入力へ写し、返事の控えを添える（運行表の道は `SstpNotify` と同じ）。
pub(crate) fn query_input(
    state: &State,
    query: SstpQuery,
    probe: &ShioriProbe,
) -> (Input, SstpReply) {
    let SstpQuery {
        event,
        references,
        pass_thru,
        reply,
    } = query;
    let pending = SstpReply::Query {
        reply,
        accepted: notify_accepted(state, &event, &references),
        probe: probe.clone(),
    };
    let input = Input::SstpNotify {
        event,
        references,
        ask: SstpAsk::mcp_query(pass_thru),
    };
    (input, pending)
}

/// 一括の処理の後に返事を組んで 1 回だけ送る。`stopped` は一括の処理が止まりで終わったこと。
///
/// 受け手が居ない（待ちの上限で先に答えた）のは異常ではないので `debug!` だけで運行を続ける。
pub(crate) fn answer(pending: SstpReply, stopped: bool, first: Option<FirstReply>) {
    let sent = match pending {
        SstpReply::Send { reply, accepted } => {
            let outcome = match (stopped, accepted) {
                (true, _) => SstpSendOutcome::Failed,
                (false, true) => SstpSendOutcome::Accepted,
                (false, false) => SstpSendOutcome::NotAccepted,
            };
            reply.send(outcome).is_ok()
        }
        SstpReply::Notify { reply, accepted } => {
            let outcome = match (stopped, accepted, first) {
                (true, _, _) => SstpNotifyOutcome::Failed,
                (false, false, _) => SstpNotifyOutcome::NotAccepted,
                (false, true, Some(FirstReply::Script(s))) => SstpNotifyOutcome::Script(s),
                (false, true, Some(FirstReply::NoReply { .. })) => SstpNotifyOutcome::NoScript,
                (false, true, Some(FirstReply::Failed)) => SstpNotifyOutcome::Failed,
                (false, true, None) => {
                    warn_no_round_trip();
                    SstpNotifyOutcome::NotAccepted
                }
            };
            reply.send(outcome).is_ok()
        }
        SstpReply::Query {
            reply,
            accepted,
            probe,
        } => {
            // どの道でも置き場を空にし、次の問いに残さない。
            let facts = probe.take_answer();
            let outcome = match (stopped, accepted, first) {
                (true, _, _) => SstpQueryOutcome::Failed,
                (false, false, _) => SstpQueryOutcome::NotAccepted,
                (false, true, None) => {
                    warn_no_round_trip();
                    SstpQueryOutcome::NotAccepted
                }
                (false, true, Some(FirstReply::Failed)) => SstpQueryOutcome::Failed,
                (false, true, Some(FirstReply::Script(s))) => query_outcome(facts, Some(s)),
                (false, true, Some(FirstReply::NoReply { .. })) => query_outcome(facts, None),
            };
            reply.send(outcome).is_ok()
        }
    };
    if !sent {
        tracing::debug!(target: "kanade", event = "sstp_reply_dropped", "SSTP の結果の受け手が居ない——返事は捨てて運行を続ける");
    }
}

/// 受け付けたなら運行表は必ず GET を 1 回出すので、構造上は起きない。
fn warn_no_round_trip() {
    tracing::warn!(target: "kanade", event = "sstp_notify_no_round_trip", "受け付けた外からのイベントに往復が無い——受け付けなかったと答える");
}

/// 応答の在った問い合わせの返事（事実が無いのは、殻と回り役の置き場が別物のときだけ）。
fn query_outcome(facts: Option<AnswerFacts>, script: Option<String>) -> SstpQueryOutcome {
    match facts {
        Some(AnswerFacts::Answered {
            status,
            headers,
            is_error,
        }) => SstpQueryOutcome::Answered(QueryAnswer {
            status,
            headers,
            is_error,
            script,
        }),
        Some(AnswerFacts::Unreadable) => SstpQueryOutcome::Unreadable,
        None => {
            tracing::warn!(target: "kanade", event = "sstp_query_no_facts", "問い合わせの応答は在るのに応答の事実が無い——読めない応答と答える");
            SstpQueryOutcome::Unreadable
        }
    }
}

#[cfg(test)]
#[path = "actor_query_tests.rs"]
mod query_tests;
