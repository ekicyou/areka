//! 台本の指令の、元になる受け口の列。

use std::sync::{Mutex, PoisonError};

use areka_ghost::sink::{BootCueSink, BootKey};
use bevy_ecs::prelude::Resource;

/// 元になる受け口の列（機能が 1 つずつ登録する）。
#[derive(Resource, Default)]
pub struct ScriptCueSinks {
    // `BootCueSink` は `Sync` でないので、資源にするために包む。
    prototypes: Mutex<Vec<Box<dyn BootCueSink>>>,
}

impl ScriptCueSinks {
    /// 元になる受け口を列の後ろへ足す。
    pub fn register(&mut self, prototype: Box<dyn BootCueSink>) {
        self.prototypes
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .push(prototype);
    }

    /// 起動 1 回ぶんの受け口。登録の順に `clone_box` し、`bind_boot` を呼んだ物を返す。
    pub fn for_boot(&self, boot: BootKey) -> Vec<Box<dyn BootCueSink>> {
        self.prototypes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|prototype| {
                let mut sink = prototype.clone_box();
                sink.bind_boot(boot);
                sink
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "cue_sinks_tests.rs"]
mod tests;
