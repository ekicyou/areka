//! OS の通知（ほかのアプリのトースト）をゴーストへ届ける。

mod event;
mod watcher;
mod windows_port;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};

use areka_session::app_exit::FirstExit;
use areka_session::boot_resolve::read_app_values;
use areka_session::other_ghost_notice::send_get_to_all;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistOutcome, PersistScope, ScopeRoots, save_scope};
use bevy_ecs::world::World;

use event::EVENT_ID;
use watcher::{Command, Delivery};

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
fn handle_deliveries(world: &mut World) {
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
