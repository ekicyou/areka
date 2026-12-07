//! 排他の系の毎フレームの `QueryState` の作り直しを避ける持ち越しの口。

use std::cell::Cell;
use std::thread::LocalKey;

use bevy_ecs::prelude::*;
use bevy_ecs::query::{QueryData, QueryFilter};
use bevy_ecs::world::WorldId;

/// `thread_local!` に置く、World ごとの `QueryState` の持ち越し先。
pub type CachedQuery<D, F = ()> = Cell<Option<(WorldId, QueryState<D, F>)>>;

/// 持ち越した `QueryState` で `f` を呼ぶ（違う World のものなら組み直す）。
///
/// `fn(&mut World)` の排他の系は `world.query()` を毎回組むと Access のビット集合を毎フレーム確保するので、
/// 系の形（テストからの直の呼び出し）を変えずに状態だけ持ち越す。
pub fn with_cached_query<D, F, R>(
    key: &'static LocalKey<CachedQuery<D, F>>,
    world: &mut World,
    f: impl FnOnce(&mut QueryState<D, F>, &World) -> R,
) -> R
where
    D: QueryData + 'static,
    F: QueryFilter + 'static,
{
    let id = world.id();
    let mut state = match key.take() {
        Some((cached, state)) if cached == id => state,
        _ => world.query_filtered::<D, F>(),
    };
    let out = f(&mut state, world);
    key.set(Some((id, state)));
    out
}

#[cfg(test)]
#[path = "cached_query_tests.rs"]
mod cached_query_tests;
