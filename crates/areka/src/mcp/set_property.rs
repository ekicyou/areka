//! `set_property` の処理（宛先の問い手で書く仕事を積んで後から答える・書きの列・書きの結果から答えへの写し）。
//!
//! 答えの文の正本は `doc/ssp-mcp/areka-tools.md` の `set_property` の節の答えの表。

use std::sync::mpsc;

use areka_ghost::sylphya_wiring::ghost_asker_id;
use areka_mcp::ToolOutcome;
use areka_mcp::tools::set_property::{Args, Layer};
use areka_mcp::tools::{ReplyTo, outcome};
use areka_session::ghost_session::{GhostSeats, only_seat};
use areka_sylphya::WriteOutcome;
use areka_sylphya::keytable::{ByName, KEY_TABLE, Refusal, rule_of};
use areka_sylphya::persist::PersistScope;
use bevy_ecs::world::World;

use super::get_property::UNAVAILABLE;
use super::resolve::{self, ActiveGhost, listed_value};

const FAILED: &str = "failed to write the property";
const REFUSED: &str = "this property cannot be written by name";
const WITHHELD: &str = "areka is running read-only; nothing was written";

type Job = Box<dyn FnOnce() + Send>;

/// 名前で書く仕事を届いた順に 1 本のスレッドで行う書きの列（World の NonSend・最初の積み込みで起こす）。
struct WriteQueue(mpsc::Sender<(areka_actor::CarriedLog, Job)>);

/// 書きの列へ 1 件積む（無ければ起こす）。起こせない・積めないときは error! を 1 件残して Err。
fn push(world: &mut World, job: Job) -> Result<(), ()> {
    let carried = (areka_actor::CarriedLog::here(), job);
    let tx = match world.get_non_send::<WriteQueue>() {
        Some(queue) => queue.0.clone(),
        None => {
            let (tx, rx) = mpsc::channel::<(areka_actor::CarriedLog, Job)>();
            let spawned = std::thread::Builder::new()
                .name("mcp-set-property".to_owned())
                .spawn(move || {
                    for (log, job) in rx {
                        let _log = log.enter();
                        // panic した仕事の結果の送り手は落ち、受け手の側が error! で答える。
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    }
                });
            if let Err(e) = spawned {
                tracing::error!(
                    event = "mcp_set_property_queue_failed",
                    reason = "spawn",
                    detail = %e,
                    "[mcp] set_property: 書きの列のスレッドを起こせない"
                );
                return Err(());
            }
            world.insert_non_send(WriteQueue(tx.clone()));
            tx
        }
    };
    if tx.send(carried).is_err() {
        tracing::error!(
            event = "mcp_set_property_queue_failed",
            reason = "gone",
            "[mcp] set_property: 書きの列のスレッドが居ないので積めない"
        );
        close(world);
        return Err(());
    }
    Ok(())
}

/// 書きの列を外す。スレッドは今の仕事を終えてから抜け、ここでは待たない。
pub(super) fn close(world: &mut World) {
    world.remove_non_send::<WriteQueue>();
}

/// 公開の鍵の表を引き直して断りの理由を読む（判断はしない）。
fn refusal_of(name: &str) -> Option<Refusal> {
    match rule_of(KEY_TABLE, name).by_name {
        ByName::Refused(reason) => Some(reason),
        ByName::Writable => None,
    }
}

/// 書きの結果を答えにする。鍵の表は断ったときだけ引く。
fn answer_reading_the_table(
    outcome: WriteOutcome,
    layer: Layer,
    ghost: &str,
    property_name: &str,
) -> ToolOutcome {
    let refusal = match outcome {
        WriteOutcome::Refused => refusal_of(property_name),
        _ => None,
    };
    answer(outcome, layer, refusal, ghost, property_name)
}

/// 書きの結果と断りの理由を答えの文にする。控えたときと理由が引けない断りのときだけ記録を 1 件残す。
///
/// 読めない名前の断りは理由の引けない断りと同じ文で答え、記録は残さない（sylphya が warn を 1 件出す）。
fn answer(
    outcome: WriteOutcome,
    layer: Layer,
    refusal: Option<Refusal>,
    ghost: &str,
    property_name: &str,
) -> ToolOutcome {
    match outcome {
        WriteOutcome::Written => outcome::ok(&format!("written to the {} layer", layer.as_str())),
        WriteOutcome::Refused => match refusal {
            Some(reason) => {
                let why = match reason {
                    Refusal::RuntimeCommand => "reserved as a runtime command",
                    Refusal::FixedWriterOnly => "only areka itself writes it",
                    Refusal::NotSettable => "a canonical name that cannot be set",
                    Refusal::Unreadable => return outcome::ng(REFUSED),
                };
                outcome::ng(format!("{REFUSED} ({why})"))
            }
            None => {
                tracing::error!(
                    event = "mcp_set_property_reason_missing",
                    ghost,
                    property_name,
                    "[mcp] set_property: 断られたのに鍵の表から断りの理由が引けない"
                );
                outcome::ng(REFUSED)
            }
        },
        WriteOutcome::Failed(_) => outcome::ng(FAILED),
        WriteOutcome::Withheld => {
            tracing::warn!(
                event = "mcp_set_property_withheld",
                ghost,
                property_name,
                layer = layer.as_str(),
                "[mcp] set_property: 読み取りだけの走りなので書かなかった"
            );
            outcome::ng(WITHHELD)
        }
    }
}

/// 宛先のゴースト自身の問い手の口で書く仕事を積み、結果は覗く関数で後から 1 回答える。
///
/// UI スレッドでは書きの返事を待たない。名前と値は手直しせずに渡す。
pub(super) fn handle(world: &mut World, ghost: &ActiveGhost, args: Args, reply: ReplyTo) {
    let kvs = only_seat(world)
        .and_then(|seat| world.get_non_send::<GhostSeats>()?.get(seat))
        .and_then(|session| session.runtime())
        .map(|runtime| {
            runtime
                .sylphya_reader()
                .kvs(ghost_asker_id(&runtime.mount().shiori.dir))
        });
    let Some(kvs) = kvs else {
        tracing::warn!(
            event = "mcp_set_property_unavailable",
            ghost = listed_value(ghost).as_str(),
            property_name = args.property_name.as_str(),
            "[mcp] set_property: 宛先のゴーストの実行系が見つからない"
        );
        reply.send(outcome::ng(UNAVAILABLE));
        return;
    };
    let Args {
        property_name,
        value,
        layer,
        ..
    } = args;
    let scope = match layer {
        Layer::App => PersistScope::App,
        Layer::Ghost => PersistScope::Ghost,
        Layer::Shell => PersistScope::Shell,
        Layer::Balloon => PersistScope::Balloon,
    };
    let (tx, rx) = mpsc::channel();
    let name = property_name.clone();
    let job: Job = Box::new(move || {
        let _ = tx.send(kvs.set(scope, &name, &value));
    });
    if push(world, job).is_err() {
        reply.send(outcome::ng(FAILED));
        return;
    }
    let ghost = ghost.clone();
    super::later(world, reply, move |w| {
        peek(w, &ghost, &rx, layer, &property_name)
    });
}

/// 1 フレームぶん覗く。起動中のゴーストが積んだ時と違えば結果を待たずに断る。
fn peek(
    world: &World,
    ghost: &ActiveGhost,
    rx: &mpsc::Receiver<WriteOutcome>,
    layer: Layer,
    property_name: &str,
) -> Option<ToolOutcome> {
    if resolve::active(world).as_ref() != Some(ghost) {
        tracing::debug!(
            tool = "set_property",
            reason = resolve::NOT_ACTIVE,
            "[mcp] 答えられない"
        );
        return Some(outcome::ng(resolve::NOT_ACTIVE));
    }
    let label = listed_value(ghost);
    match rx.try_recv() {
        Ok(written) => Some(answer_reading_the_table(
            written,
            layer,
            &label,
            property_name,
        )),
        Err(mpsc::TryRecvError::Empty) => None,
        Err(mpsc::TryRecvError::Disconnected) => {
            tracing::error!(
                event = "mcp_set_property_job_lost",
                ghost = label.as_str(),
                property_name,
                "[mcp] set_property: 書きの仕事が答えずに消えた"
            );
            Some(outcome::ng(FAILED))
        }
    }
}

#[cfg(test)]
#[path = "set_property_tests.rs"]
mod set_property_tests;
