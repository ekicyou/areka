//! DolaAnimator — dola ランタイムの ECS Component ラッパー。
//!
//! `DolaRuntime` をエンティティごとに所有し、フレーム単位で一括 tick する。
//! `tick_dola_animators` System か `tick_dola_animators_in_world` により全エンティティを
//! `FrameTime` で駆動する。
//!
//! # 安全性
//!
//! `DolaRuntime` 内部に `Rc` を含むため `Send + Sync` を手動実装する。
//! 中身に触る口（`tick`・`last_result`・`runtime`・`start_direct`・`conclude_tagged`・
//! `stop_variable`・`start_keyframe`・`stop_keyframe`・`fade_keyframe`・`value`・`subscribe`）
//! はすべて `&mut self` で、`&self`
//! からは中身に触れない。よって `Sync`（`&DolaAnimator` の共有）は中身の共有にならず、
//! `&mut` は bevy の排他で常に高々 1 スレッドになる。限界: 返す値の中の `Rc` を複製して
//! 外へ持ち出してはならない（キーフレームのつながない値の刻みの値も `Rc` を持つ。
//! 詳細は `unsafe impl` 直前の SAFETY 注記）。

use bevy_ecs::component::Component;
use bevy_ecs::system::{Query, Res};
use bevy_ecs::world::{Mut, World};
use dola::runtime::{
    DirectRequest, DolaRuntime, EvaluatedValue, KeyframeRequest, NextChange, RuntimeError,
    StartResult, TriggerResult, UpdateResult,
};

use super::graphics::FrameTime;

/// DolaRuntime の ECS Component ラッパー。
///
/// エンティティごとに独立した `DolaRuntime` を保持し、
/// `tick_dola_animators` System で一括更新される。
///
/// # 消費者パターン
///
/// 結果は可変の問い合わせ（`Query<&mut DolaAnimator>`）で読む。
///
/// ```rust,no_run
/// use bevy_ecs::system::Query;
/// use wintf::ecs::dola::DolaAnimator;
///
/// fn my_consumer(mut query: Query<&mut DolaAnimator>) {
///     for mut animator in query.iter_mut() {
///         let result = animator.last_result();
///         for change in &result.changes {
///             // 変化した変数に応じて ECS Component を更新
///             let _ = change;
///         }
///     }
/// }
/// ```
///
/// 共有の借り（`Query<&DolaAnimator>`）からは結果も実行時も読めない（組み立たない）。
/// 並列に走る読み取りの係どうしが中の `Rc` を同時に触るのを型で防ぐため。
///
/// ```rust,compile_fail,E0596
/// use bevy_ecs::system::Query;
/// use wintf::ecs::dola::DolaAnimator;
///
/// fn shared_reader(query: Query<&DolaAnimator>) {
///     for animator in query.iter() {
///         let _ = animator.last_result();
///     }
/// }
/// ```
///
/// ```rust,compile_fail,E0596
/// use bevy_ecs::system::Query;
/// use wintf::ecs::dola::DolaAnimator;
///
/// fn shared_runtime_reader(query: Query<&DolaAnimator>) {
///     for animator in query.iter() {
///         let _ = animator.runtime();
///     }
/// }
/// ```
#[derive(Component)]
pub struct DolaAnimator {
    runtime: DolaRuntime,
}

// SAFETY: DolaAnimator は `DolaRuntime` を持ち、その中の `Rc`（timeline_manager の ObjectInternPool と、
// `UpdateResult.changes` の `EvaluatedValue::Object(Rc<DynamicValue>)` と、キーフレームの刻みの値
// `EvaluatedValue::Keyframe` の `SampleValue::Discrete`（intern の表と同じ `Rc`））が自動で Send にならない。
// 作る: World へ入れる使い手のスレッド（ワークスペースの使い手は wintf の試験だけ。UI スレッドが持つ World なら UI スレッド）。
// 使う: `&mut DolaAnimator`（`Query<&mut DolaAnimator>` か `World::get_mut`）を取る係と関数だけ。推す置き場は Update の
// `tick_dola_animators` と `.after` で並べた消費者で、`single_threaded_schedules` が Update を含む 13 本を UI スレッドに固定する。
// 13 本の外に使い手が足したスケジュールは bevy_ecs の `multi_threaded` で回ごとに別の作業スレッドで回り得るが、bevy のアクセスの
// 排他で 1 つの DolaAnimator に同時に触るのは常に高々 1 スレッドで、`Rc` の参照の数の操作は 1 つの係の中で終わる。
// 捨てる: World を持つスレッド（実体の despawn か World と一緒に落ちる）。
// 健全な理由: 中身に触る口（`tick`・`last_result`・`runtime`・`start_direct`・`conclude_tagged`・`stop_variable`・`start_keyframe`・
// `stop_keyframe`・`fade_keyframe`・`value`・`subscribe`）はすべて `&mut self` で、複数の DolaAnimator の間で `Rc` を
// 共有しない（runtime ごとに別のプール）。限界: `last_result()` と `value()` の値の中の `Rc` を複製して借りの外（NonSend の置き場など）へ
// 持ち出してはならず（キーフレームのつながない値の刻みの値 `SampleValue::Discrete` も含む）、`with_runtime` に渡す `DolaRuntime` は包む前に中の `Rc` を外と共有していてはならない（例: 渡す前に
// `rt.last_result().clone()` を手元に残す）。どちらも別のスレッドで回る次の tick と非原子の参照の数を同時に触り得る。
// 型では防げないので、消費者は値を読んで写すだけにする。
unsafe impl Send for DolaAnimator {}
// SAFETY: 共有の参照 `&DolaAnimator` をどのスレッドが同時に持っても、`&self` から中身に触る口が無い（Debug は定数だけを書き、`Query<&DolaAnimator>` で結果を読む係は組み立たない＝型の説明の compile_fail の例）ので安全。
unsafe impl Sync for DolaAnimator {}

impl DolaAnimator {
    /// 新しい DolaAnimator を生成する。
    pub fn new() -> Self {
        Self {
            runtime: DolaRuntime::new(),
        }
    }

    /// 既存の DolaRuntime で DolaAnimator を生成する。
    ///
    /// 渡す `rt` の中の `Rc` を外と共有していてはならない（包む前に
    /// `rt.last_result().clone()` などを手元に残さない・SAFETY 注記の限界）。
    pub fn with_runtime(runtime: DolaRuntime) -> Self {
        Self { runtime }
    }

    /// 現在時刻まで内部状態を進行する。
    ///
    /// 通常は `tick_dola_animators` System から呼び出される。
    /// 消費者が直接呼び出す必要はない。
    pub fn tick(&mut self, current_time: dola::TimePoint) {
        self.runtime.tick(current_time);
    }

    /// 直前の `tick()` 結果を返す。
    ///
    /// 次の `tick()` まで何度でも参照可能（冪等）。`&mut self` なのは中の `Rc` を
    /// 1 スレッドの排他の下でだけ触らせるため（SAFETY 注記）。返す値の中の `Rc` を
    /// 複製して外へ持ち出さないこと。
    pub fn last_result(&mut self) -> &UpdateResult {
        self.runtime.last_result()
    }

    /// 内部 DolaRuntime への参照。
    ///
    /// ドキュメントロード状態やサブスクリプション確認に使用する。`&mut self` なのは
    /// `last_result` と同じ理由（SAFETY 注記）。
    pub fn runtime(&mut self) -> &DolaRuntime {
        &self.runtime
    }

    /// 直接の変化を始める。結果に依らず次の画面更新を予約する。
    pub fn start_direct(&mut self, request: DirectRequest) -> Result<StartResult, RuntimeError> {
        let result = self.runtime.start_direct(request);
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::ANIM);
        result
    }

    /// 印を持つ直接の変化を終える。結果に依らず次の画面更新を予約する。
    pub fn conclude_tagged(&mut self, tag: u64) -> usize {
        let count = self.runtime.conclude_tagged(tag);
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::ANIM);
        count
    }

    /// 変数の変化を止める。結果に依らず次の画面更新を予約する。
    pub fn stop_variable(&mut self, variable: &str, at: dola::TimePoint) {
        self.runtime.stop_variable(variable, at);
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::ANIM);
    }

    /// キーフレームの再生を始める。結果に依らず次の画面更新を予約する。
    pub fn start_keyframe(
        &mut self,
        request: KeyframeRequest,
    ) -> Result<StartResult, RuntimeError> {
        let result = self.runtime.start_keyframe(request);
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::ANIM);
        result
    }

    /// キーフレームの再生を止めて当てていないにする。次の画面更新を予約する。
    pub fn stop_keyframe(&mut self, variable: &str) {
        self.runtime.stop_keyframe(variable);
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::ANIM);
    }

    /// 当て具合を長さと形（None は ease）で下げて戻す。次の画面更新を予約する。
    pub fn fade_keyframe(
        &mut self,
        variable: &str,
        at: dola::TimePoint,
        length: dola::TimeSpan,
        easing: Option<dola::EasingFunction>,
        tag: u64,
    ) {
        self.runtime
            .fade_keyframe(variable, at, length, easing, tag);
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::ANIM);
    }

    /// 変数が今持つ値を借りて返す。`last_result` と同じ理由で `&mut self`（SAFETY 注記）。
    pub fn value(&mut self, variable: &str) -> Option<&EvaluatedValue> {
        self.runtime.value(variable)
    }

    /// 変数を購読する（同じ名前は同じ ID）。
    pub fn subscribe(&mut self, variable: &str) -> i64 {
        self.runtime.subscribe(variable)
    }
}

impl Default for DolaAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for DolaAnimator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DolaAnimator")
            .field("has_runtime", &true)
            .finish()
    }
}

/// 全 DolaAnimator を一括 tick する System。
///
/// 置き場は、アニメータの口（`start_direct` など）を呼ぶ系より後・値を読んで窓へ書く系より
/// 前。口より前に置くと、同じフレームで始めた変化が次のフレームまで出ない。消費者システムは
/// `.after(tick_dola_animators)` で順序依存を宣言する。フレームの処理の途中から刻むなら
/// [`tick_dola_animators_in_world`] を使う。同じフレームでこの係とその関数の両方を走らせない。
///
/// # スケジュール配置
///
/// ```rust,ignore
/// app.add_systems(Update, my_requester.before(tick_dola_animators));
/// app.add_systems(Update, my_consumer.after(tick_dola_animators));
/// ```
///
/// # 起床の旗
///
/// この tick で**活性があった**アニメータが 1 つでもあれば `ANIM` を立て、次の画面更新を
/// 予約する。活性は、[`DolaRuntime::next_change`] が毎フレームと答えること（キーフレームでない
/// 再生が一時停止中を含め 1 つでも残るか、キーフレームの値が変わり続けているか戻している）か、`tick` が置いた
/// [`UpdateResult`] に変数の変化かトリガの発火が 1 件でも載っていること。delay の間のように変化が
/// 0 件でも走っていれば起こし続け、最後の変化を出した tick の後は旗が止まる。キーフレームが
/// 始まりか回の間を待つだけ、または途中でも値の変わらない区間に居るだけなら旗は立てず、次に変わる
/// 時刻を締め切りとして預ける。
///
/// # トリガの失敗
///
/// 子の起動に失敗したトリガ（[`TriggerResult::Error`]）は、ここで `error!`（親・子・
/// エラー）に記録する。dola は結果を返すだけで記録しない（記録は呼び手の境目）。
pub fn tick_dola_animators(mut query: Query<&mut DolaAnimator>, frame_time: Res<FrameTime>) {
    tick_all(query.iter_mut(), frame_time.0);
}

/// 全 DolaAnimator を `FrameTime` で一括 tick する、フレームの処理の途中から呼べる関数。
///
/// 呼び手は 1 フレームに 1 回、アニメータの口を呼ぶ所より後・値を読んで窓へ書く所より前で
/// 呼ぶ。こうすると同じフレームで始めた変化の、そのフレームの時刻の値を読める。同じフレーム
/// で [`tick_dola_animators`] 係とこの関数の両方を走らせない。起床の旗とトリガの失敗の記録は
/// 係と同じ。`FrameTime` が World に無いときは刻まず、`error!` を 1 行書いて戻る。
pub fn tick_dola_animators_in_world(world: &mut World) {
    let Some(now) = world.get_resource::<FrameTime>().map(|t| t.0) else {
        tracing::error!("[dola] FrameTime が無いのでアニメータを刻めない");
        return;
    };
    let mut query = world.query::<&mut DolaAnimator>();
    tick_all(query.iter_mut(world), now);
}

fn tick_all<'a>(animators: impl Iterator<Item = Mut<'a, DolaAnimator>>, now: dola::TimePoint) {
    let mut active = false;
    for mut animator in animators {
        animator.tick(now);
        let result = animator.last_result();
        for triggered in &result.triggered {
            if let TriggerResult::Error {
                source_storyboard,
                target_storyboard,
                error,
            } = triggered
            {
                tracing::error!(
                    parent = source_storyboard.as_str(),
                    child = target_storyboard.as_str(),
                    error = %error,
                    "[dola] トリガの子の起動に失敗した"
                );
            }
        }
        active |= !result.changes.is_empty() || !result.triggered.is_empty();
        match animator.runtime().next_change() {
            NextChange::EveryFrame => active = true,
            NextChange::At(t) => crate::ecs::world::tick_wake::arm_deadline(t),
            NextChange::Never => {}
        }
    }
    if active {
        crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::ANIM);
    }
}

#[cfg(test)]
mod tests {
    //! `DolaAnimator` Component ラッパーと `tick_dola_animators` System の ECS 統合契約のテスト。
    //! bevy `World`/`Schedule` 上の決定論的処理で Win32/GPU に依存せず、注入時刻（`FrameTime`）で再現できる。

    use super::*;
    use bevy_ecs::schedule::Schedule;
    use bevy_ecs::system::RunSystemOnce;
    use bevy_ecs::world::World;
    use dola::TimeSpan;
    use dola::runtime::{DolaRuntime, EvaluatedValue};
    use dola::time::testing::{at_ms, ms};
    use dola::{
        AnimationVariableDef, DolaDocumentBuilder, InterruptionPolicy, StoryboardBuilder,
        StoryboardEntry, TransitionDef, TransitionRef, TransitionValue,
    };

    /// `opacity` を 0.0→1.0 へ 1 秒でフェードさせる単純なアニメーションをロードした
    /// `DolaRuntime` を返すヘルパー（`start` は未実行 ＝ 呼び出し側で開始する）。
    fn loaded_runtime() -> DolaRuntime {
        let doc = DolaDocumentBuilder::new("1.0")
            .variable(
                "opacity",
                AnimationVariableDef::Float {
                    initial: 0.0,
                    min: None,
                    max: None,
                },
            )
            .transition(
                "fade_t",
                TransitionDef {
                    from: Some(TransitionValue::Scalar(0.0)),
                    to: Some(TransitionValue::Scalar(1.0)),
                    duration: Some(ms(1000)),
                    ..Default::default()
                },
            )
            .storyboard(
                "fade_in",
                StoryboardBuilder::new()
                    .entry(StoryboardEntry {
                        variable: Some("opacity".into()),
                        transition: Some(TransitionRef::Named("fade_t".into())),
                        ..Default::default()
                    })
                    .build(),
            )
            .build()
            .unwrap();

        let mut rt = DolaRuntime::new();
        rt.subscribe("opacity");
        rt.load_document(doc).unwrap();
        rt
    }

    /// 0.0 時点で `fade_in` を開始済みの `DolaAnimator` を返すヘルパー。
    pub(super) fn started_animator() -> DolaAnimator {
        let mut rt = loaded_runtime();
        rt.start("fade_in", at_ms(0)).unwrap();
        DolaAnimator::with_runtime(rt)
    }

    // -----------------------------------------------------------------
    // DolaAnimator ラッパーの委譲契約
    // -----------------------------------------------------------------

    #[test]
    fn new_animator_has_empty_last_result() {
        // tick 未実行の新規 animator は changes/triggered ともに空
        let mut animator = DolaAnimator::new();
        let result = animator.last_result();
        assert!(
            result.changes.is_empty(),
            "new() must start with no changes"
        );
        assert!(
            result.triggered.is_empty(),
            "new() must start with no triggered results"
        );
    }

    #[test]
    fn default_animator_matches_new_empty_result() {
        // Default::default は new() に委譲されるため last_result も同様に空。
        let mut animator = DolaAnimator::default();
        let result = animator.last_result();
        assert!(
            result.changes.is_empty() && result.triggered.is_empty(),
            "default() must delegate to new() and have an empty result"
        );
    }

    #[test]
    fn with_runtime_preserves_supplied_runtime_state() {
        // with_runtime に渡したロード済みランタイムが animator 内部に保持され、
        // runtime() 経由で評価可能であること（購読済み変数が tick で変化する）。
        let animator = started_animator();
        let mut animator = animator;
        animator.tick(at_ms(500));
        assert!(
            !animator.last_result().changes.is_empty(),
            "with_runtime must retain the loaded/started runtime (opacity should change at t=500ms)"
        );
    }

    #[test]
    fn tick_updates_last_result_from_empty_to_changes() {
        let mut animator = started_animator();
        assert!(
            animator.last_result().changes.is_empty(),
            "before tick(): last_result must be empty"
        );

        animator.tick(at_ms(500));
        assert!(
            !animator.last_result().changes.is_empty(),
            "after tick(at_ms(500)): opacity change must be present"
        );
    }

    #[test]
    fn last_result_is_idempotent_across_repeated_reads() {
        // tick 後の last_result は次の tick まで何度読んでも同一（冪等）。
        let mut animator = started_animator();
        animator.tick(at_ms(500));

        let first_len = animator.last_result().changes.len();
        let second_len = animator.last_result().changes.len();
        let third_len = animator.last_result().changes.len();
        assert_eq!(
            first_len, second_len,
            "last_result() must be stable across repeated reads"
        );
        assert_eq!(
            second_len, third_len,
            "last_result() must remain idempotent"
        );
        assert!(
            first_len > 0,
            "midpoint tick must produce at least one change"
        );
    }

    #[test]
    fn tick_advancing_time_replaces_previous_result() {
        // last_result は最新 tick の差分へ置換される（累積ではない）。tick(at_ms(1000)) の後の
        // tick(at_ms(2000)) は値が 1.0 のままなので差分が空になる。
        // 観測値（probe）: start=0 → t=1000ms:[(0,1.0)] / t=2000ms:[]。
        let mut animator = started_animator();

        animator.tick(at_ms(1000));
        assert_eq!(
            animator.last_result().changes.len(),
            1,
            "tick(at_ms(1000)) must deliver the opacity end value once"
        );

        animator.tick(at_ms(2000));
        assert!(
            animator.last_result().changes.is_empty(),
            "tick(at_ms(2000)) settles at the same value: last_result is replaced by the latest (empty-diff) tick, not accumulated"
        );
    }

    #[test]
    fn repeated_tick_at_same_value_yields_empty_diff_after_first_delivery() {
        // 差分検出は前回配信値基準（subscription_manager::diff_and_update）。開始前時刻でも
        // 初回 tick は初期値 0.0 を 1 件報告し、同一時刻の再 tick は差分ゼロになる。
        // 観測値（probe）: start=1 → t=500ms:[(0,0.0)] / 同値再 tick:[]。
        let mut rt = loaded_runtime();
        rt.start("fade_in", at_ms(1000)).unwrap(); // 1.0 開始（0.5 はまだ開始前 ＝ 初期値 0.0）
        let mut animator = DolaAnimator::with_runtime(rt);

        animator.tick(at_ms(500));
        assert_eq!(
            animator.last_result().changes.len(),
            1,
            "first tick delivers the initial value (0.0) once, even before start_time"
        );

        animator.tick(at_ms(500)); // 同一時刻 → 同一値 → 前回配信と一致
        assert!(
            animator.last_result().changes.is_empty(),
            "re-ticking the same time yields no diff (value unchanged from last delivery)"
        );
    }

    #[test]
    fn runtime_accessor_returns_inner_runtime_reference() {
        let mut animator = started_animator();
        let inner: *const UpdateResult = animator.runtime().last_result();
        assert!(
            std::ptr::eq(inner, animator.last_result()),
            "runtime() must expose the same inner runtime backing last_result()"
        );
    }

    #[test]
    fn debug_format_reports_has_runtime_true() {
        let animator = DolaAnimator::new();
        let debug = format!("{animator:?}");
        assert!(
            debug.contains("DolaAnimator"),
            "Debug must include the type name: {debug}"
        );
        assert!(
            debug.contains("has_runtime") && debug.contains("true"),
            "Debug must report has_runtime: true: {debug}"
        );
    }

    // -----------------------------------------------------------------
    // tick_dola_animators System の配線（実 System を Schedule で駆動）
    // -----------------------------------------------------------------

    /// `tick_dola_animators` のみを実行する Schedule を構築する。
    fn tick_schedule() -> Schedule {
        let mut s = Schedule::default();
        s.add_systems(tick_dola_animators);
        s
    }

    #[test]
    fn tick_system_on_empty_world_is_noop() {
        // DolaAnimator エンティティゼロでも FrameTime さえあれば System は
        // パニックせず走る（Query が空でループ本体が実行されないだけ）。
        let mut world = World::new();
        world.insert_resource(FrameTime(at_ms(500)));

        let mut schedule = tick_schedule();
        schedule.run(&mut world); // パニックしないこと自体が契約
        assert_eq!(
            world.query::<&DolaAnimator>().iter(&world).count(),
            0,
            "empty world must remain empty after the tick system"
        );
    }

    #[test]
    fn tick_system_drives_all_animators_from_frame_time() {
        // 実 System が複数エンティティすべてを Res<FrameTime> の時刻で一括 tick する。
        let mut world = World::new();
        world.insert_resource(FrameTime(at_ms(500)));

        let e1 = world.spawn(started_animator()).id();
        let e2 = world.spawn(started_animator()).id();

        let mut schedule = tick_schedule();
        schedule.run(&mut world);

        for (label, e) in [("e1", e1), ("e2", e2)] {
            let mut animator = world.get_mut::<DolaAnimator>(e).unwrap();
            assert!(
                !animator.last_result().changes.is_empty(),
                "{label} must be ticked by the system at FrameTime(500ms)"
            );
        }
    }

    #[test]
    fn tick_system_uses_injected_frame_time_value() {
        // System が tick へ渡す時刻は Res<FrameTime>.0 そのもの。start=0 のフェードに FrameTime(500ms) を
        // 注入すると配信値がその時刻の補間値 0.5 になる。
        // 観測値（probe）: start=0 → t=500ms:[(0, Float(0.5))]。
        let mut world = World::new();
        world.insert_resource(FrameTime(at_ms(500)));
        let e = world.spawn(started_animator()).id();

        let mut schedule = tick_schedule();
        schedule.run(&mut world);

        let mut animator = world.get_mut::<DolaAnimator>(e).unwrap();
        let changes = &animator.last_result().changes;
        assert_eq!(changes.len(), 1, "one opacity change expected at t=500ms");
        let (var_id, value) = &changes[0];
        assert_eq!(*var_id, 0, "subscribed opacity has variable_id 0");
        match value {
            EvaluatedValue::Float(v) => assert!(
                (*v - 0.5).abs() < 1e-9,
                "FrameTime(500ms) must interpolate opacity to 0.5 (system forwards injected time), got {v}"
            ),
            other => panic!("expected Float opacity value, got {other:?}"),
        }
    }

    /// 子の起動が Never の競合で拒まれたトリガーを、進め役が `error!` 1 行（親・子・エラー）で
    /// 記録する（dola は `TriggerResult::Error` を返すだけ・記録は呼び手の境目）。
    #[test]
    fn trigger_error_is_logged() {
        let ramp = |variable: &str, duration: TimeSpan| StoryboardEntry {
            variable: Some(variable.into()),
            transition: Some(TransitionRef::Inline(TransitionDef {
                from: Some(TransitionValue::Scalar(0.0)),
                to: Some(TransitionValue::Scalar(1.0)),
                duration: Some(duration),
                ..Default::default()
            })),
            ..Default::default()
        };
        let var = || AnimationVariableDef::Float {
            initial: 0.0,
            min: None,
            max: None,
        };
        // blocker（Never）が x を握るあいだに、parent の発火で x を触る child を起こす
        let doc = DolaDocumentBuilder::new("1.0")
            .variable("x", var())
            .variable("y", var())
            .storyboard(
                "blocker",
                StoryboardBuilder::new()
                    .interruption_policy(InterruptionPolicy::Never)
                    .entry(ramp("x", ms(10_000)))
                    .build(),
            )
            .storyboard(
                "parent",
                StoryboardBuilder::new()
                    .entry(StoryboardEntry {
                        keyframe: Some("kf1".into()),
                        ..ramp("y", ms(1000))
                    })
                    .entry(StoryboardEntry {
                        trigger_storyboard: Some("child".into()),
                        at: Some(dola::KeyframeRef::Single("kf1".into())),
                        ..Default::default()
                    })
                    .build(),
            )
            .storyboard(
                "child",
                StoryboardBuilder::new().entry(ramp("x", ms(1000))).build(),
            )
            .build()
            .unwrap();
        let mut rt = DolaRuntime::new();
        rt.load_document(doc).unwrap();
        rt.start("blocker", at_ms(0)).unwrap();
        rt.start("parent", at_ms(0)).unwrap();

        let mut world = World::new();
        world.insert_resource(FrameTime(at_ms(1000)));
        world.spawn(DolaAnimator::with_runtime(rt));
        // 捕捉は今のスレッドだけを見るので、係を同じスレッドで 1 度回す
        let (ran, events) = log_capture_kit::capture(|| world.run_system_once(tick_dola_animators));
        ran.unwrap();

        let errors: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::ERROR)
            .collect();
        assert_eq!(errors.len(), 1, "error! がちょうど 1 件でない: {events:?}");
        assert_eq!(errors[0].field_str("parent"), Some("parent"), "{events:?}");
        assert_eq!(errors[0].field_str("child"), Some("child"), "{events:?}");
        assert!(
            errors[0]
                .field("error")
                .is_some_and(|e| e.contains("conflict")),
            "{events:?}"
        );
    }
}

#[cfg(test)]
#[path = "anim_wake_tests.rs"]
mod anim_wake_tests;

#[cfg(test)]
#[path = "direct_tests.rs"]
mod direct_tests;

#[cfg(test)]
#[path = "keyframe_tests.rs"]
mod keyframe_tests;
