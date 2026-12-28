//! `\![call,ghost,名(,--option=raise-event)]` の受け口。
//!
//! 台本の演出は全員へ配られるので、本受け口にも文字も演技も他人宛のコマンドも届く。ここで行うのは
//! 次の 2 つに限る。
//!
//! 1. **自己選別**——コマンド名と第 1 引数の組が `("call", "ghost")` のものだけを受理する。
//!    それ以外は担当外として `debug!` で読み飛ばす。
//! 2. **送り出し**——第 2 引数の名前を**無変形**で、`--option=raise-event` の有無とともに
//!    呼び出し要求 1 件として UI へ送る。名前の突き合わせは UI 側の入口の仕事である。
//!
//! # 黙って諦めない
//!
//! 名前なしと送出の失敗は記録して抜け、知らない option は記録して続ける。受信端が閉じていても台本は
//! 殺さない（記録して継続する）。

use std::sync::mpsc::Sender;

use dola::cue::{CueCommand, TalkCue};
use tracing::{debug, warn};
use wintf::ecs::world::TickWaker;

/// 台本の `\![call,ghost,名(,--option=raise-event)]` から届く呼び出し要求（名前は台本の字面のまま）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRequestRaw {
    pub name: String,
    pub raise_event: bool,
}

const NAME_CALL: &str = "call";
const SELECTOR_GHOST: &str = "ghost";
const OPTION_RAISE_EVENT: &str = "--option=raise-event";

/// `\![call,ghost,…]` の受け口。
///
/// 配送は台本ごとに受け口を複製するため [`Clone`] が要る（どの複製も単一の受信端へ届く）。
#[derive(Clone)]
pub struct CallCueSink {
    tx: Sender<CallRequestRaw>,
}

impl CallCueSink {
    /// 送信端から受け口を組む。
    pub fn new(tx: Sender<CallRequestRaw>) -> Self {
        Self { tx }
    }
}

impl dola::cue::CueSink for CallCueSink {
    fn emit(&mut self, cue: TalkCue) {
        let Some((name, params)) = cue.command.as_command_carrier() else {
            match &cue.command {
                CueCommand::Custom { command, .. } if command == NAME_CALL => warn!(
                    event = "call_cue_unopenable",
                    command = ?cue.command,
                    "[CallCueSink] 自分宛（call）の開けない荷物を読み飛ばす"
                ),
                _ => debug!(
                    event = "call_cue_skip",
                    command = cue.command.kind(),
                    "[CallCueSink] 担当外の cue を読み飛ばす"
                ),
            }
            return;
        };

        let selector = params.first().copied().unwrap_or_default();
        if (name, selector) != (NAME_CALL, SELECTOR_GHOST) {
            debug!(
                event = "call_cue_skip",
                name, selector, "[CallCueSink] 担当外のコマンドを読み飛ばす（自己選別）"
            );
            return;
        }

        let Some(ghost) = params.get(1).copied().filter(|n| !n.is_empty()) else {
            warn!(
                event = "call_ghost_no_name",
                "[CallCueSink] \\![call,ghost] に呼び先の名前が無い——呼び出し要求を出さない"
            );
            return;
        };

        let mut raise_event = false;
        for option in &params[2..] {
            if *option == OPTION_RAISE_EVENT {
                raise_event = true;
            } else {
                warn!(
                    event = "call_cue_unknown_option",
                    option, "[CallCueSink] 知らない option を無視する（呼び出し要求は出す）"
                );
            }
        }

        let request = CallRequestRaw {
            name: ghost.to_owned(),
            raise_event,
        };
        if self.tx.send(request).is_err() {
            warn!(
                event = "call_cue_send_failed",
                ghost, "[CallCueSink] 呼び出し要求を送り出せなかった（受信端が閉じている）"
            );
        } else {
            TickWaker::new().wake();
        }
    }
}

#[cfg(test)]
#[path = "call_cue_tests.rs"]
mod tests;
