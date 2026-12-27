//! `query_shiori` の処理。
//!
//! 引数を検査し、置き場のゴーストの kanade へ組つきの問い合わせ（`SstpQuery`）を送り、応答の状態・データ・
//! 台本を後から答える。宛先は `super::resolve`、文言の部品は `super::sakurascript` と `super::raise_event` のもの。

use areka_kanade::pass_thru::{PairError, PassThru};
use areka_kanade::sstp::{SstpQueryOutcome, validate_notify};
use areka_kanade::{KanadeMsg, SstpQuery};
use areka_mcp::tools::query_shiori::{Args, render};
use areka_mcp::tools::{ReplyTo, outcome};
use bevy_ecs::world::World;

use super::raise_event::notify_arg_text;
use super::resolve::{ActiveGhost, KanadeAsk, ask_kanade};
use super::sakurascript::{NOT_NOW, UNAVAILABLE};

/// 応答の状態の番号が読めなかったときの本文。
const UNREADABLE: &str = "the ghost returned an unreadable response.";

const ASK: KanadeAsk = KanadeAsk {
    tool: "query_shiori",
    what: "問い合わせ",
    unavailable: UNAVAILABLE,
    unavailable_event: "mcp_query_shiori_unavailable",
    gone_event: "mcp_query_shiori_kanade_gone",
    dropped_event: "mcp_query_shiori_reply_dropped",
};

/// 組の誤りの文。名前は `{:?}` で引用符を付け、制御文字を逃がす。
fn pair_error_text(error: &PairError) -> String {
    match error {
        PairError::UnusableName(name) => format!(
            "passthru name {name:?} is not usable: use one or more printable ASCII characters without spaces and colons"
        ),
        PairError::HasPrefix(name) => format!(
            "passthru name {name:?} must not include the prefix X-MCP-PassThru-: pass only the part after it"
        ),
        PairError::Duplicate(earlier, later) => {
            format!("passthru names {earlier:?} and {later:?} are the same except for letter case")
        }
        PairError::LineBreak(name) => {
            format!("passthru value of {name:?} contains CR, LF or NUL")
        }
    }
}

/// 問い合わせを 1 通送り、返事は待たずに `later` へ預ける。
///
/// `ghost` は送り口が無いときの `warn!` の欄にだけ使う。
pub(super) fn handle(world: &mut World, ghost: &ActiveGhost, args: Args, reply: ReplyTo) {
    let Args {
        event,
        references,
        passthru,
        ghost_name,
    } = args;
    let checked = validate_notify(&event, &references)
        .map_err(|e| notify_arg_text(e).to_owned())
        .and_then(|()| PassThru::mcp(passthru).map_err(|e| pair_error_text(&e)));
    let pass_thru = match checked {
        Ok(pass_thru) => pass_thru,
        Err(reason) => {
            reply.send(outcome::ng(reason));
            return;
        }
    };
    ask_kanade(
        world,
        ghost,
        ghost_name.as_deref(),
        ASK,
        reply,
        |reply| {
            KanadeMsg::SstpQuery(SstpQuery {
                event,
                references,
                pass_thru,
                reply,
            })
        },
        |answered, gone| match answered {
            SstpQueryOutcome::Answered(answer) => render(
                answer.status,
                &answer.headers,
                answer.is_error,
                answer.script.as_deref(),
            ),
            SstpQueryOutcome::Unreadable => outcome::ng(UNREADABLE),
            SstpQueryOutcome::NotAccepted => {
                tracing::debug!(
                    event = "mcp_query_shiori_not_accepted",
                    "[mcp] query_shiori: 手順の途中で問い合わせを受け付けなかった"
                );
                outcome::ng(NOT_NOW)
            }
            SstpQueryOutcome::Failed => {
                tracing::debug!(
                    event = "mcp_query_shiori_failed",
                    "[mcp] query_shiori: 問い合わせの往復が失敗したか kanade が止まった"
                );
                outcome::ng(gone)
            }
        },
    );
}

#[cfg(test)]
#[path = "query_shiori_tests.rs"]
mod query_shiori_tests;
