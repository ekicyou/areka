//! 単一スレッドで回すスケジュールの一覧のテスト。
//!
//! bevy 0.19 には実行器を読む公開の口が無いので、係が走ったスレッドを記録して確かめるほか、
//! 一覧の中身と、`EcsWorld::new` の本文が一覧から
//! `set_executor` を回していること（本文を読む構造の検査・`tick_diag_tests.rs` と同じやり方）を固定する。

use super::*;

fn all_in_run_order() -> [InternedScheduleLabel; 13] {
    [
        Input.intern(),
        Update.intern(),
        PreLayout.intern(),
        Layout.intern(),
        PostLayout.intern(),
        UISetup.intern(),
        GraphicsSetup.intern(),
        Draw.intern(),
        PreRenderSurface.intern(),
        RenderSurface.intern(),
        Composition.intern(),
        CommitComposition.intern(),
        FrameFinalize.intern(),
    ]
}

/// 一覧は 13 本すべてで、`try_tick_world` が回す順と同じ並び。
#[test]
fn single_threaded_schedules_are_all_thirteen_in_run_order() {
    assert_eq!(single_threaded_schedules(), all_in_run_order());
}

/// 一覧のスケジュールは全部 `EcsWorld::new` が入れている（一覧が空振りしない）。
#[test]
fn every_single_threaded_schedule_is_registered() {
    let ecs = EcsWorld::new();
    let schedules = ecs.world().resource::<Schedules>();
    for label in single_threaded_schedules() {
        assert!(schedules.contains(label), "{label:?} が登録されていない");
    }
}

/// `EcsWorld::new` は `set_executor` を一覧からの 1 か所でだけ呼ぶ（個別の呼び出しへ戻らない）。
#[test]
fn ecs_world_new_sets_executor_only_from_the_list() {
    let src = include_str!("mod.rs");
    let at = src
        .find("pub fn new() -> Self")
        .expect("mod.rs に EcsWorld::new が無い");
    let rest = &src[at..];
    let end = rest[1..]
        .find("pub fn ")
        .expect("EcsWorld::new の後ろに次の関数が無い");
    let body = &rest[..end];

    assert_eq!(
        body.matches("set_executor(").count(),
        1,
        "set_executor は一覧から回す 1 か所だけに在るべき"
    );
    let list = body
        .find("in single_threaded_schedules()")
        .expect("EcsWorld::new が一覧を回していない");
    let set = body.find("set_executor(").unwrap();
    assert!(list < set, "set_executor は一覧の繰り返しの中に在るべき");
}

#[derive(Resource, Clone, Default)]
struct ObservedThreads(
    std::sync::Arc<std::sync::Mutex<Vec<(InternedScheduleLabel, std::thread::ThreadId)>>>,
);

/// `try_tick_world` 1 回で、13 本の係はすべて呼び出し元のスレッドで走る。
#[test]
fn every_schedule_runs_on_the_calling_thread() {
    let labels = all_in_run_order();
    let mut ecs = EcsWorld::new();
    let sink = ObservedThreads::default();
    ecs.world_mut().insert_resource(sink.clone());
    for label in labels {
        ecs.add_systems(label, move |out: Res<ObservedThreads>| {
            out.0
                .lock()
                .expect("観測バッファの毒化なし")
                .push((label, std::thread::current().id()));
        });
    }

    assert!(ecs.try_tick_world());

    let caller = std::thread::current().id();
    let observed = sink.0.lock().expect("観測バッファの毒化なし").clone();
    let ran: Vec<_> = observed.iter().map(|(label, _)| *label).collect();
    assert_eq!(ran, labels, "13 本が 1 度ずつ回る順に走る");
    for (label, thread) in &observed {
        assert_eq!(
            *thread, caller,
            "{label:?} が呼び出し元以外のスレッドで走った"
        );
    }
}
