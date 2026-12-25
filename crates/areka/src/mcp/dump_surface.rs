//! `dump_surface` の処理——事実を集めて判断し、絵を PNG で返す。
//!
//! 結線状態が無い → 窓が無い答え。装着の相がまだ → 答えずに [`super::later`] へ覗く関数（[`Wait`]）を
//! 預けて毎フレーム 1 段ずつ進める。それ以外 → 判断して、今の見た目は最後に表示した絵を、指定は
//! 単体の合成の絵を返す。判断と絵の写しは UI スレッドで、乗算の戻し・PNG・base64 は別のスレッドで行う
//! （その場で答えられたときはそのスレッドから [`reply_elsewhere`]、預けたときは覗く関数が受け取って
//! 答える）。読むだけで、ゴーストへイベントを送らず、台本を再生せず、ファイルを書かない。

use std::sync::mpsc;
use std::time::{Duration, Instant};

use areka_emo_compose::{ComposeError, ComposedSurface};
use areka_emo_present::EmoPresenter;
use areka_mcp::ToolOutcome;
use areka_mcp::tools::dump_surface::Args;
use areka_mcp::tools::{ReplyTo, outcome};
use bevy_ecs::world::World;
use tracing::{debug, error};

use super::resolve::{self, ActiveGhost};
use areka_placement::seat::GhostSeatId;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::target_map::shell_target;
use judge::SurfacePlan;

#[path = "dump_surface_judge.rs"]
pub(in crate::mcp) mod judge;

#[path = "dump_surface_image.rs"]
pub(in crate::mcp) mod image;

const TOOL: &str = "dump_surface";

/// 符号化を受け持つスレッドの名前。
const ENCODE_THREAD: &str = "mcp-encode";

const ENCODE_GONE: &str = "the encoding thread is gone";

const ENCODE_PANICKED: &str = "the encoding thread panicked";

/// 別のスレッドで行う残りの仕事。引数は UI スレッドの側の所要時間（成功の記録に載せる）。
pub(in crate::mcp) type Job = Box<dyn FnOnce(Duration) -> ToolOutcome + Send>;

/// 文字の面の読み出しを待つ口。覗くたびに 1 度呼ぶ。`Ok(None)`＝まだ・`Ok(Some(job))`＝読めた・
/// `Err`＝想定外の失敗の答え（`fail` で記録済み）。UI スレッドだけで呼ぶ（`Send` でない）。
pub(in crate::mcp) type Reader = Box<dyn FnMut() -> Result<Option<Job>, ToolOutcome>>;

/// UI スレッドの側の答え。
pub(in crate::mcp) enum Step {
    /// その場で答える（判断で返す失敗・写しまでで起きた想定外の失敗）。
    Now(ToolOutcome),
    /// 写しまで済んだ成功（スコープ, 残りの仕事）。乗算の戻し・重ね合わせ・PNG・base64 と成功の記録を残す。
    Encode(u32, Job),
    /// 文字の面の写しを積んだ（スコープ, 読み出しを待つ口）。`dump_balloon` だけが返す。
    Read(u32, Reader),
}

/// 今答えられればその場で（成功は別のスレッドから）、装着の相がまだなら `later` に預けて答える。
pub(super) fn handle(world: &mut World, ghost: &ActiveGhost, args: Args, reply: ReplyTo) {
    let seat = ghost.seat;
    start(world, TOOL, ghost, reply, move |w| answer(w, seat, &args));
}

/// 2 本のツールの入口。`answer` を 1 度呼び、`Now`／`Encode` は [`reply_elsewhere`] で、`Read` と
/// 装着の前（`None`）は覗く関数（[`Wait`]）にして `later` へ預ける。
pub(in crate::mcp) fn start(
    world: &mut World,
    tool: &'static str,
    ghost: &ActiveGhost,
    reply: ReplyTo,
    mut answer: impl FnMut(&World) -> Option<Step> + 'static,
) {
    let started = Instant::now();
    let stage = match answer(world) {
        None => Stage::Attaching,
        Some(Step::Read(scope, read)) => Stage::Reading(scope, read),
        Some(step) => return reply_elsewhere(tool, step, started, reply),
    };
    let mut wait = Wait {
        tool,
        ghost: ghost.clone(),
        stage,
        answer,
        carry: started.elapsed(),
        ui_max: Duration::ZERO,
    };
    super::later(world, reply, move |w| wait.poll(w));
}

/// 覗く関数の状態（1 フレームで済まない仕事を、待たずに毎フレーム 1 段ずつ進める）。
struct Wait<A> {
    tool: &'static str,
    /// 呼び出しを解決したゴースト（名前とルートフォルダ）。
    ghost: ActiveGhost,
    stage: Stage,
    answer: A,
    /// 預けた直後の覗きに足す、入口で使った時間。
    carry: Duration,
    /// これまでの 1 フレームの UI スレッドの時間の最大。
    ui_max: Duration,
}

enum Stage {
    /// 装着待ち。覗くたびにゴーストを確かめてから `answer` をやり直す。
    Attaching,
    /// 読み出し待ち（スコープ, 読み出しを待つ口）。
    Reading(u32, Reader),
    /// 符号化待ち（スコープ, 答えの受け取り口）。
    Encoding(u32, mpsc::Receiver<ToolOutcome>),
}

impl<A: FnMut(&World) -> Option<Step>> Wait<A> {
    /// 1 フレームぶん進める。待たない。`Some` を返したら答えて組を外す。
    fn poll(&mut self, world: &World) -> Option<ToolOutcome> {
        let began = Instant::now();
        // 始めから戻るまでを 1 フレームの時間とし、最初の覗きには入口の時間を足す。
        let carry = std::mem::take(&mut self.carry);
        let ui_max = self.ui_max;
        let ui = move || ui_max.max(carry + began.elapsed());
        // 段は取り出して進め、待ち続ける段は進めた先で置き直す。
        let answered = match std::mem::replace(&mut self.stage, Stage::Attaching) {
            Stage::Attaching => self.attach(world, ui),
            Stage::Reading(scope, read) => self.take(Step::Read(scope, read), ui),
            Stage::Encoding(scope, rx) => self.encoding(scope, rx),
        };
        self.ui_max = ui();
        answered
    }

    /// 装着待ちの 1 段。写す前にゴーストが替わっていたら断る。答えの種は同じ覗きの
    /// 中で進める限り進める。
    fn attach(&mut self, world: &World, ui: impl FnOnce() -> Duration) -> Option<ToolOutcome> {
        if !resolve::active(world).contains(&self.ghost) {
            debug!(
                tool = self.tool,
                reason = resolve::NOT_ACTIVE,
                "[mcp] 答えられない"
            );
            return Some(outcome::ng(resolve::NOT_ACTIVE));
        }
        let step = (self.answer)(world)?;
        self.take(step, ui)
    }

    /// 答えの種を 1 段進める。`Read` は読み出しの口を 1 度呼び、まだなら読み出し待ちに
    /// 置く。写しまで済んだら符号化を起こし、同じ覗きの中で受け取り口を 1 度覗く。
    fn take(&mut self, step: Step, ui: impl FnOnce() -> Duration) -> Option<ToolOutcome> {
        let (scope, job) = match step {
            Step::Now(outcome) => return Some(outcome),
            Step::Encode(scope, job) => (scope, job),
            Step::Read(scope, mut read) => match read() {
                Ok(None) => {
                    self.stage = Stage::Reading(scope, read);
                    return None;
                }
                Err(outcome) => return Some(outcome),
                Ok(Some(job)) => (scope, job),
            },
        };
        let (tx, rx) = mpsc::channel();
        encode_elsewhere(self.tool, scope, job, ui, tx, send_back);
        self.encoding(scope, rx)
    }

    /// 符号化待ちに置き、受け取り口を 1 度覗く。
    fn encoding(&mut self, scope: u32, rx: mpsc::Receiver<ToolOutcome>) -> Option<ToolOutcome> {
        let answered = receive(self.tool, scope, &rx);
        self.stage = Stage::Encoding(scope, rx);
        answered
    }
}

/// 符号化待ちの 1 段。届いていれば答え、まだなら `None`。届けずにスレッドが消えたら
/// 想定外の失敗（[`work_elsewhere`] が必ず届けるので届かない枝）。
fn receive(
    tool: &'static str,
    scope: u32,
    rx: &mpsc::Receiver<ToolOutcome>,
) -> Option<ToolOutcome> {
    match rx.try_recv() {
        Ok(outcome) => Some(outcome),
        Err(mpsc::TryRecvError::Empty) => None,
        Err(mpsc::TryRecvError::Disconnected) => Some(fail(tool, scope, ENCODE_GONE)),
    }
}

/// その場の答えはその場で送り、写しまで済んだ成功は別のスレッドで仕上げてそのスレッドから送る
/// （`ReplyTo` はスレッドをまたげる・`later` を通さない）。スレッドを起こせなければ想定外の失敗として
/// その場で答える。`ui_us` はスレッドを起こす時間を含む。
pub(in crate::mcp) fn reply_elsewhere(
    tool: &'static str,
    step: Step,
    started: Instant,
    reply: ReplyTo,
) {
    match step {
        Step::Now(outcome) => reply.send(outcome),
        Step::Encode(scope, job) => {
            encode_elsewhere(tool, scope, job, || started.elapsed(), reply, ReplyTo::send)
        }
        // `start` は渡さない（預ける）。渡されたら黙らせず想定外の失敗で答える。
        Step::Read(scope, _) => reply.send(fail(
            tool,
            scope,
            "the text read was handed to the wrong path",
        )),
    }
}

/// 符号化のスレッド（名前 `mcp-encode`）を起こし、起こし終えた後に `ui()` で UI スレッドの側の
/// 時間を測って仕事へ渡す。届けられない失敗は `fail(tool, scope, 理由)` で答える。
fn encode_elsewhere<T: Send + 'static>(
    tool: &'static str,
    scope: u32,
    job: Job,
    ui: impl FnOnce() -> Duration,
    to: T,
    deliver: fn(T, ToolOutcome),
) {
    let work = move || -> Work {
        let ui = ui();
        Box::new(move || job(ui))
    };
    let failed = move |reason: &str| fail(tool, scope, reason);
    work_elsewhere(
        ENCODE_THREAD,
        ENCODE_GONE,
        ENCODE_PANICKED,
        failed,
        work,
        to,
        deliver,
    );
}

/// 別のスレッドで走らせる仕事。
pub(in crate::mcp) type Work = Box<dyn FnOnce() -> ToolOutcome + Send>;

/// `thread` の名前のスレッドを起こし、起こし終えた後に `work()` で仕事を作って、届け先と一緒に
/// 手渡す。起こせなければ `deliver(to, failed(理由))`、手渡しの前にスレッドが消えていたら
/// `deliver(to, failed(gone))`、仕事が panic したら `deliver(to, failed(panicked))`。必ず 1 度だけ届ける。
pub(in crate::mcp) fn work_elsewhere<T: Send + 'static>(
    thread: &str,
    gone: &str,
    panicked: &'static str,
    failed: impl Fn(&str) -> ToolOutcome + Copy + Send + 'static,
    work: impl FnOnce() -> Work,
    to: T,
    deliver: fn(T, ToolOutcome),
) {
    // 仕事と届け先は起こせた後で渡す（起こせなければ手元に残り、その場で届けられる）。
    let (tx, rx) = mpsc::channel::<(Work, T)>();
    let spawned = std::thread::Builder::new()
        .name(thread.to_owned())
        .spawn(move || {
            if let Ok((work, to)) = rx.recv() {
                deliver(to, caught(work, failed, panicked));
            }
        });
    match spawned {
        Ok(_) => {
            if let Err(mpsc::SendError((_, to))) = tx.send((work(), to)) {
                deliver(to, failed(gone));
            }
        }
        Err(e) => deliver(to, failed(&e.to_string())),
    }
}

/// [`work_elsewhere`] のスレッドの体。仕事を panic を受けて走らせ、panic なら `failed(panicked)`。
pub(in crate::mcp) fn caught(
    work: Work,
    failed: impl Fn(&str) -> ToolOutcome,
    panicked: &str,
) -> ToolOutcome {
    // panic で返事を落とすと入口が「終了中」と誤って答えるので、ここで受けて記録する。
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .unwrap_or_else(|_| failed(panicked))
}

/// 覗く関数の受け取り口へ送る。待つ側が去って受け取り口が無ければ黙って捨てる。
pub(in crate::mcp) fn send_back(tx: mpsc::Sender<ToolOutcome>, outcome: ToolOutcome) {
    let _ = tx.send(outcome);
}

/// 今答えられるなら `Some`。装着の相がまだなら `None`（`later` が次のフレームでもう 1 度呼ぶ）。
fn answer(world: &World, seat: GhostSeatId, args: &Args) -> Option<Step> {
    let Some(wiring) = areka_placement::seat::in_seat_map::<RuntimeWiring>(world, seat) else {
        return Some(Step::Now(refuse(TOOL, args.scope, judge::NO_WINDOW)));
    };
    if !wiring.attached() {
        return None;
    }
    let presenter = wiring.presenter();
    let plan = match judge::judge_surface(&PresenterFacts(presenter), args.scope, args.surface) {
        Ok(plan) => plan,
        Err(reason) => return Some(Step::Now(refuse(TOOL, args.scope, reason))),
    };
    Some(match plan {
        SurfacePlan::Shown { scope, surface_id } => {
            let target = shell_target(scope);
            match presenter.last_shown(target) {
                Some((_, Some(pic))) => picture(
                    scope,
                    surface_id,
                    judge::shown_text(scope, surface_id),
                    pic.bytes(),
                    pic.width(),
                    pic.height(),
                ),
                // 装置が替わると隠れた target の合成メモだけが捨てられ、描き直されない。後から当てた値を映して
                // いる間と、余白が 0 でない間も絵は無い。
                Some((_, None)) => composed(
                    scope,
                    surface_id,
                    judge::shown_text(scope, surface_id),
                    presenter.compose_last_shown(target),
                ),
                None => Step::Now(refuse(TOOL, args.scope, judge::NOT_SHOWN_YET)),
            }
        }
        SurfacePlan::Alone { scope, surface_id } => composed(
            scope,
            surface_id,
            judge::alone_text(scope, surface_id),
            presenter.compose_alone(shell_target(scope), surface_id),
        ),
    })
}

/// 合成し直した結果から、本文 `text` の答えの種を作る。合成の結果が無い（表示の層にスコープの
/// シェルが無い）のは、判断が同じ表示の層で登録を確かめた後なので届かない枝。届いたら専用の文言で
/// 想定外の失敗。
fn composed(
    scope: u32,
    surface_id: u32,
    text: String,
    composed: Option<Result<ComposedSurface, ComposeError>>,
) -> Step {
    match composed {
        Some(Ok(pic)) => picture(
            scope,
            surface_id,
            text,
            pic.bytes(),
            pic.width(),
            pic.height(),
        ),
        Some(Err(e)) => Step::Now(fail(TOOL, scope, &e.to_string())),
        None => Step::Now(fail(TOOL, scope, "the shell of this scope is not ready")),
    }
}

/// 絵を写して、本文＋画像 1 枚の成功を別のスレッドで仕上げる。大きさが合わなければ
/// その場で想定外の失敗。
fn picture(
    scope: u32,
    surface_id: u32,
    text: String,
    bytes: &[u8],
    width: u32,
    height: u32,
) -> Step {
    if let Err(failed) = check_size(TOOL, scope, bytes, width, height) {
        return Step::Now(failed);
    }
    let bytes = bytes.to_vec();
    Step::Encode(
        scope,
        Box::new(move |ui| {
            let started = Instant::now();
            let png = image::png_base64(&bytes, width, height);
            debug!(
                tool = TOOL,
                scope,
                surface_id,
                width,
                height,
                base64_len = png.len(),
                ui_us = ui.as_micros() as u64,
                encode_us = started.elapsed().as_micros() as u64,
                "[mcp] 絵を返す"
            );
            outcome::with_image(outcome::ok(&text), png)
        }),
    )
}

/// 乗算済み BGRA を符号化できる大きさか。幅か高さが 0、またはバイト数が幅×高さ×4 と合わなければ
/// 想定外の失敗を返す（`png_base64` の前提を守る）。
pub(in crate::mcp) fn check_size(
    tool: &str,
    scope: u32,
    bytes: &[u8],
    width: u32,
    height: u32,
) -> Result<(), ToolOutcome> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4));
    if width == 0 || height == 0 || expected != Some(bytes.len()) {
        return Err(fail(tool, scope, "picture size mismatch"));
    }
    Ok(())
}

/// 判断で返す失敗（窓・スコープ・surface ID・未表示）。記録は `debug!` だけ。
pub(in crate::mcp) fn refuse(
    tool: &str,
    scope: Option<i64>,
    reason: judge::Refusal,
) -> ToolOutcome {
    let reason = reason.as_str();
    debug!(tool, scope = ?scope, reason, "[mcp] 撮れない");
    outcome::ng(reason)
}

/// 想定外の失敗。`error!` 1 件にツール名・スコープ・理由を載せ、画像なしの `NG:` を返す。
pub(in crate::mcp) fn fail(tool: &str, scope: u32, reason: &str) -> ToolOutcome {
    error!(tool, scope, reason, "[mcp] 答えを返せなかった");
    outcome::ng(reason)
}

/// 表示の層を読んで判断の事実に答える（`dump_balloon` も使う）。
pub(in crate::mcp) struct PresenterFacts<'a>(pub(in crate::mcp) &'a EmoPresenter);

impl judge::ShellFacts for PresenterFacts<'_> {
    /// そのスコープのシェルの target が表示の層に登録されている＝絵の資産が組まれている。
    fn scope_exists(&self, scope: u32) -> bool {
        self.0.target_visible(shell_target(scope)).is_some()
    }

    fn surface_exists(&self, scope: u32, surface_id: u32) -> bool {
        self.0.has_surface(shell_target(scope), surface_id) == Some(true)
    }

    fn last_shown(&self, scope: u32) -> Option<u32> {
        self.0.last_shown(shell_target(scope)).map(|(id, _)| id)
    }
}

/// 答えを上限つきで待つ（成功は別のスレッドから届く・テスト用）。
#[cfg(test)]
pub(in crate::mcp) trait WaitAnswer {
    /// 届いた答え。打ち切り・答えずに手放したら `None`。打ち切りは呼び手が渡す足場の進みの目印
    /// `progress` で決め、打ち切ったら呼び出しの場所を添えた
    /// 文言を標準エラーへ 1 行出す。
    #[track_caller]
    fn wait_answer(
        &self,
        progress: areka_runtime::spine::Progress<'_>,
    ) -> Option<areka_mcp::tools::Answer>;
}

#[cfg(test)]
impl WaitAnswer for areka_mcp::tools::Pending {
    #[track_caller]
    fn wait_answer(
        &self,
        progress: areka_runtime::spine::Progress<'_>,
    ) -> Option<areka_mcp::tools::Answer> {
        let at = std::panic::Location::caller();
        let mut got = None;
        let _ = areka_runtime::spine::wait_until(
            &format!("MCP の答え（{}:{}）", at.file(), at.line()),
            progress,
            || match self.try_answer() {
                Ok(Some(answer)) => {
                    got = Some(answer);
                    true
                }
                Ok(None) => false,
                Err(_) => true,
            },
        )
        .inspect_err(|failure| eprintln!("{failure}"));
        got
    }
}

#[cfg(test)]
#[path = "dump_surface_tests.rs"]
pub(in crate::mcp) mod dump_surface_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dump_surface_gpu_test_support.rs"]
pub(in crate::mcp) mod gpu_test_support;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "dump_surface_gpu_tests.rs"]
mod dump_surface_gpu_tests;
