//! リンクの滞在の見張り: カーソルの居る窓の下のリンクを引き、止まったら `OnChoiceHover`・`OnAnchorHover` を送り、
//! ツールチップの番へ渡す。
//!
//! 止まりの決まりは [`plan_rest`] のもの。滞在はリンクの身元と、その場所の内容が消された回数で見分ける。

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use areka_emo_text::actor::ChoiceHitRow;
use areka_emo_text::state::SpanKind;
use areka_kanade::KanadeMsg;
use areka_kanade::change::ShioriMethod;
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut};
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker};
use bevy_ecs::prelude::*;
use tracing::debug;
use wintf::ecs::common::{CachedQuery, with_cached_query};
use wintf::ecs::pointer::PointerState;
use wintf::ecs::world::TickWaker;
use wintf::ecs::{WindowDragging, WindowHidden, find_owner_window};

use super::tooltip_turn::{self, LinkSeen};
use super::{press_arrived, window_origin};
use crate::balloon::balloon_link_under;
use crate::hover_region::{RestClock, RestPlan, RestSighting, plan_rest};
use crate::link_press::{LinkAt, PressedLink};
use crate::shell_box_handler::box_link_under;
use crate::{MouseWiring, window_runtime_wiring, window_seat};

/// カーソルの居る窓ごとの控え（鍵は窓の entity）。
#[derive(Resource, Default)]
struct LinkHovers(HashMap<Entity, Seen>);

struct Seen {
    /// 前に見た窓の中の位置。
    client: (i64, i64),
    /// `client` が変わった刻みと、ドラッグの間に写した画面の位置。
    screen: (i64, i64),
    stay: Option<LinkStay>,
}

struct LinkStay {
    link: PressedLink,
    /// その場所の内容が消された回数。
    clears: u64,
    /// カーソルが動いてこのリンクの上に居ることが分かったか。
    entered: bool,
    rest: RestClock,
}

/// 1 刻みぶんの、カーソルの居る窓 1 つの見え方。
pub(super) struct LinkSight {
    window: Entity,
    seat: GhostSeatId,
    client: (i64, i64),
    /// この刻みにどれかのボタンの押しが届いた。
    pressed: bool,
    link: Option<(LinkAt, u64)>,
}

impl LinkSight {
    /// 窓 `window` の中で、カーソルがリンクの上に居るか。
    pub(super) fn is_link_in(&self, window: Entity) -> bool {
        self.window == window && self.link.is_some()
    }
}

/// カーソルの居る窓ごとに、点の下のリンクを引く。
pub(super) fn look(world: &mut World) -> Vec<LinkSight> {
    thread_local! {
        static OWNERS: CachedQuery<Entity, With<PointerState>> = const { Cell::new(None) };
    }
    let owners: Vec<Entity> = with_cached_query(&OWNERS, world, |q, world| q.iter(world).collect());
    owners
        .into_iter()
        .filter_map(|owner| {
            let state = world.get::<PointerState>(owner)?;
            let window = find_owner_window(world, owner)?;
            let seat = window_seat(world, window)?;
            let link = if world.get::<BalloonWindowMarker>(window).is_some() {
                balloon_link_under(world, window, state)
            } else if world.get::<CharWindowMarker>(window).is_some() {
                box_link_under(world, window, state)
            } else {
                return None;
            };
            Some(LinkSight {
                window,
                seat,
                client: (state.client_point.x.into(), state.client_point.y.into()),
                pressed: press_arrived(state),
                link: link.and_then(|link| {
                    let runtime = window_runtime_wiring(world, window)?.runtime();
                    let clears = runtime
                        .try_borrow()
                        .ok()?
                        .state()
                        .clears_at(&link.key.place);
                    Some((link, clears))
                }),
            })
        })
        .collect()
}

/// カーソルが動いたかと、控えに残す画面の位置。`before` は前の刻みの控え。
///
/// 窓だけが動いたときも、遅れて届く `client` は変わる。このため画面の位置も比べる。
fn track(
    world: &World,
    before: &HashMap<Entity, Seen>,
    sight: &LinkSight,
    drag_ended: &HashSet<Entity>,
) -> (bool, (i64, i64)) {
    let window = sight.window;
    let origin = window_origin(world, window);
    let screen = (origin.0 + sight.client.0, origin.1 + sight.client.1);
    let Some(prev) = before.get(&window) else {
        let mut others = before
            .iter()
            .filter(|(w, _)| world.get::<WindowHidden>(**w).is_none())
            .peekable();
        let moved = others.peek().is_some() && others.all(|(_, seen)| seen.screen != screen);
        return (moved, screen);
    };
    let changed = prev.client != sight.client;
    // ドラッグは `client` を変えずに窓とカーソルを一緒に動かす。ほかの理由で窓が動いた間は、
    // `client` が古いままなので写さない。
    let dragged = world.get::<WindowDragging>(window).is_some() || drag_ended.contains(&window);
    let next = if changed || dragged {
        screen
    } else {
        prev.screen
    };
    (changed && prev.screen != screen, next)
}

/// 滞在とリンクのツールチップの番を 1 刻み進め、期限が来ていれば機会を始める。カーソルの居なくなった窓の控えは捨てる。
pub(super) fn step(world: &mut World, sights: Vec<LinkSight>, drag_ended: &HashSet<Entity>) {
    world.init_resource::<LinkHovers>();
    let mut before = std::mem::take(&mut world.resource_mut::<LinkHovers>().0);
    let mut seat_now: HashMap<GhostSeatId, u64> = HashMap::new();
    let tooltip_window = tooltip_turn::link_window(world);
    let mut tooltip_seen = None;
    let mut due = Vec::new();
    for sight in sights {
        let (moved, screen) = track(world, &before, &sight, drag_ended);
        let prev = before.get_mut(&sight.window).and_then(|p| p.stay.take());
        let stay = sight.link.map(|(link, clears)| {
            let mut stay = prev
                .filter(|s| s.link == link.key && s.clears == clears)
                .unwrap_or_else(|| LinkStay {
                    link: link.key,
                    clears,
                    entered: false,
                    rest: RestClock::default(),
                });
            stay.entered |= moved;
            let shut = world.get::<WindowHidden>(sight.window).is_some()
                || tooltip_turn::leaving(world, sight.seat);
            if !stay.entered {
                stay.rest.spent |= sight.pressed;
            } else if let Some(wiring) = in_seat_map_mut::<MouseWiring>(world, sight.seat) {
                let now_ms = *seat_now
                    .entry(sight.seat)
                    .or_insert_with(|| (wiring.now_ms)());
                let seen = RestSighting {
                    now_ms,
                    moved,
                    held: sight.pressed,
                    // 前のリンクを押した指が上がる前に出たリンクの 1 回は、使い切らずに残す。
                    closed: shut
                        || wiring.is_closed()
                        || (!stay.rest.spent && (wiring.buttons_held)()),
                };
                let (rest, plan) = plan_rest(stay.rest, true, seen, wiring.hover_ms);
                stay.rest = rest;
                match plan {
                    RestPlan::Idle => {}
                    RestPlan::Wait { due_ms } => {
                        TickWaker::new().wake_after(Duration::from_millis(due_ms - now_ms));
                    }
                    RestPlan::Due => {
                        stay.rest.spent = true;
                        due.push((sight.window, sight.client, stay.link.clone(), link.row));
                    }
                }
            }
            stay
        });
        if tooltip_window == Some(sight.window) {
            tooltip_seen = Some(LinkSeen {
                client: sight.client,
                pressed: sight.pressed,
                spent: stay.as_ref().is_some_and(|s| s.rest.spent),
            });
        }
        let seen = Seen {
            client: sight.client,
            screen,
            stay,
        };
        world
            .resource_mut::<LinkHovers>()
            .0
            .insert(sight.window, seen);
    }
    tooltip_turn::advance_link(world, tooltip_seen);
    for (window, client, link, row) in due {
        let references = link_references(&row);
        send_hover_event(world, &link, references.clone());
        tooltip_turn::link_opportunity(world, link.seat, window, client, &link, references);
    }
}

/// 記録に書くリンクの種類。
pub(super) fn kind_name(kind: SpanKind) -> &'static str {
    match kind {
        SpanKind::Choice => "choice",
        SpanKind::Anchor => "anchor",
    }
}

/// リンクの種類に合うイベントを送り、結果を残す。
fn send_hover_event(world: &World, link: &PressedLink, references: Vec<String>) {
    let event = match link.kind {
        SpanKind::Choice => "OnChoiceHover",
        SpanKind::Anchor => "OnAnchorHover",
    };
    let sent = send_event(world, link.seat, event, references);
    debug!(
        event = "link_hover_opportunity",
        seat = %link.seat,
        kind = kind_name(link.kind),
        id = link.id,
        sent = if sent { event } else { "" },
        reason = if sent { "" } else { "not_sent" },
        "リンクの上で止まった"
    );
}

/// イベントに載せる列: 題・ID・付随する引数（空の引数も残す）。
fn link_references(row: &ChoiceHitRow) -> Vec<String> {
    [&row.label, &row.id]
        .into_iter()
        .chain(&row.references)
        .cloned()
        .collect()
}

/// イベントを GET で送る。返り値は送れたか（kanade が止まっていれば偽）。
fn send_event(world: &World, seat: GhostSeatId, id: &str, references: Vec<String>) -> bool {
    let msg = KanadeMsg::RaiseEvent {
        id: id.to_owned(),
        references,
        method: ShioriMethod::Get,
        reply: None,
    };
    in_seat_map::<MouseWiring>(world, seat).is_some_and(|w| w.sender.send(msg).is_ok())
}

#[cfg(test)]
#[path = "link_hover_tests.rs"]
mod tests;
