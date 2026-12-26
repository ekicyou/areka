use super::*;
use crate::duration::text_playback_duration;
use dola::TimeSpan;
use dola::cue::{CueCommand, TalkCue};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ── テスト用 done ポート型（`D: From<TalkDone> + From<ChoiceWaiting>` 境界の充足） ──

/// 完了通知ポートを流れる 2 種の通知を合流させる最小の enum（本番は ghost の
/// `DispatcherMsg` が同じ役を担う）。[`TalkDone`] と [`ChoiceWaiting`] が**同一ポート**を
/// 流れることで因果順が保存されるため、檻もこの単一チャンネルで観測する。
#[derive(Debug, Clone, PartialEq)]
pub(super) enum TalkNotice {
    /// 再生完了/中断 ACK（通算高々 1 回）。
    Done(TalkDone),
    /// 選択待ち成立（バリアごとに 1 回）。
    ChoiceWaiting(ChoiceWaiting),
}

impl From<TalkDone> for TalkNotice {
    fn from(done: TalkDone) -> Self {
        TalkNotice::Done(done)
    }
}

impl From<ChoiceWaiting> for TalkNotice {
    fn from(waiting: ChoiceWaiting) -> Self {
        TalkNotice::ChoiceWaiting(waiting)
    }
}

/// `TalkDone` **だけ**を待つ受信ヘルパ（間に挟まる `ChoiceWaiting` は読み飛ばす）。
///
/// 与えた総待ち時間を deadline として守るため、`ChoiceWaiting` の読み飛ばしで窓が延びる
/// ことはない（負の窓の判定が緩まない）。
pub(super) fn recv_done(
    rx: &mpsc::Receiver<TalkNotice>,
    timeout: Duration,
) -> Result<TalkDone, RecvTimeoutError> {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(remaining)? {
            TalkNotice::Done(done) => return Ok(done),
            TalkNotice::ChoiceWaiting(_) => continue,
        }
    }
}

// ── テスト用 CueSink 群（broadcast: 登録された全 sink が全 cue を受ける） ──

/// broadcast で届いた全 cue を共有蓄積へ FIFO 追記する記録 sink（`Clone` で観測ハンドル取得）。
/// compile の strict の檻も使う。
#[derive(Clone)]
pub(crate) struct RecordingSink {
    records: Arc<Mutex<Vec<TalkCue>>>,
}

impl RecordingSink {
    pub(crate) fn new() -> Self {
        Self {
            records: Arc::new(Mutex::new(Vec::new())),
        }
    }
    pub(crate) fn records(&self) -> Arc<Mutex<Vec<TalkCue>>> {
        Arc::clone(&self.records)
    }
}

impl CueSink for RecordingSink {
    fn emit(&mut self, cue: TalkCue) {
        self.records
            .lock()
            .expect("RecordingSink records mutex poisoned")
            .push(cue);
    }
}

/// broadcast の 2 つ目のスロットを埋める no-op sink（多くのテストは片方の記録 sink のみ観測する）。
pub(super) struct NoopSink;

impl CueSink for NoopSink {
    fn emit(&mut self, _cue: TalkCue) {}
}

/// テスト用: 2 演者 sink を登録順（＝broadcast 順）で `spawn_talk` の
/// `Vec<Box<dyn CueSink + Send>>` へ束ねるヘルパ。両 sink は同一 cue 列を受けるので、
/// 観測 sink をどちらへ置いても記録内容は不変。
pub(super) fn two_sinks(
    first: impl CueSink + Send + 'static,
    second: impl CueSink + Send + 'static,
) -> Vec<Box<dyn CueSink + Send>> {
    vec![Box::new(first), Box::new(second)]
}

/// テスト用: 演者 sink 1 つだけの `Vec<Box<dyn CueSink + Send>>`（観測 sink を 1 つ持つテストの形）。
pub(super) fn one_sink(sink: impl CueSink + Send + 'static) -> Vec<Box<dyn CueSink + Send>> {
    vec![Box::new(sink)]
}

/// 同期の駆動（`spawn_talk` の本体と同じ [`SoleTalk::handle`]）をテストのスレッドの上に作る。
/// strict の檻は判定の束を渡し、ほかは `None`。
pub(super) fn driver(
    sinks: Vec<Box<dyn CueSink + Send>>,
    hooks: Option<StrictHooks>,
) -> (SoleTalk<TalkNotice>, mpsc::Receiver<TalkNotice>) {
    let (tx, rx) = mpsc::channel();
    (
        SoleTalk::new(sinks, SystemVarSnapshot::default(), tx, hooks),
        rx,
    )
}

/// 今までに届いた `TalkDone` だけを順に取り出す（`ChoiceWaiting` は読み飛ばす）。
pub(super) fn dones(rx: &mpsc::Receiver<TalkNotice>) -> Vec<TalkDone> {
    rx.try_iter()
        .filter_map(|notice| match notice {
            TalkNotice::Done(done) => Some(done),
            TalkNotice::ChoiceWaiting(_) => None,
        })
        .collect()
}

/// 3 択のメニューの台本（実の menu と同じ形・全内容が at=0・duration 0）。
pub(super) const MENU3_SCRIPT: &str = concat!(
    r"\q[おしゃべり頻度,Onおしゃべり頻度メニュー]",
    r"\n",
    r"\q[エモの位置調整,Onエモの位置調整メニュー]",
    r"\_l[5em,2lh]",
    r"\q[閉じる,Onメニュー閉じる]",
);

/// `\s[10]hello\_w[100]\q[..]` の区切りの、台本の起点からの隔たり（hello の D ＋ `\_w[100]`＝350 ms）。
pub(super) fn menu_horizon() -> TimeSpan {
    text_playback_duration("hello") + crate::duration::ms_to_span(100)
}

/// Choice の合図が届くまで受け取る（区切りの到達を決定的に待つ）。
pub(super) fn recv_until_choice(rx: &mpsc::Receiver<TalkCue>) {
    loop {
        let cue = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("Choice cue（barrier 手前）が届くべき");
        if matches!(cue.command, CueCommand::Choice { .. }) {
            break;
        }
    }
}

/// 発火の到着を barrier として同期受信するチャンネル sink（保留の決定的証明に使う）。
pub(super) struct ChannelSink {
    pub(super) tx: mpsc::Sender<TalkCue>,
}

impl CueSink for ChannelSink {
    fn emit(&mut self, cue: TalkCue) {
        let _ = self.tx.send(cue);
    }
}

/// command 抽出ヘルパ。
pub(super) fn commands(records: &Arc<Mutex<Vec<TalkCue>>>) -> Vec<CueCommand> {
    records
        .lock()
        .unwrap()
        .iter()
        .map(|c| c.command.clone())
        .collect()
}

// ── 完了通知を占有 horizon まで遅らせる drive-level 注入時刻檻 ──
//
// これらは **drive-level**（実 talk アクター＋done チャンネル）でしか捕捉できない早期終了の檻
// である（compile-level の extent 檻は「配送し終えた」時点の完了を検知できない）。共通の骨子:
//
// - **負の窓（早期終了しないことの決定的証明）**: horizon 未満の注入時刻まで駆動した後、
//   `recv_done(&done_rx, NEG_WINDOW)` が **timeout（`is_err()`）** することを主張する。完了通知は
//   `is_completed()`（占有 horizon gated）でしか送られないため、正常系では送信自体が起きず必ず
//   timeout する。「entry 枯渇＝完了」の早期終了バグがあれば、この窓で `TalkDone` が届いて
//   `is_err()` が偽になり檻が落ちる。窓長（数百 ms）はアクターの tick 処理（μs 台）を遥かに
//   上回るので両方向に決定的（実時計依存は安全余裕であって精度要件でない）。
// - **時間障壁の兼用**: `recv_timeout(NEG_WINDOW)` の待機中にアクターは投函済み Tick を全消化して
//   recv でブロックするため、窓明けの `records`（全 cue 配送済み）と `is_finished()==false`
//   （駆動継続）は race なく観測できる。
// - **正の確認**: その後 horizon 到達の Tick を投函し `recv_timeout(5s)` で `TalkDone` を受けることで
//   「horizon 到達で初めて完了する」を示す（末尾の待ち・最終テキストの duration が終端で切り捨てられない）。

/// 早期終了バグを疑って完了通知を待つ負の窓長（正常系の timeout 待機・アクター処理 μs を遥かに上回る）。
pub(super) const NEG_WINDOW: Duration = Duration::from_millis(200);
