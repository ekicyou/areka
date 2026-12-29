//! 集めた層から本体へ向かう口の束。

use areka_ghost::sink::{BootCueSink, BootKey, DiscardSink};
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_kanade::WaitBudget;
use areka_placement::seat::GhostSeatId;
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

/// 集めた層から本体へ向かう口（本体の `BODY_SYSTEMS` が中身を持つ）。
#[derive(Resource, Clone, Copy)]
pub struct BodySystems {
    /// 席を据えたとき（入力の結線を席へ移した直後）に、本体が預かった台本の要求の受け端をその席の表へ移す。
    pub bind_seat: fn(&mut World, GhostSeatId),
    /// 席を忘れるときに、本体の台本の要求の受け端を席の表から消す。
    pub forget_seat: fn(&mut World, GhostSeatId),
    /// 切替を終えたとき（真は切替先が定常に入った）に更新の窓口へ知らせる。
    pub on_switch_end: fn(&mut World, bool),
    /// 定常に届いたとき、インストール → 更新の順に窓口へ知らせる。
    pub on_steady: fn(&mut World),
    /// 降ろして全窓を閉じた直後・起こす前に、起動中のゴーストへ入れる一周を回す。
    pub overwrite_between: fn(&mut World),
    /// 更新の窓口が忙しいか。
    pub update_busy: fn(&World) -> bool,
    /// インストールの窓口が忙しいか。
    pub install_busy: fn(&World) -> bool,
    /// 受け口の列の 9・10 番目（インストール・更新の順）。
    pub cue_sinks: fn(&World) -> [Box<dyn BootCueSink>; 2],
    /// 背景の書き込みの待ちの直後に、同じ予算の残りで WinUI3 の部品の土台を止める。
    pub stop_reactor: fn(&mut World, WaitBudget),
    /// 説明書を開く（台本の `\![open,readme]`。引数は席と記録の `tag`）。
    pub open_readme: fn(&mut World, GhostSeatId, &str),
    /// 設定の窓を開く（台本の `\![open,configurationdialog,ID]`。引数は席と ID）。
    pub open_settings: fn(&mut World, GhostSeatId, Option<&str>),
}

/// 設定の窓を開く口の既定: 開かずに debug の記録だけを残す。
pub fn skip_open_settings(_world: &mut World, seat: GhostSeatId, id: Option<&str>) {
    tracing::debug!(
        event = "settings_open_skipped",
        seat = %seat,
        id = ?id,
        "[settings] 設定の窓を開く口が差し込まれていないので開かない"
    );
}

/// 席を据えたときの結線の移し（入力の結線 → 説明書 → 台本の要求の受け端の順）。終えたら席を据えたことを知らせる。
/// `boot` は席の実行系の起動の鍵（実行系の無い席は `None`）。
pub(crate) fn bind_seat_wiring(world: &mut World, seat: GhostSeatId, boot: Option<BootKey>) {
    areka_input::seat_route::bind_pending_input(world, seat);
    crate::readme::bind_pending_readme(world, seat);
    if let Some(body) = world.get_resource::<BodySystems>().copied() {
        (body.bind_seat)(world, seat);
    }
    tell(world, LayerNotice::SeatBound { seat, boot });
}

/// 本体の席の表から席を消す（席の消し方として登録する）。
pub(crate) fn forget_body_seat(world: &mut World, seat: GhostSeatId) {
    if let Some(body) = world.get_resource::<BodySystems>().copied() {
        (body.forget_seat)(world, seat);
    }
}

impl BodySystems {
    /// 据えられた束。本番で無ければ `error!(body_systems_missing)` を出して [`NO_BODY`] を返す。
    pub fn of(world: &World) -> Self {
        if let Some(body) = world.get_resource::<BodySystems>() {
            return *body;
        }
        #[cfg(not(test))]
        tracing::error!(
            event = "body_systems_missing",
            "本体の口の束が据わっていない（結線の誤り）——本体のモジュールが無いものとして続ける"
        );
        NO_BODY
    }
}

/// 本体が無いときの答え: 何もしない・偽・捨てる受け口 2 つ・説明書は OS の関連付けへ渡す。
pub(crate) const NO_BODY: BodySystems = BodySystems {
    bind_seat: |_, _| {},
    forget_seat: |_, _| {},
    on_switch_end: |_, _| {},
    on_steady: |_| {},
    overwrite_between: |_| {},
    update_busy: |_| false,
    install_busy: |_| false,
    cue_sinks: |_| [Box::new(DiscardSink::new()), Box::new(DiscardSink::new())],
    stop_reactor: |_, _| {},
    open_readme: |world, seat, tag| crate::readme::open_from_world(world, seat, tag),
    open_settings: skip_open_settings,
};

#[cfg(test)]
#[path = "body_systems_tests.rs"]
mod tests;
