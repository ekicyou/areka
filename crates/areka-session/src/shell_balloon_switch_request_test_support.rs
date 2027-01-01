//! 切替の要求のテストが分け合う小道具（`#[test]` を持たない）。

use std::any::Any;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use areka_emo_compose::BindSet;
use areka_ghost::BasewareRoot;
use areka_interface::skin::SkinKind;
use areka_kanade::{GapRaise, KanadeMsg};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::frame::shared_test_support::wiring;
use areka_runtime::skin_switch::SkinSwitchInFlight;
use areka_seriko::{
    BindResolver, MockSurfaceOutput, SerikoLoopConfig, SerikoSink, SurfaceResolver, spawn_seriko,
};
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;

use super::{SkinOrigin, SkinRequest, SkinSpec};
use crate::descript_file_test_support::write_descript;
use crate::ghost_seats_pair_test_support::spawn_seat_windows_for_test;
use crate::ghost_seats_test_support::seat_for_test;
use crate::ghost_session::GhostSession;
use crate::reload::test_support::boot_context;

/// 根のフォルダと、文脈・置き場・結線をそろえた World（今のゴーストは `A`・今のバルーンは `kaku`）。
pub struct Rig {
    pub world: World,
    /// kanade の代わり（置き場のゴーストの送出端の受信端）。
    pub kanade: Receiver<KanadeMsg>,
    pub root: BasewareRoot,
    _held: Box<dyn Any>,
}

impl Rig {
    /// `dir` を根にして組む。`held` は World の後に落とす預かり物（一時フォルダなど）。
    pub fn new(dir: &Path, held: Box<dyn Any>) -> Self {
        let root = BasewareRoot::new(dir.to_path_buf());
        let shell = root.ghost_dir("A").join("shell");
        write_descript(&shell.join("master"), "name,通常");
        write_descript(&shell.join("summer"), "name,夏服");
        write_descript(&root.balloon_dir("kaku"), "name,かくかく");
        write_descript(&root.balloon_dir("fluffy"), "name,ふわふわ");

        let mut world = World::new();
        world.init_resource::<Schedules>();
        world.insert_resource(boot_context(dir, &root));
        let (tx, kanade) = mpsc::channel();
        seat_for_test(&mut world, session(&root, Some(tx), true));
        world.put_first_seat_map(wiring().1);
        spawn_seat_windows_for_test(&mut world, GhostSeatId::FIRST, &[0, 1], "A");
        Self {
            world,
            kanade,
            root,
            _held: held,
        }
    }
}

/// テスト用の seriko の送り手（空の定義・ループ無し・出力は観測用の器）。
fn test_seriko_sink() -> SerikoSink {
    spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        areka_seriko::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    )
    .0
}

/// 置き場のゴースト（kanade の送出端と seriko の送り手を持つかを選ぶ）。
pub(crate) fn session(
    root: &BasewareRoot,
    kanade: Option<mpsc::Sender<KanadeMsg>>,
    seriko: bool,
) -> GhostSession {
    let s = GhostSession::for_test(kanade, root.ghost_dir("A"));
    if seriko {
        s.with_seriko_sink(test_seriko_sink())
    } else {
        s
    }
}

/// 切替の要求を組む。
pub fn req(kind: SkinKind, target: SkinSpec, origin: SkinOrigin) -> SkinRequest {
    SkinRequest {
        kind,
        target,
        origin,
    }
}

/// `name` で名指す切替先。
pub fn name(s: &str) -> SkinSpec {
    SkinSpec::Name(s.to_owned())
}

/// フォルダ名で名指す切替先。
#[cfg(test)]
pub(crate) fn folder(s: &str) -> SkinSpec {
    SkinSpec::Folder(s.to_owned())
}

/// 印を付けない台本からの要求。
pub const PLAIN: SkinOrigin = SkinOrigin::Script { raise_event: false };

/// kanade に届いた便り（待ちの依頼は印、それ以外は `None`）。
pub fn sent(rx: &Receiver<KanadeMsg>) -> Vec<Option<Option<GapRaise>>> {
    rx.try_iter()
        .map(|m| match m {
            KanadeMsg::AwaitTalkGap { raise, .. } => Some(raise),
            _ => None,
        })
        .collect()
}

/// 絶対パスの文字列。
pub fn absolute(path: &Path) -> String {
    std::path::absolute(path)
        .expect("絶対パスにする")
        .display()
        .to_string()
}

/// 進行中の印の切替先のフォルダ名。
pub fn marker_folder(world: &World) -> Option<String> {
    world
        .first_seat_map::<SkinSwitchInFlight>()
        .map(|m| m.target.folder.clone())
}
