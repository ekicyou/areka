//! 通知を受け取るかの選択と Windows の許可から、拾うか・何を頼むかを決める裏のスレッドの判断。

use std::time::Duration;

use super::event::Content;

const POLL_INTERVAL: Duration = Duration::from_secs(5);
const CHECK_INTERVAL: Duration = Duration::from_secs(30);

/// Windows が持つ、通知を読む許可の状態。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Access {
    Unspecified,
    Allowed,
    Denied,
    Unknown(i32),
}

/// 裏のスレッドへの命令。
pub(super) enum Command {
    Choose(bool),
    Changed,
    Consent(Result<Access, i32>),
    Quit,
}

/// UI スレッドへの届け物。中身を持つので Debug を付けない。
pub(super) enum Delivery {
    Notice(Vec<String>),
    AskConsent,
    OpenSettings,
}

/// Windows の通知の口。エラーは HRESULT の数だけを返す。
pub(super) trait Port {
    type Item;
    fn access(&self) -> Result<Access, i32>;
    fn list(&self) -> Result<Vec<(u32, Self::Item)>, i32>;
    fn created(&self, item: &Self::Item) -> i64;
    fn read(&self, item: &Self::Item) -> Result<Content, i32>;
    fn subscribe(&mut self) -> Result<(), i32>;
    fn unsubscribe(&mut self);
}

/// 通知の拾い方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Subscribe,
    Poll,
}

/// 選択と許可の状態を持つ判断の本体。
pub(super) struct Watcher<P: Port> {
    port: P,
    out: Box<dyn FnMut(Delivery)>,
    choice: bool,
    access: Option<Access>,
    method: Option<Method>,
    poll_only: bool,
    list_error: Option<i32>,
    consent_pending: bool,
    own_family: Option<String>,
}

impl<P: Port> Watcher<P> {
    /// 覚えていた選択で作り、許可を 1 回確かめる。`own_family` は MSIX 版の自分の家族名。
    pub(super) fn new(
        port: P,
        choice: bool,
        own_family: Option<String>,
        out: Box<dyn FnMut(Delivery)>,
    ) -> Self {
        let mut watcher = Self {
            port,
            out,
            choice,
            access: None,
            method: None,
            poll_only: own_family.is_none(),
            list_error: None,
            consent_pending: false,
            own_family,
        };
        watcher.tick();
        watcher
    }

    /// 命令を 1 つ処理する。`Quit` は繰り返しの側が見る。
    pub(super) fn handle(&mut self, command: Command) {
        match command {
            Command::Choose(true) => self.turn_on(),
            Command::Choose(false) => {
                self.choice = false;
                // 受け手は「受け取らない」の間の求めを捨てるので、答えが来ないことがある。
                self.consent_pending = false;
                self.follow();
            }
            Command::Changed => {
                if self.method.is_some() {
                    self.tick();
                }
            }
            Command::Consent(answer) => self.answered(answer),
            Command::Quit => {}
        }
    }

    /// 待ちの時間が過ぎたときの確かめ。
    pub(super) fn tick(&mut self) {
        self.refresh_access();
        self.follow();
    }

    /// 次の確かめまでの待ち。`None` は命令が来るまで眠る。
    pub(super) fn wait(&self) -> Option<Duration> {
        if !self.choice {
            return None;
        }
        let short = self.method == Some(Method::Poll) || self.list_error.is_some();
        Some(if self.ready() && short {
            POLL_INTERVAL
        } else {
            CHECK_INTERVAL
        })
    }

    fn turn_on(&mut self) {
        self.choice = true;
        let access = self.refresh_access();
        self.follow();
        match access {
            Access::Unspecified if !self.consent_pending => {
                self.consent_pending = true;
                (self.out)(Delivery::AskConsent);
            }
            Access::Denied => (self.out)(Delivery::OpenSettings),
            Access::Unspecified | Access::Allowed | Access::Unknown(_) => {}
        }
    }

    fn answered(&mut self, answer: Result<Access, i32>) {
        self.consent_pending = false;
        match answer {
            Ok(access) => {
                tracing::info!(
                    event = "os_notification_consent",
                    answer = ?access,
                    "[os_notification] 同意の問い合わせの答えが届きました"
                );
                // 許さない答えは、Windows の設定で先に許されていることがあるので、許可の値にしない。
                if access == Access::Allowed {
                    self.note_access(access);
                    self.follow();
                }
            }
            Err(code) => {
                tracing::warn!(
                    event = "os_notification_consent_failed",
                    code = format_args!("{code:#010x}"),
                    "[os_notification] 同意を求められませんでした"
                );
                if self.choice {
                    (self.out)(Delivery::OpenSettings);
                }
            }
        }
    }

    fn refresh_access(&mut self) -> Access {
        let access = self.port.access().unwrap_or_else(Access::Unknown);
        self.note_access(access);
        access
    }

    fn note_access(&mut self, access: Access) {
        if self.access.replace(access) == Some(access) {
            return;
        }
        match access {
            Access::Unknown(code) => tracing::warn!(
                event = "os_notification_access",
                code = format_args!("{code:#010x}"),
                "[os_notification] 通知を読む許可を確かめられないので、許されていないものとして扱います"
            ),
            Access::Unspecified | Access::Allowed | Access::Denied => tracing::info!(
                event = "os_notification_access",
                access = ?access,
                "[os_notification] 通知を読む許可の状態"
            ),
        }
    }

    fn ready(&self) -> bool {
        self.choice && self.access == Some(Access::Allowed)
    }

    /// 選択と許可に合わせて、拾い始めるか拾うのをやめる。
    fn follow(&mut self) {
        match (self.ready(), self.method.is_some()) {
            (true, false) => self.start(),
            (false, true) => self.stop(),
            (true, true) | (false, false) => {}
        }
    }

    fn start(&mut self) {
        let method = if self.poll_only {
            Method::Poll
        } else {
            Method::Subscribe
        };
        self.method = Some(method);
        tracing::info!(
            event = "os_notification_started",
            method = ?method,
            "[os_notification] 通知を拾い始めました"
        );
    }

    fn stop(&mut self) {
        self.method = None;
        tracing::info!(
            event = "os_notification_stopped",
            "[os_notification] 通知を拾うのをやめました"
        );
    }
}

#[cfg(test)]
#[path = "watcher_tests.rs"]
mod tests;
