//! # sink — cue 受信口（結線層）
//!
//! **単一の出力契約** [`dola::cue::CueSink`] を実装する `EmoTextSink` と搬送 envelope
//! `TextMsg` を担う。`emit` は cue 再生ランタイム（`CuePlayer`）／sakura drive の worker
//! スレッド上で呼ばれ、cue を UI ドレインへ非ブロック送出する（`UiSender` が配送口そのもの）。
//!
//! 演者非依存の `CueSink` 1 本へ集約する（担当かどうかは broadcast された全 cue に対し演者側
//! relevance で選ぶ）。ghost live-path も `CueSink` 注入で結線する。
//!
//! **層規律**: 結線層。送信失敗（UI アクター停止後）は `tracing::error!` 1 行・panic しない
//! （`emit` は infallible 契約・log-first）。複製が落ちるときのトークの終わりの合図（`Drop`）だけは
//! `tracing::warn!`。

use std::ops::ControlFlow;

use areka_actor::{UiSendError, UiSender};
use dola::cue::{CueCommand, CueProbe, OriginNotice, TalkCue};

/// UI ドレインへの搬送 envelope（`Send + 'static`）。
///
/// [`EmoTextSink`] が worker スレッドから積み、UI ドレイン（`spawn_ui` の drain タスク）が
/// [`handle_text_msg_with`] で写像する。cue と終了指示を同一 FIFO 口で運ぶことで、
/// 「Close より前に積まれた cue は必ず先に処理される」順序保証を channel に委ねる。
#[derive(Clone, Debug, PartialEq)]
pub enum TextMsg {
    /// sakura からの cue（受け取りでは列に足し、フレームの頭で `fire_time` の来た物を届いた順に当てる）。
    Cue(TalkCue),
    /// strict の台本の名前の形の `\b[名前]`（[`dola::cue::CueSink::emit_with`] の写し）。`Cue` と同じに捌き、
    /// 箱が見つからなければ口へ知らせる。複製・表示・等しさは口（[`CueProbe`]）の実装に従う。
    ProbedCue(TalkCue, CueProbe),
    /// 再生の前に渡された、これから届く合図の全部（[`dola::cue::CueSink::preview`] の写し）。
    /// 同じ送り手が続けて積む最初の合図より必ず前に届く。
    Upcoming(Vec<TalkCue>),
    /// 終了指示（結線側が talk 経路の畳み込みで送る・`Ok(Break)` 経路）。
    Close,
    /// トークの終わり（cue を送った複製が落ちるときに 1 回・そのトークの cue の後に届く）。
    TalkEnded,
    /// 再生が選択待ちに入った（[`dola::cue::CueSink::choice_wait_began`] の写し）。
    ChoiceWaitBegan,
    /// 選択待ちを次の追記の台本へ引き継ぐ（[`dola::cue::CueSink::choice_wait_kept`] の写し）。
    ChoiceWaitKept,
    /// 引き継ぐはずだった選択待ちが終わった（[`dola::cue::CueSink::choice_wait_dropped`] の写し）。
    ChoiceWaitDropped,
    /// 置き直しの知らせ（[`dola::cue::CueSink::origin_set`] の、前の起点が在る物だけ）。
    Origin(OriginNotice),
    /// パラレルの流れの `\s` の合図（`Cue` と同じ列に並ぶ）。字の行き先を決め直し、まだ現れていない字を移す。
    ParallelSurface(TalkCue),
}

/// **単一の出力契約** [`dola::cue::CueSink`] の実装——broadcast された全 cue を UI ドレインへ
/// 非ブロック送出する受信口（担当外 cue も届き、reveal を汚さず duration を honor する）。
///
/// - `dola::cue::CueSink + Clone + Send + 'static` を満たす（cue 再生ランタイム／`GhostBootOptions.sinks`
///   へ登録・注入可能な形・注入自体は emo2-boot の責務）。
/// - `emit` は `CuePlayer`／sakura drive の worker スレッド上で呼ばれる＝受信端はワーカー側。
///   中間アクターは設けない（[`UiSender`] が配送口そのもの）。
/// - cue は FIFO で UI ドレインへ到達する（unbounded・非ブロック）。
///
/// # Invariants
///
/// `emit`／`close` はいかなる失敗でも panic しない（送信失敗は `tracing::error!` のみ）。
pub struct EmoTextSink {
    tx: UiSender<TextMsg>,
    /// この複製が cue を 1 つ以上送った（＝落ちるときに [`TextMsg::TalkEnded`] を送る）。
    started: bool,
    /// パラレルの流れ用（`\s` の合図だけを [`TextMsg::ParallelSurface`] で送り、ほかは何も送らない）。
    parallel: bool,
}

/// 複製＝トークの境界: 複製は「cue を送った」の印を偽から始める（`NoUserBreakCueSink` と同じ手口）。
/// 前のトークの印を持ち越すと、cue を送らずに落ちた複製まで終わりを送ってしまう。
impl Clone for EmoTextSink {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            started: false,
            parallel: self.parallel,
        }
    }
}

/// **トークの終わり**——cue を送った複製が落ちるときに [`TextMsg::TalkEnded`] を 1 回送る。
///
/// 複製はトークの再生が所有し、最後まで・中断・置き換えのどの終わり方でも落ちる。同じ口の FIFO で
/// そのトークの cue の後に並び、置き換えでは配送が古いトークを閉じてから新しいトークを
/// 始めるので、次のトークの合図より前に届く。登録の原本・cue を送らなかった複製・流れ用の複製は送らない。
/// 送れないとき（UI ドレイン停止後）は `warn!` 1 行・panic しない。
impl Drop for EmoTextSink {
    fn drop(&mut self) {
        if self.started && self.tx.send(TextMsg::TalkEnded).is_err() {
            tracing::warn!("EmoTextSink::drop: UI text drain already stopped; talk end dropped");
        }
    }
}

impl EmoTextSink {
    /// UI ドレインの送信端（`spawn_ui::<TextMsg>` の戻り）から受信口を構築する。
    ///
    /// 正規の構築点は結線 API `spawn_emo_text`（actor.rs・drain 起動と対で取得する）。
    pub fn new(tx: UiSender<TextMsg>) -> Self {
        Self {
            tx,
            started: false,
            parallel: false,
        }
    }

    /// パラレルの流れ用の受け口（複製しても流れ用のまま）。`\s` の合図だけを送る。
    pub fn for_parallel(&self) -> Self {
        let mut sink = self.clone();
        sink.parallel = true;
        sink
    }

    /// 終了指示（`emit` と同じ口・FIFO で cue の後に並ぶ）。
    ///
    /// UI ドレインは [`TextMsg::Close`] 受領で `Ok(Break)`＝error ログなしのクリーン終了。
    /// 送信失敗（UI ドレイン停止後）は `tracing::error!` のみ・panic しない。
    pub fn close(&self) {
        if self.tx.send(TextMsg::Close).is_err() {
            tracing::error!(
                "EmoTextSink::close: UI text drain already stopped; close directive dropped"
            );
        }
    }

    /// 1 発火を UI ドレインへ積む（unbounded・非ブロック）。単一の出力契約
    /// [`dola::cue::CueSink`] の `emit` が用いる送出本体。
    ///
    /// 送信失敗（UI ドレイン停止後）は失われた cue の文脈付き `tracing::error!` のみで、
    /// panic せず infallible 契約に従い戻り値なし。後続の `emit` も
    /// 引き続き受理される（受信口は失敗で壊れない）。
    fn deliver(&mut self, msg: TextMsg) {
        self.started = !self.parallel;
        if let Err(UiSendError(
            TextMsg::Cue(lost) | TextMsg::ProbedCue(lost, _) | TextMsg::ParallelSurface(lost),
        )) = self.tx.send(msg)
        {
            tracing::error!(
                at = %lost.at,
                fire_time = %lost.fire_time,
                actor = ?lost.actor,
                command = lost.command.kind(),
                "EmoTextSink::emit: cue delivery failed (UI text drain stopped); \
                 dropping cue and continuing"
            );
        }
    }
}

/// **単一の出力契約**: 演者非依存の [`dola::cue::CueSink`] を実装する。
///
/// `CuePlayer` は登録された全 sink へ全 cue を broadcast し、emo-text は担当（Balloon）か否かを
/// 演者側 relevance（`cue_target_of`）で選別する——action を無視しても duration は honor する
/// （担当外 cue も本 sink 経由で純粋状態機械へ届き、reveal を汚さない）。
impl dola::cue::CueSink for EmoTextSink {
    fn emit(&mut self, cue: TalkCue) {
        if !self.parallel {
            self.deliver(TextMsg::Cue(cue));
        } else if matches!(
            cue.command,
            CueCommand::Emote { .. } | CueCommand::ShowSurface { .. }
        ) {
            self.deliver(TextMsg::ParallelSurface(cue));
        }
    }

    /// 名前の形の `\b[名前]`（鍵が整数として読めない＝`resolve_balloon_key` の名前の形）だけ口付きで積む。
    /// 箱を探すのは UI の取り出しなので、知らせもそこで決まる。ほかは `emit` と同じ。
    fn emit_with(&mut self, cue: TalkCue, probe: &CueProbe) {
        match &cue.command {
            CueCommand::BalloonSurface { key }
                if !self.parallel && areka_emo_compose::TextRoute::is_box_key(key) =>
            {
                self.deliver(TextMsg::ProbedCue(cue, probe.clone()));
            }
            _ => self.emit(cue),
        }
    }

    /// 先渡しを写して [`TextMsg::Upcoming`] として合図と同じ口へ積む。
    /// 積めなかったとき（UI ドレイン停止後）は `emit`・`close` と同じく `error!` 1 行のみ・panic しない。
    fn preview(&mut self, upcoming: &[TalkCue]) {
        if self.parallel {
            return;
        }
        if self.tx.send(TextMsg::Upcoming(upcoming.to_vec())).is_err() {
            tracing::error!(
                cues = upcoming.len(),
                "EmoTextSink::preview: UI text drain already stopped; upcoming cues dropped"
            );
        }
    }

    /// 選択待ちの始まりを [`TextMsg::ChoiceWaitBegan`] として合図と同じ口へ積む。
    /// 積めなかったとき（UI ドレイン停止後）は `preview` と同じく `error!` 1 行のみ・panic しない。
    fn choice_wait_began(&mut self) {
        if !self.parallel && self.tx.send(TextMsg::ChoiceWaitBegan).is_err() {
            tracing::error!(
                "EmoTextSink::choice_wait_began: UI text drain already stopped; choice wait start dropped"
            );
        }
    }

    /// 選択待ちの引き継ぎを [`TextMsg::ChoiceWaitKept`] として合図と同じ口へ積む。
    fn choice_wait_kept(&mut self) {
        if !self.parallel && self.tx.send(TextMsg::ChoiceWaitKept).is_err() {
            tracing::error!(
                "EmoTextSink::choice_wait_kept: UI text drain already stopped; choice wait carry dropped"
            );
        }
    }

    /// 引き継いだ選択待ちの終わりを [`TextMsg::ChoiceWaitDropped`] として合図と同じ口へ積む。
    fn choice_wait_dropped(&mut self) {
        if !self.parallel && self.tx.send(TextMsg::ChoiceWaitDropped).is_err() {
            tracing::error!(
                "EmoTextSink::choice_wait_dropped: UI text drain already stopped; choice wait end dropped"
            );
        }
    }

    /// 置き直しの知らせだけを [`TextMsg::Origin`] として合図と同じ口へ積む。最初の起点の知らせは
    /// 送らない（文字の層は起点を持たない）。流れ用の受け口も送らない（全部のスコープの字の時刻が動くため）。
    /// 積めなかったときは `preview` と同じく `error!` 1 行のみ。
    fn origin_set(&mut self, notice: OriginNotice) {
        if !self.parallel
            && notice.previous.is_some()
            && self.tx.send(TextMsg::Origin(notice)).is_err()
        {
            tracing::error!(
                effective_at = %notice.effective_at,
                "EmoTextSink::origin_set: UI text drain already stopped; origin notice dropped"
            );
        }
    }
}

/// 終了規律の正準写像。
///
/// cue の処理（状態機械適用等）を `on_cue`、先渡し（[`TextMsg::Upcoming`]）を `on_upcoming`、
/// トークの印・置き直しの知らせ・流れの `\s`（[`TextMsg::TalkEnded`]・[`TextMsg::ChoiceWaitBegan`]・
/// [`TextMsg::ChoiceWaitKept`]・[`TextMsg::ChoiceWaitDropped`]・[`TextMsg::Origin`]・
/// [`TextMsg::ParallelSurface`] のどれかだけが渡る）を `on_talk_mark` で差し込む。`on_cue` の 2 つ目は [`TextMsg::ProbedCue`] の口（`Cue` なら `None`）。
/// 終了経路はちょうど 2 つ:
///
/// - [`TextMsg::Close`] 受領 → `Ok(ControlFlow::Break(()))`（受け取りはどれも呼ばれない・
///   基盤 `spawn_ui` が error ログなしで drain を終了する）。
/// - 全 [`UiSender`]（＝全 [`EmoTextSink`] クローン）drop → drain の `recv` が閉じて正常終了
///   （本関数の外・基盤の規約）。
///
/// 受け取りの失敗は `Err` として返し、基盤が `error!`＋継続する（**失敗は終了経路ではない**・
/// ループを殺さない）。
pub fn handle_text_msg_with<E>(
    msg: TextMsg,
    on_cue: impl FnOnce(TalkCue, Option<CueProbe>) -> Result<(), E>,
    on_upcoming: impl FnOnce(Vec<TalkCue>) -> Result<(), E>,
    on_talk_mark: impl FnOnce(TextMsg) -> Result<(), E>,
) -> Result<ControlFlow<()>, E> {
    match msg {
        TextMsg::Close => Ok(ControlFlow::Break(())),
        TextMsg::Cue(cue) => on_cue(cue, None).map(|()| ControlFlow::Continue(())),
        TextMsg::ProbedCue(cue, probe) => {
            on_cue(cue, Some(probe)).map(|()| ControlFlow::Continue(()))
        }
        TextMsg::Upcoming(upcoming) => on_upcoming(upcoming).map(|()| ControlFlow::Continue(())),
        mark @ (TextMsg::TalkEnded
        | TextMsg::ChoiceWaitBegan
        | TextMsg::ChoiceWaitKept
        | TextMsg::ChoiceWaitDropped
        | TextMsg::Origin(_)
        | TextMsg::ParallelSurface(_)) => on_talk_mark(mark).map(|()| ControlFlow::Continue(())),
    }
}

#[cfg(test)]
mod tests {
    use std::ops::ControlFlow;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    use dola::cue::{CueCommand, CueSink, TalkCue};
    use dola::time::testing::ms;
    use log_capture_kit::count_levels;

    use super::{EmoTextSink, TextMsg, handle_text_msg_with};
    use crate::actor::test_support::{capture_checked, cue, pump_until_idle, spawn_message_drain};

    // ── ログ捕捉（WARN/ERROR 件数の集計は共有機構 `log-capture-kit` へ委譲） ──

    // 記録は `log-capture-kit` の `count_levels` で数える。捕捉の範囲は呼出スレッドに閉じ、
    // drain タスクは本テストスレッド（＝pump スレッド）上で走るので、handler／基盤 drain ループ／
    // `emit` 失敗経路の全ログが窓に入る。ただし「スレッドに閉じるから並行実行でも安全」は誤りで、
    // callsite の有効判定（interest）キャッシュはプロセス全体で 1 つしかなく、捕捉窓を持たない
    // スレッドが先に踏むと `never` が大域へ焼き付いて取りこぼす。共有機構が probe の常駐・窓内での
    // 有効判定の再計算・番兵イベントによる空振り検出でこれを塞ぐ（機序は `log_capture_kit` の crate doc）。

    // ── テスト土台（実 channel・実 spawn_ui・bounded pump） ──

    /// drain タスク終了の観測用センチネル。handler クロージャへ move し、drain future が
    /// drop された時（`Ok(Break)` 終了・全送信元切断終了のいずれも）に flag が立つ。
    /// async_task は future 完走時に future を即時 drop するため、pump 内で同期的に観測できる。
    struct DropFlag(Arc<AtomicBool>);

    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// 記録 handler で `spawn_ui` し、`(sink, terminated, records)` を返す。
    ///
    /// - handler は [`handle_text_msg_with`]（終了規律の正準写像）へ委譲し、cue を `records` へ
    ///   push する（＝「描画を担う側」への配送先スタンドイン。状態機械の適用はここでは見ない）。
    /// - `poison` が指す本文の Text cue は `Err` を返す（個別配送失敗の再現）。
    /// - 本テストスレッドが pump スレッドを演じる（`spawn_ui` と pump は同一スレッド必須）。
    fn spawn_recording_drain(
        poison: Option<&'static str>,
    ) -> (EmoTextSink, Arc<AtomicBool>, Arc<Mutex<Vec<TalkCue>>>) {
        let terminated = Arc::new(AtomicBool::new(false));
        let records = Arc::new(Mutex::new(Vec::new()));
        let sentinel = DropFlag(Arc::clone(&terminated));
        let recs = Arc::clone(&records);
        let (tx, _detached_drain) = areka_actor::spawn_ui(
            "emo-text-drain-test",
            move |msg: TextMsg| -> Result<ControlFlow<()>, String> {
                let _hold = &sentinel;
                handle_text_msg_with(
                    msg,
                    |cue, _| {
                        if let (Some(p), CueCommand::Text(text)) = (poison, &cue.command) {
                            if text == p {
                                return Err(format!("poison cue rejected: {text}"));
                            }
                        }
                        recs.lock().expect("records lock").push(cue);
                        Ok(())
                    },
                    |_| Ok(()),
                    |_| Ok(()),
                )
            },
        );
        (EmoTextSink::new(tx), terminated, records)
    }

    // ── 注入可能形（単一の出力契約 dola::cue::CueSink + Clone + Send + 'static） ──

    /// 単一出力契約（`dola::cue::CueSink`）への登録可能性を型で検証する（トレイトはフルパス束縛で参照）。
    fn assert_cue_sink_contract<T: dola::cue::CueSink + Clone + Send + 'static>() {}

    /// コンパイル時検証: `EmoTextSink` は cue 再生ランタイムへの登録・`GhostBootOptions.sinks` への
    /// 注入が可能な**単一の出力契約**（`dola::cue::CueSink + Clone + Send + 'static`）を満たす
    /// （単一トレイト・注入自体は emo2-boot の責務）。
    #[test]
    fn emo_text_sink_satisfies_cue_sink_contract() {
        assert_cue_sink_contract::<EmoTextSink>();
    }

    // ── 終了規律の正準写像（handle_text_msg_with・純粋部） ──

    /// `TextMsg::Close` → `Ok(Break)`（終了指示＝クリーン終了経路）。
    /// on_cue は呼ばれない。
    #[test]
    fn handle_text_msg_maps_close_to_break() {
        let result = handle_text_msg_with::<String>(
            TextMsg::Close,
            |_, _| panic!("on_cue must not be called for Close"),
            |_| panic!("on_upcoming must not be called for Close"),
            |_| panic!("on_talk_mark must not be called for Close"),
        );
        assert_eq!(result, Ok(ControlFlow::Break(())));
    }

    /// `TextMsg::Cue` → 配送成功なら `Ok(Continue)`（受理継続）。cue は無変形で配送先へ渡る。
    #[test]
    fn handle_text_msg_delivers_cue_and_continues() {
        let delivered = std::cell::RefCell::new(None);
        let sent = cue("0", ms(1500), CueCommand::Text("アヒル".into()));
        let result = handle_text_msg_with::<String>(
            TextMsg::Cue(sent.clone()),
            |c, _| {
                *delivered.borrow_mut() = Some(c);
                Ok(())
            },
            |_| Ok(()),
            |_| Ok(()),
        );
        assert_eq!(result, Ok(ControlFlow::Continue(())));
        assert_eq!(
            delivered.into_inner(),
            Some(sent),
            "cue は無変形で配送される"
        );
    }

    /// 個別配送失敗は `Err` として基盤へ返す（基盤が error!＋継続する。Break にはしない＝
    /// 失敗は終了経路ではない）。
    #[test]
    fn handle_text_msg_propagates_cue_failure_as_err() {
        let result = handle_text_msg_with(
            TextMsg::Cue(cue("0", ms(0), CueCommand::Clear)),
            |_, _| -> Result<(), String> { Err("delivery failed".into()) },
            |_| Ok(()),
            |_| Ok(()),
        );
        assert_eq!(result, Err("delivery failed".to_string()));
    }

    // ── 3 ケースの実 channel 再現（実 spawn_ui drain・bounded pump） ──

    /// ケース1: 終了指示（`close()`）——error ログを伴わずクリーンに終了する。
    /// あわせて疎通の正準観測: clone 間で interleave した emit が FIFO で配送される。
    #[test]
    fn close_directive_terminates_drain_cleanly_after_fifo_delivery() {
        // 対照の 1 件のほかに ERROR が出ないことは `capture_checked` が確かめる。
        let ((), _events) = capture_checked(|| {
            let (mut sink, terminated, records) = spawn_recording_drain(None);
            let mut sink2 = sink.clone();

            let c0 = cue("0", ms(0), CueCommand::Text("アヒルや".into()));
            let c1 = cue("1", ms(100), CueCommand::NewLine { ratio: 1.0 });
            let c2 = cue("0", ms(200), CueCommand::Clear);
            sink.emit(c0.clone());
            sink2.emit(c1.clone());
            sink.emit(c2.clone());
            sink.close();

            pump_until_idle();

            // 全送信元（sink/sink2）は生存したまま＝終了は Close（Ok(Break)）経路のみでありうる。
            assert!(
                terminated.load(Ordering::SeqCst),
                "Close 受領で drain はクリーンに終了する"
            );
            assert_eq!(
                *records.lock().expect("records lock"),
                vec![c0, c1, c2],
                "clone 間で interleave した cue が FIFO・無変形で配送される"
            );
            drop(sink);
            drop(sink2);
        });
    }

    /// ケース2: 全送信元切断（全 `EmoTextSink` clone drop）——queue 済み cue を届け切った上で
    /// error ログを伴わずクリーンに終了する。
    #[test]
    fn dropping_all_sinks_terminates_drain_cleanly() {
        let ((), _events) = capture_checked(|| {
            let (mut sink, terminated, records) = spawn_recording_drain(None);
            let sink2 = sink.clone();

            let c0 = cue("0", ms(0), CueCommand::Text("残置 cue".into()));
            sink.emit(c0.clone());

            // Close は送らない＝終了は全送信元切断（channel closed）経路のみでありうる。
            drop(sink);
            drop(sink2);

            pump_until_idle();

            assert!(
                terminated.load(Ordering::SeqCst),
                "全送信元切断で drain はクリーンに終了する"
            );
            assert_eq!(
                *records.lock().expect("records lock"),
                vec![c0],
                "切断前に queue 済みの cue は破棄されず届く"
            );
        });
    }

    /// ケース3a: 個別配送失敗（handler の `Err`）——panic せず error ログ 1 件を記録した上で、
    /// 後続 cue の受理を継続する（失敗はループを殺さない）。
    #[test]
    fn delivery_failure_is_logged_and_subsequent_cues_processed() {
        let ((), counts) = count_levels(|| {
            let (mut sink, terminated, records) = spawn_recording_drain(Some("poison"));

            let before = cue("0", ms(0), CueCommand::Text("前".into()));
            let bad = cue("0", ms(100), CueCommand::Text("poison".into()));
            let after = cue("0", ms(200), CueCommand::Text("後".into()));
            sink.emit(before.clone());
            sink.emit(bad);
            sink.emit(after.clone());
            sink.close();

            pump_until_idle();

            assert!(
                terminated.load(Ordering::SeqCst),
                "失敗後も drain は生き続け、Close で終了する（＝後続 cue まで処理が届いた）"
            );
            assert_eq!(
                *records.lock().expect("records lock"),
                vec![before, after],
                "失敗 cue の後続 cue も受理・配送される（失敗は継続・R1.5）"
            );
        });
        assert_eq!(
            counts.error, 1,
            "個別配送失敗はちょうど 1 件の error ログとして記録される"
        );
    }

    /// ケース3b: 送信側の配送失敗（UI drain 停止後の `emit`／`close`）——panic せず
    /// 1 呼び出しにつき 1 件の error ログのみで、後続の `emit` 受理（infallible 契約）を
    /// 継続する。
    #[test]
    fn emit_after_drain_stop_logs_error_without_panic_and_stays_callable() {
        // まず drain を正規経路（Close）で停止させる（channel closed 状態を作る）。
        let (mut sink, terminated, _records) = spawn_recording_drain(None);
        sink.close();
        pump_until_idle();
        assert!(terminated.load(Ordering::SeqCst), "前提: drain は停止済み");

        // 停止後の emit×2＋close×1: panic せず、各呼び出しが error 1 件のみ。
        let ((), counts) = count_levels(|| {
            sink.emit(cue("0", ms(1000), CueCommand::Text("届かない".into())));
            sink.emit(cue("0", ms(1100), CueCommand::Clear));
            sink.close();
        });
        assert_eq!(
            counts.error, 3,
            "停止後の emit/close は 1 呼び出しにつき error 1 件のみ（panic なし・受理継続）"
        );
    }

    #[test]
    fn a_failed_delivery_is_logged_without_the_words_of_the_talk() {
        let (mut sink, _terminated, _records) = spawn_recording_drain(None);
        sink.close();
        pump_until_idle();
        let ((), events) = log_capture_kit::capture(|| {
            sink.emit(cue("0", ms(1000), CueCommand::Text("目印の文".into())));
        });
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].field_str("command"), Some("Text"));
        assert!(!format!("{events:?}").contains("目印の文"), "{events:?}");
    }

    // ── 先渡し（TextMsg::Upcoming） ──

    /// `handle_text_msg_with` は先渡しを無変形で on_upcoming へ渡し、失敗は `Err` で返す。
    #[test]
    fn handle_text_msg_with_routes_upcoming_and_propagates_failure() {
        let list = vec![cue("0", ms(0), CueCommand::Text("アヒル".into()))];
        let got = std::cell::RefCell::new(None);
        let result = handle_text_msg_with::<String>(
            TextMsg::Upcoming(list.clone()),
            |_, _| panic!("on_cue must not be called for Upcoming"),
            |u| {
                *got.borrow_mut() = Some(u);
                Ok(())
            },
            |_| panic!("on_talk_mark must not be called for Upcoming"),
        );
        assert_eq!(result, Ok(ControlFlow::Continue(())));
        assert_eq!(got.into_inner(), Some(list.clone()), "先渡しは無変形で渡る");

        let failed = handle_text_msg_with(
            TextMsg::Upcoming(list),
            |_, _| -> Result<(), String> { panic!("on_cue must not be called") },
            |_| Err("busy".to_string()),
            |_| panic!("on_talk_mark must not be called"),
        );
        assert_eq!(failed, Err("busy".to_string()));
    }

    /// 実 channel: `preview` の後に `emit` した順で、先渡しの便りが合図より前に取り出される。
    #[test]
    fn preview_is_drained_before_subsequent_cues() {
        let ((), _events) = capture_checked(|| {
            let (mut sink, records) = spawn_message_drain("emo-text-preview-test");

            let c0 = cue("0", ms(0), CueCommand::Text("アヒルや".into()));
            let c1 = cue("0", ms(100), CueCommand::Clear);
            sink.preview(&[c0.clone(), c1.clone()]);
            sink.emit(c0.clone());
            sink.emit(c1.clone());
            sink.close();

            pump_until_idle();

            assert_eq!(
                *records.lock().expect("records lock"),
                vec![
                    TextMsg::Upcoming(vec![c0.clone(), c1.clone()]),
                    TextMsg::Cue(c0),
                    TextMsg::Cue(c1),
                ],
                "先渡しは写しとして合図より前に、合図は積んだ順に届く"
            );
        });
    }

    /// 停止後の `preview` は panic せず error 1 件だけを残す（`emit`・`close` と同じ規律）。
    #[test]
    fn preview_after_drain_stop_logs_one_error_without_panic() {
        let (mut sink, terminated, _records) = spawn_recording_drain(None);
        sink.close();
        pump_until_idle();
        assert!(terminated.load(Ordering::SeqCst), "前提: drain は停止済み");

        let ((), counts) = count_levels(|| {
            sink.preview(&[cue("0", ms(1000), CueCommand::Text("届かない".into()))]);
        });
        assert_eq!(
            counts.error, 1,
            "停止後の preview は error 1 件のみ（panic なし）"
        );
    }
}

#[cfg(test)]
#[path = "sink_talk_end_tests.rs"]
mod talk_end_tests;

#[cfg(test)]
#[path = "sink_parallel_tests.rs"]
mod parallel_tests;
