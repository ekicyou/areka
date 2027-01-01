//! 受け口の 1 つの接続の扱いと、受け口のスレッドの回し。

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::inbox::{Inbox, Offer, Pickup};
use super::policy::{EXCHANGE_LIMIT, PICKUP_LIMIT};
use super::wire::{
    AnswerWord, BootAsk, HEAD_LEN, Head, KIND_REQUEST, MAX_BODY, RequestId, VERSION, answer_head,
    decode, read_head,
};

/// 取り出しの待ちを切り上げて、答えを書くために残す時間。
const ANSWER_RESERVE: Duration = Duration::from_millis(100);
/// 記録の回数を数えるために番号を覚えておく頼みの数。
const REMEMBERED: usize = 64;
/// 受け口を終えるまでに、続けて許す失敗の数。
const MAX_FAILURES: u32 = 5;

/// 受け口につながった 1 本の接続の口。
pub(crate) trait Connection {
    /// `buf` が埋まるまで読む。
    fn read_exact(&mut self, buf: &mut [u8], deadline: Instant) -> Result<(), ConnError>;
    /// `bytes` を全部書く。
    fn write_all(&mut self, bytes: &[u8], deadline: Instant) -> Result<(), ConnError>;
    /// 相手がまだつながっているか。
    fn peer_connected(&mut self) -> bool;
    /// 相手が閉じるか期限まで待ち、待ちが終わった理由を返す。閉じたときは `Broken`。
    fn wait_peer_close(&mut self, deadline: Instant) -> ConnError;
}

/// 相手を 1 つずつ受ける口。
pub(crate) trait Listener: Connection {
    /// 次の相手がつながるか、止める合図が来るまで待つ。
    fn next_client(&mut self) -> Result<(), ConnError>;
    /// 相手を切り、次の相手を待てるようにする。
    fn cut(&mut self) -> Result<(), ConnError>;
}

/// 接続の読み書きや待ちが終わった理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConnError {
    TimedOut,
    /// 受け口を止める合図が来た。
    Stopped,
    /// つながりが切れた（OS のエラーの番号）。
    Broken(u32),
}

/// 接続をまたいで、もう残した記録を覚える。受け口の回しが 1 つ持つ。
#[derive(Default)]
pub(crate) struct DoorLog {
    received: VecDeque<RequestId>,
    not_picked: VecDeque<RequestId>,
    closing: bool,
}

impl DoorLog {
    fn received(&mut self, ask: &BootAsk) {
        if first_time(&mut self.received, ask.id) {
            tracing::info!(
                event = "boot_request_received",
                ask = ?ask,
                "[boot_guard] 2 つ目の areka から頼みを受け取りました"
            );
        }
    }

    fn not_picked(&mut self, ask: &BootAsk, waited: Duration) {
        let ms = waited.as_millis() as u64;
        if first_time(&mut self.not_picked, ask.id) {
            tracing::warn!(
                event = "boot_request_not_picked",
                ask = ?ask,
                ms,
                "[boot_guard] UI が頼みを取り出さないので、受け取らずに返します"
            );
        } else {
            tracing::debug!(
                event = "boot_request_not_picked",
                ask = ?ask,
                ms,
                "[boot_guard] 送り直された頼みも、UI が取り出しません"
            );
        }
    }

    /// `id` は、版が違って読めなければ None。
    fn closing(&mut self, id: Option<RequestId>) {
        let id = id.map(tracing::field::debug);
        if !std::mem::replace(&mut self.closing, true) {
            tracing::info!(
                event = "boot_request_closing",
                id,
                "[boot_guard] 終わる途中なので、頼みを受け取りません"
            );
        } else {
            tracing::debug!(
                event = "boot_request_closing",
                id,
                "[boot_guard] まだ終わる途中なので、頼みを受け取りません"
            );
        }
    }
}

/// `id` を覚え、初めてなら真。覚えるのは新しい方から `REMEMBERED` 件。
fn first_time(ids: &mut VecDeque<RequestId>, id: RequestId) -> bool {
    if ids.contains(&id) {
        return false;
    }
    if ids.len() == REMEMBERED {
        ids.pop_front();
    }
    ids.push_back(id);
    true
}

/// 止める合図が来るか、接続を待てなくなるまで、相手を 1 つずつ扱う。
pub(crate) fn serve_clients(door: &mut impl Listener, inbox: &Inbox) {
    let mut log = DoorLog::default();
    let mut failures = 0;
    loop {
        let waited = door.next_client();
        if waited == Err(ConnError::Stopped) {
            return;
        }
        if waited.is_ok() {
            serve_connection(door, inbox, &mut log, Instant::now());
        }
        // 切れない口は、次の待ちが前の相手ですぐ終わる。待ちの失敗と同じに数えないと空回りする。
        let Err(error) = waited.and(door.cut()) else {
            failures = 0;
            continue;
        };
        failures += 1;
        tracing::warn!(
            event = "boot_door_wait_failed",
            ?error,
            failures,
            "[boot_guard] 受け口で次の相手を待てません"
        );
        if failures == MAX_FAILURES {
            tracing::error!(
                event = "boot_door_stopped",
                ?error,
                "[boot_guard] 受け口を終えます（2 つ目の areka からの頼みは受け取れません）"
            );
            return;
        }
    }
}

/// 1 つの接続を扱い、記録を残す。`now` はつながった時刻。切るのは呼び手。
pub(crate) fn serve_connection(
    conn: &mut impl Connection,
    inbox: &Inbox,
    log: &mut DoorLog,
    now: Instant,
) {
    let deadline = now + EXCHANGE_LIMIT;
    let mut first = [0; HEAD_LEN];
    if let Err(error) = conn.read_exact(&mut first, deadline) {
        return abandoned("頭を読み切れない", Some(error), None);
    }
    let head = read_head(first);
    let word = match head {
        Some(head) => answer_to(conn, inbox, log, head, deadline),
        None => Some(refused(AnswerWord::Malformed, "目印が違う", None)),
    };
    let Some(word) = word else { return };
    if let Err(error) = conn.write_all(&answer_head(word), deadline) {
        return abandoned("答えを書けない", Some(error), head);
    }
    // 読まれていない答えは、切ると捨てられる。
    let ended = conn.wait_peer_close(deadline);
    if ended == ConnError::TimedOut {
        abandoned("答えた後も相手が閉じない", Some(ended), head);
    }
}

/// 頭の続きを扱い、答えを決める。相手が居なくなれば None。
fn answer_to(
    conn: &mut impl Connection,
    inbox: &Inbox,
    log: &mut DoorLog,
    head: Head,
    deadline: Instant,
) -> Option<AnswerWord> {
    let refuse = |word, reason| Some(refused(word, reason, Some(head)));
    let body_len = head.body_len as usize;
    if body_len > MAX_BODY {
        return refuse(AnswerWord::TooLong, "本文が長すぎる");
    }
    // 断るときも読み切る。送り終えていない相手は答えを読めない。
    let mut body = vec![0; body_len];
    if let Err(error) = conn.read_exact(&mut body, deadline) {
        abandoned("本文を読み切れない", Some(error), Some(head));
        return None;
    }
    if head.version != VERSION {
        if inbox.is_closing() {
            log.closing(None);
            return Some(AnswerWord::Closing);
        }
        return refuse(AnswerWord::VersionMismatch, "版が違う");
    }
    if head.kind != KIND_REQUEST {
        return refuse(AnswerWord::Malformed, "頼みでない種類");
    }
    let ask = match decode(&body) {
        Ok(ask) => ask,
        Err(reason) => return refuse(AnswerWord::Malformed, reason),
    };
    // 1 つ目が止まっていた間にあきらめた相手の頼みは扱わない。
    if !conn.peer_connected() {
        abandoned("送り終えた相手がもう居ない", None, Some(head));
        return None;
    }

    let offered = Instant::now();
    let pickup = match inbox.offer(ask.clone()) {
        Offer::Closing => Pickup::Closing,
        Offer::Queued | Offer::AlreadyQueued => inbox.wait_picked(
            ask.id,
            pickup_wait(deadline.saturating_duration_since(offered)),
        ),
    };
    Some(match pickup {
        Pickup::Picked => {
            log.received(&ask);
            AnswerWord::Accepted
        }
        Pickup::Closing => {
            log.closing(Some(ask.id));
            AnswerWord::Closing
        }
        Pickup::NotPicked => {
            log.not_picked(&ask, offered.elapsed());
            AnswerWord::NotPicked
        }
    })
}

/// UI が頼みを取り出すのを待つ長さ。`left` は接続の期限までの残り。
fn pickup_wait(left: Duration) -> Duration {
    PICKUP_LIMIT.min(left.saturating_sub(ANSWER_RESERVE))
}

/// 断りを記録し、答えの語を返す。
fn refused(word: AnswerWord, reason: &str, head: Option<Head>) -> AnswerWord {
    tracing::warn!(
        event = "boot_request_refused",
        reason,
        bytes = head.map(|head| head.body_len),
        version = head.map(|head| head.version),
        "[boot_guard] 届いた頼みを断ります"
    );
    word
}

/// 途中で居なくなったか、止まった相手を記録する。受け口を止める合図で終わったときは残さない。
fn abandoned(reason: &str, error: Option<ConnError>, head: Option<Head>) {
    if error == Some(ConnError::Stopped) {
        return;
    }
    tracing::warn!(
        event = "boot_request_abandoned",
        reason,
        error = error.map(tracing::field::debug),
        bytes = head.map(|head| head.body_len),
        version = head.map(|head| head.version),
        "[boot_guard] 頼みを送る相手が途中で居なくなったか、止まっています"
    );
}

#[cfg(test)]
#[path = "door_tests.rs"]
mod tests;
