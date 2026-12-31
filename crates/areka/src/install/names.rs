//! 置換語 `%lastghostname`・`%lastobjectname` の値。
//!
//! 値はプロセスで 1 つ（[`LastNameWords`]・入れるまでは World に無い）。書庫を 1 本入れ終えたら
//! [`update`] が値を更新して今のゴーストの記憶の書き手へ載せる。ゴーストを起こすたびの載せ直しは
//! areka-session が行う（記憶の置き場は起こすたびに新しくなる）。台詞の開始で凍結する表は語彙表を
//! 見ないので、載せた値はそのまま置き換えに使われる。値の無い語は載せない（まだ入れていなければ
//! 置き換えない）。

use areka_ghost::GhostRuntime;
use areka_ghost::sylphya_wiring::ghost_asker_id;
use areka_interface::last_name_words::LastNameWords;
use areka_interface::seat_ghost::seat_ghost;
use areka_sylphya::{AskerId, SylphyaPublisher};
use bevy_ecs::world::World;

/// 書庫を 1 本入れ終えた: `%lastobjectname` を `object` に、`%lastghostname` を
/// `ghost`（`ghost` なら入れたゴースト・`shell`／`supplement` なら宛先のゴーストの名前）にして、今の
/// ゴーストの記憶の書き手へ載せる。`ghost` が None（バルーンだけ）なら `%lastghostname` は前の値のまま。
/// 反映は待たない（呼び手が書き手の柵を掛ける）。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_25lastghostname:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_25lastobjectname:1
pub(crate) fn update(world: &mut World, object: String, ghost: Option<String>) {
    let mut names = world
        .get_resource::<LastNameWords>()
        .cloned()
        .unwrap_or_default();
    names.object = Some(object);
    if ghost.is_some() {
        names.ghost = ghost;
    }
    let published = current_runtime(world).map(|runtime| {
        let asker = ghost_asker_id(&runtime.mount().shiori.dir);
        publish(runtime.sylphya_publisher(), asker, &names);
    });
    tracing::info!(
        event = "install_names_updated",
        ghost = names.ghost.as_deref(),
        object = names.object.as_deref(),
        published = published.is_some(),
        "[install] 置換語 %lastghostname・%lastobjectname の値を替えました（published=false は今のゴーストが居ない）"
    );
    world.insert_resource(names);
}

/// 注文の席のゴーストの実行系（そのゴーストの記憶の書き手を持つ）。居なければ None。
pub(super) fn current_runtime(world: &World) -> Option<&GhostRuntime> {
    seat_ghost(world, super::order_seat::order_seat(world)?)?.runtime()
}

/// 値の在る語だけを載せる（どちらも無ければ投函しない）。
fn publish(publisher: &SylphyaPublisher, asker: AskerId, names: &LastNameWords) {
    let flat = names.flat();
    if !flat.is_empty() {
        publisher.publish_static(asker, flat, Vec::new());
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
