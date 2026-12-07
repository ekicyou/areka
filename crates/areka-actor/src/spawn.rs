//! 純粋層: 名前付きアクタースレッドの spawn／`ActorHandle`／受信ループヘルパ。
//!
//! `std`（[`std::sync::mpsc`]＋[`std::thread`]）のみを用い、wintf/executor 非依存で
//! 実装される。提供物は次の 8 つ:
//!
//! - [`spawn_actor`] — アクターを名前付きスレッドとして起動し、inbox の送信端と
//!   [`ActorHandle`] を返す原語。
//! - [`spawn_actor_retained`] — 同じ起こし方で inbox を容量を保つ受け口にした版。
//! - [`spawn_actor_reused`]／[`ActorCarriers`] — 本体が終わっても残るスレッドの上で本体を回す版
//!   （短い寿命のアクターを繰り返し起こす所が、スレッドを毎回起こさないために使う）。
//! - [`run_inbox`] — worker 側の正準受信ループヘルパ（使用は任意）。
//! - [`ActorHandle`] — 非 RAII（detach）な join ハンドル。
//! - [`ActorError`] — join 時に panic を観測可能な失敗として写像するエラー型。
//! - [`install_thread_start_hook`] — 生成されたスレッドの走り始めに 1 度呼ばれる
//!   [`ThreadStartHook`] の呼ばれ口（何を行うかは統合側が決める・依存の向きは不変）。
//! - [`CarriedLog`] — 呼んだスレッドの記録の受け手を別のスレッドへ運ぶ写し。
//!
//! 起こす側のスレッドの今の受け手が開いている捕捉の窓（`log-capture-kit` の `capture`）の
//! ときだけ、その受け手を子のスレッドの既定にする（窓の中で起こしたアクターの記録が窓に
//! 入る）。判定は受け手が目印 `CaptureWindowMarker` に答えるかの 1 回だけで、ビルドの種類・
//! 機能の旗・環境変数は読まない。本番には窓が無いので何も据えない。窓を開く前に起こした
//! アクターの記録は窓に入らない（判定は起こした時点の 1 度きり）。

use std::any::Any;
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, RecvError, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError, Weak};
use std::thread::{self, JoinHandle};

use crate::retained::{RetainedReceiver, RetainedSender, retained_channel};

/// アクタースレッドの走り始めに 1 度だけ呼ばれるフック。引数はアクター名（＝スレッド名）。
///
/// # なぜフックなのか（依存の向き）
///
/// スレッド 1 本ごとの CPU を役割名で読むために、生成されたスレッドは自分を wintf の
/// スレッド名簿へ登録する必要がある。ところが本クレートも `areka-ghost` も
/// **wintf に依存していない**し、依存を足すこともできない。そこで本クレートは登録の**呼ばれ口**だけを
/// 持ち、実際に何を登録するかは wintf と本クレートの双方を知る統合側（実行体 `areka` の
/// `thread_roles`）が 1 箇所で宣言する。本クレートは相手を知らないままで済む。
pub type ThreadStartHook = fn(&str);

/// フックが既に導入済みだったことを表すエラー（最初の導入だけが効く）。
#[derive(Debug, thiserror::Error)]
#[error("thread start hook is already installed")]
pub struct ThreadStartHookAlreadyInstalled;

/// 捕捉の窓の受け手だけが答える目印。std の型だけで書いた大きさ 0 の型で、
/// `log-capture-kit` の `src/capture.rs` に同じ形がある（2 か所は同じでなければならない。
/// ずれると引き継ぎが止まり、`spawn_log_capture_tests.rs` の ⑴ が赤になる）。
pub(crate) type CaptureWindowMarker = [(); 0x6172_656B];

/// 起こす側のスレッドの今の受け手 `current` が開いている捕捉の窓なら、その写しを返す。
/// 全体の受け手・受け手なし・窓でない差し替え・閉じた窓は `None`。
fn inheritable(current: &tracing::Dispatch) -> Option<tracing::Dispatch> {
    current.is::<CaptureWindowMarker>().then(|| current.clone())
}

/// プロセス共有のスレッド開始フック。未導入なら [`spawn_actor`] は何もしない
/// （費用は `OnceLock::get` 1 回だけ）。
static THREAD_START_HOOK: OnceLock<ThreadStartHook> = OnceLock::new();

/// スレッド開始フックを導入する（プロセスに 1 度きり・最初の導入が勝つ）。
///
/// 2 度目以降は導入されず [`ThreadStartHookAlreadyInstalled`] を返す。黙って上書きも
/// panic もしない——導入の取り合いは記録に残す（`warn!`）だけで、アクターの挙動は
/// 一切変わらない。
///
/// 導入前に起動済みのスレッドは対象外である（フックは spawn の時点で読まれる）。
/// よって導入は起動のできるだけ早い段階で 1 度行うこと。
pub fn install_thread_start_hook(
    hook: ThreadStartHook,
) -> Result<(), ThreadStartHookAlreadyInstalled> {
    match THREAD_START_HOOK.set(hook) {
        Ok(()) => Ok(()),
        Err(_) => {
            tracing::warn!("[actor] thread start hook is already installed; keeping the first one");
            Err(ThreadStartHookAlreadyInstalled)
        }
    }
}

/// アクターを名前付きスレッドとして起動し、inbox の送信端と join ハンドルを返す。
///
/// inbox は本関数内部で [`mpsc::channel`] を生成し、`Receiver` を `body` へ move する
/// （body が単独所有＝inbox 1 本の構造保証）。`Sender` を呼び出し側へ返す。
/// スレッドは [`std::thread::Builder::new`]`.name(name)` で名前付き起動され、body は
/// [`tracing::info_span!`]`("actor", actor = %name)` の中で実行されるため、スレッド名＝
/// アクター名が span に載る。
///
/// 追加の常駐機構（レジストリ・監督・stop_flag）は持たない素の thread spawn である。
/// 停止はメッセージ Close／全 Sender drop の 2 経路が原語。
///
/// [`install_thread_start_hook`] でフックが導入されている場合のみ、生成されたスレッドの中
/// で `body` より前に 1 度フックを呼ぶ（引数はアクター名）。未導入なら何もしない。
///
/// 起こす時点で呼び出し側のスレッドの今の受け手が開いている捕捉の窓なら、その受け手を
/// 生成されたスレッドの既定に据える（区間とフックより前・`body` の終わりまで）。判定は
/// 起こす時点の 1 度きりで、後から差し替えない。本番には窓が無いので何も据えず、窓を開く
/// 前に起こしたアクターの記録は窓に入らない。
///
/// # 運用規約（デッドロック注意）
///
/// `join` は body の終了後に呼ぶ。呼び出し側が `Sender` を握ったまま Close も送らずに
/// [`ActorHandle::join`] すると body は永久に受信待ちとなりデッドロックし得る。停止駆動
/// （Close 送信／全 Sender drop）を先に行うこと。
///
/// # Panics
///
/// [`std::thread::Builder::spawn`] が OS リソース枯渇等で失敗した場合、`tracing::error!`
/// でアクター名と原因を記録したうえで panic する（スレッド起動不能はプロセス継続不能級・
/// 既存 wintf 資産の `expect` 慣行に整合）。
pub fn spawn_actor<M, F>(name: &str, body: F) -> (Sender<M>, ActorHandle)
where
    M: Send + 'static,
    F: FnOnce(Receiver<M>) + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<M>();
    (tx, spawn_named(name, rx, body))
}

/// [`spawn_actor`] と同じ起こし方で、inbox だけを容量を保つ受け口
/// （[`crate::retained::RetainedReceiver`]）にしたアクターを起こす。
///
/// # Panics
///
/// [`spawn_actor`] と同じ。
pub fn spawn_actor_retained<M, F>(name: &str, body: F) -> (RetainedSender<M>, ActorHandle)
where
    M: Send + 'static,
    F: FnOnce(RetainedReceiver<M>) + Send + 'static,
{
    let (tx, rx) = retained_channel::<M>();
    (tx, spawn_named(name, rx, body))
}

fn spawn_named<R, F>(name: &str, inbox: R, body: F) -> ActorHandle
where
    R: Send + 'static,
    F: FnOnce(R) + Send + 'static,
{
    let name: Box<str> = name.into();
    let span_name: String = name.to_string();
    let inherited = tracing::dispatcher::get_default(inheritable);

    let spawn_result = thread::Builder::new()
        .name(name.to_string())
        .spawn(move || {
            let _window = inherited.map(|d| tracing::dispatcher::set_default(&d));
            let span = tracing::info_span!("actor", actor = %span_name);
            let _enter = span.enter();
            if let Some(hook) = THREAD_START_HOOK.get() {
                hook(&span_name);
            }
            body(inbox);
        });

    let handle = match spawn_result {
        Ok(handle) => handle,
        Err(e) => {
            tracing::error!(actor = %name, cause = %e, "failed to spawn actor thread");
            panic!("failed to spawn actor thread '{name}': {e}");
        }
    };

    ActorHandle {
        name,
        end: BodyEnd::Thread(handle),
    }
}

/// [`spawn_actor_reused`] が本体を回すスレッドの持ち主。
///
/// 本体が終わったスレッドは終わらずに次の本体を待つ。同時に回る本体の数だけスレッドが起き、
/// それより後はスレッドを起こさない。持ち主が落ちると、待っているスレッドは終わる
/// （本体を回している最中のスレッドは、その本体が終わった時に終わる）。
#[derive(Debug, Default)]
pub struct ActorCarriers {
    idle: Arc<Mutex<Vec<Sender<Job>>>>,
}

impl ActorCarriers {
    /// スレッドを 1 本も持たない持ち主を作る。
    pub fn new() -> Self {
        Self::default()
    }
}

/// 待っているスレッドへ渡す 1 つの本体。`run` の引数は、起こしたばかりのスレッドの最初の本体か
/// （真の時だけスレッド開始フックを呼ぶ）。`carrier` は渡した先のスレッドの送り口で、
/// 待っているスレッドの送り口は持ち主の表にしか無い（持ち主が落ちると受け口が切れて終わる）。
struct Job {
    run: Box<dyn FnOnce(bool) + Send>,
    end: Arc<ReusedEnd>,
    carrier: Sender<Job>,
}

/// 使い回すスレッドの上の本体の終わり（`Err` は panic の中身）。
#[derive(Default)]
struct ReusedEnd {
    result: Mutex<Option<thread::Result<()>>>,
    ended: Condvar,
}

impl std::fmt::Debug for ReusedEnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReusedEnd").finish_non_exhaustive()
    }
}

fn carry(mut job: Job, jobs: Receiver<Job>, idle: Weak<Mutex<Vec<Sender<Job>>>>) {
    let mut thread_started_now = true;
    loop {
        let Job { run, end, carrier } = job;
        let result = catch_unwind(AssertUnwindSafe(|| run(thread_started_now)));
        thread_started_now = false;
        // 終わりを知らせる前に表へ戻す: join が戻った直後に起こす本体がこのスレッドを引ける。
        match idle.upgrade() {
            Some(idle) => idle
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(carrier),
            None => drop(carrier),
        }
        *end.result.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
        end.ended.notify_all();
        drop(end);
        match jobs.recv() {
            Ok(next) => job = next,
            Err(RecvError) => return,
        }
    }
}

/// [`spawn_actor`] と同じ形のアクターを、`carriers` の待っているスレッドの上で起こす。
///
/// 待っているスレッドが無ければ `name` の名前のスレッドを 1 本起こし、スレッド開始フックを
/// その時に 1 度だけ、最初の本体の前に呼ぶ（OS のスレッドの名前とフックへ渡る名前は、そのスレッドを
/// 起こした最初の本体の名前のまま残る）。`body` はどちらの時も
/// [`tracing::info_span!`]`("actor", actor = %name)` の中で回り、捕捉の窓の引き継ぎは
/// [`spawn_actor`] と同じ規則を本体ごとに当てる（フックも最初の本体の窓と区間の中で走る）。
///
/// [`ActorHandle::join`] は `body` と `body` が持っていた物が落ちた後に戻る（スレッドの終わりは
/// 待たない）。`body` の panic はスレッドを止めず、`join` が [`ActorError::Panicked`] で返す。
/// フックの panic も同じで、その時は最初の本体を回さずに `join` が返す。
/// スレッドに付く値（`thread_local!`）は本体をまたいで残る。
///
/// # Panics
///
/// [`spawn_actor`] と同じ（スレッドを起こす時だけ）。
pub fn spawn_actor_reused<M, F>(
    carriers: &ActorCarriers,
    name: &str,
    body: F,
) -> (Sender<M>, ActorHandle)
where
    M: Send + 'static,
    F: FnOnce(Receiver<M>) + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<M>();
    let name: Box<str> = name.into();
    let span_name = name.to_string();
    let inherited = tracing::dispatcher::get_default(inheritable);
    let end = Arc::new(ReusedEnd::default());
    let run: Box<dyn FnOnce(bool) + Send> = Box::new(move |thread_started_now| {
        let _window = inherited.map(|d| tracing::dispatcher::set_default(&d));
        let span = tracing::info_span!("actor", actor = %span_name);
        let _enter = span.enter();
        if thread_started_now && let Some(hook) = THREAD_START_HOOK.get() {
            hook(&span_name);
        }
        body(rx);
    });
    let handle = ActorHandle {
        name: name.clone(),
        end: BodyEnd::Reused(Arc::clone(&end)),
    };

    let mut next = (run, end);
    loop {
        let waiting = carriers
            .idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        let Some(carrier) = waiting else { break };
        let job = Job {
            run: next.0,
            end: next.1,
            carrier: carrier.clone(),
        };
        match carrier.send(job) {
            Ok(()) => return (tx, handle),
            Err(mpsc::SendError(job)) => next = (job.run, job.end),
        }
    }
    let (carrier, jobs) = mpsc::channel::<Job>();
    let job = Job {
        run: next.0,
        end: next.1,
        carrier,
    };
    let idle = Arc::downgrade(&carriers.idle);
    let spawned = thread::Builder::new()
        .name(name.to_string())
        .spawn(move || carry(job, jobs, idle));
    if let Err(e) = spawned {
        tracing::error!(actor = %name, cause = %e, "failed to spawn actor thread");
        panic!("failed to spawn actor thread '{name}': {e}");
    }
    (tx, handle)
}

/// 正準受信ループ。`handler` の戻りで挙動を固定する:
///
/// - `Ok(ControlFlow::Continue(()))` → 次の recv へ。
/// - `Ok(ControlFlow::Break(()))` → 即時 `return`（Close 受領時・積み残しは `rx` の drop で
///   破棄される）。
/// - `Err(e)` → [`tracing::error!`]（`%e`）を記録して**ループ継続**（個別メッセージ処理の
///   失敗はループを殺さない）。
///
/// 全 `Sender` drop（[`RecvError`]／Disconnected）でも `return`（正常終了）。
///
/// ＝ループの終了経路は `Ok(Break)` と Disconnected の 2 経路のみ（型と実装で強制される）。
///
/// 周期 tick 等で自前ループ（`recv_timeout` 利用）を書く場合も、本規約に従うこと。
///
/// 失敗しない `handler` は `E = `[`std::convert::Infallible`] を使う。
pub fn run_inbox<M, E>(rx: Receiver<M>, mut handler: impl FnMut(M) -> Result<ControlFlow<()>, E>)
where
    E: std::fmt::Display,
{
    loop {
        match rx.recv() {
            Ok(msg) => match handler(msg) {
                Ok(ControlFlow::Continue(())) => continue,
                Ok(ControlFlow::Break(())) => return,
                Err(e) => {
                    tracing::error!(error = %e, "actor message handler returned error; continuing");
                    continue;
                }
            },
            Err(RecvError) => return,
        }
    }
}

/// 呼んだスレッドの記録の受け手の写し。別のスレッドで [`CarriedLog::enter`] すると、
/// その間の記録が写した側と同じ受け手へ届く。
///
/// [`spawn_actor`] の引き継ぎ（起こす時点 1 度きり・捕捉の窓だけ）と違い、受け手を選ばずに
/// そのまま運ぶ。アクターでないスレッドや、仕事ごとに積んだ側の受け手が違う使い回しの
/// スレッドが使う。本番の写しは全体の既定そのものなので、本番の記録の行き先は変わらない。
#[derive(Clone, Debug)]
pub struct CarriedLog(tracing::Dispatch);

impl CarriedLog {
    /// 呼んだスレッドの今の受け手を写す。
    pub fn here() -> Self {
        Self(tracing::dispatcher::get_default(Clone::clone))
    }

    /// 写した受け手を呼んだスレッドの既定にする。戻りを落とすまで効く。
    pub fn enter(&self) -> tracing::dispatcher::DefaultGuard {
        tracing::dispatcher::set_default(&self.0)
    }
}

/// アクタースレッドの join ハンドル。
///
/// 非 RAII である: `drop` しても join しない（detach）。body の終了を待って回収したい場合は
/// [`join`](ActorHandle::join) を明示的に呼ぶ。
#[derive(Debug)]
pub struct ActorHandle {
    name: Box<str>,
    end: BodyEnd,
}

#[derive(Debug)]
enum BodyEnd {
    Thread(JoinHandle<()>),
    Reused(Arc<ReusedEnd>),
}

impl ActorHandle {
    /// アクター名（＝スレッド名）を返す。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// body の終了を待つ。正常終了なら `Ok(())`。body が panic していた場合は panic を握り
    /// 潰さず [`ActorError::Panicked`]（アクター名＋payload 文字列）へ写像して返す。
    ///
    /// panic を観測した際は返す前に [`tracing::warn!`] でアクター名と payload を記録する
    /// （失敗経路のログ規律・黙って握り潰さない）。
    pub fn join(self) -> Result<(), ActorError> {
        let result = match self.end {
            BodyEnd::Thread(handle) => handle.join(),
            BodyEnd::Reused(end) => {
                let mut result = end.result.lock().unwrap_or_else(PoisonError::into_inner);
                loop {
                    match result.take() {
                        Some(result) => break result,
                        None => {
                            result = end
                                .ended
                                .wait(result)
                                .unwrap_or_else(PoisonError::into_inner);
                        }
                    }
                }
            }
        };
        match result {
            Ok(()) => Ok(()),
            Err(payload) => {
                let message = panic_message(&payload);
                tracing::warn!(actor = %self.name, panic = %message, "actor thread panicked");
                Err(ActorError::Panicked {
                    actor: self.name.into_string(),
                    message,
                })
            }
        }
    }

    /// アクタースレッドが既に終了しているかを返す（join せず状態のみ観測）。
    pub fn is_finished(&self) -> bool {
        match &self.end {
            BodyEnd::Thread(handle) => handle.is_finished(),
            BodyEnd::Reused(end) => end
                .result
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_some(),
        }
    }
}

/// panic payload（`Box<dyn Any>`）から表示用文字列を取り出す。`&str`／`String` を優先し、
/// いずれでもない場合は総称メッセージへフォールバックする。
fn panic_message(payload: &Box<dyn Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_owned()
    }
}

/// アクター関連のエラー。
#[derive(Debug, thiserror::Error)]
pub enum ActorError {
    /// アクタースレッドが panic した（join 時に観測）。
    #[error("actor '{actor}' panicked: {message}")]
    Panicked {
        /// panic したアクターの名前。
        actor: String,
        /// panic payload の表示文字列。
        message: String,
    },
}

#[cfg(test)]
#[path = "spawn_hook_tests.rs"]
mod hook_tests;

#[cfg(test)]
#[path = "spawn_reused_tests.rs"]
mod reused_tests;

#[cfg(test)]
#[path = "spawn_log_capture_tests.rs"]
mod log_capture_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn thread_name_equals_actor_name() {
        let (name_tx, name_rx) = mpsc::channel::<Option<String>>();
        let (_tx, handle) = spawn_actor::<(), _>("kanade-test", move |_rx| {
            let observed = thread::current().name().map(|s| s.to_owned());
            name_tx.send(observed).expect("send observed thread name");
        });

        let observed = name_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("actor should report its thread name");
        assert_eq!(observed.as_deref(), Some("kanade-test"));
        assert_eq!(handle.name(), "kanade-test");
        handle.join().expect("body completes normally");
    }
}
