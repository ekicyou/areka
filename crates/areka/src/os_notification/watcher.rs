//! 通知を受け取るかの選択と Windows の許可から、拾うか・何を頼むかを決める裏のスレッドの判断。

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::event::{Content, references};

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
    /// 知らせ済みの通知の番号。`None` なら、次の一覧は残っていた物として覚えるだけにする。
    seen: Option<HashSet<u32>>,
    list_error: Option<i32>,
    consent_pending: bool,
    own_family: Option<String>,
    /// 今の回に許可を確かめたか。拾っている間は、一覧も読んだことになる。
    checked: bool,
}

impl<P: Port> Watcher<P> {
    /// 覚えていた選択で作り、許可を 1 回確かめる。`own_family` は MSIX 版の自分の家族名。
    ///
    /// 選択が「受け取る」なら拾い始めるところまで行い、Windows の答えを待つ。裏のスレッドの上で作る。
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
            seen: None,
            list_error: None,
            consent_pending: false,
            own_family,
            checked: false,
        };
        watcher.tick();
        watcher
    }

    /// 命令を待って動く。`Quit` が来るか送り手が全部居なくなると、拾うのをやめて戻る。
    pub(super) fn run(&mut self, commands: &Receiver<Command>) {
        let mut checked = Instant::now();
        loop {
            let timeout = self
                .wait()
                .map(|wait| wait.saturating_sub(checked.elapsed()));
            let Some(batch) = next_batch(commands, timeout) else {
                break;
            };
            if self.turn(batch, checked.elapsed()) {
                checked = Instant::now();
            }
        }
        if self.method.is_some() {
            self.stop();
        }
    }

    /// 溜まっていた命令を処理し、前の確かめから時間が過ぎていれば確かめる。確かめたかを返す。
    fn turn(&mut self, batch: Vec<Command>, since_check: Duration) -> bool {
        self.checked = false;
        let mut signalled = false;
        for command in batch {
            match command {
                Command::Changed => signalled = true,
                other => self.handle(other),
            }
        }
        // 知らせは全部、この回の処理より前に届いている。途中で一覧を読んだなら読み直さない。
        if signalled && !self.checked {
            self.handle(Command::Changed);
        }
        if !self.checked && self.wait().is_some_and(|wait| since_check >= wait) {
            self.tick();
        }
        self.checked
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

    /// 待ちの時間が過ぎたときの確かめ。拾っている間は一覧も読む。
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
                if self.choice && access == Access::Allowed {
                    self.tick();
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
        self.checked = true;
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

    /// 選択と、確かめたばかりの許可に合わせて、拾い始めるか、1 回拾うか、拾うのをやめる。
    fn follow(&mut self) {
        match (self.ready(), self.method.is_some()) {
            (true, false) => {
                // 逆の順にすると、その間に届いた通知を失う。
                self.start();
                self.pick();
            }
            (true, true) => self.pick(),
            (false, true) => self.stop(),
            (false, false) => {}
        }
    }

    fn start(&mut self) {
        if !self.poll_only
            && let Err(code) = self.port.subscribe()
        {
            self.poll_only = true;
            tracing::warn!(
                event = "os_notification_subscribe_failed",
                code = format_args!("{code:#010x}"),
                "[os_notification] 知らせの受け取りを始められないので、一定の間隔の読み取りで拾います"
            );
        }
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
        if self.method.take() == Some(Method::Subscribe) {
            self.port.unsubscribe();
        }
        self.seen = None;
        self.list_error = None;
        tracing::info!(
            event = "os_notification_stopped",
            "[os_notification] 通知を拾うのをやめました"
        );
    }

    /// 一覧を読み、覚えていない番号の通知だけを届いた順に渡す。
    fn pick(&mut self) {
        let mut items = match self.port.list() {
            Ok(items) => items,
            Err(code) => {
                if self.list_error.replace(code) != Some(code) {
                    tracing::warn!(
                        event = "os_notification_list_failed",
                        code = format_args!("{code:#010x}"),
                        "[os_notification] 通知の一覧を読めないので、後で読み直します"
                    );
                }
                return;
            }
        };
        // 許可を取り消すと一覧はエラーでなく空になる。それを覚えると、許し直した後に古い通知を送ってしまう。
        self.refresh_access();
        if !self.ready() {
            self.stop();
            return;
        }
        if self.list_error.take().is_some() {
            tracing::info!(
                event = "os_notification_list_recovered",
                "[os_notification] 通知の一覧をまた読めるようになりました"
            );
        }
        let now = items.iter().map(|(id, _)| *id).collect();
        let Some(seen) = self.seen.replace(now) else {
            return;
        };
        items.retain(|(id, _)| !seen.contains(id));
        items.sort_by_cached_key(|(id, item)| (self.port.created(item), *id));
        for (id, item) in &items {
            self.send(*id, item);
        }
    }

    fn send(&mut self, id: u32, item: &P::Item) {
        match self.port.read(item) {
            Ok(content) if self.own_family.is_some() && content.family == self.own_family => {
                tracing::info!(
                    event = "os_notification_own_skipped",
                    id,
                    "[os_notification] areka 自身の通知なので送りません"
                );
            }
            Ok(content) => (self.out)(Delivery::Notice(references(&content))),
            Err(code) => tracing::warn!(
                event = "os_notification_read_failed",
                id,
                code = format_args!("{code:#010x}"),
                "[os_notification] 通知の中身を読めないので、この 1 件を飛ばします"
            ),
        }
    }
}

/// 届いている命令をまとめて取り出す。時間が過ぎたら空、`Quit` が在るか送り手が居なければ `None`。
fn next_batch(commands: &Receiver<Command>, timeout: Option<Duration>) -> Option<Vec<Command>> {
    let first = match timeout {
        Some(timeout) => commands.recv_timeout(timeout),
        None => commands.recv().map_err(RecvTimeoutError::from),
    };
    let batch: Vec<_> = match first {
        Ok(first) => std::iter::once(first).chain(commands.try_iter()).collect(),
        Err(RecvTimeoutError::Timeout) => Vec::new(),
        Err(RecvTimeoutError::Disconnected) => return None,
    };
    let quit = batch.iter().any(|c| matches!(c, Command::Quit));
    (!quit).then_some(batch)
}

#[cfg(test)]
#[path = "watcher_tests.rs"]
mod tests;
