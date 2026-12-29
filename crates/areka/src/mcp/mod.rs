//! MCP のツールの要求を UI スレッドで汲んで振り分ける口。
//!
//! 受け口（`McpInbox`）・据え付け・系の登録・終了の途中の始末・汲む系・振り分けを置く。
//! 各ツールの処理はツールごとのファイルに持ち、テストの接続もそのファイル自身に書く。

mod resolve;

mod check_script;
mod check_script_impact;
pub(crate) mod check_script_judge;
mod dump_balloon;
mod dump_surface;
mod get_active_ghost_list;
mod get_expression_table;
mod get_log;
mod get_property;
mod get_status;
mod query_shiori;
mod raise_event;
mod reload;
mod sakurascript;
mod set_property;
mod set_property_impact;
mod set_property_log_keep;
mod set_property_raise_on_talk;
mod set_property_scaling;
mod wait_user_response;

use std::sync::mpsc::Receiver;

use areka_input::input_slot::InputSlot;
use areka_mcp::ToolOutcome;
use areka_mcp::tools::{ReplyTo, ToolCall, ToolRequest, outcome};
use areka_session::ghost_swap::withhold_event;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::world::TickWaker;

use resolve::{ActiveGhost, Omitted};

/// MCP の要求の受け口（World の NonSend・プロセスに 1 つ）。
pub(crate) struct McpInbox(Receiver<ToolRequest>);

/// 後から答える組を覗く関数。`Some` を返したらその結果を送って組を外す。
type Poll = Box<dyn FnMut(&mut World) -> Option<ToolOutcome>>;

/// 後から答える置き場（World の NonSend・`install` が受け口と一緒に置く）。
pub(crate) struct McpLater(Vec<(Poll, ReplyTo)>);

/// 受け口と後から答える置き場を World に置く（`fn main()` が `register_systems` の後に 1 度呼ぶ）。
/// 置く前に届いた要求は受け口に溜まっていて、最初の汲みで答えられる。
pub(crate) fn install(world: &mut World, inbox: Receiver<ToolRequest>) {
    world.insert_non_send(McpInbox(inbox));
    world.insert_non_send(McpLater(Vec::new()));
    wait_user_response::install(world);
}

/// 汲む系を Input 段（[`InputSlot::BeforeChoiceDrain`]）へ登録する（`register_body` から）。
pub(crate) fn register(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain
            .in_set(InputSlot::BeforeChoiceDrain)
            .after(crate::menu::readme_window::drain_readme_loads),
    );
}

/// 終了を始めた所で受け口と置き場を外す。溜まった要求・預かった組の `ReplyTo` が落ちて
/// 即座に "shutting down" になり、以後の送りも失敗する。
pub(crate) fn close(world: &mut World) {
    world.remove_non_send::<McpInbox>();
    world.remove_non_send::<McpLater>();
    wait_user_response::close(world);
    crate::write_queue::close(world);
}

/// 溜まった要求を全件取り出して振り分け、その後で預かった組を全件覗く（Input の系）。
/// 受け口が無ければ無操作。UI スレッドで待つ所は無い。
pub(crate) fn drain(world: &mut World) {
    let Some(inbox) = world.get_non_send::<McpInbox>() else {
        return;
    };
    // 受け口の借用を切ってから振り分ける（処理が World を借りる）。
    let requests: Vec<ToolRequest> = inbox.0.try_iter().collect();
    for request in requests {
        // 1 件ごとに読み直す（前の要求の処理がゴーストを替えうる）。
        let actives = resolve::active(world);
        dispatch(world, &actives, request);
    }
    poll_later(world);
    wait_user_response::poll(world);
}

/// 1 件を振り分ける（この `match` がツールごとの `ghost_name` の扱いの正本）。
pub(crate) fn dispatch(world: &mut World, actives: &[ActiveGhost], request: ToolRequest) {
    let ToolRequest { call, reply } = request;
    let displayed = areka_session::ghost_swap::displayed_seat(world);
    // 台本かイベントを届けるツールの、送らない時に記録する名前（読むだけのツールは止めない）。
    let event = match &call {
        ToolCall::Sakurascript(_) => Some(call.name().to_owned()),
        ToolCall::RaiseEvent(args) => Some(args.event.clone()),
        ToolCall::QueryShiori(args) => Some(args.event.clone()),
        ToolCall::GetActiveGhostList
        | ToolCall::GetStatus(_)
        | ToolCall::GetExpressionTable(_)
        | ToolCall::GetProperty(_)
        | ToolCall::GetLog(_)
        | ToolCall::Reload(_)
        | ToolCall::DumpSurface(_)
        | ToolCall::DumpBalloon(_)
        | ToolCall::CheckScript(_)
        | ToolCall::SetProperty(_)
        | ToolCall::WaitUserResponse(_) => None,
    };
    // 失敗は `NG:` で終えて処理を呼ばない。成功はゴーストの名前を記録に添える。
    macro_rules! resolved {
        ($tool:ident, $args:expr, $omitted:expr) => {
            resolved!($tool, $args, $omitted, actives)
        };
        ($tool:ident, $args:expr, $omitted:expr, $actives:expr) => {{
            let args = $args;
            match resolve::resolve_displayed(
                $actives,
                args.ghost_name.as_deref(),
                $omitted,
                displayed,
            ) {
                Err(reason) => reply.send(outcome::ng(reason)),
                Ok(ghost) => {
                    let reply = reply.for_ghost(resolve::listed_value(ghost));
                    if event.is_some_and(|name| withhold_event(world, ghost.seat, &name)) {
                        reply.send(outcome::ng(sakurascript::NOT_NOW));
                        return;
                    }
                    $tool::handle(world, ghost, args, reply);
                }
            }
        }};
    }
    match call {
        ToolCall::GetActiveGhostList => get_active_ghost_list::handle(actives, reply),
        ToolCall::GetExpressionTable(args) => {
            resolved!(get_expression_table, args, Omitted::Reject)
        }
        // 読み直しの間は実行系の無い席にも答える。
        ToolCall::GetStatus(args) => {
            let reloading = resolve::active_or_reloading(world, actives);
            resolved!(get_status, args, Omitted::UseActive, &reloading)
        }
        ToolCall::GetProperty(args) => resolved!(get_property, args, Omitted::UseActive),
        ToolCall::Sakurascript(args) => resolved!(sakurascript, args, Omitted::UseActive),
        ToolCall::RaiseEvent(args) => resolved!(raise_event, args, Omitted::UseActive),
        ToolCall::Reload(args) => resolved!(reload, args, Omitted::UseActive),
        ToolCall::DumpSurface(args) => resolved!(dump_surface, args, Omitted::UseActive),
        ToolCall::DumpBalloon(args) => resolved!(dump_balloon, args, Omitted::UseActive),
        // areka 独自のツール。解決の規則は省略を起動中へ解く 7 本と同じ。
        ToolCall::CheckScript(args) => resolved!(check_script, args, Omitted::UseActive),
        ToolCall::SetProperty(args) => resolved!(set_property, args, Omitted::UseActive),
        ToolCall::QueryShiori(args) => resolved!(query_shiori, args, Omitted::UseActive),
        // `get_log` は解決しない。
        ToolCall::GetLog(args) => get_log::handle(actives, args, reply),
        // ゴースト名は省略を全ゴーストと読み、解いた名で記録を絞る。
        ToolCall::WaitUserResponse(args) => wait_user_response::handle(world, actives, args, reply),
    }
}

/// その場で答えられない処理が、返事と「覗く関数」を預ける。覗く関数は毎フレーム呼ばれ、
/// `Some` を返したらその結果が送られて組は外れる。置き場が無い（`install` の前・`close` の後）
/// なら組をその場で落とす＝"shutting down" と答える。
pub(crate) fn later(
    world: &mut World,
    reply: ReplyTo,
    poll: impl FnMut(&mut World) -> Option<ToolOutcome> + 'static,
) {
    if let Some(mut pairs) = world.get_non_send_mut::<McpLater>() {
        pairs.0.push((Box::new(poll), reply));
    }
}

/// 預かった組を全件覗く。列を World から取り出して回す（覗く関数が World を借りられ、
/// 覗く中で `later` が呼ばれても壊れない）。待つ側の居ない組は覗かずに捨てる。
fn poll_later(world: &mut World) {
    let Some(mut pairs) = world.get_non_send_mut::<McpLater>() else {
        return;
    };
    let taken = std::mem::take(&mut pairs.0);
    let mut kept = Vec::new();
    for (mut poll, reply) in taken {
        if reply.is_abandoned() {
            continue;
        }
        match poll(world) {
            Some(result) => reply.send(result),
            None => kept.push((poll, reply)),
        }
    }
    // 覗く中で預けられた組（列の後ろ）の前へ戻す。覗く中で閉じられていたら落とす。
    if let Some(mut pairs) = world.get_non_send_mut::<McpLater>() {
        kept.append(&mut pairs.0);
        pairs.0 = kept;
        // 待ちには送る側の無いもの（GPU の読み戻し・席の結線）もあるので、残る間は毎フレーム覗く。
        if !pairs.0.is_empty() {
            TickWaker::new().wake();
        }
    }
}

#[cfg(test)]
mod kanade_fake_test_support;

#[cfg(test)]
#[path = "mcp_tests.rs"]
mod mcp_tests;

#[cfg(test)]
#[path = "ghost_swap_tests.rs"]
mod ghost_swap_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "named_scope_gpu_tests.rs"]
mod named_scope_gpu_tests;

#[cfg(all(test, target_pointer_width = "64"))]
pub(crate) use dump_surface::gpu_test_support::GpuRig;
