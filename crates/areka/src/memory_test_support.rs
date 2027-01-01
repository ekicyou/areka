//! テストが記憶を読み書きし、今の決め方を書き換える支え。

use std::path::Path;

use areka_interface::seat_current::{BalloonRoute, GhostRoute};
use areka_session::ghost_seats_test_support::ghost_for_test;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistScope, ScopeRoots, SylphyaPublisher, load_scope};
use bevy_ecs::prelude::World;

/// アプリの記憶に最後のゴーストを書く。
pub(crate) fn save_scope(app_dir: &Path, ghost_folder: &str) {
    assert_eq!(
        areka_sylphya::save_scope(
            PersistScope::App,
            &ScopeRoots {
                app: Some(app_dir.to_path_buf()),
                ..ScopeRoots::default()
            },
            &fs_backend(),
            vec![(PersistKey::LastGhost, ghost_folder.to_owned())],
        ),
        areka_sylphya::PersistOutcome::Saved,
        "記憶を書けない: {}",
        app_dir.display()
    );
}

/// 保存の口から 1 つの key を読み返す。
pub(crate) fn read_back(
    app: &Path,
    ghost: &Path,
    scope: PersistScope,
    key: PersistKey,
) -> Option<String> {
    let roots = ScopeRoots {
        app: Some(app.to_path_buf()),
        ghost: Some(ghost.to_path_buf()),
        ..ScopeRoots::default()
    };
    load_scope(scope, &roots, &fs_backend())
        .into_iter()
        .find_map(|(k, v)| (k == key).then_some(v))
}

/// 動いているゴーストの記憶の書き手。
pub(crate) fn publisher_of(world: &World) -> SylphyaPublisher {
    ghost_for_test(&world)
        .and_then(|s| s.runtime())
        .expect("ゴーストの実行系が起きている")
        .sylphya_publisher()
        .clone()
}

/// 今のゴースト・バルーンの決め方を書き換える（argv で決まった側は最後に使ったものを書かない）。
pub(crate) fn routes(world: &mut World, ghost: GhostRoute, balloon: BalloonRoute) {
    let mut current =
        areka_session::ghost_seats_test_support::current_for_test_mut(world).expect("席の決め");
    current.0.ghost.route = ghost;
    current.0.balloon.route = balloon;
}
