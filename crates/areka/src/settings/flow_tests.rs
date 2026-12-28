//! 設定の窓の窓口を、メニュー・土台の知らせ・共有の書きの列・MCP・台本の本物の道で通すテスト。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Instant;

use areka_mcp::ToolOutcome;
use areka_mcp::tools::set_property::{Args, Layer};
use areka_mcp::tools::{Pending, ToolCall, ToolRequest, get_property, outcome};
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat_windows::put_seat_state;
use areka_reactor::{FoundationState, Notice, SettingControl};
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::scaling_write::ScalingChange;
use areka_session::ghost_seats_test_support::first_seat;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_sylphya::persist::PersistScope;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::model::ZOOM;
use super::*;
use crate::menu::reactor_show::FakeFoundation;
use crate::menu::{ItemBody, MenuContext};
use crate::sample_test_support::switch_rig;

const SHELL: &str = "areka.scaling.shell";

struct Flow {
    rig: SwitchRig,
    seat: GhostSeatId,
    fake: Rc<RefCell<FakeFoundation>>,
    mcp: mpsc::Sender<ToolRequest>,
}

fn flow(on_boot: &'static str) -> Flow {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(move || standard_script(on_boot))),
    )]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.wire_app_memory();
    rig.plant_boot_record("A");
    rig.boot("A");
    let (mcp, inbox) = mpsc::channel();
    crate::mcp::install(&mut rig.world, inbox);
    let fake = Rc::new(RefCell::new(FakeFoundation {
        state: FoundationState::Usable,
        outcome: None,
        opened: Vec::new(),
        closes: 0,
        releases: 0,
        shown: Vec::new(),
        settings: Vec::new(),
        refreshed: Vec::new(),
        pointed: None,
    }));
    rig.world.insert_non_send(Rc::clone(&fake));
    let seat = first_seat(&rig.world).expect("A の席");
    rig.world.insert_non_send(SeatTook(Vec::new()));
    // 足場は `Input` だけを回すので、`Update` の 2 つの系をその後ろに続ける。
    rig.world.resource_mut::<Schedules>().add_systems(
        Input,
        (seat_takes_notices, answer_written)
            .chain()
            .after(collect_written),
    );
    Flow {
        rig,
        seat,
        fake,
        mcp,
    }
}

/// 席へ届いた表示倍率の知らせの控え。
struct SeatTook(Vec<ScalingChange>);

/// 席へ届いた表示倍率の知らせを、席の値へ畳む。
///
/// 足場には描く層が無く、知らせを畳むフレームの相が回らないので、同じ畳み方でここが代わる。
fn seat_takes_notices(world: &mut World) {
    let changes: Vec<ScalingChange> = world
        .first_seat_map::<RuntimeWiring>()
        .map(|wiring| wiring.scaling_notices().collect())
        .unwrap_or_default();
    if changes.is_empty() {
        return;
    }
    let seat = first_seat(world).expect("A の席");
    let mut scaling = seat_display_scaling(world, seat);
    for change in &changes {
        match *change {
            ScalingChange::Shell(zoom) => scaling.shell = zoom,
            ScalingChange::BalloonSync(on) => scaling.balloon_sync = on,
        }
    }
    put_seat_state(world, seat, scaling);
    world.non_send_mut::<SeatTook>().0.extend(changes);
}

impl Flow {
    fn choose_settings_in_the_menu(&mut self) {
        let ctx = MenuContext {
            seat: self.seat,
            scope: 0,
        };
        let ItemBody::Action(action) =
            crate::menu::settings_frame::settings_item(&self.rig.world, &ctx).body
        else {
            panic!("「設定…」は葉のはず");
        };
        action(&mut self.rig.world, &ctx);
    }

    fn deliver(&mut self, notice: SettingsNotice) {
        crate::reactor::icon_actions::dispatch(
            &mut self.rig.world,
            Notice::Settings(notice),
            Instant::now(),
        );
    }

    fn open(&mut self) {
        self.choose_settings_in_the_menu();
        self.deliver(SettingsNotice::Opened);
    }

    fn bar(&mut self, percent: u32, serial: u64) {
        self.deliver(SettingsNotice::Changed {
            item: ZOOM,
            value: SettingValue::Slider(percent),
            serial: EditSerial(serial),
        });
    }

    fn ask(&self, call: ToolCall) -> Pending {
        let (request, pending) = ToolRequest::new(call);
        self.mcp.send(request).expect("MCP の受け口がある");
        pending
    }

    fn ask_set_zoom(&self, percent: u16) -> Pending {
        self.ask(ToolCall::SetProperty(Args {
            property_name: SHELL.to_owned(),
            value: percent.to_string(),
            layer: Layer::Ghost,
            ghost_name: None,
        }))
    }

    /// Input の段（MCP の汲み出しと書きの答え）を答えが届くまで回す。
    fn answer(&mut self, pending: &Pending) -> Option<ToolOutcome> {
        let mut got = None;
        self.rig.pump_input_until(|_| {
            got = got
                .take()
                .or_else(|| pending.try_answer().ok().flatten().map(|a| a.outcome));
            got.is_some()
        });
        got
    }

    fn mcp_zoom(&mut self) -> Option<ToolOutcome> {
        let pending = self.ask(ToolCall::GetProperty(get_property::Args {
            property_name: SHELL.to_owned(),
            ghost_name: None,
        }));
        self.answer(&pending)
    }

    fn remembered_zoom(&self) -> Option<String> {
        seat_kvs(&self.rig.world, self.seat)
            .expect("席の記憶")
            .get_in(PersistScope::Ghost, SHELL)
    }

    /// 窓へ送り直した最後の表示倍率（値と受けた番号）が `want` になるまで Input の段を回す。
    fn window_shows(&mut self, want: (u32, EditSerial)) -> bool {
        let fake = Rc::clone(&self.fake);
        self.rig
            .pump_input_until(|_| last_zoom(&fake.borrow().refreshed) == Some(want))
    }

    /// 前に呼んでから席へ届いた表示倍率の知らせ。
    fn seat_took(&mut self) -> Vec<ScalingChange> {
        std::mem::take(&mut self.rig.world.non_send_mut::<SeatTook>().0)
    }

    fn seat_zoom(&self) -> u16 {
        seat_display_scaling(&self.rig.world, self.seat)
            .shell
            .percent()
    }
}

fn last_zoom(refreshed: &[SettingsWindowDescription]) -> Option<(u32, EditSerial)> {
    refreshed
        .last()?
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.items)
        .find(|item| item.id == ZOOM)
        .and_then(|item| match item.control {
            SettingControl::Slider { value, .. } => Some((value, item.acked)),
            _ => None,
        })
}

fn shell(percent: u16) -> ScalingChange {
    ScalingChange::Shell(areka_emo_present::DisplayZoom::new(percent).expect("範囲の中"))
}

fn value(text: &str) -> Option<ToolOutcome> {
    Some(outcome::value(text))
}

fn written() -> Option<ToolOutcome> {
    Some(outcome::ok("written to the ghost layer"))
}

#[test]
fn the_menu_opens_the_window_and_each_bar_change_comes_back_with_its_serial() {
    let mut f = flow(r"\0A\e");

    f.open();
    let opened = {
        let fake = f.fake.borrow();
        (
            fake.settings
                .iter()
                .map(|(description, page)| {
                    (
                        description.pages[0].subject.as_ref().map(|s| s.selected),
                        *page,
                    )
                })
                .collect::<Vec<_>>(),
            fake.refreshed.len(),
        )
    };
    let mut rounds = Vec::new();
    for (percent, serial) in [(150, 1), (125, 2)] {
        f.bar(percent, serial);
        let sent_back = f.window_shows((percent, EditSerial(serial)));
        rounds.push((sent_back, f.remembered_zoom(), f.mcp_zoom()));
    }
    let seat = f.seat_took();
    let down = f.rig.shutdown();

    assert_eq!(
        (opened, rounds, seat, down),
        (
            (
                vec![(
                    Some(0),
                    PageRequest::Keep(model::page_id(PageKind::ThisGhost))
                )],
                1
            ),
            vec![
                (true, Some("150".to_owned()), value("150")),
                (true, Some("125".to_owned()), value("125")),
            ],
            vec![shell(150), shell(125)],
            true
        ),
        "（開いた記述とページ・送り直しの数／回ごとの受けた番号つきの送り直し・覚えた値・MCP の読み／席への知らせ／降ろせた）"
    );
}

#[test]
fn an_mcp_zoom_write_brings_the_open_window_to_the_same_value() {
    let mut f = flow(r"\0A\e");
    f.open();

    let pending = f.ask_set_zoom(175);
    let answered = f.answer(&pending);
    let aligned = f.window_shows((175, EditSerial(0)));
    let seat = f.seat_took();
    let down = f.rig.shutdown();

    assert_eq!(
        (answered, seat, aligned, down),
        (written(), vec![shell(175)], true, true),
        "（MCP の答え・席への知らせ・窓の値がそろった・降ろせた）"
    );
}

#[test]
fn the_last_of_a_window_and_an_mcp_write_in_a_row_is_remembered_on_the_seat_and_in_the_window() {
    let mut f = flow(r"\0A\e");
    f.open();

    f.bar(150, 1);
    let pending = f.ask_set_zoom(175);
    let answered = f.answer(&pending);
    let shown = f.window_shows((175, EditSerial(1)));
    let mcp_last = (
        answered,
        shown,
        f.remembered_zoom(),
        f.seat_took(),
        f.seat_zoom(),
        f.mcp_zoom(),
    );

    let pending = f.ask_set_zoom(125);
    f.rig.world.run_schedule(wintf::ecs::Input);
    f.bar(200, 2);
    let answered = f.answer(&pending);
    let shown = f.window_shows((200, EditSerial(2)));
    let window_last = (
        answered,
        shown,
        f.remembered_zoom(),
        f.seat_took(),
        f.seat_zoom(),
        f.mcp_zoom(),
    );
    let down = f.rig.shutdown();

    assert_eq!(
        (mcp_last, window_last, down),
        (
            (
                written(),
                true,
                Some("175".to_owned()),
                vec![shell(150), shell(175)],
                175,
                value("175"),
            ),
            (
                written(),
                true,
                Some("200".to_owned()),
                vec![shell(125), shell(200)],
                200,
                value("200"),
            ),
            true
        ),
        "（MCP が後: 答え・受けた番号つきの窓の値・覚えた値・席への知らせ・席の値・MCP の読み／窓が後: 同じ／降ろせた）"
    );
}

#[test]
fn a_script_configurationdialog_developer_opens_the_advanced_page_for_its_seat() {
    let mut f = flow(r"\0A\![open,configurationdialog,developer]\e");

    let steady = f.rig.wait_steady();
    let fake = Rc::clone(&f.fake);
    let reached = f
        .rig
        .pump_talking_until(|_| !fake.borrow().settings.is_empty());
    let sent: Vec<_> = fake
        .borrow()
        .settings
        .iter()
        .map(|(description, page)| {
            (
                description.pages[0].subject.as_ref().map(|s| s.selected),
                *page,
            )
        })
        .collect();
    let shown = f.rig.world.non_send::<SettingsDesk>().shown;
    let down = f.rig.shutdown();

    assert_eq!(
        (steady, reached, sent, shown, down),
        (
            true,
            true,
            vec![(
                Some(0),
                PageRequest::Select(model::page_id(PageKind::Advanced))
            )],
            Some(f.seat),
            true
        ),
        "（定常・届いた・開く仕事のページと相手・出している席・降ろせた）"
    );
}
