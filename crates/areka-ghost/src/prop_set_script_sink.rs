//! `\![set,property,名前,値]` の受け口。
//!
//! broadcast された全 cue のうち、名前 [`PROP_SET_SCRIPT_CUE_NAME`]・第 1 引数
//! [`PROP_SET_SCRIPT_SELECTOR`] のキャリアだけを選び、名前と値を手直しせずに書きの列
//! （[`PropWriteQueue`]）へ積む。積むだけで待たず、どの分かれ方でも再生を止めない。
//! 段の分け方は [`crate::prop_get_sink::PropGetCueSink`] と同じ（自分宛の非正準は warn・担当外は debug）。

use areka_sakura::contract::{CueCommand, CueSink, TalkCue};
use tracing::{debug, error, warn};

use crate::prop_write_queue::PropWriteQueue;

// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bset_2cproperty_2c_30d7_30ed_30d1_30c6_30a3_540d_2c_5024_5d:1
/// `\![set,property,…]` の運搬名。
pub const PROP_SET_SCRIPT_CUE_NAME: &str = "set";
/// `\![set,property,…]` の選別子（第 1 引数）。
pub const PROP_SET_SCRIPT_SELECTOR: &str = "property";

/// `\![set,property]` の台本のスレッド側の受け口。
///
/// dispatcher が talk ごとに clone するので、持つのは列の送信端だけ。
#[derive(Clone)]
pub struct ScriptPropSetCueSink {
    queue: PropWriteQueue,
}

impl ScriptPropSetCueSink {
    /// 書きの列の送信端から作る。
    pub fn new(queue: PropWriteQueue) -> Self {
        Self { queue }
    }
}

impl CueSink for ScriptPropSetCueSink {
    fn emit(&mut self, cue: TalkCue) {
        let Some((name, tokens)) = cue.command.as_command_carrier() else {
            match &cue.command {
                CueCommand::Custom { command, .. } if command == PROP_SET_SCRIPT_CUE_NAME => warn!(
                    command = ?cue.command,
                    "ScriptPropSetCueSink: 自分宛（{PROP_SET_SCRIPT_CUE_NAME}）の非正準 Custom params を良性スキップ"
                ),
                _ => debug!(
                    command = ?cue.command,
                    "ScriptPropSetCueSink: 非キャリア／他人宛の cue を良性スキップ（担当外）"
                ),
            }
            return;
        };

        if name != PROP_SET_SCRIPT_CUE_NAME || tokens.first() != Some(&PROP_SET_SCRIPT_SELECTOR) {
            debug!(
                name,
                "ScriptPropSetCueSink: 担当外の命令を良性スキップ（名前と第 1 引数で選別）"
            );
            return;
        }

        let name = match tokens.get(1) {
            Some(name) if !name.trim().is_empty() => *name,
            _ => {
                warn!(
                    event = "property_set_no_name",
                    token_count = tokens.len() - 1,
                    "ScriptPropSetCueSink: 名前が無い・空・空白だけのため積まない"
                );
                return;
            }
        };
        let Some(value) = tokens.get(2) else {
            warn!(
                event = "property_set_no_value",
                name, "ScriptPropSetCueSink: 値の引数が無いため積まない"
            );
            return;
        };
        if tokens.len() > 3 {
            debug!(
                event = "property_set_extra_args",
                name,
                extra = tokens.len() - 3,
                "ScriptPropSetCueSink: 余分な引数を捨てた"
            );
        }

        if self.queue.enqueue(name, value).is_err() {
            error!(
                event = "property_set_queue_gone",
                name, "ScriptPropSetCueSink: 書きの列が止まっているため積めない"
            );
        }
    }
}

#[cfg(test)]
#[path = "prop_set_script_sink_tests.rs"]
mod prop_set_script_sink_tests;
