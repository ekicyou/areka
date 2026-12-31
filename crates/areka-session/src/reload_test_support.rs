//! 読み直しのテストが分け合う小道具（`#[test]` を持たない）。

use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_placement::seat::SeatMapForTest as _;
use std::path::Path;
use std::sync::mpsc;

use areka_actor::reply_channel;
use areka_ghost::BasewareRoot;
use areka_runtime::skin_switch::{SkinSwitchInFlight, SkinSwitchStage};
use bevy_ecs::world::World;

use areka_interface::boot_context::BootContext;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use areka_interface::seat_current::{ConfigInputs, CurrentGhost};

/// 差し替えの相の終わりの知らせを、読み直しの窓口が受けるようにする。
pub fn receive_notices(world: &mut World) {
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
