//! 読み直しのテストが分け合う小道具（`#[test]` を持たない）。

use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadStage, ReloadTarget};
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_interface::switch_in_flight::SwitchStage;
use areka_placement::seat::SeatMapForTest as _;
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use areka_actor::reply_channel;
use areka_ghost::BasewareRoot;
use areka_kanade::KanadeMsg;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::skin_switch::{SkinSwitchInFlight, SkinSwitchStage};
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;

use super::{ReloadRequest, register};
use crate::ghost_seats_test_support::seat_for_test;
use crate::ghost_session::GhostSession;
use areka_interface::boot_context::BootContext;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use areka_interface::seat_current::{ConfigInputs, CurrentGhost};

/// 起動の文脈・置き場のゴースト（kanade の送出端だけ）・窓口の登録をそろえた World。
pub struct Rig {
    pub world: World,
    /// kanade の代わり（置き場のゴーストの送出端の受信端）。
    pub kanade: Receiver<KanadeMsg>,
    /// 記録に出るゴースト名（ルートフォルダの絶対パス）。
    pub ghost: String,
    _held: Box<dyn Any>,
}

impl Rig {
    /// `root` を根にして組む。`held` は World の後に落とす預かり物（一時フォルダなど）。
    pub fn new(root: &Path, held: Box<dyn Any>) -> Self {
        let base = BasewareRoot::new(root.to_path_buf());
        let mut world = World::new();
        world.init_resource::<Schedules>();
        world.insert_resource(boot_context(root, &base));
        let (tx, kanade) = mpsc::channel();
        seat_for_test(
            &mut world,
            GhostSession::for_test(Some(tx), base.ghost_dir("A")),
        );
        register(&mut world);
        let ghost = std::path::absolute(base.ghost_dir("A"))
            .unwrap()
            .display()
            .to_string();
        Self {
            world,
            kanade,
            ghost,
            _held: held,
        }
    }
}

/// MCP から来た読み直しの要求。
pub fn mcp(target: ReloadTarget) -> ReloadRequest {
    ReloadRequest {
        target,
        origin: ReloadOrigin::Mcp,
        notes: DescriptNotes::default(),
    }
}

/// 別の読み直しの最中の印を直に置く。
pub fn plant_reload(world: &mut World) {
    world.put_first_seat_map(ReloadInFlight {
        target: ReloadTarget::Shell,
        origin: ReloadOrigin::Script,
        ghost: "planted".to_owned(),
        stage: ReloadStage::Switching {
            reserved: PathBuf::from("planted"),
        },
    });
}

/// 他人のゴーストの切替の予約を直に置く。
pub fn plant_ghost_switch(world: &mut World) {
    world.put_first_seat_map(crate::session_end::test_support::reservation(
        SwitchStage::SendOff,
    ));
}

/// 差し替えの相の終わりの知らせを、読み直しの窓口が受けるようにする。
#[cfg(test)]
pub(crate) fn receive_notices(world: &mut World) {
    crate::session_notices::register_notice_receiver(world);
}

/// 起動の文脈（今のゴースト `A`・今のバルーン `kaku`・置き場は `temp` の下）。
pub fn boot_context(temp: &Path, root: &BasewareRoot) -> BootContext {
    boot_context_named(temp, root, "A", "kaku")
}

/// 起動の文脈（今のゴースト `ghost`・今のバルーン `balloon`・置き場は `temp` の下）。
pub fn boot_context_named(
    temp: &Path,
    root: &BasewareRoot,
    ghost: &str,
    balloon: &str,
) -> BootContext {
    BootContext {
        roots: areka_ghost::BasewareRoots::single(root.dir().to_path_buf()),
        roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
        app_profile_dir: temp.join("profile"),
        helper_dir: temp.join("helper"),
        argv_session: false,
        modules: areka_interface::boot_context::ModulePolicy::Load,
        startup: CurrentGhost {
            cfg: ConfigInputs {
                ghost_root: root.ghost_dir(ghost),
                balloon_root: root.balloon_dir(balloon),
            },
            ghost: GhostDecision {
                route: GhostRoute::Default,
                dir: root.ghost_dir(ghost),
                folder: Some(ghost.to_owned()),
            },
            balloon: BalloonDecision {
                route: BalloonRoute::Default,
                dir: root.balloon_dir(balloon),
                folder: Some(balloon.to_owned()),
            },
        },
    }
}

/// 他人のシェル／バルーンの切替の予約を直に置く（利用者の `\![change,shell,…]` の代わり）。
pub fn plant_skin_switch(world: &mut World, kind: SkinKind, dir: &Path) {
    world.put_first_seat_map(SkinSwitchInFlight {
        kind,
        target: SkinCandidate {
            dir: dir.to_path_buf(),
            folder: "planted".to_owned(),
            name: None,
            hidden: false,
            shared: false,
        },
        stage: SkinSwitchStage::Waiting {
            gap: Some(reply_channel().1),
            gap_result: None,
            build: mpsc::channel().1,
            built: None,
        },
    });
}
