//! 毎 tick の窓の見張りの系。
//!
//! キャラ窓ごとに出入り（`OnMouseEnter`／`Leave`／`EnterAll`／`LeaveAll`）とホイール
//! （`OnMouseWheel`）を見張って kanade へ送る排他の系。処理の順は、出る窓を入る窓より先・出入りをホイールより先。
//! 出入りは移動の間引きを通さない。横のホイールは読まない。
//! バルーンと箱のリンクの滞在（`OnChoiceHover`・`OnAnchorHover`）は `link_hover.rs` が見張る。

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::thread::LocalKey;
use std::time::Duration;

use areka_emo_present::presenter::ShownSurface;
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::scroll_marker::WheelLines;
use areka_interface::seat_ghost::seat_seriko;
use areka_kanade::{ClickButton, HoverEdge, MouseEventKind, MouseInput};
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemState;
use bevy_ecs::world::WorldId;
use dola::cue::ActorKey;
use wintf::ecs::common::{CachedQuery, with_cached_query};
use wintf::ecs::cursor::CursorTrigger;
use wintf::ecs::cursor::answer::push_cursor;
use wintf::ecs::find_owner_window;
use wintf::ecs::pointer::{PointerState, dispatch_pointer_events};
use wintf::ecs::world::TickWaker;
use wintf::ecs::{FrameTime, Input, WindowDragging, WindowHidden, WindowPos};

use super::balloon_wheel::os_wheel_lines;
use super::hover_region::{
    AnimSighting, HoverSend, HoverSighting, RestPlan, RestSighting, plan_anim, plan_hover,
    plan_rest,
};
use super::shell_box::box_under_point;
use super::shell_box_handler::box_place;
use super::wheel::{WheelAccum, WheelPlan, WheelRotation, plan_wheel};
use super::{MouseWiring, char_scope, mouse_wiring_mut, resolve_hit_owned, window_seat};
use areka_placement::seat::{GhostSeatId, in_seat_map, seat_ghost_name, seats_in_map};
use areka_placement::spawn::CharWindowMarker;

/// 窓の外へ出たときに捨てる押下の控え（左は捕捉で持ち主が残るので含めない）。
const UNCAPTURED_BUTTONS: [ClickButton; 4] = [
    ClickButton::Right,
    ClickButton::Middle,
    ClickButton::XButton1,
    ClickButton::XButton2,
];

/// 見張りの系を `Input` の段の `dispatch_pointer_events` の前へ 1 回だけ登録し、ツールチップの線を作る
/// （`areka_session::ghost_session::register_systems` からプロセスに 1 回呼ぶ）。
pub fn register_char_watch(world: &mut World) {
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, char_watch.before(dispatch_pointer_events));
    cursor_answer::register_char_cursor(world);
    tooltip_turn::register(world);
}

/// カーソルが上に居るキャラ窓 1 つの見え方。
#[derive(Clone, Copy)]
struct Over {
    window: Entity,
    scope: u32,
    client: (i64, i64),
    /// 持ち主が窓の entity そのもの（絵の透けた所の上）。
    transparent: bool,
    wheel: i16,
    /// この刻みにどれかのボタンの押しが届いた（配りの前なので押した刻みの旗が残っている）。
    pressed: bool,
    /// 箱のリンクの上（下の当たり判定のツールチップと `OnMouseHover` だけを止める）。
    on_link: bool,
}

fn send_hover(wiring: &MouseWiring, scope: u32, s: HoverSend) {
    let input = MouseInput {
        scope,
        x: s.surface.0,
        y: s.surface.1,
        region: s.region,
        kind: MouseEventKind::Hover(s.edge),
    };
    wiring.send_mouse(input, "hover");
}

/// 毎 tick の見張りの系（排他）。
pub(crate) fn char_watch(world: &mut World) {
    char_watch_with(world, os_wheel_lines);
}

/// 系の中身。`read_lines` は箱の送りへ回すホイールを受けた時だけ呼ぶ（テストは差し替える）。
///
/// マウスの結線のある席を起きた順に回し、その席の窓だけを見る。結線の無い席の窓は窓ごとに 1 度記録して見ない。
pub fn char_watch_with(world: &mut World, mut read_lines: impl FnMut() -> WheelLines) {
    let seats = seats_in_map::<MouseWiring>(world);
    let mut overs = collect_overs(world);
    let news = collect_news(world);
    let links = link_hover::look(world);
    for (_, over) in &mut overs {
        over.on_link = links.iter().any(|l| l.is_link_in(over.window));
    }
    for seat in seats {
        let (mine, rest): (Vec<_>, Vec<_>) = overs.into_iter().partition(|(s, _)| *s == seat);
        overs = rest;
        let mine = mine.into_iter().map(|(_, o)| o).collect();
        watch_seat(world, seat, mine, &news, &mut read_lines);
    }
    link_hover::step(world, links, &news.drag_ended);
    tooltip_turn::drop_orphan(world);
    for (_, over) in overs {
        crate::seat_route::warn_unresolved_once::<MouseWiring>(world, over.window);
    }
}

/// この刻みにどれかのボタンの押しが届いたか。
fn press_arrived(s: &PointerState) -> bool {
    s.left_down || s.right_down || s.middle_down || s.xbutton1_down || s.xbutton2_down
}

/// PointerState の持ち主からキャラ窓を引く（持ち主は 1 窓に高々 1 つ）。席の印の無い窓は除く。
fn collect_overs(world: &mut World) -> Vec<(GhostSeatId, Over)> {
    thread_local! {
        static OWNERS: CachedQuery<(Entity, &'static PointerState)> = const { Cell::new(None) };
    }
    let owners: Vec<(Entity, (i64, i64), i16, bool)> =
        with_cached_query(&OWNERS, world, |q, world| {
            q.iter(world)
                .map(|(e, s)| {
                    let client = (s.client_point.x as i64, s.client_point.y as i64);
                    (e, client, s.wheel.vertical, press_arrived(s))
                })
                .collect()
        });
    owners
        .into_iter()
        .filter_map(|(owner, client, wheel, pressed)| {
            let window = find_owner_window(world, owner)?;
            let scope = char_scope(world, window)?;
            let seat = window_seat(world, window)?;
            Some((
                seat,
                Over {
                    window,
                    scope,
                    client,
                    transparent: owner == window,
                    wheel,
                    pressed,
                    on_link: false,
                },
            ))
        })
        .collect()
}

/// 前の回の後に面の印が替わった窓・隠れた窓・また見えた窓・ドラッグが終わった窓。
#[derive(Default)]
struct WindowNews {
    recheck: HashSet<Entity>,
    hidden: HashSet<Entity>,
    drag_ended: HashSet<Entity>,
}

/// 外れた印 `T` の読み口の持ち越し先（World ごと）。
type RemovedReader<T> =
    Cell<Option<(WorldId, SystemState<RemovedComponents<'static, 'static, T>>)>>;

/// 前の回の後に印 `T` が外れた窓を `out` へ足す（読み口を回をまたいで持ち越し、同じ外れを 2 度読まない）。
fn read_removed<T: Component>(
    key: &'static LocalKey<RemovedReader<T>>,
    world: &mut World,
    out: &mut HashSet<Entity>,
) {
    let id = world.id();
    let mut state = match key.take() {
        Some((cached, state)) if cached == id => state,
        _ => SystemState::new(world),
    };
    out.extend(
        state
            .get(world)
            .expect("外れた印の読み口は資源を求めない")
            .read(),
    );
    key.set(Some((id, state)));
}

/// 変化の検出で窓の知らせを集める。
fn collect_news(world: &mut World) -> WindowNews {
    type Shown = CachedQuery<Entity, Changed<ShownSurface>>;
    type Hidden = CachedQuery<Entity, Added<WindowHidden>>;
    thread_local! {
        static SHOWN: Shown = const { Cell::new(None) };
        static HIDDEN: Hidden = const { Cell::new(None) };
        static UNHIDDEN: RemovedReader<WindowHidden> = const { Cell::new(None) };
        static UNDRAGGED: RemovedReader<WindowDragging> = const { Cell::new(None) };
    }
    let mut news = WindowNews::default();
    with_cached_query(&SHOWN, world, |q, world| news.recheck.extend(q.iter(world)));
    with_cached_query(&HIDDEN, world, |q, world| news.hidden.extend(q.iter(world)));
    read_removed(&UNHIDDEN, world, &mut news.recheck);
    read_removed(&UNDRAGGED, world, &mut news.drag_ended);
    news
}

/// 窓の左上の画面座標（物理 px・位置が無ければ原点）。
fn window_origin(world: &World, window: Entity) -> (i64, i64) {
    world
        .get::<WindowPos>(window)
        .and_then(|p| p.position)
        .map_or((0, 0), |p| (i64::from(p.x), i64::from(p.y)))
}

/// 最後に見た画面座標を今の窓の位置で窓の中へ写して解き直した名前（隠れている・窓の外なら無し）。
fn recheck_region(world: &World, window: Entity, scope: u32, screen: (i64, i64)) -> Option<String> {
    if world.get::<WindowHidden>(window).is_some() {
        return None;
    }
    let origin = window_origin(world, window);
    let (x, y) = (screen.0 - origin.0, screen.1 - origin.1);
    let size = world.get::<WindowPos>(window).and_then(|p| p.size);
    let inside = size.is_none_or(|s| {
        (0..i64::from(s.width)).contains(&x) && (0..i64::from(s.height)).contains(&y)
    });
    if !inside {
        return None;
    }
    resolve_hit_owned(world, window, scope, x, y).region
}

/// 席に seriko の送り手が据わっているか。
fn seriko_ready(world: &World, seat: GhostSeatId) -> bool {
    #[cfg(test)]
    if let Some(ready) = anim_tests::tap_ready() {
        return ready;
    }
    seat_seriko(world, seat).is_some()
}

/// 決めた乗っている名前を seriko へこの刻みの時刻で送る。SHIORI の門と間引きは通らない。
fn send_anims(world: &World, seat: GhostSeatId, anims: Vec<(u32, Option<String>)>) {
    if anims.is_empty() {
        return;
    }
    let at = world
        .get_resource::<FrameTime>()
        .copied()
        .unwrap_or_default()
        .0;
    #[cfg(test)]
    if anims
        .iter()
        .all(|(scope, region)| anim_tests::tap_send(*scope, region, at))
    {
        return;
    }
    let Some(sink) = seat_seriko(world, seat) else {
        return;
    };
    for (scope, region) in anims {
        sink.send_hover(scope, region, at);
    }
}

/// 名前を決め、送るなら `anims` へ積んで控えに書く次の名前を返す。送り先が無ければ前の名前のまま。
fn plan_anim_into(
    anims: &mut Vec<(u32, Option<String>)>,
    ready: bool,
    scope: u32,
    prev: Option<String>,
    now: AnimSighting,
) -> Option<String> {
    if !ready {
        return prev;
    }
    let plan = plan_anim(prev.as_deref(), now);
    if plan.send {
        anims.push((scope, plan.next.clone()));
    }
    plan.next
}

/// 席 1 つの見張り（`overs` はその席の窓だけ）。
fn watch_seat(
    world: &mut World,
    seat: GhostSeatId,
    overs: Vec<Over>,
    news: &WindowNews,
    read_lines: &mut impl FnMut() -> WheelLines,
) {
    let ready = seriko_ready(world, seat);
    let mut anims = Vec::new();
    let wiring = in_seat_map::<MouseWiring>(world, seat).expect("席は結線の在る表から引いた");

    // 消えた窓（entity が無い・CharWindowMarker が無い）の覚えを黙って捨てる。
    let known: HashSet<Entity> = wiring
        .hover
        .keys()
        .chain(wiring.wheel.keys())
        .chain(wiring.presses.keys().map(|(e, _)| e))
        .copied()
        .collect();
    let gone: Vec<Entity> = known
        .into_iter()
        .filter(|e| world.get::<CharWindowMarker>(*e).is_none())
        .collect();

    let wiring = mouse_wiring_mut(world, seat);
    let now_ms = (wiring.now_ms)();
    for e in gone {
        wiring.hover.remove(&e);
        wiring.wheel.remove(&e);
        wiring.presses.retain(|(w, _), _| *w != e);
        tracing::trace!(event = "mouse_watch_forget", ?e, "消えた窓の覚えを捨てる");
    }

    // 持ち主が居なくなった窓の出入りを先に送り、右・中・拡張の押下の控えを捨てる。
    let over_set: HashSet<Entity> = overs.iter().map(|o| o.window).collect();
    let leaving: Vec<Entity> = wiring
        .hover
        .keys()
        .filter(|e| !over_set.contains(e))
        .copied()
        .collect();
    for e in leaving {
        let prev = wiring.hover.remove(&e);
        let scope = prev.as_ref().map_or(0, |p| p.scope);
        if let Some(p) = &prev {
            let seen = AnimSighting::Seen(None);
            plan_anim_into(&mut anims, ready, scope, p.anim_region.clone(), seen);
        }
        let (_, sends) = plan_hover(prev.as_ref(), HoverSighting::Away);
        for s in sends {
            send_hover(wiring, scope, s);
        }
        for b in UNCAPTURED_BUTTONS {
            wiring.presses.remove(&(e, b));
        }
    }

    // 上に居る窓: 動いた・初めて見た・ホイールが回ったときだけ当たり判定を解く。
    let mut rotations: HashMap<Entity, (u32, WheelRotation)> = HashMap::new();
    let hovers = mouse_wiring_mut(world, seat).hover.clone();
    let mut moved_windows = HashSet::new();
    for o in &overs {
        let prev = hovers.get(&o.window).cloned();
        let moved = prev.as_ref().is_none_or(|p| p.client != o.client);
        let origin = window_origin(world, o.window);
        let screen = (origin.0 + o.client.0, origin.1 + o.client.1);
        // ドラッグは窓の中の位置を変えずに窓を動かすので、動いていなくても画面座標を写し直す。
        // 台本が窓を動かしたときは写し直さない（前の窓の中の位置を新しい窓の位置へ足してしまう）。
        let dragged =
            world.get::<WindowDragging>(o.window).is_some() || news.drag_ended.contains(&o.window);
        if !moved
            && dragged
            && let Some(s) = mouse_wiring_mut(world, seat).hover.get_mut(&o.window)
        {
            s.screen = screen;
        }
        if !moved && o.wheel == 0 {
            continue;
        }
        let hit = resolve_hit_owned(world, o.window, o.scope, o.client.0, o.client.1);
        // 透けた所は同じ持ち主で当たり判定「無し」として扱う。
        let region = if o.transparent { None } else { hit.region };
        let hidden = world.get::<WindowHidden>(o.window).is_some();
        let wiring = mouse_wiring_mut(world, seat);
        if moved {
            moved_windows.insert(o.window);
            let sighting = HoverSighting::Over {
                scope: o.scope,
                client: o.client,
                surface: hit.surface_point,
                region: region.clone(),
            };
            let (next, sends) = plan_hover(prev.as_ref(), sighting);
            for s in sends {
                send_hover(wiring, o.scope, s);
            }
            match next {
                Some(mut n) => {
                    n.screen = screen;
                    let seen = AnimSighting::Seen(if hidden { None } else { region.clone() });
                    n.anim_region = plan_anim_into(&mut anims, ready, o.scope, n.anim_region, seen);
                    wiring.hover.insert(o.window, n)
                }
                None => wiring.hover.remove(&o.window),
            };
        }
        if o.wheel == 0 {
            continue;
        }
        // 隠れた行のある箱の上の回転は箱の送りに使い、`OnMouseWheel` へ積まない。
        // 透けた所の判断より前（箱の文字の上は絵が透けていても箱の上）。
        let runtime = super::window_runtime_wiring(world, o.window).map(|w| Rc::clone(w.runtime()));
        if runtime
            .as_ref()
            .is_some_and(|rt| wheel_box(rt, o.scope, o.client, o.wheel, read_lines))
        {
            continue;
        }
        if o.transparent {
            tracing::trace!(
                event = "mouse_wheel_not_sent",
                reason = "transparent",
                scope = o.scope
            );
            continue;
        }
        let rotation = WheelRotation {
            delta: i32::from(o.wheel),
            surface: hit.surface_point,
            region,
        };
        rotations.insert(o.window, (o.scope, rotation));
    }

    // 止まっている窓の面が替わった・隠れた・また見えた。解き直しは seriko 向けの名前だけを書く。
    let still: Vec<Entity> = hovers
        .into_keys()
        .filter(|e| {
            !moved_windows.contains(e) && (news.recheck.contains(e) || news.hidden.contains(e))
        })
        .collect();
    for e in still {
        // ドラッグの写し直しを見るので、回の始めの写しでなく今の控えを読む。
        let Some(s) = mouse_wiring_mut(world, seat).hover.get(&e).cloned() else {
            continue;
        };
        let now = if news.recheck.contains(&e) {
            AnimSighting::Rechecked(recheck_region(world, e, s.scope, s.screen))
        } else {
            AnimSighting::Seen(None)
        };
        let next = plan_anim_into(&mut anims, ready, s.scope, s.anim_region, now);
        if let Some(s) = mouse_wiring_mut(world, seat).hover.get_mut(&e) {
            s.anim_region = next;
        }
    }
    send_anims(world, seat, anims);
    tooltip_turn::advance(world, seat, &overs);

    let mut earliest: Option<u64> = None;
    watch_rest(world, seat, &overs, &moved_windows, now_ms, &mut earliest);

    // 溜めの残る窓と回った窓の期限を確かめて吐き出す。
    let wiring = mouse_wiring_mut(world, seat);
    let mut windows: Vec<Entity> = wiring.wheel.keys().copied().collect();
    windows.extend(rotations.keys().filter(|e| !wiring.wheel.contains_key(e)));
    let mut dropped_zero = Vec::new();
    for e in windows {
        let rotation = rotations.remove(&e);
        let acc = wiring.wheel.entry(e).or_insert_with(|| WheelAccum {
            scope: rotation.as_ref().map_or(0, |(s, _)| *s),
            last_sent_ms: None,
            pending: None,
        });
        let scope = acc.scope;
        match plan_wheel(acc, now_ms, rotation.map(|(_, r)| r)) {
            WheelPlan::Send(p) => {
                let input = MouseInput {
                    scope,
                    x: p.surface.0,
                    y: p.surface.1,
                    region: p.region,
                    kind: MouseEventKind::Wheel { delta: p.sum },
                };
                wiring.send_mouse(input, "wheel");
            }
            WheelPlan::DropZero => dropped_zero.push(scope),
            WheelPlan::Wait { until_ms } => {
                earliest = Some(earliest.map_or(until_ms, |t| t.min(until_ms)));
            }
            WheelPlan::Idle => {}
        }
    }
    for scope in dropped_zero {
        tracing::debug!(
            event = "mouse_wheel_not_sent",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "zero_sum",
            scope
        );
    }

    // 溜めか止まりの期限が残っていれば最も早い期限で起こしを預け直す（預かりは到来すると倒れる）。
    if let Some(until_ms) = earliest {
        TickWaker::new().wake_after(Duration::from_millis(until_ms.saturating_sub(now_ms)));
    }
}

/// 上に居る窓ごとに止まりの時計を 1 刻み進め、期限が来た窓へ止まったを送る。待つ窓の期限は `earliest` へ混ぜる。
fn watch_rest(
    world: &mut World,
    seat: GhostSeatId,
    overs: &[Over],
    moved_windows: &HashSet<Entity>,
    now_ms: u64,
    earliest: &mut Option<u64>,
) {
    for o in overs {
        let hidden = world.get::<WindowHidden>(o.window).is_some();
        let wiring = mouse_wiring_mut(world, seat);
        let closed = wiring.is_closed() || hidden || o.on_link;
        let (hover_ms, buttons_held) = (wiring.hover_ms, wiring.buttons_held);
        let Some(state) = wiring.hover.get_mut(&o.window) else {
            continue;
        };
        let in_region = state.region.is_some();
        let seen = RestSighting {
            now_ms,
            moved: moved_windows.contains(&o.window),
            // areka の押下の控えは読まない（押したまま窓を離れると左の控えが残る道がある）。
            held: !o.on_link && (o.pressed || (in_region && !state.rest.spent && buttons_held())),
            closed,
        };
        let (next, plan) = plan_rest(state.rest, in_region, seen, hover_ms);
        state.rest = next;
        match plan {
            RestPlan::Idle => {}
            RestPlan::Wait { due_ms } => {
                *earliest = Some(earliest.map_or(due_ms, |t| t.min(due_ms)));
            }
            RestPlan::Due => send_rest(world, seat, o),
        }
    }
}

/// 期限が来た窓の今の面の当たり判定で止まったを送り、送れたらツールチップを出す機会を渡す。
/// 名前があれば送れたかに関わらずその滞在を使い切る。
fn send_rest(world: &mut World, seat: GhostSeatId, o: &Over) {
    if o.transparent {
        tracing::debug!(
            event = "mouse_hover_not_sent",
            reason = "transparent",
            scope = o.scope
        );
        return;
    }
    let hit = resolve_hit_owned(world, o.window, o.scope, o.client.0, o.client.1);
    let Some(region) = hit.region else {
        tracing::debug!(
            event = "mouse_hover_not_sent",
            reason = "no_region",
            scope = o.scope
        );
        return;
    };
    let wiring = mouse_wiring_mut(world, seat);
    let input = MouseInput {
        scope: o.scope,
        x: hit.surface_point.0,
        y: hit.surface_point.1,
        region: Some(region.clone()),
        kind: MouseEventKind::Hover(HoverEdge::Rest),
    };
    let sent = wiring.send_mouse(input, "hover_rest");
    if let Some(s) = wiring.hover.get_mut(&o.window) {
        s.rest.spent = true;
    }
    if sent {
        push_hover_cursor(world, o.window);
        tooltip_turn::opportunity(world, seat, o, hit.surface_point, region);
    }
}

/// 送った窓のカーソルの形を「止まった」にする。
fn push_hover_cursor(world: &World, window: Entity) {
    #[cfg(test)]
    if rest_tests::tap_cursor(window) {
        return;
    }
    push_cursor(world, window, CursorTrigger::Hover);
}

/// 点（シェルの窓のクライアント物理 px）の下の箱に隠れた行があれば、その箱を回転 `delta` で送って
/// `true`。箱が無い・隠れた行が無い・借りられないなら `false`（呼び手はそのまま積む）。
fn wheel_box(
    runtime: &RefCell<TextLayerRuntime>,
    scope: u32,
    client: (i64, i64),
    delta: i16,
    read_lines: &mut impl FnMut() -> WheelLines,
) -> bool {
    let Ok(mut rt) = runtime.try_borrow_mut() else {
        tracing::error!(
            event = "balloon_runtime_borrow_failed",
            scope,
            "runtime try_borrow_mut 失敗（箱の上のホイール）: OnMouseWheel へ回す"
        );
        return false;
    };
    let actor = ActorKey::from(scope.to_string());
    let Some(name) = box_under_point(rt.shown_boxes(&actor), client.0 as f32, client.1 as f32)
        .map(|b| b.name.clone())
    else {
        return false;
    };
    let place = box_place(scope as usize, &name);
    if !rt.has_hidden_lines_at(&place) {
        return false;
    }
    let change = rt.wheel_at(&place, i32::from(delta), read_lines());
    tracing::trace!(
        event = "box_wheel_scrolled",
        scope,
        r#box = name.as_str(),
        delta,
        ?change,
        "隠れた行のある箱の上のホイール: 箱を送り OnMouseWheel にしない"
    );
    true
}

#[path = "cursor_answer.rs"]
pub mod cursor_answer;

#[path = "link_hover.rs"]
mod link_hover;

#[path = "tooltip_turn.rs"]
pub mod tooltip_turn;

#[cfg(test)]
#[path = "char_watch_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "char_watch_anim_tests.rs"]
mod anim_tests;

#[cfg(test)]
#[path = "char_watch_rest_tests.rs"]
mod rest_tests;

#[cfg(test)]
#[path = "char_watch_tooltip_tests.rs"]
mod tooltip_tests;

/// OS の「マウスを止めたと見なす時間」（ms）。読めなければ 400 で続け、警告はプロセスで 1 回だけ。
pub(crate) fn os_hover_ms() -> u64 {
    use crate::bindings::{SPI_GETMOUSEHOVERTIME, SystemParametersInfoW};
    const DEFAULT_HOVER_MS: u64 = 400;
    static WARNED: std::sync::Once = std::sync::Once::new();
    let mut ms: u32 = DEFAULT_HOVER_MS as u32;
    // SAFETY: SPI_GETMOUSEHOVERTIME は pvparam へ u32 を 1 つ書くだけ。
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETMOUSEHOVERTIME as u32,
            0,
            (&mut ms as *mut u32).cast(),
            0,
        )
        .ok()
    };
    match read {
        Ok(()) => u64::from(ms),
        Err(e) => {
            WARNED.call_once(|| {
                tracing::warn!(
                    event = "mouse_hover_time_unreadable",
                    error = %e,
                    "OS のマウスの止まり時間を読めない → {DEFAULT_HOVER_MS} ミリ秒で続ける"
                );
            });
            DEFAULT_HOVER_MS
        }
    }
}

/// OS のボタン（左・右・中・X1・X2）がどれか今押されているか。
pub(crate) fn os_buttons_held() -> bool {
    use crate::bindings::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_XBUTTON1, VK_XBUTTON2,
    };
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
        .into_iter()
        // SAFETY: GetAsyncKeyState は仮想キー番号を値で受け取り、状態を返すだけ。
        .any(|vk| unsafe { GetAsyncKeyState(vk) } < 0)
}
