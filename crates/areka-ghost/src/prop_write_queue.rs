//! `\![set,property]` の書きを届いた順に 1 本のスレッドで書く書きの列。
//!
//! 受け口は [`PropWriteQueue::enqueue`] で積むだけで返事を待たない。列のスレッドが書く口
//! （[`PropWritePort`]）を呼び、結果を記録する。次の台本の値を読む前は
//! [`PropWriteQueue::settle`] で、それまでに積んだ書きが済むのを待つ。値そのものは記録に載せない。

use std::convert::Infallible;
use std::ops::ControlFlow;
use std::sync::mpsc::Sender;

use areka_actor::{ActorHandle, ReplySender, reply_channel, run_inbox, spawn_actor};
use areka_sylphya::{AskerId, PersistScope, SylphyaReader, WriteOutcome};
use tracing::{debug, error, info};

use crate::runtime::SystemVarSource;

/// 名前で書く口（本番は Kvs::set をゴーストの層で呼ぶ・試験は偽の口）。
pub type PropWritePort = Box<dyn Fn(&str, &str) -> WriteOutcome + Send>;

enum PropWriteMsg {
    Write { name: String, value: String },
    Settle(ReplySender<()>),
}

/// 書きの列の送信端（clone できる）。
#[derive(Clone)]
pub struct PropWriteQueue {
    tx: Sender<PropWriteMsg>,
}

/// 列のアクターが止まっている。
#[derive(Debug, PartialEq, Eq)]
pub struct PropWriteQueueGone;

impl PropWriteQueue {
    /// 書きを 1 件積む（待たない）。
    pub fn enqueue(&self, name: &str, value: &str) -> Result<(), PropWriteQueueGone> {
        self.tx
            .send(PropWriteMsg::Write {
                name: name.to_string(),
                value: value.to_string(),
            })
            .map_err(|_| PropWriteQueueGone)
    }

    /// それまでに積んだ書きが全部済むまで待つ。
    pub fn settle(&self) -> Result<(), PropWriteQueueGone> {
        let (reply, done) = reply_channel();
        self.tx
            .send(PropWriteMsg::Settle(reply))
            .map_err(|_| PropWriteQueueGone)?;
        done.recv().map_err(|_| PropWriteQueueGone)
    }
}

/// 列を起こす（送信端と join ハンドル）。
pub fn spawn_prop_write_queue(port: PropWritePort) -> (PropWriteQueue, ActorHandle) {
    let (tx, handle) = spawn_actor("prop-write-queue", move |rx| {
        run_inbox(rx, |msg| {
            match msg {
                PropWriteMsg::Write { name, value } => record(&name, port(&name, &value)),
                PropWriteMsg::Settle(reply) => {
                    if reply.send(()).is_err() {
                        debug!(
                            event = "property_write_settle_abandoned",
                            "PropWriteQueue: 待ち合わせの呼び手がもう居ない"
                        );
                    }
                }
            }
            Ok::<_, Infallible>(ControlFlow::Continue(()))
        });
    });
    (PropWriteQueue { tx }, handle)
}

fn record(name: &str, outcome: WriteOutcome) {
    match outcome {
        WriteOutcome::Written => debug!(
            event = "property_set_written",
            name, "PropWriteQueue: 名前で書いた"
        ),
        // 断った理由の warn! は sylphya が 1 件だけ出す。
        WriteOutcome::Refused => debug!(
            event = "property_set_refused",
            name, "PropWriteQueue: 名前では書けない鍵なので書かなかった"
        ),
        WriteOutcome::Rejected(reason) => debug!(
            event = "property_set_refused",
            name, reason, "PropWriteQueue: 値の置き場が断ったので書かなかった"
        ),
        WriteOutcome::Withheld => info!(
            event = "property_set_withheld",
            name, "PropWriteQueue: 読み取りだけの走りなので書くのを控えた"
        ),
        WriteOutcome::Failed(reason) => error!(
            event = "property_set_failed",
            name,
            reason = ?reason,
            "PropWriteQueue: 書けなかった"
        ),
    }
}

/// 本番の書く口（ゴーストの層・ゴースト自身の問い手）。
pub fn ghost_layer_port(reader: SylphyaReader, asker: AskerId) -> PropWritePort {
    let kvs = reader.kvs(asker);
    Box::new(move |name, value| kvs.set(PersistScope::Ghost, name, value))
}

/// 源を呼ぶ前に列の待ち合わせを行う源を返す。
pub(crate) fn settled_source(queue: PropWriteQueue, source: SystemVarSource) -> SystemVarSource {
    Box::new(move |script| {
        if queue.settle().is_err() {
            error!(
                event = "property_write_settle_failed",
                "PropWriteQueue: 列が止まっているので待たずに読む"
            );
        }
        source(script)
    })
}

#[cfg(test)]
#[path = "prop_write_queue_tests.rs"]
mod prop_write_queue_tests;
