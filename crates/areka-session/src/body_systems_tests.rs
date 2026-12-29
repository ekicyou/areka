//! 口の束の各欄が呼ばれる順を、記録する偽物の組で確かめるテスト。

use areka_interface::layer_notice::{LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_interface::marks::{BootHold, BootHoldFor, BusyMarks};
use areka_interface::reload_in_flight::{ReloadOrigin, ReloadTarget};
use areka_interface::skin::SkinKind;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use std::cell::RefCell;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use areka_ghost::sink::BootCueSink;
use areka_interface::cue_sinks::ScriptCueSinks;
use areka_kanade::ChangeOrigin;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::spine::ScriptedShioriBackend;
use areka_shiori_client::ExitKind;
use bevy_ecs::prelude::IntoScheduleConfigs;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use dola::cue::{CueSink, TalkCue};
use sample_ghost_kit::SampleRoot;
use wintf::AppExit;
use wintf::ecs::Input;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;
use wintf::ecs::widget::bitmap_source::systems::drain_task_pool_commands;

use super::*;
use crate::ghost_session::{commit_ghost_windows, prepare_ghost_windows, register_systems};
use crate::ghost_switch::{
    BUSY_INSTALL, BUSY_UPDATE, GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch,
    resume_between,
};
use crate::ghost_switch_test_support::{FakeShiori, RigSample, SwitchRig};
use crate::reload::{RefusedReason, ReloadRequest, ReloadVerdict, request_reload};
use crate::shell_balloon_switch::{
    SkinOrigin, SkinRequest, SkinSpec, SkinVerdict, request_skin_switch,
};
use areka_interface::switch_in_flight::SwitchInFlight;

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn record(slot: &'static str) {
    LOG.with(|log| log.borrow_mut().push(slot));
}

/// 呼ばれた欄の名前を記録から取り出す。
fn take_log() -> Vec<&'static str> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// 起動の鍵を受けるたびに記録し、鍵を控える受け口。
struct KeyProbe(Arc<Mutex<Vec<BootKey>>>);

impl CueSink for KeyProbe {
    fn emit(&mut self, _cue: TalkCue) {}
}

impl BootCueSink for KeyProbe {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self(self.0.clone()))
    }

    fn bind_boot(&mut self, boot: BootKey) {
        record(BIND_BOOT);
        self.0.lock().unwrap().push(boot);
    }
}

const BIND_BOOT: &str = "bind_boot";

/// 各欄が名前をスレッドの記録へ足す偽物の組。
pub(crate) const RECORDING: BodySystems = BodySystems {
    stop_reactor: |_, _| record("stop_reactor"),
    open_readme: |_, _, _| record("open_readme"),
    open_settings: |_, _, _| record("open_settings"),
};

/// 同じスレッドで前に走ったテストの記録を捨てる。
fn reset() {
    take_log();
}

/// 印の断りは、読み直しとシェル・バルーンの切替のどちらも更新 → インストールの順に効く。両方立っていれば
/// 更新の語で断り、インストールだけならその語で断り、どちらも無ければ文脈の判定まで進む。
#[test]
fn busy_marks_refuse_update_first() {
    let mut got = Vec::new();
    for (update, install) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut world = World::new();
        let mut marks = BusyMarks::default();
        marks.set(BUSY_UPDATE, update);
        marks.set(BUSY_INSTALL, install);
        world.insert_resource(marks);
        let reload = request_reload(
            &mut world,
            GhostSeatId::FIRST,
            ReloadRequest {
                target: ReloadTarget::Ghost,
                origin: ReloadOrigin::Mcp,
                notes: DescriptNotes::default(),
            },
        );
        let skin = request_skin_switch(
            &mut world,
            GhostSeatId::FIRST,
            SkinRequest {
                kind: SkinKind::Shell,
                target: SkinSpec::Name("planted".to_owned()),
                origin: SkinOrigin::Menu,
            },
        );
        got.push((reload, skin));
    }

    let refused = ReloadVerdict::Refused;
    assert_eq!(
        got,
        [
            (refused(RefusedReason::Updating), SkinVerdict::Updating),
            (refused(RefusedReason::Updating), SkinVerdict::Updating),
            (refused(RefusedReason::Installing), SkinVerdict::Installing),
            (refused(RefusedReason::NoContext), SkinVerdict::NoContext),
        ],
        "(読み直し, シェルの切替) の判定が (両方・更新だけ・インストールだけ・無し) の順で違う"
    );
}

/// 系の登録が席の器の消し方を登録する数（器を足したら数え直す）。
#[test]
fn registration_registers_one_seat_forgetter_per_seat_store() {
    reset();
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());

    register_systems(&mut world, RECORDING);

    assert_eq!(
        world
            .resource::<areka_placement::seat::GhostSeatForgetters>()
            .len(),
        12,
        "席の器（GhostSeats・記憶の送り口・シェルのカーソル・毎フレームの相の結線・入力の結線・説明書・切り替えと読み直しの受信端と印・止まりかけの席・起き終わりの控え・呼び出しの控え・交代モードの鍵・他のゴーストとの線）の消し方の登録の数が違う"
    );
}

/// 届いた知らせの名前をスレッドの記録へ足し、知らせを写して残す受け手。待たせた切替は、受けたその場で続きを起こす。
#[derive(Default)]
struct Told(Vec<LayerNotice>);

struct Inbox(Receiver<LayerNotice>);

fn register_recording_receiver(world: &mut World) {
    let inbox = subscribe(world);
    world.insert_non_send(Inbox(inbox));
    world.insert_non_send(Told::default());
    world.get_resource_or_init::<Schedules>().add_systems(
        LayerNoticeDrain,
        (|world: &mut World| {
            let notices: Vec<_> = world.non_send::<Inbox>().0.try_iter().collect();
            for notice in &notices {
                record(match notice {
                    LayerNotice::RuntimeWired { .. } => "RuntimeWired",
                    LayerNotice::SeatBound { .. } => "SeatBound",
                    LayerNotice::SeatWindowsChanged { .. } => WINDOWS,
                    LayerNotice::SwitchEnded {
                        reached_target: true,
                        ..
                    } => "SwitchEnded(true)",
                    LayerNotice::SeatSteady { .. } => STEADY,
                    LayerNotice::SwitchBootHeld { .. } => "SwitchBootHeld",
                    _ => "other_notice",
                });
                if let LayerNotice::SwitchBootHeld { .. } = notice {
                    resume_between(world);
                }
            }
            world.non_send_mut::<Told>().0.extend(notices);
        })
        .in_set(LayerNoticeOrder::Body),
    );
}

const WINDOWS: &str = "SeatWindowsChanged";
const STEADY: &str = "SeatSteady";

fn count(slot: &str) -> usize {
    LOG.with(|log| log.borrow().iter().filter(|s| **s == slot).count())
}

/// 台詞を返さない台本（起動記録を植えたゴースト用・どの起動の事象も 204）。
fn silent() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| {
        ScriptedShioriBackend::builder()
            .notify("OnInitialize", Ok(()))
            .get("OnGhostChanged", Ok(None))
            .get("OnBoot", Ok(None))
            .notify("basewareversion", Ok(()))
            .notify("OnClose", Ok(()))
            .unload(Ok(ExitKind::Clean))
    }))
}

/// A を窓ごと起こして定常にし、B へ切り替えて B の窓と定常まで回す。窓を開くたびに `SeatWindowsChanged` が 1 件、
/// 起こすたびに、登録した受け口が鍵を受けた後で `RuntimeWired` → `SeatBound` が 1 件ずつ（鍵は同じ）届く。
/// B への切替は印で待たせる。`SwitchBootHeld` は B の受け口が鍵を受けるより前、B の定常で `SwitchEnded`（切替先に着いた） → `SeatSteady` が届く。
#[test]
fn notices_and_body_slots_follow_the_boot_and_switch_order() {
    reset();
    let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let mut rig = SwitchRig::with(
        RigSample::of(sample),
        RECORDING,
        vec![("A", silent()), ("B", silent())],
    );
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.world
        .resource_mut::<Schedules>()
        .add_systems(Input, drain_task_pool_commands);
    register_recording_receiver(&mut rig.world);
    let keys = Arc::default();
    rig.world
        .get_resource_or_init::<ScriptCueSinks>()
        .register(Box::new(KeyProbe(Arc::clone(&keys))));
    rig.plant_boot_record("A");
    rig.plant_boot_record("B");

    let cfg_a = rig.cfg("A");
    let a_opened = prepare_ghost_windows(&mut rig.world, &cfg_a)
        .map(|prepared| {
            let seat = areka_placement::test_support::ensure_first_seat(&mut rig.world);
            commit_ghost_windows(&mut rig.world, prepared, seat)
        })
        .is_ok();
    rig.boot("A");
    let a_ready = rig.pump_input_until(|_| count(STEADY) == 1 && count(WINDOWS) == 1);
    rig.world.insert_resource(BootHold(Some(BootHoldFor {
        folder: "B".to_owned(),
        seat: Some(GhostSeatId::FIRST),
    })));
    let verdict = request_ghost_switch(
        &mut rig.world,
        GhostSeatId::FIRST,
        SwitchRequest {
            ghost: GhostSpec::Folder("B".to_owned()),
            raise_event: false,
            origin: ChangeOrigin::Manual,
            boot_event: None,
        },
    );
    let b_ready = rig.pump_input_until(|rig| {
        count(STEADY) == 2
            && count(WINDOWS) == 2
            && rig.world.first_seat_map::<SwitchInFlight>().is_none()
    });
    let log = take_log();
    let shutdown_ok = rig.shutdown();

    let (mut wired_boots, mut bound) = (Vec::new(), Vec::new());
    let mut window_seats = Vec::new();
    for notice in &rig.world.non_send::<Told>().0 {
        match notice {
            LayerNotice::RuntimeWired { boot, .. } => wired_boots.push(Some(*boot)),
            LayerNotice::SeatBound { seat, boot } => bound.push((*seat, *boot)),
            LayerNotice::SeatWindowsChanged { seat } => window_seats.push(*seat),
            _ => {}
        }
    }

    let window = |slot: &&str| *slot == WINDOWS;
    let positions = |slot: &str| -> Vec<usize> {
        log.iter()
            .enumerate()
            .filter(|(_, s)| **s == slot)
            .map(|(at, _)| at)
            .collect()
    };
    let (wired, windows) = (positions("RuntimeWired"), positions(WINDOWS));
    // B の窓の閉包と B の定常の知らせはどちらが先に着くかが決まらないので、全体の並びでなく
    // 窓の知らせとそれ以外を別々に比べ、窓の知らせの位置は起こした回の結線の後かで見る。
    let windows_after_wiring = [
        wired.first(),
        windows.first(),
        positions("SwitchBootHeld").first(),
        wired.get(1),
        windows.get(1),
    ]
    .into_iter()
    .collect::<Option<Vec<_>>>()
    .is_some_and(|at| at.is_sorted());
    assert_eq!(
        (
            (a_opened, a_ready, verdict, b_ready, shutdown_ok),
            log.iter()
                .copied()
                .filter(|s| !window(s))
                .collect::<Vec<_>>(),
            log.iter().copied().filter(window).collect::<Vec<_>>(),
            windows_after_wiring,
        ),
        (
            (true, true, SwitchVerdict::Accepted, true, true),
            vec![
                BIND_BOOT,
                "RuntimeWired",
                "SeatBound",
                STEADY,
                "SwitchBootHeld",
                BIND_BOOT,
                "RuntimeWired",
                "SeatBound",
                "SwitchEnded(true)",
                STEADY,
            ],
            vec![WINDOWS, WINDOWS],
            true,
        ),
        "((A の窓の準備, A の窓と定常, 受理, B の窓と定常, 降ろせた), 窓の外の欄と知らせ, 窓の知らせ, 窓が結線の後): {log:?}"
    );
    let seat = GhostSeatId::FIRST;
    assert_eq!(window_seats, [seat, seat]);
    assert_eq!(
        bound,
        wired_boots
            .iter()
            .map(|boot| (seat, *boot))
            .collect::<Vec<_>>(),
        "席を据えた知らせは、結線の知らせと同じ起動の鍵を持つ"
    );
    assert_ne!(wired_boots[0], wired_boots[1]);
    let keys: Vec<_> = keys.lock().unwrap().iter().copied().map(Some).collect();
    assert_eq!(
        keys, wired_boots,
        "受け口が受けた鍵は、同じ起動の結線の知らせの鍵と同じ"
    );
}
