//! 合成シェルの着せ替えの持ち越し: 控えた差のうち読み直したシェルで当てる分を選び、seriko へ借り口ごとに戻す。

use areka_emo_compose::BindSet;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_seriko::{BindResolver, DefaultBinds, DressCarry, DressNote, SerikoSink};
use bevy_ecs::world::World;
use dola::cue::ActorKey;
use tracing::{error, info, warn};

use crate::frame::resolve_frame_now;
use crate::session_hooks::SessionHooks;

/// スコープ 1 つの控え: 読み直しの前の既定との差と、着せ替えの名前の控え。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CarriedDress {
    carried: Vec<DressCarry>,
    notes: Vec<DressNote>,
}

impl CarriedDress {
    /// 今のシェルの既定 `defaults` と名前表 `resolver` で、`scope` の着せ替えを控える（差も控えも無ければ `None`）。
    pub(super) fn capture(
        sink: &SerikoSink,
        scope: u32,
        defaults: &DefaultBinds,
        resolver: &BindResolver,
    ) -> Option<Self> {
        let key = ActorKey::from(scope.to_string());
        let diff = |worn: BindSet| resolver.dress_diff(defaults, &key, &worn);
        let dress = Self {
            carried: sink.worn_binds(scope).map(diff).unwrap_or_default(),
            notes: sink.dress_notes(scope),
        };
        (dress != Self::default()).then_some(dress)
    }
}

/// 控えた着せ替えを、読み直したシェルで当てる分と落とす分に分けたもの。
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct DressRestore {
    apply: Vec<DressCarry>,
    /// 借り口か名前が無くなって戻せないもの（`warn!` で残す）。
    dropped: Vec<DressCarry>,
    notes: Vec<DressNote>,
}

/// `dress` を読み直したシェルの既定 `new_static` と名前表 `resolver` で分ける（純粋）。新しい既定のままで済む分は
/// どちらにも入れない。
pub(crate) fn decide_dress(
    scope: u32,
    dress: &CarriedDress,
    new_static: &DefaultBinds,
    resolver: &BindResolver,
) -> DressRestore {
    let key = ActorKey::from(scope.to_string());
    let defaults = new_static.for_scope(&key);
    let mut out = DressRestore {
        notes: dress.notes.clone(),
        ..DressRestore::default()
    };
    for carry in &dress.carried {
        match resolver.carried_key(new_static.lenders(), &key, carry) {
            Some(id) if defaults.contains(id) == carry.on => {}
            Some(_) => out.apply.push(carry.clone()),
            None => out.dropped.push(carry.clone()),
        }
    }
    out
}

/// 決めた着せ替えを置き場のゴーストの seriko へ戻す。初めの `Show` を着せ替えた姿にするため、面を出す合図
/// （[`super::replay`]）より前に呼ぶ。
pub(crate) fn restore_dress(world: &World, seat: GhostSeatId, dresses: Vec<(u32, DressRestore)>) {
    if dresses.is_empty() {
        return;
    }
    let Some(sink) = (SessionHooks::of(world).seriko_sink)(world, seat) else {
        warn!(
            event = "reload_shell_replay_unavailable",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "置き場のゴーストの seriko が無いので、読み直しの前の着せ替えを戻せない"
        );
        return;
    };
    let Some(frame_now) = resolve_frame_now(None, world) else {
        error!(
            event = "reload_shell_replay_no_frame_time",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "フレームの時刻が無いので、読み直しの前の着せ替えを戻せない"
        );
        return;
    };
    for (scope, dress) in dresses {
        for carry in &dress.apply {
            info!(
                event = "reload_shell_bind_restored",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                lender = carry.lender.as_ref().map(|key| key.lender.0.as_str()),
                side = carry.lender.as_ref().map(|key| key.lender.1),
                category = %carry.category,
                part = %carry.part,
                on = carry.on,
                "読み直しの前の着せ替えを出し直す"
            );
        }
        for carry in &dress.dropped {
            warn!(
                event = "reload_shell_bind_dropped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                lender = carry.lender.as_ref().map(|key| key.lender.0.as_str()),
                side = carry.lender.as_ref().map(|key| key.lender.1),
                category = %carry.category,
                part = %carry.part,
                on = carry.on,
                "読み直しの前の着せ替えの借り口か名前が読み直したシェルに無い——持ち越さない"
            );
        }
        let actor = ActorKey::from(scope.to_string());
        sink.send_dress_restore(actor, frame_now, dress.apply, dress.notes);
    }
}
