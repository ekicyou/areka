//! Windows の通知の口の本物。許可・一覧・中身・知らせの受け取りを `UserNotificationListener` から取る。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use areka_session::readme::os_port::{self, OsCall, OsPort, Verb, WindowsShell};
use windows_collections::IVectorView;
use windows_core::{Error, EventRevoker, Result, RuntimeType};
use windows_future::IAsyncOperation;

use super::event::Content;
use super::watcher::{Access, Command, Port};
use crate::bindings::{
    COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, NotificationKinds, UserNotification,
    UserNotificationListener, UserNotificationListenerAccessStatus,
};

/// 今のトーストが文を入れる組の名前。
const TOAST_BINDING: &str = "ToastGeneric";

/// Windows の設定の、通知を読む許可の頁。
const SETTINGS_URI: &str = "ms-settings:privacy-notifications";

/// Windows の通知の口。作ったスレッドの上だけで使う。
pub(super) struct WindowsPort {
    listener: UserNotificationListener,
    commands: Sender<Command>,
    /// 知らせの受け取りの登録。落とすと外れる。
    changed: Option<EventRevoker>,
}

impl WindowsPort {
    /// このスレッドの COM を MTA で用意し、通知の口を取る。裏のスレッドの始めに呼ぶ。
    ///
    /// 知らせが来るたびに `commands` へ `Command::Changed` を送る。
    pub(super) fn new(commands: Sender<Command>) -> std::result::Result<Self, i32> {
        // SAFETY: 予約の引数は null で、フラグは決まりの値。ほかの COM の使い手が居ない専用のスレッドで呼ぶ。
        // 対の解除は呼ばない。口を取れずにスレッドが先に終わっても、残るのはこのスレッドの初期化の数だけで害は無い。
        unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32) }
            .ok()
            .map_err(code)?;
        Ok(Self {
            listener: UserNotificationListener::Current().map_err(code)?,
            commands,
            changed: None,
        })
    }
}

impl Port for WindowsPort {
    type Item = UserNotification;

    fn access(&self) -> std::result::Result<Access, i32> {
        self.listener.GetAccessStatus().map(to_access).map_err(code)
    }

    fn list(&self) -> std::result::Result<Vec<(u32, UserNotification)>, i32> {
        let items = self
            .listener
            .GetNotificationsAsync(NotificationKinds::Toast)
            .and_then(|operation| operation.join())
            .and_then(|view| elements(&view))
            .map_err(code)?;
        Ok(items
            .into_iter()
            .filter_map(|item| Some((item.Id().ok()?, item)))
            .collect())
    }

    fn created(&self, item: &UserNotification) -> i64 {
        item.CreationTime().map_or(0, |time| time.universal_time)
    }

    fn read(&self, item: &UserNotification) -> std::result::Result<Content, i32> {
        let texts = texts(item).map_err(code)?;
        let app = item.AppInfo().ok();
        Ok(Content {
            family: app.as_ref().and_then(|app| app.PackageFamilyName().ok()),
            app: app.and_then(|app| app.DisplayInfo().ok()?.DisplayName().ok()),
            texts,
        })
    }

    fn subscribe(&mut self) -> std::result::Result<(), i32> {
        let commands = self.commands.clone();
        let changed = self
            .listener
            .NotificationChanged(move |_, _| {
                // 送れないのは、受け手のスレッドが終わった後だけ。
                let _ = commands.send(Command::Changed);
            })
            .map_err(code)?;
        self.changed = Some(changed);
        Ok(())
    }

    fn unsubscribe(&mut self) {
        self.changed = None;
    }
}

/// 同意を求める。UI スレッドで呼ぶ。答えは待たず、後で `Command::Consent` として 1 つだけ送る。
///
/// `waiting` は呼び手が立て、答えの処理が下ろす。求めること自体の失敗も `Consent` として届く。
pub(super) fn ask_consent(tx: Sender<Command>, waiting: Arc<AtomicBool>) {
    let operation =
        UserNotificationListener::Current().and_then(|listener| listener.RequestAccessAsync());
    answer_later(operation, tx, waiting);
}

fn answer_later(
    operation: Result<IAsyncOperation<UserNotificationListenerAccessStatus>>,
    tx: Sender<Command>,
    waiting: Arc<AtomicBool>,
) {
    let answer = move |status: Result<UserNotificationListenerAccessStatus>| {
        waiting.store(false, Ordering::SeqCst);
        // 送れないのは、受け手のスレッドが終わった後だけ。
        let _ = tx.send(Command::Consent(status.map(to_access).map_err(code)));
    };
    // `when` が Err を返すときは、渡した受け口は呼ばれずに捨てられる。
    if let Err(error) = operation.and_then(|operation| operation.when(answer.clone())) {
        answer(Err(error));
    }
}

/// 専用のスレッドで Windows の設定の通知の頁を開く。失敗は警告に残す。
pub(super) fn open_settings() {
    let spawned = std::thread::Builder::new()
        .name("os-notification-settings".to_owned())
        .spawn(|| {
            let com = os_port::init_com_for_shell();
            open_settings_page(&mut WindowsShell);
            if com {
                // SAFETY: 上の初期化の成功と対になる解放（同じスレッド）。
                unsafe { CoUninitialize() };
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(
            event = "os_notification_settings_failed",
            code = error.raw_os_error(),
            "[os_notification] Windows の設定を開くスレッドを起こせませんでした"
        );
    }
}

fn open_settings_page(os: &mut impl OsPort) {
    let call = OsCall {
        verb: Verb::Open,
        file: SETTINGS_URI.into(),
        params: None,
        dir: None,
    };
    if let Err(code) = os.shell_execute(&call) {
        tracing::warn!(
            event = "os_notification_settings_failed",
            code,
            "[os_notification] Windows の設定を開けませんでした"
        );
    }
}

/// Windows のエラーの文は持ち回らず、番号だけにする。
fn code(error: Error) -> i32 {
    error.code().0
}

fn to_access(status: UserNotificationListenerAccessStatus) -> Access {
    match status {
        UserNotificationListenerAccessStatus::Unspecified => Access::Unspecified,
        UserNotificationListenerAccessStatus::Allowed => Access::Allowed,
        UserNotificationListenerAccessStatus::Denied => Access::Denied,
        other => Access::Unknown(other.0),
    }
}

/// 集まりの要素を順に全部読む。`IntoIterator` は途中の失敗を「終わり」にするので使わない。
fn elements<T: RuntimeType + 'static>(view: &IVectorView<T>) -> Result<Vec<T>> {
    (0..view.Size()?).map(|index| view.GetAt(index)).collect()
}

/// 通知の文の要素。`ToastGeneric` の組が無ければ空。
fn texts(item: &UserNotification) -> Result<Vec<String>> {
    let binding = match item.Notification()?.Visual()?.GetBinding(TOAST_BINDING) {
        Ok(binding) => binding,
        // 組が無いと成功の番号と null が返り、束縛はそれを成功の番号の Err にする。
        Err(error) if error.code().is_ok() => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    elements(&binding.GetTextElements()?)?
        .iter()
        .map(|text| text.Text())
        .collect()
}

#[cfg(test)]
#[path = "windows_port_tests.rs"]
mod tests;
