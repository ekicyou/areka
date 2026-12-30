//! 偽の SHIORI を持つゴーストを同じ World で起こす統合テストの土台。
//!
//! 一時の根（emo2 検体の複製を根にして `ghost/A`・`ghost/B` を足したもの）に
//! `ghost/A`・`ghost/B`・`ghost/emo2` と既定のバルーン `balloon/emo2-kakukaku` を並べ、
//! ゴーストのフォルダ名ごとに偽の SHIORI（台本は起こすたびに新品）を選ぶ起動入力の作り口
//! （[`GhostBootInputsSource`]）を World に据える。World は系の登録を 1 回だけ済ませ、
//! 起動の文脈（[`BootContext`]）と終了の指示の受け口（`AppExit`）を持つ。フレームは回さず、
//! 通知の相と台本の切替要求の取り出しを [`SwitchRig::pump_until`] で有界に回す。台本の中の
//! `\![change,ghost,…]` から切替を通すときは [`SwitchRig::pump_talking_until`] が、置き場の
//! ゴーストの dispatcher へ合成の Tick を注入して台詞を進め、`Input` の段（登録済みの取り出しの系）を回す。
//! 足場の待ちはどれも進みの目印（[`SwitchRig::progress_probe`]）を待ちの芯へ渡し、打ち切りを「相手が
//! 進まなかった時間」で決める。

use crate::ghost_seats_test_support::{
    ghost_for_test, seat_for_test, session_for_test, take_session_for_test,
};
#[cfg(test)]
use areka_user_data::profile_areka_root;
use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::rc::Rc;
#[cfg(test)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
#[cfg(test)]
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use areka_ghost::dispatcher::DispatcherMsg;
use areka_ghost::{BasewareRoot, ShioriWiring, TickerMode};
use areka_kanade::{BootOrigin, CloseReason, KanadeNotice};
#[cfg(test)]
use areka_kanade::{ShioriBackend, ShioriUnblock};
use areka_shiori_client::ExitKind;
#[cfg(test)]
use areka_shiori_client::{HelperStatus, RequestError, ShutdownError};
use bevy_ecs::schedule::Schedules;
use bevy_ecs::system::{IntoSystem, System};
use bevy_ecs::world::World;
#[cfg(test)]
use sample_ghost_kit::SampleRoot;
use wintf::AppExit;
use wintf::ecs::Input;

use super::ghost_switch::drain_change_requests;
use crate::body_systems::BodySystems;
#[cfg(test)]
use crate::body_systems::NO_BODY;
use crate::ghost_quit::run_ghost_quit_phase;
use crate::ghost_session::{
    GhostBootInputs, GhostBootInputsSource, GhostSession, StartupDescriptValues, boot_ghost,
    boot_inputs, register_systems,
};
use areka_interface::boot_context::{BootContext, ModulePolicy};
use areka_interface::seat_current::ConfigInputs;
use areka_interface::seat_current::CurrentGhost;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use areka_placement::AuthorDpi;
use areka_runtime::RuntimeInputs;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_runtime::spine::{
    HOMEURL_RESOURCE, Progress, RecordedCall, ScriptedShioriBackend, ScriptedShioriBackendBuilder,
    ScriptedShioriHandle, WaitFailure, run_bounded_watching, wait_recv, wait_until,
    wait_until_with,
};

/// 既定のバルーン（emo2 の同梱）。
pub const BALLOON: &str = "emo2-kakukaku";

/// `Input` で席の要求を取り出す 6 つの系の型。
pub fn input_drain_types() -> [TypeId; 6] {
    [
        IntoSystem::into_system(crate::other_ghost_line::drain_other_ghost_lines).system_type(),
        IntoSystem::into_system(crate::ghost_call_progress::drain_call_requests).system_type(),
        IntoSystem::into_system(crate::reload::drain).system_type(),
        IntoSystem::into_system(crate::shell_balloon_switch::drain_switch_requests).system_type(),
        IntoSystem::into_system(drain_change_requests).system_type(),
        IntoSystem::into_system(crate::readme::drain_readme_requests).system_type(),
    ]
}

/// 接続に失敗する偽の SHIORI の理由。
pub const CONNECT_ERR: &str = "ghost-switch-rig simulated connect failure";

/// ゴーストごとの偽の SHIORI。
pub enum FakeShiori {
    /// 台本の組み立て（起こすたびに呼んで新品の台本を作る）。
    Scripted(Box<dyn Fn() -> ScriptedShioriBackendBuilder>),
    /// 接続に失敗する（kanade は `Fault` で止まる）。
    ConnectFail,
    /// 最初の起動だけ台本で起き、2 回目からは接続に失敗する（同じゴーストへの切替の失敗を作る）。
    ScriptedThenConnectFail(Box<dyn Fn() -> ScriptedShioriBackendBuilder>),
    /// 起動の結線が同期で成立しない（結線の入力の根が実在しない＝`boot_ghost_strict` は `Err`）。
    /// 窓の準備は構成入力の本物の根で通る。`boot_ghost` では LogSink の腕へ倒れ、倒れた先も
    /// 起点が無くて失敗する（実行系なし）。
    WiringFail,
    /// 結線は成立しないが LogSink の起動は成功する（バルーンの根が実在しない・ゴーストの根は本物）。
    /// `boot_ghost` は LogSink の腕へ倒れ、mount が通って実行系が起きる（SHIORI は使わない helper の
    /// 経路で接続に失敗し、kanade は `Fault` で止まる）。[`FakeShiori::WiringFail`] と対で、倒れた先の
    /// 成功と失敗の両方を作る。
    BalloonMissing,
    /// 台本どおりに答えるが、[`Stall`] の GET に入ったところで解かれるまで止まる。解いた後は台本どおりに
    /// 答える（`hold_at` と違って失敗を返さない＝呼び出しの並びは止めない場合と同じになる）。
    #[cfg(test)]
    ScriptedStalled(Box<dyn Fn() -> ScriptedShioriBackendBuilder>, Stall),
}

/// 偽の SHIORI を 1 つの GET の入口で止める栓（相手が進めない状態を、時間でなく固まりで作る）。
/// 解く手 [`Stall::release`] は一度呼べば下ろさない（以後の同じ GET は止まらない）。
#[cfg(test)]
#[derive(Clone)]
pub struct Stall {
    at: &'static str,
    /// （入ったか・解かれたか）と、解かれたことを知らせる条件変数。
    state: Arc<(Mutex<(bool, bool)>, Condvar)>,
    ended: Arc<AtomicBool>,
}

#[cfg(test)]
impl Stall {
    /// `id` の GET で止まる栓。
    pub(crate) fn at(id: &'static str) -> Self {
        Self {
            at: id,
            state: Arc::default(),
            ended: Arc::default(),
        }
    }

    /// 止まる GET に一度でも入ったか（後戻りしない観測）。
    pub(crate) fn entered(&self) -> bool {
        self.state.0.lock().expect("stall poisoned").0
    }

    /// 解く（止まっている GET を通し、以後は止めない）。
    pub(crate) fn release(&self) {
        self.state.0.lock().expect("stall poisoned").1 = true;
        self.state.1.notify_all();
    }

    /// 手伝いのプロセスが終わったことにする（以後の死活は `Exited`・下ろさない）。
    pub(crate) fn end_helper(&self) {
        self.ended.store(true, Ordering::Release);
    }

    /// GET の入口（SHIORI のアクターのスレッド）。`id` が栓の GET なら解かれるまで待つ。
    fn pass(&self, id: &str) {
        if id != self.at {
            return;
        }
        let (lock, released) = &*self.state;
        let mut state = lock.lock().expect("stall poisoned");
        state.0 = true;
        let _released = released
            .wait_while(state, |s| !s.1)
            .expect("stall poisoned");
    }
}

/// [`Stall`] を前に置いた台本の偽の SHIORI（止まるのは GET の入口だけ・死活は [`Stall::end_helper`] の後だけ `Exited`・ほかは台本へそのまま渡す）。
#[cfg(test)]
struct StalledBackend {
    inner: ScriptedShioriBackend,
    stall: Stall,
}

#[cfg(test)]
impl ShioriBackend for StalledBackend {
    fn get(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        self.stall.pass(id);
        self.inner.get(id, references, status)
    }

    fn notify(
        &mut self,
        id: &str,
        references: &[String],
        status: Option<&str>,
    ) -> Result<(), RequestError> {
        self.inner.notify(id, references, status)
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        self.inner.unload()
    }

    fn status(&mut self) -> HelperStatus {
        if self.stall.ended.load(Ordering::Acquire) {
            return HelperStatus::Exited(ExitKind::Abnormal(1));
        }
        self.inner.status()
    }

    fn unblock_handle(&self) -> Option<ShioriUnblock> {
        self.inner.unblock_handle()
    }
}

/// 標準の台本: 起動系列（`OnInitialize`・`OnFirstBoot` 204・`OnBoot` は `on_boot`・
/// `basewareversion`）と降ろすときの `OnClose`・`Unload`。切替の握手の応答は呼び手が足す。
/// 起動記録があって `OnFirstBoot` が呼ばれなくても、使われない応答は残るだけで害は無い。
pub fn standard_script(on_boot: &str) -> ScriptedShioriBackendBuilder {
    ScriptedShioriBackend::builder()
        .notify("OnInitialize", Ok(()))
        .get("OnFirstBoot", Ok(None))
        .get("OnBoot", Ok(Some(on_boot.to_owned())))
        .notify("basewareversion", Ok(()))
        .notify("OnCloseAll", Ok(()))
        .notify("OnClose", Ok(()))
        .unload(Ok(ExitKind::Clean))
}

/// `unload` の答えを持たない台本（SHIORI のアクターが倒れ、降ろす `shutdown` が失敗する）。
#[cfg(test)]
pub(crate) fn script_without_unload() -> ScriptedShioriBackendBuilder {
    ScriptedShioriBackend::builder()
        .notify("OnInitialize", Ok(()))
        .get("OnFirstBoot", Ok(None))
        .get("OnBoot", Ok(Some(r"\0A\e".to_owned())))
        .notify("basewareversion", Ok(()))
        .notify("OnClose", Ok(()))
}

/// 起動の呼び出しの列（`GET username` を含む）へ、その直後に続く既定位置の先読みの GET を共有の定数から差し込む。
pub fn with_boot_default_positions<S: Into<String>>(
    calls: impl IntoIterator<Item = S>,
) -> Vec<String> {
    let mut out = Vec::new();
    for call in calls {
        let call: String = call.into();
        let after_username = call == "GET username";
        out.push(call);
        if after_username {
            out.extend(
                areka_kanade::resources::BOOT_DEFAULT_POSITION_IDS
                    .iter()
                    .map(|id| format!("GET {}", id.as_str())),
            );
        }
    }
    out
}

/// 注入する Tick 1 回で台詞の時計を進める幅（合成の ms）。
pub(crate) const TICK_STEP_MS: u64 = 100;
/// Tick を注入する実時間の最小間隔（spin の反復ごとに投函して受信箱を溢れさせない）。
pub(crate) const TICK_EVERY: Duration = Duration::from_millis(1);

/// 起こしたゴースト 1 回分の記録（フォルダ名と偽の SHIORI の観測口）。
type BootLedger = Rc<RefCell<Vec<(String, ScriptedShioriHandle)>>>;

/// 2 体以上の偽ゴーストを同じ World で起こす土台。
pub struct SwitchRig {
    pub world: World,
    pub root: BasewareRoot,
    boots: BootLedger,
    /// ゴーストの作り口（[`GhostBootInputsSource::Replaced`] の閉包）が呼ばれた回数（進みの目印の片方）。
    /// 台帳 `boots` の長さでは足りない: 台帳に載るのは台本つきの回だけで、`ConnectFail`・`WiringFail`・
    /// `BalloonMissing` で起こした回（切替の失敗から既定ゴーストへ戻るテスト）が入らない。
    factory_calls: Rc<Cell<u64>>,
    /// 起こす実行系に App スコープの置き場（[`SwitchRig::app_dir`]）を渡すか（既定は渡さない＝
    /// 最後に使ったゴーストと印を実行系の記憶の書き手が書かない）。[`SwitchRig::wire_app_memory`] で立てる。
    /// `Update` の段（致命の机の汲み出し）を回す足場は必ず立てる。本番は App の置き場が必ず在り、
    /// 置き場が無いと App スコープの投函が致命の机で終了を招くため。
    app_memory: Rc<Cell<bool>>,
    /// 注入した Tick の合成の時刻（UI の時計 `dola::now` と同じ基準から数える・単調増加・ゴーストを
    /// またいでも戻さない）。
    talk_clock: dola::TimePoint,
    /// 根の木の寿命（捨てると木が消えるので最後に落ちる欄に置く）。
    sample: RigSample,
}

/// 切替の足場へ渡す検体（根・ゴーストのフォルダ・同梱バルーンの道と、木の寿命を持つ値）。
pub struct RigSample {
    pub root: PathBuf,
    pub ghost: PathBuf,
    pub bundled_balloon: PathBuf,
    /// 読まず、捨てると木が消える寿命だけを持つ。
    pub keep: Box<dyn std::any::Any>,
}

impl RigSample {
    /// 窓口の検体の道を写し、検体そのものを寿命の欄に預ける。
    #[cfg(test)]
    pub(crate) fn of(sample: SampleRoot) -> Self {
        Self {
            root: sample.root().to_path_buf(),
            ghost: sample.folder().to_path_buf(),
            bundled_balloon: sample
                .balloon(BALLOON)
                .expect("emo2 の同梱バルーン")
                .to_path_buf(),
            keep: Box::new(sample),
        }
    }

    /// バルーンの無い新しい根（`target\` の下）に、検体の emo2 を中のバルーン抜きで写す。
    #[cfg(test)]
    pub(crate) fn without_balloons(sample: SampleRoot) -> Self {
        let dir = temp_path_kit::TempPath::under_target("ghost-switch-no-balloon");
        let mut rig = Self::of(sample);
        copy_tree(
            &rig.ghost,
            &dir.path().join("ghost").join("emo2"),
            Some(&rig.ghost.join("balloon")),
        );
        rig.root = dir.path().to_path_buf();
        rig.keep = Box::new((rig.keep, dir));
        rig
    }
}

impl SwitchRig {
    /// emo2 の検体と本体の無い系の登録の組で足場を組む。
    #[cfg(test)]
    pub(crate) fn new(scripts: Vec<(&str, FakeShiori)>) -> Self {
        let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
        Self::with(RigSample::of(sample), NO_BODY, scripts)
    }

    /// 根にも emo2 の中にもバルーンの無い足場（[`RigSample::without_balloons`]・本体の無い系の登録）。
    #[cfg(test)]
    pub(crate) fn without_balloons(scripts: Vec<(&str, FakeShiori)>) -> Self {
        let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
        Self::assemble(RigSample::without_balloons(sample), NO_BODY, scripts)
    }

    /// 根を組み、World を組み立てる（系の登録 1 回・作り口・終了の指示の受け口）。
    /// `scripts` はフォルダ名ごとの偽の SHIORI（無いフォルダを起こすと panic）。
    pub fn with(sample: RigSample, body: BodySystems, scripts: Vec<(&str, FakeShiori)>) -> Self {
        // 既定のバルーンは根の `balloon\` に置く（同梱はゴーストの中へ入る）。根へは写し、A／B の複製へは
        // 持ち込まない。移す（rename）・消す（remove_dir）は
        // 写した直後の木を他のプロセスが握っていると拒まれるので使わない。
        let root = BasewareRoot::new(sample.root.clone());
        copy_tree(&sample.bundled_balloon, &root.balloon_dir(BALLOON), None);
        // 字の面の寸と画素の期待は余白の無い面のものなので、同梱のバルーンの字の現れ方を持ち込まない。
        for face in ["balloons0s.txt", "balloonk0s.txt"] {
            rewrite_lines(&root.balloon_dir(BALLOON).join(face), |line| {
                if line.starts_with("text_reveal,") {
                    String::new()
                } else {
                    line.to_owned()
                }
            });
        }
        Self::assemble(sample, body, scripts)
    }

    fn assemble(sample: RigSample, body: BodySystems, scripts: Vec<(&str, FakeShiori)>) -> Self {
        // SAFETY: 引数は有効な定数で、S_FALSE（既初期化）も RPC_E_CHANGED_MODE も戻り値ごと捨てる。呼んだスレッドの COM の状態以外に触れない。
        unsafe {
            let _ = crate::bindings::CoInitializeEx(
                std::ptr::null_mut(),
                crate::bindings::COINIT_MULTITHREADED as u32,
            );
        }
        let root = BasewareRoot::new(sample.root.clone());
        let inner = sample.ghost.join("balloon");
        for folder in ["A", "B"] {
            copy_ghost(
                &sample.ghost,
                &sample.root.join("ghost").join(folder),
                folder,
                &inner,
            );
        }

        let mut world = World::new();
        world.init_resource::<Schedules>();
        world.insert_non_send(AppExit::new());
        register_systems(&mut world, body);

        let boots: BootLedger = Rc::default();
        let scripts: HashMap<String, FakeShiori> = scripts
            .into_iter()
            .map(|(folder, fake)| (folder.to_owned(), fake))
            .collect();
        let ledger = Rc::clone(&boots);
        let factory_calls = Rc::new(Cell::new(0u64));
        let calls = Rc::clone(&factory_calls);
        let app_memory = Rc::new(Cell::new(false));
        let app_dir = app_dir_of(&sample.root);
        let wired_app = Rc::clone(&app_memory);
        world.insert_non_send(GhostBootInputsSource::Replaced(Box::new(
            move |cfg: &ConfigInputs, origin: BootOrigin, modules| {
                calls.set(calls.get() + 1);
                let folder = folder_of(&cfg.ghost_root);
                let mut ghost_root = cfg.ghost_root.clone();
                let mut balloon_root = cfg.balloon_root.clone();
                let booted_before = ledger.borrow().iter().any(|(f, _)| *f == folder);
                let shiori = match scripts.get(&folder) {
                    Some(FakeShiori::ScriptedThenConnectFail(_)) if booted_before => {
                        ShioriWiring::Custom(Box::new(|| Err(CONNECT_ERR.to_owned())))
                    }
                    Some(
                        FakeShiori::Scripted(script) | FakeShiori::ScriptedThenConnectFail(script),
                    ) => {
                        let (backend, handle) = script().build();
                        ledger.borrow_mut().push((folder, handle));
                        ShioriWiring::Custom(Box::new(move || {
                            Ok(Box::new(backend) as Box<dyn areka_kanade::ShioriBackend>)
                        }))
                    }
                    #[cfg(test)]
                    Some(FakeShiori::ScriptedStalled(script, stall)) => {
                        let (backend, handle) = script().build();
                        ledger.borrow_mut().push((folder, handle));
                        let stall = stall.clone();
                        ShioriWiring::Custom(Box::new(move || {
                            Ok(Box::new(StalledBackend {
                                inner: backend,
                                stall,
                            }) as Box<dyn ShioriBackend>)
                        }))
                    }
                    Some(FakeShiori::ConnectFail) => {
                        ShioriWiring::Custom(Box::new(|| Err(CONNECT_ERR.to_owned())))
                    }
                    Some(FakeShiori::WiringFail) => {
                        ghost_root = PathBuf::from("ghost_switch_test_support/無い/ghost");
                        ShioriWiring::Custom(Box::new(|| Err(CONNECT_ERR.to_owned())))
                    }
                    Some(FakeShiori::BalloonMissing) => {
                        balloon_root = PathBuf::from("ghost_switch_test_support/無い/balloon");
                        ShioriWiring::Custom(Box::new(|| Err(CONNECT_ERR.to_owned())))
                    }
                    None => panic!("偽の SHIORI の台本が無いゴースト: {folder}"),
                };
                GhostBootInputs {
                    wiring: RuntimeInputs {
                        ghost_root,
                        balloon_root,
                        shiori,
                        ticker: TickerMode::Disabled,
                        app_profile_dir: wired_app.get().then(|| app_dir.clone()),
                        boot_origin: origin,
                        roots: None,
                    },
                    // 結線ありの腕を通す形では、fallback に落ちると記録が残らず判定が赤になる。WiringFail／BalloonMissing はわざと倒れ、倒れた先の SHIORI はこの helper で接続に失敗する。
                    helper_dir: PathBuf::from("ghost_switch_test_support/使わない/helper"),
                    modules,
                }
            },
        )));

        Self {
            world,
            root,
            boots,
            factory_calls,
            app_memory,
            talk_clock: dola::now(),
            sample,
        }
    }

    /// 根に検体のゴーストの複製 `ghost/<folder>` を A・B と同じ書き換えで足す（3 体目の切替先）。
    #[cfg(test)]
    pub(crate) fn add_ghost_copy(&self, folder: &str) {
        copy_ghost(
            &self.sample.ghost,
            &self.root.ghost_dir(folder),
            folder,
            &self.sample.ghost.join("balloon"),
        );
    }

    /// `folder` に起動記録（`[boot] count`）を先に書く（次の起動は `OnFirstBoot` を飛ばす）。
    pub fn plant_boot_record(&self, folder: &str) {
        self.write_boot_record(folder, "");
    }

    /// 起動の文脈に据える App スコープの記憶の置き場（最後に使ったゴースト・起動中の印）。
    pub fn app_dir(&self) -> PathBuf {
        app_dir_of(&self.sample.root)
    }

    /// 以後に起こす実行系へ App スコープの置き場（[`SwitchRig::app_dir`]＝起動の文脈と同じ場所）を
    /// 渡す（本番の `default_app_profile_dir()` の代わり）。起動の直後と定常到達の記憶の投函が実 fs に
    /// 届く。立てる前に起こした実行系には効かない。
    pub fn wire_app_memory(&self) {
        self.app_memory.set(true);
    }

    /// 根に既定のバルーンの複製 `balloon/<folder>` を足し、その descript.txt の `name` を `name` に
    /// 書き換える（2 つ目のバルーン）。
    #[cfg(test)]
    pub(crate) fn add_balloon_copy(&self, folder: &str, name: &str) {
        self.copy_balloon_to(&self.root.balloon_dir(folder), name);
    }

    /// ゴーストの中に既定のバルーンの複製 `ghost/<ghost>/balloon/<folder>` を足し、`name` を書き換える。
    /// 足した場所を返す。
    pub fn add_ghost_balloon_copy(&self, ghost: &str, folder: &str, name: &str) -> PathBuf {
        let to = self.root.ghost_dir(ghost).join("balloon").join(folder);
        self.copy_balloon_to(&to, name);
        to
    }

    /// `ghost` に起動記録とバルーンの記憶（フォルダ名）を記憶の口で書く（[`SwitchRig::plant_boot_record`]
    /// を置き換える）。
    #[cfg(test)]
    pub(crate) fn plant_last_balloon(&self, ghost: &str, folder: &str) {
        let root = profile_areka_root(&self.root.ghost_dir(ghost).join("ghost").join("master"));
        assert_eq!(
            areka_sylphya::save_scope(
                areka_sylphya::PersistScope::Ghost,
                &areka_sylphya::ScopeRoots {
                    ghost: Some(root),
                    ..areka_sylphya::ScopeRoots::default()
                },
                &areka_sylphya::store::fs_backend(),
                vec![
                    (areka_sylphya::PersistKey::BootCount, "1".to_owned()),
                    (areka_sylphya::PersistKey::LastBalloon, folder.to_owned()),
                ],
            ),
            areka_sylphya::PersistOutcome::Saved,
            "{ghost} の記憶を書けない"
        );
    }

    /// `ghost` の `profile/areka/sylphya.toml` に起動記録と `rest` を書く。
    fn write_boot_record(&self, ghost: &str, rest: &str) {
        let dir = self
            .root
            .ghost_dir(ghost)
            .join("ghost")
            .join("master")
            .join("profile")
            .join("areka");
        std::fs::create_dir_all(&dir).expect("profile/areka を組む");
        std::fs::write(
            dir.join("sylphya.toml"),
            format!("format-version = 1\n[boot]\ncount = \"1\"\n{rest}"),
        )
        .expect("起動記録を書く");
    }

    fn copy_balloon_to(&self, to: &Path, name: &str) {
        copy_tree(&self.sample.bundled_balloon, to, None);
        rewrite_lines(&to.join("descript.txt"), |line| {
            if line.starts_with("name,") {
                format!("name,{name}")
            } else {
                line.to_owned()
            }
        });
    }

    /// これから起動入力を組むたびに渡る SHIORI の読み方の指定を控える（組むのは足場の作り口のまま）。
    pub fn record_modules(&mut self) -> Rc<RefCell<Vec<ModulePolicy>>> {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let inner = self
            .world
            .remove_non_send::<GhostBootInputsSource>()
            .expect("足場の作り口")
            .into_replaced();
        let log = Rc::clone(&seen);
        self.world
            .insert_non_send(GhostBootInputsSource::Replaced(Box::new(
                move |cfg, origin, modules| {
                    log.borrow_mut().push(modules);
                    inner(cfg, origin, modules)
                },
            )));
        seen
    }

    /// 構成入力（ゴーストの根と既定のバルーン）。
    pub fn cfg(&self, folder: &str) -> ConfigInputs {
        ConfigInputs {
            ghost_root: self.root.ghost_dir(folder),
            balloon_root: self.root.balloon_dir(BALLOON),
        }
    }

    /// `folder` を今のゴーストとして起こす（起動の文脈を据え、作り口の入力で `boot_ghost` し、
    /// 置き場へ入れる＝`fn main` の据え付けと同じ形）。
    pub fn boot(&mut self, folder: &str) {
        let balloon = BalloonDecision {
            route: BalloonRoute::Companion,
            dir: self.root.balloon_dir(BALLOON),
            folder: Some(BALLOON.to_owned()),
        };
        self.boot_with_balloon(folder, balloon);
    }

    /// [`SwitchRig::boot`] の、起動のバルーンを `balloon` に決めた形（構成入力のバルーンもその場所）。
    pub(crate) fn boot_with_balloon(&mut self, folder: &str, balloon: BalloonDecision) {
        let session = self.boot_unseated(folder, balloon);
        seat_for_test(&mut self.world, session);
        drain_layer_notices(&mut self.world);
    }

    /// [`SwitchRig::boot_with_balloon`] の、席を据える手前まで（据えるのは呼び手）。
    pub(crate) fn boot_unseated(&mut self, folder: &str, balloon: BalloonDecision) -> GhostSession {
        let mut cfg = self.cfg(folder);
        cfg.balloon_root = balloon.dir.clone();
        let ghost = GhostDecision {
            route: GhostRoute::Memory,
            dir: cfg.ghost_root.clone(),
            folder: Some(folder.to_owned()),
        };
        let inputs = boot_inputs(&self.world, &cfg, BootOrigin::Plain);
        self.world.insert_resource(BootContext {
            roots: areka_ghost::BasewareRoots::single(self.root.dir().to_path_buf()),
            roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
            app_profile_dir: self.app_dir(),
            helper_dir: inputs.helper_dir.clone(),
            argv_session: false,
            modules: ModulePolicy::Load,
            startup: CurrentGhost {
                cfg,
                ghost: ghost.clone(),
                balloon: balloon.clone(),
            },
        });
        let descript = StartupDescriptValues {
            scopes: vec![0, 1],
            author_dpi: AuthorDpi::DEFAULT,
            zorder_raw: None,
            default_surfaces: areka_placement::DefaultSurfaces::builtin(),
        };
        boot_ghost(&mut self.world, inputs, &descript, &ghost, &balloon)
    }

    /// `folder` を起こした回ごとの呼出列（状態の問い合わせと、定常到達で更新の窓口が飛ばす
    /// `homeurl` の照会を除く・起こした順）。照会は UI の定常到達の処理から非同期に届くので、
    /// 観測した時点で記録に載っているかが決まらない。
    pub fn calls(&self, folder: &str) -> Vec<Vec<RecordedCall>> {
        self.boots
            .borrow()
            .iter()
            .filter(|(f, _)| f == folder)
            .map(|(_, handle)| {
                handle
                    .non_status_calls()
                    .into_iter()
                    .filter(
                        |c| !matches!(c, RecordedCall::Get { id, .. } if id == HOMEURL_RESOURCE),
                    )
                    .collect()
            })
            .collect()
    }

    /// `folder` を最後に起こした回の偽の SHIORI の観測口（固まりの確かめ・解く手）。
    pub fn handle(&self, folder: &str) -> ScriptedShioriHandle {
        self.boots
            .borrow()
            .iter()
            .rev()
            .find(|(f, _)| f == folder)
            .map(|(_, handle)| handle.clone())
            .unwrap_or_else(|| panic!("{folder} を台本つきで起こしていない"))
    }

    /// 進みの目印を数える関数: 作り口が呼ばれた回数＋起こした全部の偽の SHIORI が受けた呼び出しの数
    /// （状態の問い合わせは除く＝SHIORI のアクターは手が空くと 500 ms ごとに問い合わせるので、数えると
    /// 止まっていても増え続ける）。数えと台帳の写しだけを掴み World を借りないので、条件の関数が足場を
    /// 可変で借りている間も読める。
    pub fn progress_probe(&self) -> impl Fn() -> u64 + 'static {
        let (factory_calls, boots) = (Rc::clone(&self.factory_calls), Rc::clone(&self.boots));
        move || {
            let shiori_calls: u64 = boots.borrow().iter().map(|(_, h)| h.call_count()).sum();
            factory_calls.get() + shiori_calls
        }
    }

    /// 段を回す待ちの芯（時計 `now` と休み `pause` は檻のための継ぎ目）。`turn` が真になるまで回し、
    /// 打ち切りは進みの目印 [`SwitchRig::progress_probe`] で決める。「何を」は呼び出しの場所。
    #[track_caller]
    fn pump_with(
        &mut self,
        now: impl FnMut() -> Instant,
        pause: impl FnMut(Duration),
        mut turn: impl FnMut(&mut Self) -> bool,
    ) -> Result<(), WaitFailure> {
        let probe = self.progress_probe();
        wait_until_with(
            now,
            pause,
            &place(Location::caller()),
            Progress::Count(&probe),
            || turn(self),
        )
    }

    /// [`SwitchRig::pump_until`] の中身（時計と休みを差し替えられる・足場の待ちの檻が偽の時計で呼ぶ）。
    #[track_caller]
    fn pump_until_with(
        &mut self,
        now: impl FnMut() -> Instant,
        pause: impl FnMut(Duration),
        mut done: impl FnMut(&Self) -> bool,
    ) -> Result<(), WaitFailure> {
        self.pump_with(now, pause, |rig| {
            run_ghost_quit_phase(&mut rig.world);
            drain_layer_notices(&mut rig.world);
            drain_change_requests(&mut rig.world);
            drain_layer_notices(&mut rig.world);
            done(rig)
        })
    }

    /// 通知の相と台本の切替要求の取り出しを、`done` が真になるまで有界に回す（届かなければ打ち切りの
    /// 文言を標準エラーへ 1 行出して `false`）。打ち切りは進みの目印で決める（進む限り時間だけでは打ち切らない）。
    #[track_caller]
    pub fn pump_until(&mut self, done: impl FnMut(&Self) -> bool) -> bool {
        reported(self.pump_until_with(Instant::now, std::thread::sleep, done))
    }

    /// 台詞を進めながら回す: 置き場のゴーストの dispatcher へ合成の Tick を注入し（台本の cue が
    /// 受け口へ届き、再生の完了が kanade へ届く）、通知の相と `Input` の段（`register_systems` が
    /// 登録した台本の切替要求の取り出しを含む）を `done` が真になるまで有界に回す（届かなければ
    /// [`SwitchRig::pump_until`] と同じく文言を出して `false`）。
    ///
    /// `done` には後戻りしない観測（呼び出しの記録が増えた・切替の予約が下りた、など）だけを渡す。
    /// 台詞の途中の状態を待たない: 台詞の時計は相手の処理を待たずに進むので（[`SwitchRig::inject_talk_tick`]）、
    /// 途中の状態は観測する前に過ぎ去りうる。
    #[track_caller]
    pub fn pump_talking_until(&mut self, mut done: impl FnMut(&Self) -> bool) -> bool {
        let mut last_tick: Option<Instant> = None;
        reported(self.pump_with(Instant::now, std::thread::sleep, |rig| {
            if last_tick.is_none_or(|at| at.elapsed() >= TICK_EVERY) {
                last_tick = Some(Instant::now());
                rig.inject_talk_tick(TICK_STEP_MS);
            }
            run_ghost_quit_phase(&mut rig.world);
            drain_layer_notices(&mut rig.world);
            rig.world.run_schedule(Input);
            drain_layer_notices(&mut rig.world);
            done(rig)
        }))
    }

    /// 足場の時刻の注入の唯一の口: 台詞の時計を `step_ms` 進め、置き場のゴーストの dispatcher へ
    /// `DispatcherMsg::Tick` を 1 つ送る。kanade へは送らない（足場は `TickerMode::Disabled` で
    /// 起こすので、足場の kanade は Tick を 1 つも受け取らない）。
    ///
    /// dispatcher は Tick を届いた順に消化し、再生中の台詞へ「その台詞が最初に見た Tick からの経過」と
    /// して渡すだけで、合成の締切も後戻りする状態も持たない。だから足場の時計が相手の処理より先へ
    /// 進んでも、増えるのは順番待ちの列だけで、合成の締切（kanade の `close_talk_deadline` ＝
    /// 30,000 ms）だけが切れる赤は作らない。これが「追い越しうる時刻には頭打ちを置く」
    /// （`spine_wait.rs`）の例外である理由で、時計の先行の檻（`ghost_switch_talk_clock_tests.rs`）が
    /// 固定する。kanade へ時刻を届ける送り先を足すと、この理由が崩れる。
    pub fn inject_talk_tick(&mut self, step_ms: u64) {
        self.talk_clock = self.talk_clock + dola::TimeSpan::from_millis(step_ms as u32);
        let now = self.talk_clock;
        if let Some(dispatcher) =
            ghost_for_test(&self.world).and_then(|session| session.dispatcher())
        {
            // 降ろしている最中の dispatcher は閉じていてよい（次の反復で次のゴーストへ届く）。
            let _ = dispatcher.send(DispatcherMsg::Tick { now });
        }
    }

    /// 巡ごとに `FrameTime` へ置くフレームの時刻: 実の時計と注入した Tick の時刻の遅い方。
    ///
    /// 文字の層とバルーンの寿命は、台本の時刻（Tick から決まる合図の発火時刻）と現実の出来事の時刻
    /// （`TalkClock`＝`dola::now`）を同じ時計で比べ、フレームの時刻が届いた物から当てる。Tick は実時間より
    /// 先へ進みうるので、どちらにも追い越されない値を置く（実の時計だけだと先へ進んだ台詞の字が
    /// 実時間が追い付くまで出ない）。
    pub fn frame_time(&self) -> dola::TimePoint {
        self.talk_clock.max(dola::now())
    }

    /// 台詞の時計を進めずに回す: 通知の相と `Input` の段（登録済みの取り出しの系＝台本の切替要求と
    /// インストールの窓口の取り出し）を、`done` が真になるまで有界に回す（届かなければ
    /// [`SwitchRig::pump_until`] と同じく文言を出して `false`）。
    #[track_caller]
    pub fn pump_input_until(&mut self, mut done: impl FnMut(&Self) -> bool) -> bool {
        reported(self.pump_with(Instant::now, std::thread::sleep, |rig| {
            run_ghost_quit_phase(&mut rig.world);
            drain_layer_notices(&mut rig.world);
            rig.world.run_schedule(Input);
            drain_layer_notices(&mut rig.world);
            done(rig)
        }))
    }

    /// 段を回さずに `cond` だけを待つ（別スレッドの到着を読むだけの待ち）。打ち切りは進みの目印で決め、届かなければ文言を標準エラーへ 1 行出して `false`。
    #[track_caller]
    pub fn wait_for(&self, cond: impl FnMut() -> bool) -> bool {
        let probe = self.progress_probe();
        reported(wait_until(
            &place(Location::caller()),
            Progress::Count(&probe),
            cond,
        ))
    }

    /// 席の受信端から定常到達を 1 件待って読み捨てる（眠って待つ・進みの目印つき・届けば `true`）。
    /// 先に別の通知が届いたら、届いたものを標準エラーへ出して `false`。届かなければ打ち切りの文言を
    /// 出して `false`。台詞の時計を回す前に呼べば、台本の切替要求は必ず定常の kanade へ届く。
    #[track_caller]
    pub fn wait_steady(&self) -> bool {
        let probe = self.progress_probe();
        let rx = session_for_test(&self.world)
            .expect("席にゴーストが居る")
            .notices();
        let what = place(Location::caller());
        let mut got = wait_recv(&what, Progress::Count(&probe), rx);
        if matches!(got, Ok(KanadeNotice::DefaultPositions { .. })) {
            got = wait_recv(&what, Progress::Count(&probe), rx);
        }
        match got {
            Ok(KanadeNotice::Steady) => true,
            Ok(other) => {
                eprintln!("定常到達を待っていた「{what}」に、先に別の通知が届いた: {other:?}");
                false
            }
            Err(failure) => reported(Err(failure)),
        }
    }

    /// 終了が指示されたか。
    pub fn exit_requested(&self) -> bool {
        self.world.non_send::<AppExit>().is_requested()
    }

    /// 置き場のゴーストを有界に降ろす（成功で `true`・置き場が空でも `true`）。
    pub fn shutdown(&mut self) -> bool {
        let Some(session) = take_session_for_test(&mut self.world) else {
            return true;
        };
        let (session, _wiring) = session.into_sendable_for_test();
        let (tx, rx) = mpsc::channel();
        // 降ろしの OnClose・Unload が目印を進める。進んでいる限り負荷で遅いだけでは打ち切らない。
        let probe = self.progress_probe();
        run_bounded_watching(
            "置き場のゴーストを降ろす",
            Progress::Count(&probe),
            move || {
                let _ = tx.send(
                    session
                        .into_inner()
                        .shutdown(CloseReason::User { scope: 0 })
                        .is_ok(),
                );
            },
        );
        rx.recv().unwrap_or(false)
    }
}

/// 待ちの「何を」に使う呼び出しの場所（ファイルと行）。
fn place(at: &Location<'_>) -> String {
    format!("{}:{}", at.file(), at.line())
}

/// 待ちの結果を `bool` へ畳む。打ち切りなら文言を標準エラーへ 1 行出して `false`（黙って `false` にしない）。
fn reported(result: Result<(), WaitFailure>) -> bool {
    match result {
        Ok(()) => true,
        Err(failure) => {
            eprintln!("{failure}");
            false
        }
    }
}

/// 今のゴーストを `current` のフォルダとする起動の文脈（置き場と helper は根の直下・バルーンは
/// `StayseeBalloon`）。
pub fn boot_context(root: &BasewareRoot, current: &str) -> BootContext {
    BootContext {
        roots: areka_ghost::BasewareRoots::single(root.dir().to_path_buf()),
        roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
        app_profile_dir: root.dir().join("profile"),
        helper_dir: root.dir().join("helper"),
        argv_session: false,
        modules: ModulePolicy::Load,
        startup: CurrentGhost {
            cfg: ConfigInputs {
                ghost_root: root.ghost_dir(current),
                balloon_root: root.balloon_dir("StayseeBalloon"),
            },
            ghost: GhostDecision {
                route: GhostRoute::Default,
                dir: root.ghost_dir(current),
                folder: Some(current.to_owned()),
            },
            balloon: BalloonDecision {
                route: BalloonRoute::Default,
                dir: root.balloon_dir("StayseeBalloon"),
                folder: Some("StayseeBalloon".to_owned()),
            },
        },
    }
}

fn app_dir_of(root: &Path) -> PathBuf {
    root.join("profile")
}

fn folder_of(ghost_root: &Path) -> String {
    ghost_root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// 検体のゴーストを `to` へ複製し、`descript.txt` の `name` をフォルダ名に、`sakura.name` を
/// 「フォルダ名のさくら」に書き換える（切替先の名前と本体側の名前を体ごとに見分ける）。
fn copy_ghost(from: &Path, to: &Path, folder: &str, skip: &Path) {
    copy_tree(from, to, Some(skip));
    rewrite_lines(
        &to.join("ghost").join("master").join("descript.txt"),
        |line| {
            if line.starts_with("name,") {
                format!("name,{folder}")
            } else if line.starts_with("sakura.name,") {
                format!("sakura.name,{folder}のさくら")
            } else {
                line.to_owned()
            }
        },
    );
}

/// フォルダ `from` を `to` へ再帰で複製する（`skip` のフォルダは中ごと写さない）。
pub fn copy_tree(from: &Path, to: &Path, skip: Option<&Path>) {
    let mut stack = vec![(from.to_path_buf(), to.to_path_buf())];
    while let Some((src, dst)) = stack.pop() {
        std::fs::create_dir_all(&dst).expect("複製のフォルダを作る");
        for entry in std::fs::read_dir(&src).expect("検体を走査する") {
            let entry = entry.expect("検体の要素");
            let target = dst.join(entry.file_name());
            if entry.file_type().expect("要素の種別").is_dir() {
                if skip != Some(entry.path().as_path()) {
                    stack.push((entry.path(), target));
                }
            } else {
                std::fs::copy(entry.path(), &target).expect("検体のファイルを写す");
            }
        }
    }
}

/// UTF-8 のテキスト `path` の各行を `map` で書き換え、CRLF でつないで書き戻す。
fn rewrite_lines(path: &Path, map: impl Fn(&str) -> String) {
    let text = std::fs::read_to_string(path).expect("テキストは UTF-8");
    let rewritten: Vec<String> = text.lines().map(map).collect();
    std::fs::write(path, rewritten.join("\r\n")).expect("テキストを書き換える");
}

#[cfg(test)]
#[path = "ghost_switch_rig_wait_tests.rs"]
mod rig_wait_tests;

#[cfg(test)]
#[path = "ghost_switch_talk_clock_tests.rs"]
mod talk_clock_tests;

#[cfg(test)]
#[path = "ghost_switch_rig_root_tests.rs"]
mod rig_root_tests;
