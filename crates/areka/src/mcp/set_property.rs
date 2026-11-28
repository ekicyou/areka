//! `set_property` の処理（書きの列・書きの結果から答えへの写し）。
//!
//! 答えの文の正本は `doc/ssp-mcp/areka-tools.md` の `set_property` の節の答えの表。

use std::sync::mpsc;

use areka_mcp::ToolOutcome;
use areka_mcp::tools::outcome;
use areka_mcp::tools::set_property::Layer;
use areka_sylphya::WriteOutcome;
use areka_sylphya::keytable::{ByName, KEY_TABLE, Refusal, rule_of};
use bevy_ecs::world::World;

const FAILED: &str = "failed to write the property";
const REFUSED: &str = "this property cannot be written by name";
const WITHHELD: &str = "areka is running read-only; nothing was written";

type Job = Box<dyn FnOnce() + Send>;

/// 名前で書く仕事を届いた順に 1 本のスレッドで行う書きの列（World の NonSend・最初の積み込みで起こす）。
struct WriteQueue(mpsc::Sender<(areka_actor::CarriedLog, Job)>);

/// 書きの列へ 1 件積む（無ければ起こす）。起こせない・積めないときは error! を 1 件残して Err。
#[cfg_attr(not(test), allow(dead_code))]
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
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn close(world: &mut World) {
    world.remove_non_send::<WriteQueue>();
}

/// 公開の鍵の表を引き直して断りの理由を読む（判断はしない）。
#[cfg_attr(not(test), allow(dead_code))]
fn refusal_of(name: &str) -> Option<Refusal> {
    match rule_of(KEY_TABLE, name).by_name {
        ByName::Refused(reason) => Some(reason),
        ByName::Writable => None,
    }
}

/// 書きの結果を答えにする。鍵の表は断ったときだけ引く。
#[cfg_attr(not(test), allow(dead_code))]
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
#[cfg_attr(not(test), allow(dead_code))]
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

#[cfg(test)]
#[path = "set_property_tests.rs"]
mod set_property_tests;
