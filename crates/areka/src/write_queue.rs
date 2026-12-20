//! 名前で書く仕事を積んだ順に 1 本のスレッドで行う共有の書きの列（MCP の `set_property` と設定の窓が使う）。

use std::sync::mpsc;

use bevy_ecs::world::World;

pub(crate) type Job = Box<dyn FnOnce() + Send>;

/// 書きの列（World の NonSend・最初の積み込みで起こす）。
pub(crate) struct WriteQueue(mpsc::Sender<(areka_actor::CarriedLog, Job)>);

/// 書きの列へ 1 件積む（無ければ起こす）。起こせない・積めないときは error! を 1 件残して Err。
pub(crate) fn push(world: &mut World, job: Job) -> Result<(), ()> {
    let carried = (areka_actor::CarriedLog::here(), job);
    let tx = match world.get_non_send::<WriteQueue>() {
        Some(queue) => queue.0.clone(),
        None => {
            let (tx, rx) = mpsc::channel::<(areka_actor::CarriedLog, Job)>();
            let spawned = std::thread::Builder::new()
                .name("areka-write-queue".to_owned())
                .spawn(move || {
                    for (log, job) in rx {
                        let _log = log.enter();
                        // panic した仕事の結果の送り手は落ち、受け手の側が error! で答える。
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    }
                });
            if let Err(e) = spawned {
                tracing::error!(
                    event = "write_queue_failed",
                    reason = "spawn",
                    detail = %e,
                    "[write_queue] 書きの列のスレッドを起こせない"
                );
                return Err(());
            }
            world.insert_non_send(WriteQueue(tx.clone()));
            tx
        }
    };
    if tx.send(carried).is_err() {
        tracing::error!(
            event = "write_queue_failed",
            reason = "gone",
            "[write_queue] 書きの列のスレッドが居ないので積めない"
        );
        close(world);
        return Err(());
    }
    Ok(())
}

/// 書きの列を外す。スレッドは今の仕事を終えてから抜け、ここでは待たない。
pub(crate) fn close(world: &mut World) {
    world.remove_non_send::<WriteQueue>();
}

#[cfg(test)]
#[path = "write_queue_tests.rs"]
mod write_queue_tests;
