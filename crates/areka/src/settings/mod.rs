//! 設定の窓の窓口。

#[cfg_attr(not(test), allow(dead_code))]
mod apply;
#[cfg_attr(not(test), allow(dead_code))]
mod limits_memory;
mod model;

pub(crate) use apply::seat_kvs;
pub(crate) use limits_memory::load_at_boot;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::Receiver;

use areka_emo_atlas::AnimationLimits;
use areka_placement::display_scaling::seat_display_scaling;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use areka_reactor::{
    EditSerial, PageRequest, SettingId, SettingValue, SettingsPageId, SettingsWindowDescription,
};
use areka_sylphya::WriteOutcome;
use bevy_ecs::world::World;
use tracing::{debug, info, warn};
use wintf::ecs::DPI;
use wintf::ecs::world::{WakingSender, waking_channel};

use crate::menu::info_frame::{ReactorWindowStep, SkipReason, decide};
use crate::menu::{reactor_show, runtime_guide};
use model::{PageKind, SettingsView};

/// 設定の窓の窓口（プロセスに 1 つ・席にもゴーストにも結ばない）。
pub(crate) struct SettingsDesk {
    open: bool,
    shown: Option<GhostSeatId>,
    /// 起動の間だけ持つ（記憶には書かない）。
    last_page: Option<PageKind>,
    acked: BTreeMap<SettingId, EditSerial>,
    subject_acked: EditSerial,
    /// 席ごとに、表示倍率のバーの最後に積んだ書きの番号（書きの列のスレッドと分け合う）。
    latest_zoom: BTreeMap<GhostSeatId, Arc<AtomicU64>>,
    written_tx: SettingsChangeSender,
    #[cfg_attr(not(test), allow(dead_code))]
    written: Receiver<SettingsWritten>,
}

impl Default for SettingsDesk {
    fn default() -> Self {
        let (written_tx, written) = waking_channel();
        SettingsDesk {
            open: false,
            shown: None,
            last_page: None,
            acked: BTreeMap::new(),
            subject_acked: EditSerial(0),
            latest_zoom: BTreeMap::new(),
            written_tx,
            written,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Menu,
    Script,
}

impl Origin {
    fn as_str(self) -> &'static str {
        match self {
            Origin::Menu => "menu",
            Origin::Script => "script",
        }
    }
}

/// メニューの「設定…」の動作（出すゴーストはメニューの持ち主）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn open_from_menu(world: &mut World, owner: GhostSeatId) {
    let page = page_id_or_default(world);
    open(world, Origin::Menu, owner, PageRequest::Keep(page));
}

/// 台本の `\![open,configurationdialog,ID]`（出すゴーストは台本を流した席）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn open_from_script(world: &mut World, seat: GhostSeatId, id: Option<&str>) {
    let page = match model::page_for_dialog_id(id) {
        Some(kind) => PageRequest::Select(model::page_id(kind)),
        None => PageRequest::Keep(page_id_or_default(world)),
    };
    open(world, Origin::Script, seat, page);
}

fn page_id_or_default(world: &World) -> SettingsPageId {
    let last = world
        .get_non_send::<SettingsDesk>()
        .and_then(|desk| desk.last_page);
    model::page_id(last.unwrap_or(PageKind::ThisGhost))
}

fn open(world: &mut World, origin: Origin, seat: GhostSeatId, page: PageRequest) {
    let state = reactor_show::foundation_state(world);
    info!(
        event = "settings_window_requested",
        origin = %origin.as_str(),
        seat = seat.get(),
        state = ?state,
        "[settings] 設定の窓を開くよう頼まれました"
    );
    match (decide(state.as_ref()), origin) {
        (ReactorWindowStep::Show, _) => {}
        (ReactorWindowStep::Guide(reason), Origin::Menu) => {
            runtime_guide::open_guide(reason);
            return;
        }
        (ReactorWindowStep::Skip(SkipReason::Stopped), _) => {
            debug!(
                event = "settings_window_unavailable",
                origin = %origin.as_str(),
                reason = ?SkipReason::Stopped,
                "[settings] 土台が止まるところなので、設定の窓を開きません"
            );
            return;
        }
        (ReactorWindowStep::Guide(reason), Origin::Script) => {
            unavailable(origin, &SkipReason::Unavailable(reason));
            return;
        }
        (ReactorWindowStep::Skip(reason), _) => {
            unavailable(origin, &reason);
            return;
        }
    }
    let awake = awake_seats(world);
    let gone = if awake.is_empty() {
        Some("no_awake_seat")
    } else if !awake.contains(&seat) {
        Some("owner_seat_gone")
    } else {
        None
    };
    if let Some(reason) = gone {
        warn!(
            event = "settings_window_unavailable",
            origin = %origin.as_str(),
            seat = seat.get(),
            reason,
            "[settings] 出す席が無いので、設定の窓を開きません（次に頼まれたらまた確かめます）"
        );
        return;
    }
    desk_mut(world).shown = Some(seat);
    let description = describe(world, &awake, seat);
    reactor_show::show_settings_window(world, description, page);
}

fn awake_seats(world: &World) -> Vec<GhostSeatId> {
    world
        .get_resource::<GhostSeatIndex>()
        .map(|index| index.in_boot_order().collect())
        .unwrap_or_default()
}

fn unavailable(origin: Origin, reason: &SkipReason) {
    warn!(
        event = "settings_window_unavailable",
        origin = %origin.as_str(),
        reason = ?reason,
        "[settings] 土台が使えないので、設定の窓を開きません"
    );
}

fn desk_mut(world: &mut World) -> bevy_ecs::world::Mut<'_, SettingsDesk> {
    if world.get_non_send::<SettingsDesk>().is_none() {
        world.insert_non_send(SettingsDesk::default());
    }
    world.non_send_mut::<SettingsDesk>()
}

/// 記述を席の今の値から組む（記憶の番人へは問い合わせない）。
fn describe(world: &World, awake: &[GhostSeatId], shown: GhostSeatId) -> SettingsWindowDescription {
    let scaling = seat_display_scaling(world, shown);
    let character_dpis = seat_windows(world, shown)
        .map(|windows| {
            windows
                .scopes()
                .filter_map(|scope| windows.char_window(scope))
                .filter_map(|window| world.get::<DPI>(window))
                .map(|dpi| u32::from(dpi.dpi_x))
                .collect()
        })
        .unwrap_or_default();
    let desk = world.get_non_send::<SettingsDesk>();
    model::build_description(&SettingsView {
        seats: awake
            .iter()
            .map(|&seat| (seat, seat_ghost_name(world, seat).to_owned()))
            .collect(),
        shown,
        zoom: scaling.shell,
        balloon_sync: scaling.balloon_sync,
        character_dpis,
        limits: AnimationLimits::report(),
        readonly: areka_session::readonly::of(world),
        acked: desk.map(|d| d.acked.clone()).unwrap_or_default(),
        subject_acked: desk.map_or(EditSerial(0), |d| d.subject_acked),
    })
}

/// 窓が開いた知らせ（下げて描いている値の文もここで組み直す）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn on_opened(world: &mut World) {
    desk_mut(world).open = true;
    refresh(world);
}

/// 窓が閉じた知らせ。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn on_closed(world: &mut World) {
    desk_mut(world).open = false;
}

/// ページを選んだ知らせ（次に開くときのページに使う）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn on_page_selected(world: &mut World, page: SettingsPageId) {
    match model::page_kind(page) {
        Some(kind) => desk_mut(world).last_page = Some(kind),
        None => warn!(
            event = "settings_page_unknown",
            page = page.0,
            "[settings] 知らないページが選ばれたので、前回のページを替えません"
        ),
    }
}

/// 相手を選び替えた知らせ（`index` は起きた順の席の位置）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn on_subject_selected(
    world: &mut World,
    page: SettingsPageId,
    index: usize,
    serial: EditSerial,
) {
    let seat = world
        .get_resource::<GhostSeatIndex>()
        .and_then(|seats| seats.in_boot_order().nth(index));
    let mut desk = desk_mut(world);
    desk.subject_acked = desk.subject_acked.max(serial);
    match seat {
        Some(seat) => {
            debug!(
                event = "settings_subject_selected",
                page = page.0,
                seat = seat.get(),
                "[settings] 出しているゴーストを替えます"
            );
            desk.shown = Some(seat);
        }
        None => warn!(
            event = "settings_subject_unknown",
            page = page.0,
            index,
            "[settings] 選ばれた位置に席が無いので、出しているゴーストを替えません"
        ),
    }
    refresh(world);
}

/// 窓が開いている間だけ、記述を組み直して中身だけを替える口で送る。
fn refresh(world: &mut World) {
    let Some(shown) = world
        .get_non_send::<SettingsDesk>()
        .filter(|desk| desk.open)
        .and_then(|desk| desk.shown)
    else {
        return;
    };
    let awake = awake_seats(world);
    let description = describe(world, &awake, shown);
    reactor_show::refresh_settings_window(world, description);
}

/// 書きの仕事が窓口へ返す「書けた」の知らせ（MCP の書きは番号を持たない）。
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SettingsWritten {
    pub seat: GhostSeatId,
    pub item: SettingId,
    pub serial: Option<EditSerial>,
    pub value: SettingValue,
    pub outcome: WriteOutcome,
}

/// 「書けた」の知らせの送り口（送ると主スレッドを起こす）。
pub(crate) type SettingsChangeSender = WakingSender<SettingsWritten>;

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
