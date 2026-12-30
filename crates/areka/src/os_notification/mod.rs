//! OS の通知（ほかのアプリのトースト）をゴーストへ届ける。

mod event;
mod watcher;
mod windows_port;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};

use areka_input::input_slot::InputSlot;
use areka_interface::exit::FirstExit;
use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_session::boot_config::default_app_profile_dir;
use areka_session::boot_resolve::read_app_values;
use areka_session::exit_wait::{self, WorkGate};
use areka_session::other_ghost_notice::send_get_to_all;
use areka_session::package;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots, save_scope};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::pointer::dispatch_pointer_events;
use wintf::ecs::world::{Input, waking_channel};

use event::EVENT_ID;
use watcher::{Command, Delivery, Port, Watcher};
use windows_port::WindowsPort;

/// 通知を受け取るかの選択と、裏のスレッドとの通り道を持つ窓口。UI スレッドだけで使う。
struct Desk {
    on: bool,
    app_dir: PathBuf,
    commands: Sender<Command>,
    deliveries: Receiver<Delivery>,
    /// 同意の答えを待っているか。求める前に立て、答えの処理が下ろす。
    asking: Arc<AtomicBool>,
    ask_consent: Box<dyn Fn(Sender<Command>, Arc<AtomicBool>)>,
    open_settings: Box<dyn Fn()>,
}

/// 窓口を据え、通知を拾う裏のスレッドを起こし、終了の門と、終了の知らせの受け手を登録する（`main.rs` が起動のときに 1 回）。
///
/// 拾う働きを始められなくても、警告を残すだけで起動は続く。
pub(crate) fn install(world: &mut World) {
    let own_family = package::run()
        .identity()
        .map(|identity| identity.family_name.clone());
    install_with(
        world,
        default_app_profile_dir(),
        own_family,
        |body| {
            std::thread::Builder::new()
                .name("os-notification".to_owned())
                .spawn(body)
                .map(drop)
        },
        WindowsPort::new,
    );
}

/// 拾った知らせを受ける系を `Input` の段へ足し、終了の始まりの受け手を登録する。
pub(crate) fn register(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        handle_deliveries
            .after(dispatch_pointer_events)
            .before(InputSlot::BeforeChoiceDrain),
    );
    let inbox = subscribe(world);
    world.insert_non_send(ExitNotices(inbox));
    world.resource_mut::<Schedules>().add_systems(
        LayerNoticeDrain,
        take_exit_notice.in_set(LayerNoticeOrder::Body),
    );
}

/// 終了の始まりの知らせの受信端。
struct ExitNotices(Receiver<LayerNotice>);

fn take_exit_notice(world: &mut World) {
    let notices: Vec<_> = world.non_send::<ExitNotices>().0.try_iter().collect();
    for notice in notices {
        if let LayerNotice::ExitStarted = notice {
            close(world);
        }
    }
}

fn install_with<P: Port>(
    world: &mut World,
    app_dir: PathBuf,
    own_family: Option<String>,
    start_thread: impl FnOnce(Box<dyn FnOnce() + Send>) -> io::Result<()>,
    make_port: impl FnOnce(Sender<Command>) -> Result<P, i32> + Send + 'static,
) {
    let on = read_choice(&app_dir);
    let (commands, orders) = std::sync::mpsc::channel();
    let (deliver, deliveries) = waking_channel();
    let port_commands = commands.clone();
    // 口も `Watcher` も Windows の答えを待つことがあるので、裏のスレッドの上で作る。
    let body = Box::new(move || {
        let port = match make_port(port_commands) {
            Ok(port) => port,
            Err(code) => {
                tracing::warn!(
                    event = "os_notification_start_failed",
                    code = format_args!("{code:#010x}"),
                    "[os_notification] Windows の通知の口を用意できないので、この起動では通知を拾いません"
                );
                return;
            }
        };
        let out = Box::new(move |delivery| {
            // 送れないのは、終了の片付けで窓口が無くなった後だけ。
            let _ = deliver.send(delivery);
        });
        Watcher::new(port, on, own_family, out).run(&orders);
    });
    if let Err(error) = start_thread(body) {
        tracing::warn!(
            event = "os_notification_start_failed",
            code = error.raw_os_error(),
            "[os_notification] 通知を拾うスレッドを起こせないので、この起動では通知を拾いません"
        );
    }
    world.insert_non_send(Desk {
        on,
        app_dir,
        commands,
        deliveries,
        asking: Arc::default(),
        ask_consent: Box::new(windows_port::ask_consent),
        open_settings: Box::new(windows_port::open_settings),
    });
    register(world);
    // 門は「書いている最中」にしない。終了は裏のスレッドを待たない。
    exit_wait::register_gate(world, "os-notification", Arc::new(WorkGate::default()));
}

/// 裏のスレッドを起こさずに窓口を据える（メニューの項目のテスト用）。
#[cfg(test)]
pub(crate) fn install_for_test(world: &mut World, app_dir: PathBuf) {
    install_with(
        world,
        app_dir,
        None,
        |_| Ok(()),
        |_| Err::<WindowsPort, i32>(0),
    );
}

/// 終了の片付け。裏のスレッドは待たない。
fn close(world: &mut World) {
    if let Some(desk) = world.remove_non_send::<Desk>() {
        // 知らせの受け取りも送り口を持つので、窓口を外すだけではスレッドは終わらない。
        // 送れないのは、スレッドが始められずに終わっていたときだけ。
        let _ = desk.commands.send(Command::Quit);
    }
}

/// 「通知を受け取る」が選ばれているか。
pub(crate) fn is_on(world: &World) -> bool {
    world.get_non_send::<Desk>().is_some_and(|desk| desk.on)
}

/// 受け取るかを切り替えて保存し、裏のスレッドへ知らせる。
pub(crate) fn toggle(world: &mut World) {
    let Some(mut desk) = world.get_non_send_mut::<Desk>() else {
        tracing::debug!(
            event = "os_notification_desk_absent",
            "[os_notification] 窓口が無いので、受け取るかを切り替えません"
        );
        return;
    };
    desk.on = !desk.on;
    save_choice(&desk.app_dir, desk.on);
    if desk.commands.send(Command::Choose(desk.on)).is_err() {
        tracing::warn!(
            event = "os_notification_watcher_gone",
            on = desk.on,
            "[os_notification] 通知を拾うスレッドが居ないので、選択はこの起動では効きません"
        );
    }
}

/// 覚えた選択を読む。無いときと知らない値は「受け取らない」。
fn read_choice(app_dir: &Path) -> bool {
    let value = read_app_values(app_dir, &[PersistKey::OsNotification]).remove(0);
    match value.as_deref() {
        Some("true") => true,
        Some("false") | None => false,
        Some(value) => {
            tracing::warn!(
                event = "os_notification_choice_unreadable",
                value,
                "[os_notification] 覚えた選択が true でも false でもないので、受け取らないものとして扱います"
            );
            false
        }
    }
}

/// 選択を書く。`Kvs` の書き口は、失敗すると areka を終わらせるので使わない。
fn save_choice(app_dir: &Path, on: bool) {
    let roots = ScopeRoots {
        app: Some(app_dir.to_path_buf()),
        ..ScopeRoots::default()
    };
    let entries = vec![(PersistKey::OsNotification, on.to_string())];
    match save_scope(PersistScope::App, &roots, &fs_backend(), entries) {
        PersistOutcome::Saved => tracing::info!(
            event = "os_notification_choice_saved",
            on,
            "[os_notification] 通知を受け取るかの選択を保存しました"
        ),
        PersistOutcome::Withheld => tracing::info!(
            event = "os_notification_choice_withheld",
            on,
            "[os_notification] 読み取りだけなので、選択を保存せず、この起動の間だけ使います"
        ),
        PersistOutcome::Degraded(failure) => tracing::warn!(
            event = "os_notification_choice_unsaved",
            on,
            reason = ?failure.cause,
            "[os_notification] 選択を保存できなかったので、この起動の間だけ使います"
        ),
    }
}

/// 裏のスレッドから届いた物を全部処理する。受け取らない間と、終了が始まった後の物は捨てる。
pub(crate) fn handle_deliveries(world: &mut World) {
    let world = &*world;
    let Some(desk) = world.get_non_send::<Desk>() else {
        return;
    };
    let wanted = desk.on && !world.contains_resource::<FirstExit>();
    for delivery in desk.deliveries.try_iter().filter(|_| wanted) {
        match delivery {
            Delivery::Notice(refs) => send_get_to_all(world, EVENT_ID, &refs),
            Delivery::AskConsent => {
                if !desk.asking.swap(true, Ordering::SeqCst) {
                    (desk.ask_consent)(desk.commands.clone(), Arc::clone(&desk.asking));
                }
            }
            Delivery::OpenSettings => (desk.open_settings)(),
        }
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
