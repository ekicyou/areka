//! セッションの窓口（席に在る間の残りの読み口・実行系の付け直し・降ろす手順）。

use super::*;
use crate::seat_reaper::SessionRemains;
use areka_ghost::sink::BootKey;
use areka_interface::seat_ghost::{SeatGhostParts, seat_ghost, seat_ghost_mut};

/// 席の実行系を付け直し、新しい知らせの受信端を席に置く（kanade の送出端は新しい実行系から写す）。
/// 付いていた実行系は降ろさずに落ちるので、先に [`SeatGhost::split_runtime`] で外しておくこと
/// （外し忘れは `error!`）。席に残っていた知らせは汲んで捨てる。席にセッションが無ければ付けずに実行系を返す。
pub(super) fn attach_runtime(
    world: &mut World,
    seat: GhostSeatId,
    (runtime, boot): (areka_ghost::GhostRuntime, BootKey),
    notices: Receiver<KanadeNotice>,
) -> Option<areka_ghost::GhostRuntime> {
    let seated = world.get_non_send::<GhostSeats>().and_then(|s| s.get(seat));
    let (Some(ghost), Some(session)) = (seat_ghost(world, seat), seated) else {
        return Some(runtime);
    };
    session.drain_notices_on_remove(seat, ghost);
    if ghost.runtime().is_some() {
        tracing::error!(
            ghost_dir = %ghost.ghost_dir().display(),
            "実行系を外さずに付け直した（前の実行系は降ろさずに落ちる）"
        );
    }
    if let Some(ghost) = seat_ghost_mut(world, seat) {
        ghost.attach_runtime(runtime, boot);
    }
    if let Some(session) = world.non_send_mut::<GhostSeats>().get_mut(seat) {
        session.notices = notices;
    }
    None
}

impl SeatedSession {
    /// 窓への結線が成立せず LogSink の起動へ倒れた単位か（印の判定の材料）。
    pub fn logsink_fallback(&self) -> bool {
        self.logsink_fallback
    }

    /// 起動で読んだ合成の色空間（シェル・バルーンの切り替えはこの値で作り直す）。
    pub fn compose_mode(&self) -> areka_runtime::switch_assets::ComposeMode {
        self.compose_mode
    }

    /// 受け口の送出端の束（結線ありの腕だけ `Some`）。
    pub fn sink_sources(&self) -> Option<&CueSinkSources> {
        self.sinks.as_ref()
    }

    /// 起動の結線が組んだ毎フレームの相の結線を取り出す（席を据える所が席の表へ移す）。
    pub(crate) fn take_runtime_wiring(&mut self) -> Option<areka_runtime::frame::RuntimeWiring> {
        self.runtime_wiring.take()
    }

    /// kanade の知らせの受信端（終わりの相が汲む）。
    pub fn notices(&self) -> &Receiver<KanadeNotice> {
        &self.notices
    }

    /// 知らせの受信端を差し替える（テスト用）。
    #[cfg(any(test, feature = "test-support"))]
    pub fn replace_notices_for_test(&mut self, notices: Receiver<KanadeNotice>) {
        self.notices = notices;
    }

    /// 降ろす席の受信端に残った知らせを汲み、件数と種類を記録して捨てる。
    pub(crate) fn drain_notices_on_remove(&self, seat: GhostSeatId, ghost: &SeatGhost) {
        let kinds: Vec<&'static str> = self.notices.try_iter().map(|n| notice_kind(&n)).collect();
        if kinds.is_empty() {
            return;
        }
        tracing::warn!(
            event = "seat_notices_discarded",
            seat = %seat,
            ghost = %ghost_seats::seat_names(ghost).name,
            count = kinds.len(),
            kinds = ?kinds,
            "降ろす席の受信端に残った kanade の知らせを捨てる"
        );
    }
}

impl GhostSession {
    /// テスト用の組み立てに記憶の書き手を持たせる（差し替えの後始末の記憶を観測するため）。
    #[cfg(test)]
    pub(crate) fn with_memory_publisher(
        mut self,
        publisher: areka_sylphya::SylphyaPublisher,
    ) -> Self {
        self.ghost = self.ghost.with_memory_publisher(publisher);
        self
    }

    /// テスト用の組み立てに seriko の送り手を持たせる（切替の入口の文脈の判定を通すため）。
    #[cfg(any(test, feature = "test-support"))]
    pub fn with_seriko_sink(mut self, sink: areka_seriko::SerikoSink) -> Self {
        self.ghost = self.ghost.with_seriko(sink);
        self
    }

    /// 実行系を持たないセッション（テスト用）: kanade への送出端と根だけを持つ。
    /// 降ろすもの（実行系・seriko・ticker）が無いので `shutdown` は何もせず `Ok` を返す。
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_test(
        kanade: Option<mpsc::Sender<areka_kanade::KanadeMsg>>,
        ghost_dir: PathBuf,
    ) -> Self {
        Self {
            ghost: SeatGhost::for_test(kanade, ghost_dir),
            seated: SeatedSession {
                seriko: None,
                loop_ticker: None,
                sinks: None,
                notices: mpsc::channel().1,
                logsink_fallback: false,
                compose_mode: areka_runtime::switch_assets::ComposeMode::default(),
                runtime_wiring: None,
            },
        }
    }

    /// 別のスレッドで降ろすために、毎フレームの相の結線を外して包む（テスト用・結線は呼び手が降ろし終えるまで持つ）。
    #[cfg(any(test, feature = "test-support"))]
    pub fn into_sendable_for_test(
        mut self,
    ) -> (
        SendableSessionForTest,
        Option<areka_runtime::frame::RuntimeWiring>,
    ) {
        let wiring = self.seated.runtime_wiring.take();
        (SendableSessionForTest(self), wiring)
    }

    /// 降ろす: ① loop ticker の停止（seriko の送り手の複製と束も落とす）→ ② ゴースト実行系の
    /// 終了（`reason` を渡す）→ ③ seriko の join。無い段は飛ばし、②③ の失敗は `error!` の上で
    /// `Err` を返して以降を飛ばす。perf の最終報告はプロセスに 1 回なので呼び手が後で行う。
    pub fn shutdown(self, reason: areka_kanade::CloseReason) -> windows_core::Result<()> {
        self.shutdown_impl(reason, None).0
    }

    /// [`GhostSession::shutdown`] と同じ手順で降ろし、MAKOTO の DLL の降ろしは始めるだけで待たない。
    /// 呼び手は `GhostRuntime::makoto` の写しを先に取り、後で待つ。
    pub(crate) fn shutdown_leaving_makoto(
        self,
        reason: areka_kanade::CloseReason,
    ) -> windows_core::Result<()> {
        self.detach_for_reap().finish_leaving_makoto(reason)
    }

    /// 期限つきで降ろす（OS のセッションの終了の受け手だけが呼ぶ）。手順は
    /// [`GhostSession::shutdown`] と同じで、② だけを見張りつきの `GhostRuntime::shutdown_within` に
    /// 替える。戻りの 2 つ目は上限で SHIORI の待ちを打ち切ったときだけ `Some`（実行系が無ければ `None`）。
    pub(crate) fn shutdown_within(
        self,
        reason: areka_kanade::CloseReason,
        budget: areka_kanade::WaitBudget,
    ) -> (windows_core::Result<()>, Option<areka_kanade::ShioriCut>) {
        self.shutdown_impl(reason, Some(budget))
    }

    /// 降ろす手順の本体（`budget` が在れば ② を見張りつきで走らせる）。
    fn shutdown_impl(
        self,
        reason: areka_kanade::CloseReason,
        budget: Option<areka_kanade::WaitBudget>,
    ) -> (windows_core::Result<()>, Option<areka_kanade::ShioriCut>) {
        self.detach_for_reap().finish(reason, budget)
    }

    /// 降ろす手順のうち UI スレッドで済ませる段（①）: loop ticker の停止と、seriko の送り手の複製・束を
    /// 落とす。残り（②③）は戻りの [`SessionRemains::finish`] が降ろす（背景のスレッドへ渡せる）。
    pub(crate) fn detach_for_reap(self) -> SessionRemains {
        // ① loop ticker Close: ticker の worker スレッドは closure 内に `SerikoSink` の複製（tick_sink）を
        // 握る。先に停止させないと seriko inbox が ticker 経由で生き続け、③ の join が全 Sender の drop を
        // 永遠に待って hang する。呼び手は ticker の JoinHandle を持たず直接 join できないが、③ の join が
        // 全 Sender drop まで block するので ticker worker の終端を待つ形になる。失敗（既に終端済み）は
        // shutdown の期待事象なので `debug!`。
        let Self { ghost, seated } = self;
        if let Some(ticker) = seated.loop_ticker {
            match ticker.send(areka_ghost::ticker::TickerMsg::Close) {
                Ok(()) => tracing::info!(
                    "seriko: loop ticker を Close しました（終了順序①・SERIKO 再生ループ停止）"
                ),
                Err(_) => tracing::debug!(
                    "seriko: loop ticker は既に終端済み（Close 送信先なし・shutdown 期待事象）"
                ),
            }
            // 送信の成否に依らず停止端 Sender をここで drop し、確実に制御チャンネルを disconnected にする。
            drop(ticker);
        }
        // セッションが持つ seriko の送り手の複製（差し替えの口）も ① で落とす。残すと残りの降ろしの
        // seriko の join が「全 Sender drop」を待ち続けて hang する。受け口の送出端の束（束の seriko の
        // 送り手）も同じ。毎フレームの相の結線（`Rc` を持つ）もここ＝UI スレッドで落ちる。
        let SeatGhostParts {
            runtime,
            kanade,
            seriko: _session_sink,
            ghost_dir: _,
        } = ghost.into_parts();
        SessionRemains {
            ghost: runtime.map(|(runtime, _)| runtime),
            seriko: seated.seriko,
            _kanade: kanade,
            _notices: seated.notices,
        }
    }
}

fn notice_kind(notice: &KanadeNotice) -> &'static str {
    match notice {
        KanadeNotice::Stopped(_) => "Stopped",
        KanadeNotice::Steady => "Steady",
        KanadeNotice::ChangeCancelled { .. } => "ChangeCancelled",
        KanadeNotice::BootTalkEnded { .. } => "BootTalkEnded",
        KanadeNotice::DefaultPositions { .. } => "DefaultPositions",
    }
}

/// 毎フレームの相の結線を持たないセッション（テストが降ろしを別のスレッドで見張るための包み）。
#[cfg(any(test, feature = "test-support"))]
pub struct SendableSessionForTest(GhostSession);

#[cfg(any(test, feature = "test-support"))]
impl SendableSessionForTest {
    pub fn into_inner(self) -> GhostSession {
        self.0
    }
}

// SAFETY: `GhostSession` で `Send` でない欄は `seated` の `runtime_wiring`（`Rc` を持つ結線）だけで、
// 包むのは `into_sendable_for_test` がその欄を `None` にした後に限る（包みは外から組めない）。
#[cfg(any(test, feature = "test-support"))]
unsafe impl Send for SendableSessionForTest {}
