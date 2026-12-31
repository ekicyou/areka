//! 設定の窓の窓口。

mod apply;
mod limits_memory;
pub(crate) mod log_keep;
mod model;
pub(crate) mod raise_on_talk;

pub(crate) use apply::{SeatKvs, seat_kvs, written_outside};
pub(crate) use limits_memory::load_at_boot;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::Receiver;

use areka_emo_atlas::AnimationLimits;
use areka_input::input_slot::InputSlot;
use areka_interface::exit::FirstExit;
use areka_placement::display_scaling::{DisplayScaling, seat_display_scaling};
use areka_placement::raise_on_talk::seat_raise_on_talk;
use areka_placement::seat::{
    GhostSeat, GhostSeatId, GhostSeatIndex, GhostSeatNames, seat_ghost_name,
};
use areka_placement::seat_windows::seat_windows;
use areka_reactor::{
    EditSerial, PageRequest, SettingId, SettingValue, SettingsNotice, SettingsPageId,
    SettingsWindowDescription,
};
use areka_runtime::frame::frame_system;
use areka_sylphya::WriteOutcome;
use bevy_ecs::prelude::{Commands, Insert, On, Query, Remove};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use tracing::{debug, info, warn};
use wintf::ecs::world::{WakingSender, waking_channel};
use wintf::ecs::{DPI, Input, Update};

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
    written: Receiver<SettingsWritten>,
    /// この刻みの `Input` までに戻っていた書きの答え（[`answer_written`] が片づける）。
    arrived: Vec<SettingsWritten>,
    /// 席の表示倍率が入った（席が起きた・切り替わった・値が届いた）。次の [`answer_written`] で送り直す。
    seats_changed: bool,
    /// 終わった席とそのゴーストの名前（次の [`answer_written`] で出している席を移す）。
    ended: Vec<(GhostSeatId, String)>,
    /// 最後に終わった席の名前（席が消えた後に届く書けたの記録に使う）。
    gone_names: BTreeMap<GhostSeatId, String>,
    /// areka の終わりが決まった（以後は知らせを捨てて何も送らない）。
    exited: bool,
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
            arrived: Vec::new(),
            seats_changed: false,
            ended: Vec::new(),
            gone_names: BTreeMap::new(),
            exited: false,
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
pub(crate) fn open_from_menu(world: &mut World, owner: GhostSeatId) {
    let page = page_id_or_default(world);
    open(world, Origin::Menu, owner, PageRequest::Keep(page));
}

/// 台本の `\![open,configurationdialog,ID]`（出すゴーストは台本を流した席）。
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
    if exited(world) {
        debug!(
            event = "settings_window_unavailable",
            origin = %origin.as_str(),
            reason = "exiting",
            "[settings] areka の終わりが決まった後なので、設定の窓を開きません"
        );
        return;
    }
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
        raise_on_talk: seat_raise_on_talk(world, shown).is_on(),
        character_dpis,
        limits: AnimationLimits::report(),
        keep_days: log_keep::shown(),
        readonly: areka_session::readonly::of(world),
        acked: desk.map(|d| d.acked.clone()).unwrap_or_default(),
        subject_acked: desk.map_or(EditSerial(0), |d| d.subject_acked),
    })
}

/// 土台からの知らせを受ける（`reactor/icon_actions.rs` が呼ぶ）。
pub(crate) fn on_notice(world: &mut World, notice: SettingsNotice) {
    if exited(world) {
        debug!(
            event = "settings_notice_dropped",
            notice = ?notice,
            "[settings] areka の終わりが決まった後なので、設定の窓の知らせを捨てます"
        );
        return;
    }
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

/// 書きの列から戻った答えを取り出す系（毎刻みの `Input`）。
///
/// 書きの仕事は値の知らせを席へ送ってから答えるので、ここで取り出した答えの値は、同じ刻みの `frame_system` が席に入れる。
pub(crate) fn collect_written(world: &mut World) {
    note(world, |desk| {
        let SettingsDesk {
            written, arrived, ..
        } = desk;
        arrived.extend(written.try_iter());
    });
}

/// 取り出した答えと observer が積んだ席の移り変わりを片づけ、窓へ送り直す系（毎刻みの `Update`・`frame_system` の後）。
fn answer_written(world: &mut World) {
    let Some(mut desk) = world.get_non_send_mut::<SettingsDesk>() else {
        return;
    };
    let ended = std::mem::take(&mut desk.ended);
    let seats_changed = std::mem::take(&mut desk.seats_changed);
    if desk.arrived.is_empty() && ended.is_empty() && !seats_changed {
        return;
    }
    if !ended.is_empty() {
        desk.gone_names = ended.iter().cloned().collect();
    }
    record_arrived(world);
    if exited(world) {
        apply::flush_zoom(world);
    }
    for (seat, _) in ended {
        follow_ended(world, seat);
    }
    refresh(world);
}

/// 取り出した答えを記録し、受けた番号を進める（窓へは送らない）。
fn record_arrived(world: &mut World) {
    let mut arrived = Vec::new();
    note(world, |desk| arrived = std::mem::take(&mut desk.arrived));
    for written in arrived {
        apply::on_written(world, written);
    }
}

/// 表示倍率のバーの操作をここで区切る（取り出し済みの答えの値まで 1 行に入れる）。
fn cut_zoom(world: &mut World) {
    record_arrived(world);
    apply::flush_zoom(world);
}

/// 1 刻みぶんの取り出しと片づけを続けて行う（段を回さないテストが使う口）。
#[cfg(test)]
pub(crate) fn drain_written(world: &mut World) {
    collect_written(world);
    answer_written(world);
}

/// 終わった席を忘れ、出している席なら起きた順で最初の席へ移す。
fn follow_ended(world: &mut World, ended: GhostSeatId) {
    let shown = {
        let mut desk = desk_mut(world);
        desk.latest_zoom.remove(&ended);
        desk.shown
    };
    if shown != Some(ended) {
        return;
    }
    apply::flush_zoom(world);
    let next = model::next_shown_seat(&awake_seats(world), ended);
    debug!(
        event = "settings_shown_seat_ended",
        seat = ended.get(),
        next = ?next.map(GhostSeatId::get),
        "[settings] 出している席が終わったので、別の席へ移ります"
    );
    desk_mut(world).shown = next;
}

fn note(world: &mut World, change: impl FnOnce(&mut SettingsDesk)) {
    if let Some(mut desk) = world.get_non_send_mut::<SettingsDesk>() {
        change(&mut desk);
    }
}

/// 記録の `ghost` の欄（席が終わった後は終わったときの名前）。
fn ghost_name(world: &World, seat: GhostSeatId) -> &str {
    let name = seat_ghost_name(world, seat);
    if !name.is_empty() {
        return name;
    }
    world
        .get_non_send::<SettingsDesk>()
        .and_then(|desk| desk.gone_names.get(&seat))
        .map_or("", String::as_str)
}

fn exited(world: &World) -> bool {
    world
        .get_non_send::<SettingsDesk>()
        .is_some_and(|desk| desk.exited)
}

/// 窓口を据え、席の移り変わりの observer と、書きの答えを取り出す系（`Input`）・窓へ返す系（`Update`）を登録する（プロセスに 1 回）。
///
/// observer は窓口に仕事を積むだけで、送り直しは次の [`answer_written`] で行う。
pub(crate) fn register(world: &mut World) {
    world.insert_non_send(SettingsDesk::default());
    // 切り替えの GhostSeatCurrent の入れ替えでは新しいセッションがまだ席に無いので、表示倍率が入った時点に結ぶ。
    world.add_observer(|_: On<Insert<DisplayScaling>>, mut commands: Commands| {
        commands.queue(|world: &mut World| note(world, |desk| desk.seats_changed = true));
    });
    world.add_observer(
        |on: On<Remove<GhostSeat>>,
         seats: Query<(&GhostSeat, Option<&GhostSeatNames>)>,
         mut commands: Commands| {
            let Ok((seat, names)) = seats.get(on.entity) else {
                return;
            };
            let ended = (seat.id, names.map(|n| n.name.clone()).unwrap_or_default());
            commands.queue(move |world: &mut World| note(world, |desk| desk.ended.push(ended)));
        },
    );
    world.add_observer(|_: On<Insert<FirstExit>>, mut commands: Commands| {
        commands.queue(|world: &mut World| {
            // 閉じた知らせは捨てるので、動かしている途中のバーの値はここで 1 行にする。
            cut_zoom(world);
            note(world, |desk| desk.exited = true);
        });
    });
    let mut schedules = world.resource_mut::<Schedules>();
    schedules.add_systems(Input, collect_written.in_set(InputSlot::BeforeChoiceDrain));
    schedules.add_systems(Update, answer_written.after(frame_system));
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
pub(crate) fn on_opened(world: &mut World) {
    desk_mut(world).open = true;
    refresh(world);
}

/// 窓が閉じた知らせ。
pub(crate) fn on_closed(world: &mut World) {
    cut_zoom(world);
    desk_mut(world).open = false;
}

/// ページを選んだ知らせ（次に開くときのページに使う）。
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
pub(crate) fn on_subject_selected(
    world: &mut World,
    page: SettingsPageId,
    index: usize,
    serial: EditSerial,
) {
    cut_zoom(world);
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
        .filter(|desk| desk.open && !desk.exited)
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

#[cfg(test)]
#[path = "flow_tests.rs"]
mod flow_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "answer_order_gpu_tests.rs"]
mod answer_order_gpu_tests;
