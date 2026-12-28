//! `set_property` の処理（宛先の問い手で書く仕事を積んで後から答える・書きの列・書きの結果から答えへの写し）。
//!
//! 答えの文の正本は `doc/ssp-mcp/areka-tools.md` の `set_property` の節の答えの表。

use std::sync::mpsc;

use areka_ghost::AliasKind;
use areka_mcp::ToolOutcome;
use areka_mcp::tools::set_property::{Args, Layer};
use areka_mcp::tools::{ReplyTo, outcome};
use areka_session::roots::alias::{ALIAS_SPECS, AliasSpec, RowRefusal, check_for_write};
use areka_session::roots::alias_env_set;
use areka_sylphya::WriteOutcome;
use areka_sylphya::keytable::{ByName, KEY_TABLE, Refusal, rule_of};
use areka_sylphya::persist::PersistScope;
use bevy_ecs::world::World;

use areka_placement::raise_on_talk::{seat_raise_on_talk, write_raise_on_talk};
use areka_runtime::scaling_write::{seat_scaling_sender, write_scaling};

use crate::settings::{log_keep, raise_on_talk};
use crate::write_queue::{Job, push};

use super::get_property::UNAVAILABLE;
use super::resolve::{self, ActiveGhost, listed_value};
use super::set_property_impact::record_if_kept;
use super::set_property_log_keep::{check as check_days, is_log_keep};
use super::set_property_raise_on_talk::{check as check_raise, is_raise_on_talk};
use super::set_property_scaling::{check_and_log, scaling_key};

const FAILED: &str = "failed to write the property";
const REFUSED: &str = "this property cannot be written by name";
const WITHHELD: &str = "areka is running read-only; nothing was written";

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
        WriteOutcome::Rejected(reason) => outcome::ng(format!("{reason}; nothing was written")),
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

/// App の層で鍵の表がエイリアスの行に当てる名前なら、その組。
fn alias_spec(layer: Layer, name: &str) -> Option<&'static AliasSpec> {
    if layer != Layer::App {
        return None;
    }
    let row = rule_of(KEY_TABLE, name);
    ALIAS_SPECS
        .iter()
        .find(|spec| std::ptr::eq(row, rule_of(KEY_TABLE, spec.key)))
}

fn kind_label(spec: &AliasSpec) -> &'static str {
    spec.key.rsplit('.').next().unwrap_or(spec.key)
}

/// エイリアスの表の書きの結果を答えにする。行を断ったときに info を 1 件残す。
fn alias_answer(
    result: Result<WriteOutcome, Vec<RowRefusal>>,
    spec: &AliasSpec,
    ghost: &str,
    property_name: &str,
) -> ToolOutcome {
    let kind = kind_label(spec);
    match result {
        Ok(WriteOutcome::Written) => {
            outcome::ok("written to the app layer; aliases take effect from the next start")
        }
        Ok(other) => answer_reading_the_table(other, Layer::App, ghost, property_name),
        Err(refusals) => {
            tracing::info!(
                event = "mcp_set_property_alias_refused",
                kind,
                rows = refusals.len(),
                "[mcp] set_property: エイリアスの表の行を断ったので書かなかった"
            );
            let listed: Vec<String> = refusals
                .iter()
                .map(|r| format!("{} ({})", r.row, r.reason))
                .collect();
            outcome::ng(format!("alias rows refused: {}", listed.join("; ")))
        }
    }
}

/// その種類の環境変数が効いていれば、書かずに断る答え。
fn alias_env_lock(spec: &AliasSpec, env_set: fn(AliasKind) -> bool) -> Option<ToolOutcome> {
    if !env_set(spec.kind) {
        return None;
    }
    tracing::info!(
        event = "mcp_set_property_alias_env_locked",
        kind = kind_label(spec),
        env = spec.env,
        "[mcp] set_property: エイリアスの表は環境変数が置き換えているので書かなかった"
    );
    Some(outcome::ng(format!(
        "the alias table is overridden by {}; nothing was written",
        spec.env
    )))
}

/// 宛先のゴースト自身の問い手の口で書く仕事を積み、結果は覗く関数で後から 1 回答える。
///
/// UI スレッドでは書きの返事を待たない。名前と値は手直しせずに渡す。
pub(super) fn handle(world: &mut World, ghost: &ActiveGhost, args: Args, reply: ReplyTo) {
    handle_with_env(world, ghost, args, reply, alias_env_set);
}

fn handle_with_env(
    world: &mut World,
    ghost: &ActiveGhost,
    args: Args,
    reply: ReplyTo,
    env_set: fn(AliasKind) -> bool,
) {
    let Some(kvs) = crate::settings::seat_kvs(world, ghost.seat) else {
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
    if let Some(key) = scaling_key(&property_name) {
        let label = listed_value(ghost);
        let change = match check_and_log(key, layer, &value, &label, &property_name) {
            Ok(change) => change,
            Err(refused) => {
                reply.send(refused);
                return;
            }
        };
        let seat = ghost.seat;
        let seat_tx = seat_scaling_sender(world, seat);
        let window = crate::settings::change_sender(world);
        push_write(
            world,
            ghost,
            reply,
            layer,
            property_name,
            value,
            move || {
                let outcome = write_scaling(&kvs, &seat_tx, change);
                if let (WriteOutcome::Written, Some(window)) = (&outcome, &window) {
                    let _ = window.send(crate::settings::written_outside(seat, change));
                }
                outcome
            },
        );
        return;
    }
    if is_raise_on_talk(&property_name) {
        let label = listed_value(ghost);
        let on = match check_raise(layer, &value, &label, &property_name) {
            Ok(on) => on,
            Err(refused) => {
                reply.send(refused);
                return;
            }
        };
        let seat = ghost.seat;
        let setting = seat_raise_on_talk(world, seat);
        let window = crate::settings::change_sender(world);
        push_write(
            world,
            ghost,
            reply,
            layer,
            property_name,
            value,
            move || {
                let outcome = write_raise_on_talk(&kvs, &setting, on);
                if let (WriteOutcome::Written, Some(window)) = (&outcome, &window) {
                    let _ = window.send(raise_on_talk::written_outside(seat, on));
                }
                outcome
            },
        );
        return;
    }
    if is_log_keep(&property_name) {
        let label = listed_value(ghost);
        let days = match check_days(layer, &value, &label, &property_name) {
            Ok(days) => days,
            Err(refused) => {
                reply.send(refused);
                return;
            }
        };
        let Some(memory) = log_keep::writer_kvs(world) else {
            tracing::warn!(
                event = "mcp_set_property_log_keep_unavailable",
                ghost = label.as_str(),
                property_name,
                value = days,
                "[mcp] set_property: App の範囲の記憶の書き手の席が無いので書かなかった"
            );
            reply.send(outcome::ng(FAILED));
            return;
        };
        let seat = ghost.seat;
        let window = crate::settings::change_sender(world);
        push_write(
            world,
            ghost,
            reply,
            layer,
            property_name,
            value,
            move || {
                let outcome = log_keep::write(&memory, days);
                if let (WriteOutcome::Written, Some(window)) = (&outcome, &window) {
                    let _ = window.send(log_keep::written_outside(seat, days));
                }
                outcome
            },
        );
        return;
    }
    if let Some(spec) = alias_spec(layer, &property_name) {
        if let Some(refused) = alias_env_lock(spec, env_set) {
            reply.send(refused);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let label = listed_value(ghost);
        let name = property_name.clone();
        // フォルダの在否を見る検査は UI スレッドで行わない。
        let job: Job = Box::new(move || {
            let result = check_for_write(spec.kind, &value).map(|()| {
                let outcome = kvs.put(PersistScope::App, &[(spec.key, &value)]);
                record_if_kept(&outcome, &label, layer, &name, &value);
                outcome
            });
            let _ = tx.send(result);
        });
        if push(world, job).is_err() {
            reply.send(outcome::ng(FAILED));
            return;
        }
        let ghost = ghost.clone();
        super::later(world, reply, move |w| {
            peek_with(w, &ghost, &rx, &property_name, |result, label, name| {
                alias_answer(result, spec, label, name)
            })
        });
        return;
    }
    let (name, written) = (property_name.clone(), value.clone());
    push_write(
        world,
        ghost,
        reply,
        layer,
        property_name,
        value,
        move || kvs.set(scope, &name, &written),
    );
}

/// 書きを列へ積み、結果を後から 1 回答える。`value` は影響の記録に載せる、呼び手が渡したままの値。
fn push_write(
    world: &mut World,
    ghost: &ActiveGhost,
    reply: ReplyTo,
    layer: Layer,
    property_name: String,
    value: String,
    write: impl FnOnce() -> WriteOutcome + Send + 'static,
) {
    let (tx, rx) = mpsc::channel();
    let label = listed_value(ghost);
    let name = property_name.clone();
    let job: Job = Box::new(move || {
        let outcome = write();
        record_if_kept(&outcome, &label, layer, &name, &value);
        let _ = tx.send(outcome);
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
    peek_with(world, ghost, rx, property_name, |written, label, name| {
        answer_reading_the_table(written, layer, label, name)
    })
}

fn peek_with<T>(
    world: &World,
    ghost: &ActiveGhost,
    rx: &mpsc::Receiver<T>,
    property_name: &str,
    answer: impl FnOnce(T, &str, &str) -> ToolOutcome,
) -> Option<ToolOutcome> {
    if !resolve::active(world).contains(ghost) {
        tracing::debug!(
            tool = "set_property",
            reason = resolve::NOT_ACTIVE,
            "[mcp] 答えられない"
        );
        return Some(outcome::ng(resolve::NOT_ACTIVE));
    }
    let label = listed_value(ghost);
    match rx.try_recv() {
        Ok(written) => Some(answer(written, &label, property_name)),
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

#[cfg(test)]
#[path = "set_property_alias_tests.rs"]
mod set_property_alias_tests;

#[cfg(test)]
#[path = "set_property_impact_tests.rs"]
mod set_property_impact_tests;

#[cfg(test)]
#[path = "set_property_log_keep_tests.rs"]
mod set_property_log_keep_tests;

#[cfg(test)]
#[path = "set_property_raise_on_talk_tests.rs"]
mod set_property_raise_on_talk_tests;

#[cfg(test)]
#[path = "set_property_scaling_tests.rs"]
mod set_property_scaling_tests;
