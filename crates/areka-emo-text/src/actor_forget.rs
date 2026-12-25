//! actor の子: 1 つの actor を忘れる口と、作成待ちの印を置く口。

use areka_sakura::contract::ActorKey;
use bevy_ecs::world::World;
use tracing::debug;

use super::{ActorRender, TextLayerRuntime};
use crate::place::PlaceKey;

impl TextLayerRuntime {
    /// 窓を作っている途中の actor に印を置く（装着先の未解決を warn でなく debug で記録する）。
    pub fn expect_actor(&mut self, actor: ActorKey) {
        self.expected.insert(actor);
    }

    /// actor の装着先・解いた入力・描き手・溜めた文字・警告の覚え・作成待ちの印を消す。
    ///
    /// 表示対象を外した後（差し込み口が先に消えた後）に呼んでもよい。
    pub fn forget_actor(&mut self, world: &mut World, actor: &ActorKey) {
        let mine = |key: &PlaceKey| key.actor == *actor;
        let renders: Vec<_> = self.surfaces.keys().filter(|k| mine(k)).cloned().collect();
        for key in &renders {
            if let Some(render) = self.surfaces.remove(key)
                && let Some(render) = drop_if_slot_gone(world, actor, render)
            {
                render.discard(world);
            }
        }
        // 退役した描き手は actor を持たないので、差し込み口が消えたものを全部ここで捨てる（次の提示で外させない）。
        self.retired_renders = std::mem::take(&mut self.retired_renders)
            .into_iter()
            .filter_map(|render| drop_if_slot_gone(world, actor, render))
            .collect();
        self.forget_pictures(mine);
        self.routing.retain(|k, _| !mine(k));
        self.layout_input.retain(|k, _| !mine(k));
        self.resolve_inputs.retain(|k, _| !mine(k));
        self.unresolved_warned.retain(|k| !mine(k));
        self.choice_hover.retain(|k, _| !mine(k));
        self.choice_snapshot.retain(|k, _| !mine(k));
        self.box_sites.retain(|k, _| !mine(k));
        self.box_shell_size.retain(|k, _| !mine(k));
        self.box_revealed.remove(actor);
        self.box_cut_warned.retain(|k| !mine(k));
        self.collapsed_regions.retain(|k| !mine(k));
        self.scrolls.retain(|k, _| !mine(k));
        self.surface_failed.retain(|k, _| !mine(k));
        self.cursor_warn.forget(actor);
        self.balloon_background.remove(actor);
        self.inline_marker.remove(actor);
        self.inline_marker_changed.remove(actor);
        self.balloon_label.remove(actor);
        self.hidden_boxes.remove(actor);
        self.shown_boxes.remove(actor);
        self.balloon_markers.remove(actor);
        self.box_markers.remove(actor);
        self.expected.remove(actor);
        self.state.forget_actor(actor);
        debug!(actor = %actor, renders = renders.len(), "actor を忘れた（文字・装着先・描き手・警告の覚え）");
    }

    /// `gone` の場所の絵の取っ手を外す（装置の替わり・actor を忘れる・箱の定義の入れ替えだけが呼ぶ）。
    ///
    /// 退役した描き手が写しを持っていても残らないよう、字の絵の覚えと絵の控えはここで捨てる。矢印の絵は
    /// 取っ手を外すだけでよい: 退役した印の面はもう描かず、次の提示の頭で写しごと捨てられる。
    pub(super) fn forget_pictures(&mut self, gone: impl Fn(&PlaceKey) -> bool) {
        self.place_pictures.retain(|place, pictures| {
            let gone = gone(place);
            if gone {
                pictures.layer.fail();
            }
            !gone
        });
    }
}

/// 差し込み口が表示対象と一緒に消えた描き手なら印の面だけ消して捨て、そうでなければ返す。
fn drop_if_slot_gone(
    world: &mut World,
    actor: &ActorKey,
    render: ActorRender,
) -> Option<ActorRender> {
    match render.surface.slot_owner() {
        Some(slot) if world.get_entity(slot).is_err() => {
            if let Some(markers) = render.markers {
                markers.despawn(world);
            }
            debug!(actor = %actor, ?slot, "差し込み口は表示対象と一緒に消えた——描き手だけ捨てる");
            None
        }
        _ => Some(render),
    }
}
