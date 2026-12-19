//! 設定の窓の窓口。

#[cfg_attr(not(test), allow(dead_code))]
mod apply;
#[cfg_attr(not(test), allow(dead_code))]
mod limits_memory;
mod model;

pub(crate) use apply::{seat_kvs, written_outside};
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
    EditSerial, PageRequest, SettingId, SettingValue, SettingsNotice, SettingsPageId,
    SettingsWindowDescription,
};
use areka_sylphya::WriteOutcome;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use tracing::{debug, info, warn};
use wintf::ecs::pointer::dispatch_pointer_events;
use wintf::ecs::world::{WakingSender, waking_channel};
use wintf::ecs::{DPI, Input};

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
    zoom_adjustment: Option<apply::ZoomAdjustment>,
    /// バーを動かし終えたが、最後に積んだバーの書きの答えがまだ戻っていない。
    zoom_settling: bool,
    written_tx: SettingsChangeSender,
    #[cfg_attr(not(test), allow(dead_code))]
    written: Receiver<SettingsWritten>,
}

impl SettingsDesk {
    fn ack(&mut self, item: SettingId, serial: EditSerial) {
        let acked = self.acked.entry(item).or_insert(serial);
        *acked = (*acked).max(serial);
    }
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
            zoom_adjustment: None,
            zoom_settling: false,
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

/// 土台からの知らせを受ける（`reactor/icon_actions.rs` が呼ぶ）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn on_notice(world: &mut World, notice: SettingsNotice) {
    match notice {
        SettingsNotice::Opened => on_opened(world),
        SettingsNotice::Closed => on_closed(world),
        SettingsNotice::PageSelected(page) => on_page_selected(world, page),
        SettingsNotice::SubjectSelected {
            page,
            index,
            serial,
        } => on_subject_selected(world, page, index, serial),
        SettingsNotice::Changed {
            item,
            value,
            serial,
        } => apply::on_changed(world, item, value, serial),
        SettingsNotice::Settled { item } => apply::on_settled(world, item),
    }
}

/// 書きの列から戻った知らせを取り出して記録し、受けた番号を進めて窓へ送り直す系（毎刻み）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn drain_written(world: &mut World) {
    let Some(desk) = world.get_non_send::<SettingsDesk>() else {
        return;
    };
    let written: Vec<SettingsWritten> = desk.written.try_iter().collect();
    if written.is_empty() {
        return;
    }
    for written in written {
        apply::on_written(world, written);
    }
    refresh(world);
}

/// 窓口を据え、書けたの取り出しの系を Input の段（`dispatch_pointer_events` の後）へ登録する（プロセスに 1 回）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn register(world: &mut World) {
    world.insert_non_send(SettingsDesk::default());
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, drain_written.after(dispatch_pointer_events));
}

/// 書きの仕事が「書けた」を窓口へ返す送り口（窓口が無ければ `None`）。
pub(crate) fn change_sender(world: &World) -> Option<SettingsChangeSender> {
    world
        .get_non_send::<SettingsDesk>()
        .map(|desk| desk.written_tx.clone())
}

/// 窓口に届いている「書けた」を取り出す（テストが読む口）。
#[cfg(test)]
pub(crate) fn written_for_test(world: &World) -> Vec<SettingsWritten> {
    world
        .get_non_send::<SettingsDesk>()
        .map_or_else(Vec::new, |desk| desk.written.try_iter().collect())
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
    apply::flush_zoom(world);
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
    apply::flush_zoom(world);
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

/// 書きの仕事が窓口へ返す「書けた」の知らせ（MCP の書きは番号と前の値を持たない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SettingsWritten {
    pub seat: GhostSeatId,
    pub item: SettingId,
    pub serial: Option<EditSerial>,
    pub before: Option<SettingValue>,
    pub value: SettingValue,
    /// `None` は仕事が答えずに落ちた。
    pub outcome: Option<WriteOutcome>,
}

/// 走り出した書きの仕事の答え（答えずに落ちたら結果なしで返す）。
pub(crate) struct Answer {
    done: SettingsChangeSender,
    written: Option<SettingsWritten>,
}

impl Answer {
    /// `written.outcome` は送るときに埋める。
    pub(crate) fn new(done: SettingsChangeSender, written: SettingsWritten) -> Self {
        Answer {
            done,
            written: Some(written),
        }
    }

    pub(crate) fn send(mut self, outcome: WriteOutcome) {
        if let Some(mut written) = self.written.take() {
            written.outcome = Some(outcome);
            let _ = self.done.send(written);
        }
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        if let Some(mut written) = self.written.take() {
            written.outcome = None;
            let _ = self.done.send(written);
        }
    }
}

/// 「書けた」の知らせの送り口（送ると主スレッドを起こす）。
pub(crate) type SettingsChangeSender = WakingSender<SettingsWritten>;

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
