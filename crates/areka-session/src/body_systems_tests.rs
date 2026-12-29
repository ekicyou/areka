//! 口の束の各欄が呼ばれる順を、記録する偽物の組で確かめるテスト。

use areka_interface::layer_notice::{LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_interface::reload_in_flight::{ReloadOrigin, ReloadTarget};
use areka_interface::skin::SkinKind;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use std::cell::{Cell, RefCell};
use std::sync::mpsc::Receiver;

use areka_kanade::ChangeOrigin;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::spine::ScriptedShioriBackend;
use areka_shiori_client::ExitKind;
use bevy_ecs::prelude::IntoScheduleConfigs;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use sample_ghost_kit::SampleRoot;
use wintf::AppExit;
use wintf::ecs::Input;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;
use wintf::ecs::widget::bitmap_source::systems::drain_task_pool_commands;

use super::*;
use crate::ghost_session::{commit_ghost_windows, prepare_ghost_windows, register_systems};
use crate::ghost_switch::{GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch};
use crate::ghost_switch_test_support::{FakeShiori, RigSample, SwitchRig};
use crate::reload::{RefusedReason, ReloadRequest, ReloadVerdict, request_reload};
use crate::shell_balloon_switch::{
    SkinOrigin, SkinRequest, SkinSpec, SkinVerdict, request_skin_switch,
};
use areka_interface::switch_in_flight::SwitchInFlight;

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static UPDATE_BUSY: Cell<bool> = const { Cell::new(false) };
    static INSTALL_BUSY: Cell<bool> = const { Cell::new(false) };
}

fn record(slot: &'static str) {
    LOG.with(|log| log.borrow_mut().push(slot));
}

/// 呼ばれた欄の名前を記録から取り出す。
fn take_log() -> Vec<&'static str> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// 各欄が名前をスレッドの記録へ足す偽物の組。忙しさの答えは `UPDATE_BUSY`・`INSTALL_BUSY`。
pub(crate) const RECORDING: BodySystems = BodySystems {
    bind_seat: |_, _| {},
    forget_seat: |_, _| {},
    overwrite_between: |_| record("overwrite_between"),
    update_busy: |_| {
        record("update_busy");
        UPDATE_BUSY.with(Cell::get)
    },
    install_busy: |_| {
        record("install_busy");
        INSTALL_BUSY.with(Cell::get)
    },
    cue_sinks: |world| {
        record("cue_sinks");
        (NO_BODY.cue_sinks)(world)
    },
    stop_reactor: |_, _| record("stop_reactor"),
    open_readme: |_, _, _| record("open_readme"),
    open_settings: |_, _, _| record("open_settings"),
};

/// 同じスレッドで前に走ったテストの記録・忙しさの答えを戻す。
fn reset() {
    take_log();
    UPDATE_BUSY.with(|busy| busy.set(false));
    INSTALL_BUSY.with(|busy| busy.set(false));
}

/// MCP からの読み直しは更新 → インストールの順に問い、更新が忙しければインストールを問わない。
/// シェル・バルーンの切替は更新だけを問う。
#[test]
fn busy_slots_are_asked_update_first() {
    reset();
    let mut world = World::new();
    world.insert_resource(RECORDING);
    let reload = |world: &mut World| {
        request_reload(
            world,
            GhostSeatId::FIRST,
            ReloadRequest {
                target: ReloadTarget::Ghost,
                origin: ReloadOrigin::Mcp,
                notes: DescriptNotes::default(),
            },
        )
    };
    let skin = |world: &mut World| {
        request_skin_switch(
            world,
            GhostSeatId::FIRST,
            SkinRequest {
                kind: SkinKind::Shell,
                target: SkinSpec::Name("planted".to_owned()),
                origin: SkinOrigin::Script { raise_event: false },
            },
        )
    };

    UPDATE_BUSY.with(|busy| busy.set(true));
    let reload_busy = (reload(&mut world), take_log());
    let skin_busy = (skin(&mut world), take_log());
    UPDATE_BUSY.with(|busy| busy.set(false));
    let reload_idle = (reload(&mut world), take_log());
    let skin_idle = (skin(&mut world), take_log());

    assert_eq!(
        (reload_busy, reload_idle),
        (
            (
                ReloadVerdict::Refused(RefusedReason::Updating),
                vec!["update_busy"]
            ),
            (
                ReloadVerdict::Refused(RefusedReason::NoContext),
                vec!["update_busy", "install_busy"]
            ),
        ),
        "読み直しの (判定, 問われた欄) が 更新が忙しい・暇 の順で違う"
    );
    assert_eq!(
        (skin_busy, skin_idle),
        (
            (SkinVerdict::Updating, vec!["update_busy"]),
            (SkinVerdict::NoContext, vec!["update_busy"]),
        ),
        "シェル・バルーンの切替の (判定, 問われた欄) が 更新が忙しい・暇 の順で違う"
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
        13,
        "席の器（GhostSeats・記憶の送り口・シェルのカーソル・毎フレームの相の結線・入力の結線・説明書・切り替えと読み直しの受信端と印・本体の台本の要求の受け端・止まりかけの席・起き終わりの控え・呼び出しの控え・交代モードの鍵・他のゴーストとの線）の消し方の登録の数が違う"
    );
}

/// 届いた知らせの名前をスレッドの記録へ足し、知らせを写して残す受け手。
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
                    _ => "other_notice",
                });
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
/// 起こすたびに `cue_sinks` の後で `RuntimeWired` → `SeatBound` が 1 件ずつ（鍵は同じ）届く。
/// メニューからの切替要求は `update_busy` を 1 回読み、`overwrite_between` は B の `cue_sinks` より前、B の定常で `SwitchEnded`（切替先に着いた） → `SeatSteady` が届く。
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
        positions("overwrite_between").first(),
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
                "cue_sinks",
                "RuntimeWired",
                "SeatBound",
                STEADY,
                "update_busy",
                "overwrite_between",
                "cue_sinks",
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
}
