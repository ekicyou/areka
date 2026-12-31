//! 席に居るゴーストの値（実行系・kanade と seriko の送り手・ゴーストの根）。

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use areka_ghost::GhostRuntime;
#[cfg(any(test, feature = "test-support"))]
use areka_ghost::dispatcher::DispatcherMsg;
use areka_ghost::sink::BootKey;
use areka_kanade::KanadeMsg;
use areka_parsers::package::GhostNames;
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut};
use areka_seriko::SerikoSink;
use areka_sylphya::SylphyaPublisher;
use bevy_ecs::world::World;

/// 席に居るゴーストの値。席に据えている間は席の表 `GhostSeatMap<SeatGhost>` に在る。
///
/// **落としても実行系は降りない。** 降ろす側が [`SeatGhost::into_parts`] か
/// [`SeatGhost::split_runtime`] で実行系を取り出して終わらせる。
pub struct SeatGhost {
    runtime: Option<(GhostRuntime, BootKey)>,
    /// 実行系から毎回引かずに持つのは、テストが実行系を起こさずに送出端だけを差せるようにするため。
    kanade: Option<Sender<KanadeMsg>>,
    seriko: Option<SerikoSink>,
    ghost_dir: PathBuf,
    #[cfg(any(test, feature = "test-support"))]
    memory_publisher_for_test: Option<SylphyaPublisher>,
}

/// [`SeatGhost::into_parts`] が分けた 4 つの値。
pub struct SeatGhostParts {
    /// 実行系と、その起動の鍵。
    pub runtime: Option<(GhostRuntime, BootKey)>,
    /// kanade への送出端の写し。
    pub kanade: Option<Sender<KanadeMsg>>,
    /// seriko の送り手の複製（残すと seriko の join が戻らない）。
    pub seriko: Option<SerikoSink>,
    /// ゴーストの根。
    pub ghost_dir: PathBuf,
}

impl SeatGhost {
    /// 起こしたゴーストの値を組む（kanade の送出端は実行系から写す）。
    pub fn new(
        runtime: Option<(GhostRuntime, BootKey)>,
        seriko: Option<SerikoSink>,
        ghost_dir: PathBuf,
    ) -> Self {
        Self {
            kanade: runtime.as_ref().map(|(r, _)| r.kanade().clone()),
            runtime,
            seriko,
            ghost_dir,
            #[cfg(any(test, feature = "test-support"))]
            memory_publisher_for_test: None,
        }
    }

    /// ゴーストの実行系。無ければ `None`。
    pub fn runtime(&self) -> Option<&GhostRuntime> {
        self.runtime.as_ref().map(|(runtime, _)| runtime)
    }

    /// 今の実行系の起動の鍵。実行系が無ければ `None`。
    pub fn boot(&self) -> Option<BootKey> {
        self.runtime.as_ref().map(|&(_, boot)| boot)
    }

    /// kanade への送出端。実行系が無ければ `None`。
    pub fn kanade(&self) -> Option<&Sender<KanadeMsg>> {
        self.kanade.as_ref()
    }

    /// seriko の送り手の複製（シェル・バルーンの差し替えを頼む）。結線ありの起動でなければ `None`。
    pub fn seriko(&self) -> Option<&SerikoSink> {
        self.seriko.as_ref()
    }

    /// ゴーストの根（実行系が無くても起動に渡した根を返す）。
    pub fn ghost_dir(&self) -> &Path {
        &self.ghost_dir
    }

    /// ゴーストの名前情報（descript の `name`・`sakura.name` ほか）。実行系が無ければ `None`。
    pub fn names(&self) -> Option<&GhostNames> {
        self.runtime().map(|r| &r.mount().names)
    }

    /// Reference のゴーストの名前: descript の `name`、無ければフォルダ名（`name` が空の文字なら空のまま）。
    pub fn ref_name(&self) -> String {
        self.names()
            .and_then(|names| names.name.clone())
            .unwrap_or_else(|| {
                self.ghost_dir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
    }

    /// 実行系の記憶の書き手（差し替えの後始末が `LastShell`／`LastBalloon` を投函する）。
    /// 実行系が無ければ `None`。
    pub fn memory_publisher(&self) -> Option<&SylphyaPublisher> {
        #[cfg(any(test, feature = "test-support"))]
        if let Some(publisher) = &self.memory_publisher_for_test {
            return Some(publisher);
        }
        self.runtime().map(GhostRuntime::sylphya_publisher)
    }

    /// 今のシェルのフォルダ（実行系のマウント）。実行系が無ければ `None`。
    pub fn current_shell_dir(&self) -> Option<&Path> {
        self.runtime().map(|r| r.mount().shell.dir.as_path())
    }

    /// 今のシェルのフォルダ名（実行系のマウントの末尾）。実行系が無ければ `None`。
    pub fn current_shell_folder(&self) -> Option<String> {
        let name = self.current_shell_dir()?.file_name()?;
        Some(name.to_string_lossy().into_owned())
    }

    /// 今のシェルのフォルダとシェルの層の記憶の置き場を書き換える（実行系へ委ねる）。実行系が無ければ偽。
    pub fn set_shell_dir(&mut self, dir: PathBuf, memory_root: PathBuf) -> bool {
        let Some((runtime, _)) = self.runtime.as_mut() else {
            return false;
        };
        runtime.set_shell_dir(dir, memory_root);
        true
    }

    /// sylphya のバルーンの層を付け替える（実行系へ委ねる）。実行系が無ければ偽。
    pub fn set_balloon_dir(&self, dir: &Path) -> bool {
        let Some(runtime) = self.runtime() else {
            return false;
        };
        runtime.set_balloon_dir(dir);
        true
    }

    /// ゴーストの名前を替える（実行系へ委ねる）。実行系が無ければ偽。
    pub fn set_names(&mut self, names: GhostNames) -> bool {
        let Some((runtime, _)) = self.runtime.as_mut() else {
            return false;
        };
        runtime.set_names(names);
        true
    }

    /// 実行系だけを外し、kanade の送出端も落とす（seriko の送り手は残る）。実行系が無ければ `None`。
    pub fn split_runtime(&mut self) -> Option<GhostRuntime> {
        self.kanade = None;
        self.runtime.take().map(|(runtime, _)| runtime)
    }

    /// 新しい実行系を付け、kanade の送出端を写す。付いていた実行系は降ろさずに落ちるので、
    /// 先に [`SeatGhost::split_runtime`] で外しておくこと。
    pub fn attach_runtime(&mut self, runtime: GhostRuntime, boot: BootKey) {
        self.kanade = Some(runtime.kanade().clone());
        self.runtime = Some((runtime, boot));
    }

    /// 降ろす手順のために、4 つの値へ分ける。
    pub fn into_parts(self) -> SeatGhostParts {
        SeatGhostParts {
            runtime: self.runtime,
            kanade: self.kanade,
            seriko: self.seriko,
            ghost_dir: self.ghost_dir,
        }
    }
}

/// 席のゴースト（席にゴーストが居なければ `None`）。
pub fn seat_ghost(world: &World, seat: GhostSeatId) -> Option<&SeatGhost> {
    in_seat_map(world, seat)
}

/// 席のゴーストを書き換える口（席にゴーストが居なければ `None`）。
pub fn seat_ghost_mut(world: &mut World, seat: GhostSeatId) -> Option<&mut SeatGhost> {
    in_seat_map_mut(world, seat)
}

/// 席の kanade への送出端（席にゴーストか実行系が無ければ `None`）。
pub fn seat_kanade(world: &World, seat: GhostSeatId) -> Option<&Sender<KanadeMsg>> {
    seat_ghost(world, seat)?.kanade()
}

/// 席の seriko の送り手（席にゴーストが居ないか、結線ありの起動でなければ `None`）。
pub fn seat_seriko(world: &World, seat: GhostSeatId) -> Option<&SerikoSink> {
    seat_ghost(world, seat)?.seriko()
}

/// 席の Reference のゴーストの名前（[`SeatGhost::ref_name`]・席にゴーストが居なければ空）。
pub fn seat_ref_name(world: &World, seat: GhostSeatId) -> String {
    seat_ghost(world, seat).map_or_else(String::new, SeatGhost::ref_name)
}

#[cfg(any(test, feature = "test-support"))]
impl SeatGhost {
    /// 実行系を持たない値（テスト用）: kanade への送出端と根だけを持つ。
    pub fn for_test(kanade: Option<Sender<KanadeMsg>>, ghost_dir: PathBuf) -> Self {
        Self {
            kanade,
            ..Self::new(None, None, ghost_dir)
        }
    }

    /// seriko の送り手を持たせる（テスト用）。
    pub fn with_seriko(self, seriko: SerikoSink) -> Self {
        Self {
            seriko: Some(seriko),
            ..self
        }
    }

    /// 台詞を進める Tick の注入口（テスト用・時計を止めて起こした実行系の dispatcher）。
    /// 実行系が無ければ `None`。
    pub fn dispatcher(&self) -> Option<&Sender<DispatcherMsg>> {
        self.runtime().map(GhostRuntime::dispatcher)
    }

    /// 記憶の書き手を差し替える（テスト用・実行系を起こさずに記憶の書き込みを観測する）。
    pub fn with_memory_publisher(self, publisher: SylphyaPublisher) -> Self {
        Self {
            memory_publisher_for_test: Some(publisher),
            ..self
        }
    }
}

#[cfg(test)]
#[path = "seat_ghost_tests.rs"]
mod tests;
