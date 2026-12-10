//! 決定論 spine e2e。
//!
//! 本ファイルは spine の子モジュールと兄弟の統合テストが共有するテスト専用の型と道具を置く:
//! - [`ScriptedShioriBackend`] — `areka_kanade::ShioriBackend` を実装する台本 fake。
//! - [`RecordingSink`] — 演者非依存の単一出力契約 `areka_sakura::contract::CueSink` を実装する、
//!   `Clone` 可能な記録 sink（broadcast で全 cue を受ける）。
//! - fixture（`write_ghost_fixture`）・有界の合流（`join_bounded`）・期待の組み立て（`boot_script` 等）・
//!   待ちの輪（`spin_pumping_ticks`／`wait_until`）。
//!
//! boot〜close の各シナリオ（S1〜S7）の `#[test]` は子モジュール `spine_e2e_test_s*.rs` に置く。

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use areka_kanade::ShioriBackend;
use areka_sakura::contract::{ActorKey, CueCommand, CueSink, TalkCue};
use areka_shiori_client::{ExitKind, HelperStatus, RequestError, ShutdownError};

/// host-32 IPC 有界 e2e の壁時計安全弁（ハング検出器）。兄弟 e2e 規約（emo2_greeting/real_pasta/
/// snapshot_capture = 60s）へ整合。意味論 deadline は 合成の時刻で注入されるため
/// この壁時計値はテスト意味論に影響せず、workspace 並列負荷の飢餓による偽赤のみを防ぐ。
pub(crate) const BOUND: std::time::Duration = std::time::Duration::from_secs(60);

/// talk 駆動の効果（cue 発火・TalkDone・その後段の close 握手）を待つ有界スピン。
/// **待っている間も dispatcher へ Tick を注入し続ける**のが本ヘルパの要点である。
///
/// # なぜ「待つ間も注入し続ける」必要があるか
///
/// `TickerMode::Disabled` 下では仮想時刻は**注入された Tick でしか進まない**。ゆえに「最初の cue が出たら
/// Tick を止めて `yield_now` だけで待つ」形は、スレッドスケジューリング次第で壊れる:
///
/// - **注入不足**（引き渡しが速く `now` が talk horizon 未満で止まる）: 挨拶 talk（`\s[0]hello\e`＝`hello` の
///   250ms）が完了せず `TalkDone` が出ない。kanade は `Steady{talk: Some(greeting)}` で close を保留し続け、
///   以降 Tick が来ないので**永久に握手が始まらない**（S4 の `Unload` 待ち・S5 の `OnClose` 待ちが 60s 安全弁まで
///   空転して落ちる）。
///
/// 本ヘルパは待機条件を `done` で明示的に表明させ、仮想時刻は常に単調前進させる。これにより「何を待っているか」と
/// 「時計をどれだけ進めたか」が分離され、結果が決定的になる。
///
/// `send_tick` は dispatcher 宛の Tick 送出のみを行うこと（kanade 宛の Tick は `Steady` pump として消費され
/// 台本外の `OnSecondChange` NOTIFY を誘発する）。
pub(crate) fn spin_pumping_ticks(
    what: &str,
    now: &mut i64,
    mut send_tick: impl FnMut(i64),
    mut done: impl FnMut() -> bool,
) {
    let deadline = std::time::Instant::now() + BOUND;
    while std::time::Instant::now() < deadline {
        if done() {
            return;
        }
        send_tick(*now);
        *now += 1;
        std::thread::yield_now();
    }
    panic!("{what}（有界スピンが {BOUND:?} を超過）");
}

// ===================== シナリオの共有の道具（S1〜S7・sylphya の結合テスト） =====================

/// 条件が真になるまで待つだけの有界の輪（Tick は送らない）。[`BOUND`] を越えたら `what` で panic する。
pub(crate) fn wait_until(what: &str, mut cond: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + BOUND;
    while std::time::Instant::now() < deadline {
        if cond() {
            return;
        }
        std::thread::yield_now();
    }
    panic!("{what}（有界の待ちが {BOUND:?} を超過）");
}

/// dispatcher へ `Tick{now}` を 1 本送る閉包（[`spin_pumping_ticks`] の `send_tick` に渡す）。
pub(crate) fn dispatcher_tick(
    dispatcher: &std::sync::mpsc::Sender<areka_ghost::dispatcher::DispatcherMsg>,
) -> impl FnMut(i64) + '_ {
    move |now| {
        dispatcher
            .send(areka_ghost::dispatcher::DispatcherMsg::Tick {
                now: dola::time::testing::at_ms(now),
            })
            .expect("dispatcher actor should still be alive while driving the talk");
    }
}

/// `ActorHandle::join` を [`BOUND`] の上限つきで待つ（宙吊りと panic を分ける `crate::common::run_bounded`）。
pub(crate) fn join_bounded(
    what: &str,
    handle: areka_actor::ActorHandle,
) -> Result<(), areka_actor::ActorError> {
    crate::common::run_bounded(what, BOUND, move || handle.join())
}

/// 動いているゴーストの読み口に起動の記録（`areka.boot.count`）が在るか。
pub(crate) fn boot_record_resolved(
    runtime: &areka_ghost::GhostRuntime,
    ghost_root: &std::path::Path,
) -> bool {
    let ctx = areka_sylphya::AskerContext {
        asker: areka_ghost::sylphya_wiring::ghost_asker_id(
            &ghost_root.join("ghost").join("master"),
        ),
    };
    matches!(
        runtime.sylphya_reader().resolve_dotted_str(
            &ctx,
            &areka_sylphya::PersistKey::BootCount.to_canonical_key()
        ),
        areka_sylphya::DottedResolution::Value(_)
    )
}

/// 降ろした後のゴーストの置き場（`ghost/master/profile/areka`）から起動の記録の値を読む。
pub(crate) fn boot_record_in_place(ghost_root: &std::path::Path) -> Option<String> {
    let roots = areka_sylphya::ScopeRoots {
        ghost: Some(areka_ghost::sylphya_wiring::profile_areka_root(
            &ghost_root.join("ghost").join("master"),
        )),
        ..areka_sylphya::ScopeRoots::default()
    };
    areka_sylphya::load_scope(
        areka_sylphya::PersistScope::Ghost,
        &roots,
        &areka_sylphya::store::fs_backend(),
    )
    .into_iter()
    .find_map(|(key, value)| (key == areka_sylphya::PersistKey::BootCount).then_some(value))
}

/// 一時フォルダ（`TempPath`）の下に解決できる最小のゴースト（`ghost/master` と `shell/master` の
/// descript.txt）を書いて返す。shell の `name` は `OnBoot` の Ref0（`KanadeConfig::shell_name`）になる。
pub(crate) fn write_ghost_fixture(ghost_name: &str, shell_name: &str) -> temp_path_kit::TempPath {
    write_ghost_fixture_with(ghost_name, shell_name, "")
}

/// [`write_ghost_fixture`] に、ghost の descript.txt へ足す行（`extra_descript`・各行 `\n` 終わり）を
/// `name` 行の直後へ差し込める形。
pub(crate) fn write_ghost_fixture_with(
    ghost_name: &str,
    shell_name: &str,
    extra_descript: &str,
) -> temp_path_kit::TempPath {
    let temp = temp_path_kit::TempPath::new(&format!("ghost-spine-{ghost_name}"));
    let ghost_master = temp.path().join("ghost").join("master");
    std::fs::create_dir_all(&ghost_master).expect("create ghost/master");
    std::fs::write(
        ghost_master.join("descript.txt"),
        format!(
            "charset,UTF-8\nname,{ghost_name}\n{extra_descript}shiori,dummy.dll\nseriko.defaultsurfacedirectoryname,master\n"
        ),
    )
    .expect("write ghost descript.txt");
    let shell_dir = temp.path().join("shell").join("master");
    std::fs::create_dir_all(&shell_dir).expect("create shell/master");
    std::fs::write(
        shell_dir.join("descript.txt"),
        format!("charset,UTF-8\nname,{shell_name}\n"),
    )
    .expect("write shell descript.txt");
    temp
}

/// events 表の [`areka_kanade::ShioriCall`] を [`RecordedCall`] へ写す（期待と実装が events 表を共有する）。
pub(crate) fn expected_from_shiori_call(call: areka_kanade::ShioriCall) -> RecordedCall {
    match call {
        areka_kanade::ShioriCall::Get { id, references, .. } => RecordedCall::Get {
            id: id.to_string(),
            references,
        },
        areka_kanade::ShioriCall::Notify { id, references, .. } => RecordedCall::Notify {
            id: id.to_string(),
            references,
        },
    }
}

/// 起動の `OnBoot` が返す挨拶の台詞。
pub(crate) const GREETING: &str = r"\s[0]hello\e";

/// 初回起動の起動系列（OnInitialize→username の先読み→OnFirstBoot→OnBoot（挨拶）→basewareversion）を
/// 積んだ台本。username は既定の username の世界を写して 204、OnFirstBoot も 204 で OnBoot へ落ちる。
pub(crate) fn boot_script() -> ScriptedShioriBackendBuilder {
    boot_script_with(GREETING)
}

/// [`boot_script`] の `OnBoot` の挨拶を `greeting` に差し替えた形。
pub(crate) fn boot_script_with(greeting: &str) -> ScriptedShioriBackendBuilder {
    ScriptedShioriBackend::builder()
        .notify("OnInitialize", Ok(()))
        .get("username", Ok(None))
        .get("OnFirstBoot", Ok(None))
        .get("OnBoot", Ok(Some(greeting.to_string())))
        .notify("basewareversion", Ok(()))
}

/// [`boot_script`] の起動系列が SHIORI へ届く順の期待（Status を除く）。events 表から導く。
pub(crate) fn expected_boot_prefix(config: &areka_kanade::KanadeConfig) -> Vec<RecordedCall> {
    expected_boot_prefix_with(config, GREETING)
}

/// [`boot_script_with`] の起動系列が SHIORI へ届く順の期待（Status を除く）。
pub(crate) fn expected_boot_prefix_with(
    config: &areka_kanade::KanadeConfig,
    greeting: &str,
) -> Vec<RecordedCall> {
    use areka_kanade::{events, resources};
    let inactive = &areka_kanade::ExecutionSnapshot::INACTIVE;
    let mut calls = vec![
        expected_from_shiori_call(events::on_initialize(inactive)),
        expected_from_shiori_call(resources::resource_get(
            &resources::ResourceId::Fixed("username"),
            inactive,
        )),
    ];
    calls.extend(
        resources::BOOT_DEFAULT_POSITION_IDS
            .iter()
            .map(|id| expected_from_shiori_call(resources::resource_get(id, inactive))),
    );
    calls.extend([
        // 永続ファイルの無い fixture＝vanish 不在ゆえ Ref0="0"。
        expected_from_shiori_call(events::on_first_boot(inactive, 0)),
        expected_from_shiori_call(events::on_boot(config, inactive)),
        // 挨拶の台詞は再生の前に OnTranslate へかける（偽の SHIORI の既定は 204）。
        expected_translate(greeting, &events::on_boot(config, inactive)),
        expected_from_shiori_call(events::baseware_version(config, inactive)),
    ]);
    calls
}

/// 受けた呼び出しのうち死活の問い合わせ（`Status`）を除いた列。shiori アクターは届くたびに
/// 冒頭で `status()` を確かめるので、順序の照合ではこれを外す。
pub(crate) fn non_status_calls(handle: &ScriptedShioriHandle) -> Vec<RecordedCall> {
    handle
        .calls()
        .lock()
        .expect("calls mutex poisoned")
        .iter()
        .filter(|c| !matches!(c, RecordedCall::Status))
        .cloned()
        .collect()
}

// ===================== ScriptedShioriBackend =====================

/// backend が受領した 1 呼出の記録（照合用）。
///
/// `Get`/`Notify` は id・references を保持する。`Unload`/`Status` は引数を持たないため variant のみで足りる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordedCall {
    /// GET 呼出（応答を要するイベント）。
    Get { id: String, references: Vec<String> },
    /// NOTIFY 呼出（片道イベント）。
    Notify { id: String, references: Vec<String> },
    /// unload（正規 clean shutdown）呼出。
    Unload,
    /// status（非ブロッキング死活問い合わせ）呼出。
    Status,
}

/// 元のイベントの呼出 `source` が台詞 `script` を返した後に届く `OnTranslate` の期待の記録
/// （[`ScriptedShioriBackend`] の既定は 204）。期待は events 表の `on_translate` から導く
/// （Reference をハードコードしない）。記録は Status を持たないので、Status は何でもよい。
pub fn expected_translate(script: &str, source: &areka_kanade::ShioriCall) -> RecordedCall {
    let (areka_kanade::ShioriCall::Get { id, references, .. }
    | areka_kanade::ShioriCall::Notify { id, references, .. }) = source;
    let source = areka_kanade::events::SourceEvent {
        id: id.clone(),
        references: references.clone(),
    };
    let status = areka_kanade::ExecutionStatus::derive(&areka_kanade::ExecutionSnapshot::INACTIVE);
    let areka_kanade::ShioriCall::Get { id, references, .. } =
        areka_kanade::events::on_translate(script, &source, status)
    else {
        panic!("OnTranslate は GET");
    };
    RecordedCall::Get {
        id: id.to_string(),
        references,
    }
}

/// [`ScriptedShioriBackend`] を組み立てるビルダー（台本の事前登録）。
///
/// GET/NOTIFY は id ごとに応答列（`VecDeque`）を積み上げ、呼出のたびに先頭から 1 件
/// 消費する（`RequestError`/`ShutdownError` は `Clone` を実装しないため、値そのものを
/// 使い切り消費する設計にする——スクリプトの再利用は想定しない）。
pub struct ScriptedShioriBackendBuilder {
    get_scripts: HashMap<String, VecDeque<Result<Option<String>, RequestError>>>,
    notify_scripts: HashMap<String, VecDeque<Result<(), RequestError>>>,
    unload_script: Option<Result<ExitKind, ShutdownError>>,
    initial_status: HelperStatus,
}

impl ScriptedShioriBackendBuilder {
    /// 空の台本（既定 status=`Running`）から開始する。
    pub fn new() -> Self {
        Self {
            get_scripts: HashMap::new(),
            notify_scripts: HashMap::new(),
            unload_script: None,
            initial_status: HelperStatus::Running,
        }
    }

    /// `id` に対する GET 応答を 1 件、応答列の末尾へ積む（複数回呼べば FIFO に消費される）。
    pub fn get(
        mut self,
        id: impl Into<String>,
        response: Result<Option<String>, RequestError>,
    ) -> Self {
        self.get_scripts
            .entry(id.into())
            .or_default()
            .push_back(response);
        self
    }

    /// `id` に対する NOTIFY 応答を 1 件、応答列の末尾へ積む。
    pub fn notify(mut self, id: impl Into<String>, response: Result<(), RequestError>) -> Self {
        self.notify_scripts
            .entry(id.into())
            .or_default()
            .push_back(response);
        self
    }

    /// `unload()` の結果を台本化する（一度きり消費・`Option::take` で払い出す）。
    pub fn unload(mut self, response: Result<ExitKind, ShutdownError>) -> Self {
        self.unload_script = Some(response);
        self
    }

    /// 初期 `status()` を台本化する（既定は `Running`）。
    pub fn status(mut self, status: HelperStatus) -> Self {
        self.initial_status = status;
        self
    }

    /// backend 本体（アクタースレッドへ move する側）と、テストが状態変更・照合に使う
    /// [`ScriptedShioriHandle`] のペアを構築する。
    pub fn build(mut self) -> (ScriptedShioriBackend, ScriptedShioriHandle) {
        for id in areka_kanade::resources::BOOT_DEFAULT_POSITION_IDS.iter() {
            self.get_scripts
                .entry(id.as_str().to_string())
                .or_insert_with(|| VecDeque::from([Ok(None)]));
        }
        let status = Arc::new(Mutex::new(self.initial_status));
        let calls = Arc::new(Mutex::new(Vec::new()));
        let backend = ScriptedShioriBackend {
            get_scripts: self.get_scripts,
            notify_scripts: self.notify_scripts,
            unload_script: self.unload_script,
            status: Arc::clone(&status),
            calls: Arc::clone(&calls),
        };
        let handle = ScriptedShioriHandle { status, calls };
        (backend, handle)
    }
}

impl Default for ScriptedShioriBackendBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// 台本化したテスト専用 SHIORI backend（`areka_kanade::ShioriBackend` 実装）。
///
/// プロセス spawn・実窓・i686 成果物を一切要さない（純 x64）。応答・終了結果は [`ScriptedShioriBackendBuilder`] で
/// 事前登録し、`status()` は [`ScriptedShioriHandle`] 経由でテスト自身のスレッドから途中差し替え可能
/// （helper がシナリオ途中で死ぬ様子を再現する。S3 が利用する）。
pub struct ScriptedShioriBackend {
    get_scripts: HashMap<String, VecDeque<Result<Option<String>, RequestError>>>,
    notify_scripts: HashMap<String, VecDeque<Result<(), RequestError>>>,
    unload_script: Option<Result<ExitKind, ShutdownError>>,
    status: Arc<Mutex<HelperStatus>>,
    calls: Arc<Mutex<Vec<RecordedCall>>>,
}

impl ScriptedShioriBackend {
    /// ビルダー起点（[`ScriptedShioriBackendBuilder::new`] の別名）。
    pub fn builder() -> ScriptedShioriBackendBuilder {
        ScriptedShioriBackendBuilder::new()
    }
}

impl ShioriBackend for ScriptedShioriBackend {
    fn get(
        &mut self,
        id: &str,
        references: &[String],
        _status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        self.calls
            .lock()
            .expect("calls mutex poisoned")
            .push(RecordedCall::Get {
                id: id.to_string(),
                references: references.to_vec(),
            });
        self.get_scripts
            .get_mut(id)
            .and_then(VecDeque::pop_front)
            // OnTranslate は台詞の数だけ届く＝台本に無ければ既定の 204 で答える（記録には残る）。
            .or_else(|| (id == "OnTranslate").then_some(Ok(None)))
            .unwrap_or_else(|| {
                panic!("ScriptedShioriBackend::get(\"{id}\"): no scripted response left (never configured or script exhausted)")
            })
    }

    fn notify(
        &mut self,
        id: &str,
        references: &[String],
        _status: Option<&str>,
    ) -> Result<(), RequestError> {
        self.calls
            .lock()
            .expect("calls mutex poisoned")
            .push(RecordedCall::Notify {
                id: id.to_string(),
                references: references.to_vec(),
            });
        self.notify_scripts
            .get_mut(id)
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| {
                panic!("ScriptedShioriBackend::notify(\"{id}\"): no scripted response left (never configured or script exhausted)")
            })
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        self.calls
            .lock()
            .expect("calls mutex poisoned")
            .push(RecordedCall::Unload);
        self.unload_script.take().unwrap_or_else(|| {
            panic!("ScriptedShioriBackend::unload(): no scripted response configured")
        })
    }

    fn status(&mut self) -> HelperStatus {
        self.calls
            .lock()
            .expect("calls mutex poisoned")
            .push(RecordedCall::Status);
        *self.status.lock().expect("status mutex poisoned")
    }
}

/// [`ScriptedShioriBackend`] をテスト側から観測・操作するためのハンドル。
///
/// backend 本体（`Box<dyn ShioriBackend>` としてアクタースレッドへ move される）とは
/// 独立に、`Arc` 共有を通じて status の途中差し替え・呼出記録の照合を行える。
#[derive(Clone)]
pub struct ScriptedShioriHandle {
    status: Arc<Mutex<HelperStatus>>,
    calls: Arc<Mutex<Vec<RecordedCall>>>,
}

impl ScriptedShioriHandle {
    /// `status()` が以後返す値を差し替える（helper がシナリオ途中で死ぬ様子の再現）。
    /// テスト自身のスレッドから、backend が別スレッド（shiori actor）で生きている間に
    /// 呼べる。
    pub fn set_status(&self, status: HelperStatus) {
        *self.status.lock().expect("status mutex poisoned") = status;
    }

    /// 受領記録（`Arc` クローン）を返す。backend を別スレッドへ move した後も、
    /// このハンドルから発火列を照合できる。
    pub fn calls(&self) -> Arc<Mutex<Vec<RecordedCall>>> {
        Arc::clone(&self.calls)
    }
}

// ===================== RecordingSink =====================

/// テスト専用の `Clone` 可能な記録 sink（演者非依存の単一出力契約 [`CueSink`] を実装する）。
///
/// sakura の `MockSink`（`tests/ghost/` から見て他クレートの凍結面）とは同型だが `Clone` を実装しない。
/// dispatcher の per-talk 注入（`S: CueSink + Clone`/`T: CueSink + Clone`）を満たすため、`tests/ghost/` 側で
/// 定義し直す。broadcast ゆえ登録された全 sink が全 cue を受ける（surface/text スロットの別なく同一の全 cue が
/// 届き、演者側 relevance が action を選別する）。
#[derive(Clone)]
pub struct RecordingSink {
    records: Arc<Mutex<Vec<TalkCue>>>,
}

impl RecordingSink {
    /// 空の共有蓄積を持つ sink を生成する。
    pub fn new() -> Self {
        Self {
            records: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// 共有蓄積の `Arc` クローンを返す。`RecordingSink` を clone してアクタースレッドへ
    /// 渡した後も、このハンドルから発火列を照合できる。
    pub fn records(&self) -> Arc<Mutex<Vec<TalkCue>>> {
        Arc::clone(&self.records)
    }
}

impl Default for RecordingSink {
    fn default() -> Self {
        Self::new()
    }
}

impl CueSink for RecordingSink {
    fn emit(&mut self, cue: TalkCue) {
        self.records
            .lock()
            .expect("records mutex poisoned")
            .push(cue);
    }
}

#[cfg(test)]
#[path = "spine_e2e_test_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "spine_e2e_test_s1_boot_success.rs"]
mod s1_boot_success;

#[cfg(test)]
#[path = "spine_e2e_test_s2_connect_failure.rs"]
mod s2_connect_failure;

#[cfg(test)]
#[path = "spine_e2e_test_s3_helper_liveness_detected.rs"]
mod s3_helper_liveness_detected;

#[cfg(test)]
#[path = "spine_e2e_test_s4_close_handshake.rs"]
mod s4_close_handshake;

#[cfg(test)]
#[path = "spine_e2e_test_s5_close_deadline.rs"]
mod s5_close_deadline;

#[cfg(test)]
#[path = "spine_e2e_test_s6_full_disconnect.rs"]
mod s6_full_disconnect;

#[cfg(test)]
#[path = "spine_e2e_test_global_log_probe.rs"]
pub(crate) mod global_log_probe;

#[cfg(test)]
#[path = "spine_e2e_test_s7_second_boot_record_present.rs"]
mod s7_second_boot_record_present;
