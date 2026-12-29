//! `get_status` の処理。
//!
//! 置き場のゴーストの kanade へ今の実行の状態を問い、返事を後から答える口（`super::later`）で
//! 毎フレーム覗く。届いた値は旗の語のカンマ連結をそのまま本文にする（無ければ空の本文）。
//! 答える前にゴーストが降りたら、宛先の解決に失敗したときと同じ文言で答える。
//! 宛先の席に読み直しの印がある間は、kanade に問わず（問うた後でも）`scriptbusy` だけで答える。

use areka_interface::reload_in_flight::ReloadInFlight;
use areka_kanade::{KanadeMsg, SCRIPT_BUSY, StatusQueryReply};
use areka_mcp::tools::get_status::Args;
use areka_mcp::tools::{ReplyTo, outcome};
use areka_placement::seat::in_seat_map;
use areka_session::reload::accept_script_requests;
use bevy_ecs::world::World;

use super::resolve::{ActiveGhost, KanadeAsk, ask_kanade_covered};

/// 置き場に問い合わせ先（kanade の送り口）が無いときの本文（areka 独自・本番では起きない）。
const UNAVAILABLE: &str = "Status is not available";

const ASK: KanadeAsk = KanadeAsk {
    tool: "get_status",
    what: "問い合わせ",
    unavailable: UNAVAILABLE,
    unavailable_event: "mcp_get_status_unavailable",
    gone_event: "mcp_get_status_kanade_gone",
    dropped_event: "mcp_get_status_reply_dropped",
};

/// 問い合わせを 1 通送り、返事は待たずに `later` へ預ける。
///
/// `ghost` は問い合わせ先が無いときの `warn!` の欄にだけ使う（問い合わせ先は置き場の 1 体から引く）。
/// 成功の枝では記録を出さない（橋が `debug!` を 1 行残す）。
pub(super) fn handle(world: &mut World, ghost: &ActiveGhost, args: Args, reply: ReplyTo) {
    let seat = ghost.seat;
    ask_kanade_covered(
        world,
        ghost,
        args.ghost_name.as_deref(),
        ASK,
        reply,
        |reply| KanadeMsg::StatusQuery { reply },
        |status: StatusQueryReply, _| outcome::value(status.render()),
        move |world| {
            accept_script_requests(world);
            in_seat_map::<ReloadInFlight>(world, seat).map(|_| outcome::value(SCRIPT_BUSY))
        },
    );
}

#[cfg(test)]
#[path = "get_status_tests.rs"]
mod get_status_tests;

#[cfg(test)]
#[path = "get_status_reload_tests.rs"]
mod get_status_reload_tests;
