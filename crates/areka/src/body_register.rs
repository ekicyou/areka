//! 本体の機能の系・席の消し方・置き場を World へ登録する入口。

use bevy_ecs::world::World;

use crate::{
    desk_notices, file_drop, install, mcp, menu, reactor, seat_cues, session_end_body, settings,
    update, window_open_cue,
};

/// 本体の各機能の登録の関数を順に呼ぶ（`ghost_session::register_systems` の直後に、プロセスに 1 回）。
///
/// 登録の順は走る順を決めない。`InputSlot::BeforeChoiceDrain` の系は、設定の取り込み → 汲む系 → 説明書の読み込み → MCP →
/// 更新 → インストール → 通知領域のアイコンの差し替えの順を、各機能の登録が `after` で決める。
pub(crate) fn register_body(world: &mut World) {
    menu::register_menu_poll(world);
    menu::register_notices(world);
    file_drop::register_notices(world);
    menu::shortcut::register_notices(world);
    seat_cues::register(world);
    install::register(world);
    update::register(world);
    desk_notices::register(world);
    mcp::register(world);
    reactor::register(world);
    menu::readme_window::register(world);
    settings::register(world);
    window_open_cue::register(world);
    session_end_body::register(world);
}

#[cfg(test)]
#[path = "body_register_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "body_register_consumer_ledger_tests.rs"]
mod consumer_ledger_tests;

#[cfg(test)]
#[path = "body_register_script_impact_tests.rs"]
mod script_impact_tests;

#[cfg(test)]
#[path = "body_register_order_tests.rs"]
mod order_tests;
