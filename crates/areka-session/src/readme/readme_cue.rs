//! 開く系のタグの受け口。
//!
//! 台本の演出は演者ごとに振り分けられずに全員へ配られるので、本受け口にも文字も演技も
//! 他人宛のコマンドも届く。ここで行うのは次の 2 つに限る。
//!
//! 1. **自己選別**——`("open", "readme")`・`("open", "configurationdialog")` の組と、行き先の規則
//!    （[`crate::readme::destination::classify`]）が開く系とみなすもの
//!    （`\![open,file|browser|explorer|editor|mailer,…]` と運搬名 `\j` の `\j[ID]`）だけを
//!    受理し、それ以外（他の名前・`\![open,help]` など他の選別子・裸の `\![open]`・
//!    キャリアでない cue）は担当外として読み飛ばす。
//! 2. **送り出し**——引数なしの `\![open,readme]` は説明書の要求、
//!    `\![open,configurationdialog,ID]` は第 2 引数を ID とする設定の窓の要求（第 3 引数から
//!    先は読まない）、開く系は規則が分類した行き先を 1 件ずつ UI へ送る。
//!    引数付きの `\![open,readme,種類,名前]` は列挙が要るので
//!    語彙だけを持ち、警告して何もしない。規則が断る入力（引数が無い・
//!    `\j` の ID が知らない形・扱えない種類）は `open_external_rejected` を 1 行残して送らない。
//!
//! 行き先の規則は台本からの取り出し（`link_destinations`）と同じ 1 つの関数で、両者が
//! 食い違わない。行き先を解決するのも開くのも開く専用のスレッドの仕事で、
//! 本受け口は OS・fs・World に触れない（台本の再生を止めない）。
//!
//! 骨格は `zorder_cue.rs`／`move_cue.rs` の受け口と同型で、開封できない荷物を宛名で
//! 分ける規律もそのまま踏襲する（自分宛の壊れ物は警告・他人宛は良性の読み飛ばし）。
//! 開封できない荷物は第 1 引数を読めないので、名前 `open` と運搬名 `\j` を自分宛とみなす。
//! `\![open,help]` など `open` の他の選別子に別の担当が付いた日には、この述語を消費者台帳の
//! 登記と突き合わせて見直すこと（他人宛の壊れ物に本受け口が警告を出してしまう）。
//!
//! # 黙って諦めない
//!
//! 読み飛ばし・断り・送出の失敗のいずれの経路も、必ず理由を記録してから抜ける。受け口が
//! 閉じていても台本は殺さない（記録して継続する）。

use std::sync::mpsc::Sender;

use dola::cue::{CueCommand, TalkCue};
use tracing::{debug, warn};
use wintf::ecs::world::TickWaker;

use areka_ghost::sink::BootCueSink;
use areka_parsers::sakura::JUMP_TAG_CARRIER;
use areka_runtime::script_impact::{ImpactCaller, stamp};
use areka_talk::{ScriptOrigin, TalkId, TalkMeta, TalkRunner};

use crate::readme::ReadmeRequest;
use crate::readme::destination::classify;

/// コマンド名（作り付けの窓や外部を開く汎用の名前）。
const NAME_OPEN: &str = "open";
/// 第 1 引数（選別子）——本受け口が担当するのはこの選別子を伴う組だけである。
const SELECTOR_README: &str = "readme";
/// 設定の窓を開く選別子（第 2 引数が ID）。
///
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bopen_2cconfigurationdialog_2c_30c0_30a4_30a2_30ed_30b0ID_5d:1
const SELECTOR_CONFIGURATION_DIALOG: &str = "configurationdialog";

/// 開く系のタグ（`\![open,readme]` を含む）の受け口。
///
/// 配送は台本ごとに受け口を複製する。どの複製も単一の受信端（UI の `ReadmeWiring`）へ届く。
pub struct ReadmeCueSink {
    /// UI スレッド（説明書の取り出しの段）への送出端。
    tx: Sender<ReadmeRequest>,
    /// このトークの実行するゴースト（begin_talk で控える・既定は置き場が無い）。
    runner: TalkRunner,
    /// このトークの出どころ（begin_talk で控える）。
    caller: ImpactCaller,
}

impl ReadmeCueSink {
    /// 送信端（受信端は結線の task が `wire_readme` へ渡す）から受け口を組む。
    pub fn new(tx: Sender<ReadmeRequest>) -> Self {
        Self {
            tx,
            runner: TalkRunner::default(),
            caller: ImpactCaller::default(),
        }
    }
}

/// `Clone` を持たないのは、複製で控えを既定へ戻して前のトークの実行するゴーストを持ち越さないため。
impl BootCueSink for ReadmeCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self::new(self.tx.clone()))
    }

    fn begin_talk(&mut self, _talk_id: TalkId, origin: ScriptOrigin, meta: &TalkMeta) {
        self.runner = meta.runner.clone();
        self.caller = ImpactCaller::of_talk(&origin, meta);
    }
}

/// 演者非依存の単一出力契約を実装する（配送への登録が要求する形）。
///
/// 全ての cue が届くので、担当外は記録付きの良性な読み飛ばしへ落とす。cue の占有時間には
/// 一切触れない（観測するだけで、待ちの契約に影響を与えない）。
impl dola::cue::CueSink for ReadmeCueSink {
    fn emit(&mut self, cue: TalkCue) {
        // 開封できない荷物は宛名で水準を分ける。
        let Some((name, params)) = cue.command.as_command_carrier() else {
            match &cue.command {
                CueCommand::Custom { command, .. }
                    if command == NAME_OPEN || command == JUMP_TAG_CARRIER =>
                {
                    warn!(
                        event = "readme_cue_unopenable",
                        command = ?cue.command,
                        "[readme] 自分宛（open・\\j）の開けない荷物を良性に読み飛ばす（宛名の規律）"
                    )
                }
                CueCommand::Custom { .. } => debug!(
                    event = "readme_cue_skip",
                    command = cue.command.kind(),
                    "[readme] 他人宛の開けない荷物を良性に読み飛ばす（担当外・宛名の規律）"
                ),
                _ => debug!(
                    event = "readme_cue_skip",
                    command = cue.command.kind(),
                    "[readme] キャリアでない cue を良性に読み飛ばす（担当外）"
                ),
            }
            return;
        };

        let selector = params.first().copied().unwrap_or_default();
        let request = if (name, selector) == (NAME_OPEN, SELECTOR_README) {
            // 引数付き（`\![open,readme,種類,名前]`）は列挙が要るので語彙だけを持ち、
            // 警告して何もしない。ukadoc の URL は `CommandConsumer::ReadmeSink` の doc にある。
            if params.len() > 1 {
                warn!(
                    event = "readme_cue_unsupported",
                    arguments = ?&params[1..],
                    "[readme] 引数付きの説明書タグは語彙のみのため何もしない"
                );
                return;
            }
            ReadmeRequest::Readme
        } else if (name, selector) == (NAME_OPEN, SELECTOR_CONFIGURATION_DIALOG) {
            ReadmeRequest::Settings {
                id: params.get(1).map(|id| (*id).to_owned()),
            }
        } else {
            // 規則が対象外とするもの（他の名前・`\![open,help]`・裸の `\![open]`）は担当外で、
            // 報せる責任はその担当者にある。
            match classify(name, &params) {
                None => {
                    debug!(
                        event = "readme_cue_skip",
                        name, selector, "[readme] 担当外のコマンドを良性に読み飛ばす（自己選別）"
                    );
                    return;
                }
                Some(Err(rejected)) => {
                    warn!(
                        event = "open_external_rejected",
                        tag = %rejected.tag,
                        reason = ?rejected.reason,
                        "[readme] 開く系のタグを断った（開かない）"
                    );
                    return;
                }
                Some(Ok(dest)) => ReadmeRequest::Open {
                    dest,
                    runner: self.runner.clone(),
                    impact: stamp(&self.caller, name, &params),
                },
            }
        };

        // 受信端が閉じていても台本は殺さない（記録して継続）。
        if self.tx.send(request).is_err() {
            warn!(
                event = "readme_cue_send_failed",
                "[readme] 開く系の要求を送り出せなかった（受信端が閉じている）"
            );
        } else {
            TickWaker::new().wake();
        }
    }
}

#[cfg(test)]
#[path = "readme_cue_tests.rs"]
mod tests;
