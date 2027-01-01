//! ツールチップの番: 止まりの機会 1 回を、答え待ち・開き待ち・表示と進めて消すまでの状態機械。
//!
//! 番はプロセスに 1 つ。文字の決め方（定義リスト、無ければゴーストの答え）・改行の読み方・避ける矩形・
//! 消すきっかけもここが決める。出し消しは [`TooltipOrder`] で頼み、答えも表示も待たない。

use std::ptr::null_mut;
use std::sync::Once;
use std::sync::mpsc::{self, Receiver};

use areka_actor::ReplyReceiver;
use areka_interface::seat_closing::seat_leaving;
use areka_interface::skin::SkinKind;
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_interface::tooltip::{
    TooltipAvailability, TooltipId, TooltipLines, TooltipOrder, TooltipProgress, TooltipRect,
    TooltipReport, TooltipRequest,
};
use areka_kanade::resources::{ResourceId, ResourceOutcome};
use areka_kanade::{KanadeMsg, ReferencedResourceQuery};
use areka_placement::seat::{GhostSeatId, in_seat_map};
use areka_placement::spawn::CharWindowMarker;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::skin_switch::SkinSwitchInFlight;
use bevy_ecs::prelude::*;
use tracing::{debug, warn};
use windows_core::w;
use wintf::ecs::cursor::cursor_size_for_dpi;
use wintf::ecs::{DPI, WindowHidden};

use super::{Over, cursor_answer, window_origin};
use crate::MouseWiring;
use crate::bindings::{ERROR_FILE_NOT_FOUND, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

/// ツールチップの注文の受信端（NonSend・土台を持つ層が自分の登録で取り出す）。
pub struct TooltipOrdersRx(pub Receiver<TooltipOrder>);

/// 報告の受信端（NonSend）。
struct TooltipReportsRx(Receiver<TooltipReport>);

/// 注文と報告の線を作り、端を World へ据える（1 回）。
pub(super) fn register(world: &mut World) {
    let (orders, orders_rx) = mpsc::channel();
    let (reports, reports_rx) = mpsc::channel();
    world.insert_resource(TooltipLines { orders, reports });
    world.insert_non_send(TooltipOrdersRx(orders_rx));
    world.insert_non_send(TooltipReportsRx(reports_rx));
}

/// 今の番（プロセスに 1 つ・NonSend）。
#[derive(Default)]
struct TooltipTurns {
    turn: Option<TooltipTurn>,
    /// 最後に振った番号。
    last_id: u64,
}

struct TooltipTurn {
    seat: GhostSeatId,
    window: Entity,
    target: TurnTarget,
    source: TextSource,
    step: TurnStep,
}

/// 何のツールチップか。
enum TurnTarget {
    /// キャラクターの当たり判定。
    Region { scope: u32, region: String },
}

/// 文字の出どころ。
#[derive(Clone, Copy)]
enum TextSource {
    /// まだ文字が無い。
    None,
    Definition,
    Shiori,
}

enum TurnStep {
    Asking(ReplyReceiver<Option<ResourceOutcome>>),
    Opening(TooltipId),
    Shown(TooltipId),
}

/// 1 刻みぶんの、番の窓の見え方。
#[derive(Clone, Copy)]
struct TurnSighting {
    seat_gone: bool,
    leaving: bool,
    hidden: bool,
    pressed: bool,
    closed: bool,
    same_stay: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EndCause {
    SeatGone,
    Leaving,
    Hidden,
    Pressed,
    InputClosed,
    LeftRegion,
    /// 次の機会が来た。
    Replaced,
    /// ツールチップが自分で消えたか、別の求めに替わった。
    Dismissed,
}

/// 消すきっかけを決める（最初に当たった 1 つ・純粋）。
fn end_cause(seen: TurnSighting) -> Option<EndCause> {
    [
        (seen.seat_gone, EndCause::SeatGone),
        (seen.leaving, EndCause::Leaving),
        (seen.hidden, EndCause::Hidden),
        (seen.pressed, EndCause::Pressed),
        (seen.closed, EndCause::InputClosed),
        (!seen.same_stay, EndCause::LeftRegion),
    ]
    .into_iter()
    .find_map(|(met, cause)| met.then_some(cause))
}

fn turns(world: &mut World) -> &mut TooltipTurns {
    if !world.contains_non_send::<TooltipTurns>() {
        world.insert_non_send(TooltipTurns::default());
    }
    world.non_send_mut::<TooltipTurns>().into_inner()
}

fn turn_slot(world: &mut World) -> &mut Option<TooltipTurn> {
    &mut turns(world).turn
}

/// 注文を 1 つ送る（印が在る World だけで呼ぶので、受け取る層は居る）。
fn order(world: &World, order: TooltipOrder) {
    // 受信端は World が持つので、送れないのは World が壊れるときだけ。
    let _ = world.resource::<TooltipLines>().orders.send(order);
}

/// 前に読んだ後に届いた、その番号の最後の報告（無ければ `Opening`・ほかの番号の報告は読み捨てる）。
fn progress(world: &World, id: TooltipId) -> TooltipProgress {
    let reports = &world.non_send::<TooltipReportsRx>().0;
    let last = reports.try_iter().filter(|r| r.id == id).last();
    last.map_or(TooltipProgress::Opening, |r| r.progress)
}

/// 席がシェルかゴーストの切り替え・終わりの途中か。
pub(super) fn leaving(world: &World, seat: GhostSeatId) -> bool {
    in_seat_map::<SkinSwitchInFlight>(world, seat).is_some_and(|f| f.kind == SkinKind::Shell)
        || in_seat_map::<SwitchInFlight>(world, seat).is_some()
        || seat_leaving(world, seat)
}

/// 止まりを送れた所から 1 回呼ぶ（`hit` と `region` は `OnMouseHover` に載せた値）。
pub(super) fn opportunity(
    world: &mut World,
    seat: GhostSeatId,
    over: &Over,
    hit: (i64, i64),
    region: String,
) {
    let scope = over.scope;
    let target = TurnTarget::Region {
        scope,
        region: region.clone(),
    };
    if let Err(reason) = make_way(world, seat) {
        return target.log_opportunity(seat, TextSource::None, reason);
    }
    let defined = in_seat_map::<RuntimeWiring>(world, seat)
        .and_then(|w| w.shell_tooltips().by_name(scope, &region));
    let (source, step) = if let Some(entry) = defined {
        let id = show(world, over.window, over.client, display_text(&entry.text));
        (TextSource::Definition, TurnStep::Opening(id))
    } else {
        let references = vec![
            hit.0.to_string(),
            hit.1.to_string(),
            "0".into(),
            scope.to_string(),
            region,
            "0".into(),
        ];
        let Some(answer) = ask(world, seat, "tooltip", references) else {
            return target.log_opportunity(seat, TextSource::None, "not_sent");
        };
        (TextSource::None, TurnStep::Asking(answer))
    };
    *turn_slot(world) = Some(TooltipTurn {
        seat,
        window: over.window,
        target,
        source,
        step,
    });
}

/// 前の番を終えて次の機会に備える。出せないときは、その理由を返す。
fn make_way(world: &mut World, seat: GhostSeatId) -> Result<(), &'static str> {
    if let Some(prev) = turn_slot(world).take() {
        proceed(world, prev, Err(EndCause::Replaced));
    }
    if leaving(world, seat) {
        return Err("leaving");
    }
    match world.get_resource::<TooltipAvailability>() {
        Some(TooltipAvailability::Ready) => Ok(()),
        Some(TooltipAvailability::Starting) => Err("starting"),
        Some(TooltipAvailability::Unavailable(_)) => {
            order(world, TooltipOrder::Declined);
            Err("unavailable")
        }
        None => Err("unavailable"),
    }
}

/// 席の出入りを決めた後、止まりの時計の前に呼ぶ。番がその席のものでなければ何もしない。
pub(super) fn advance(world: &mut World, seat: GhostSeatId, overs: &[Over]) {
    let Some(turn) = turn_slot(world).take_if(|t| t.seat == seat) else {
        return;
    };
    let over = overs.iter().find(|o| o.window == turn.window);
    let wiring = in_seat_map::<MouseWiring>(world, seat);
    let seen = TurnSighting {
        seat_gone: wiring.is_none(),
        leaving: leaving(world, seat),
        hidden: world.get::<WindowHidden>(turn.window).is_some()
            || world.get::<CharWindowMarker>(turn.window).is_none(),
        pressed: over.is_some_and(|o| o.pressed) || wiring.is_some_and(|w| (w.buttons_held)()),
        closed: wiring.is_some_and(MouseWiring::is_closed),
        same_stay: wiring
            .and_then(|w| w.hover.get(&turn.window))
            .is_some_and(|s| s.rest.spent),
    };
    let now = match end_cause(seen) {
        Some(cause) => Err(cause),
        None => over.map(|o| o.client).ok_or(EndCause::LeftRegion),
    };
    let next = proceed(world, turn, now);
    *turn_slot(world) = next;
}

/// 席の輪の後に呼ぶ。番の席がもう無ければ終える。
pub(super) fn drop_orphan(world: &mut World) {
    let Some(seat) = turn_slot(world).as_ref().map(|t| t.seat) else {
        return;
    };
    if in_seat_map::<MouseWiring>(world, seat).is_none()
        && let Some(turn) = turn_slot(world).take()
    {
        proceed(world, turn, Err(EndCause::SeatGone));
    }
}

/// 番を 1 刻み進め、続く番を返す。`now` は番の窓の中の今のカーソルの点か、消すきっかけ（きっかけなら番は必ず終わる）。
fn proceed(
    world: &mut World,
    mut turn: TooltipTurn,
    now: Result<(i64, i64), EndCause>,
) -> Option<TooltipTurn> {
    match &turn.step {
        TurnStep::Asking(answer) => {
            let Ok(client) = now else {
                turn.log_outcome("ended_before_shown");
                return None;
            };
            let text = match answer.try_recv() {
                Ok(None) => return Some(turn),
                Ok(Some(Some(ResourceOutcome::Value(text)))) if !text.is_empty() => text,
                Ok(Some(Some(ResourceOutcome::Value(_) | ResourceOutcome::NoContent))) => {
                    turn.log_outcome("no_answer");
                    return None;
                }
                Ok(Some(Some(ResourceOutcome::Failed(reason)))) => {
                    turn.warn_query_failed(&reason);
                    turn.log_outcome("query_failed");
                    return None;
                }
                // 送り口が落ちるのは kanade の終わりで、ふつうの終了でも起きる。
                Ok(Some(None)) | Err(_) => {
                    turn.log_outcome("not_sent");
                    return None;
                }
            };
            turn.source = TextSource::Shiori;
            let id = show(world, turn.window, client, display_text(&text));
            turn.step = TurnStep::Opening(id);
            Some(turn)
        }
        // きっかけより先に結果を読む（後にすると、出たものを出なかったと記録し、失敗の警告を落とす）。
        &TurnStep::Opening(id) => {
            match progress(world, id) {
                TooltipProgress::Opening => {
                    let Err(cause) = now else {
                        return Some(turn);
                    };
                    turn.log_outcome("ended_before_shown");
                    turn.hide(world, id, cause);
                    return None;
                }
                TooltipProgress::Shown => turn.log_outcome(""),
                TooltipProgress::Closed => {
                    turn.log_outcome("ended_before_shown");
                    turn.log_hidden(EndCause::Dismissed);
                    return None;
                }
                TooltipProgress::Failed(reason) => {
                    turn.warn_show_failed(&reason);
                    turn.log_outcome("show_failed");
                    return None;
                }
            }
            if let Err(cause) = now {
                turn.hide(world, id, cause);
                return None;
            }
            turn.step = TurnStep::Shown(id);
            Some(turn)
        }
        &TurnStep::Shown(id) => {
            if let Err(cause) = now {
                turn.hide(world, id, cause);
                return None;
            }
            match progress(world, id) {
                TooltipProgress::Opening | TooltipProgress::Shown => return Some(turn),
                TooltipProgress::Closed => turn.log_hidden(EndCause::Dismissed),
                TooltipProgress::Failed(reason) => turn.warn_show_failed(&reason),
            }
            None
        }
    }
}

/// ゴーストへ `resource` を問い合わせ、答えの受け口を返す（kanade が止まっていれば `None`）。
fn ask(
    world: &World,
    seat: GhostSeatId,
    resource: &'static str,
    references: Vec<String>,
) -> Option<ReplyReceiver<Option<ResourceOutcome>>> {
    let (reply, answer) = areka_actor::reply_channel();
    let query = ReferencedResourceQuery {
        id: ResourceId::Fixed(resource),
        references,
        reply,
    };
    in_seat_map::<MouseWiring>(world, seat)?
        .sender
        .send(KanadeMsg::ReferencedResourceQuery(query))
        .ok()?;
    Some(answer)
}

/// 窓の中の点 `client` で、`text` をそのまま出す。
fn show(world: &mut World, window: Entity, client: (i64, i64), text: String) -> TooltipId {
    let origin = window_origin(world, window);
    let at = ((origin.0 + client.0) as i32, (origin.1 + client.1) as i32);
    let dpi = world.get::<DPI>(window).copied().unwrap_or_default();
    let dpi = u32::from(dpi.dpi_x);
    let mut size = cursor_size_for_dpi(dpi);
    if !cursor_answer::shows_cur_picture(world, window) {
        size = size_with_setting(size, cursor_base_size(), dpi);
    }
    let request = TooltipRequest {
        text,
        at,
        avoid: cursor_box(at, extent_or_standard(size, dpi)),
    };
    let turns = turns(world);
    turns.last_id += 1;
    let id = TooltipId(turns.last_id);
    order(world, TooltipOrder::Show { id, request });
    id
}

/// OS の標準の形が画面に出る大きさ。`base` は設定の「カーソルの大きさ」（96 DPI のピクセル・標準は 32）で、
/// 標準より大きい、設定に在りうる値だけを使う（純粋）。
fn size_with_setting(size: u32, base: Option<u32>, dpi: u32) -> u32 {
    match base {
        Some(base @ 33..=256) => size.max((base * dpi).div_ceil(96)),
        _ => size,
    }
}

/// 設定の「カーソルの大きさ」。`GetSystemMetricsForDpi` には表れないので、レジストリから読む。
fn cursor_base_size() -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: value と size は生きた変数で、RRF_RT_REG_DWORD なので書かれるのは 4 バイトまで。
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Control Panel\Cursors"),
            w!("CursorBaseSize"),
            RRF_RT_REG_DWORD as u32,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    if status != 0 && status != ERROR_FILE_NOT_FOUND {
        static SAID: Once = Once::new();
        SAID.call_once(|| {
            warn!(
                event = "shell_tooltip_cursor_setting_unreadable",
                status, "カーソルの大きさの設定が読めないので、標準の大きさで避ける"
            );
        });
    }
    (status == 0).then_some(value)
}

/// カーソルの大きさ。読めなかった（0）ときは、標準の 32（96 DPI）を画面の拡大率に合わせる。
fn extent_or_standard(size: u32, dpi: u32) -> i32 {
    if size > 0 {
        return size as i32;
    }
    debug!(
        event = "shell_tooltip_cursor_size_unreadable",
        dpi, "カーソルの大きさが読めないので、標準の大きさで避ける"
    );
    (32 * dpi / 96) as i32
}

impl TooltipTurn {
    fn hide(&self, world: &World, id: TooltipId, cause: EndCause) {
        order(world, TooltipOrder::Hide { id });
        self.log_hidden(cause);
    }

    fn log_outcome(&self, reason: &str) {
        self.target.log_opportunity(self.seat, self.source, reason);
    }

    fn log_hidden(&self, cause: EndCause) {
        let TurnTarget::Region { scope, region } = &self.target;
        debug!(
            event = "shell_tooltip_hidden",
            seat = %self.seat,
            scope,
            region,
            ?cause,
            "ツールチップを終えた"
        );
    }

    fn warn_query_failed(&self, reason: &str) {
        let TurnTarget::Region { scope, region } = &self.target;
        warn!(
            event = "shell_tooltip_query_failed",
            seat = %self.seat,
            scope,
            region,
            reason,
            "tooltip の問い合わせが失敗したので、ツールチップを出さない"
        );
    }

    fn warn_show_failed(&self, reason: &str) {
        let TurnTarget::Region { scope, region } = &self.target;
        warn!(
            event = "shell_tooltip_show_failed",
            seat = %self.seat,
            scope,
            region,
            reason,
            "ツールチップを出せない"
        );
    }
}

impl TurnTarget {
    /// 機会 1 回の結果を残す（`reason` は出さなかった理由・出したときは空）。
    fn log_opportunity(&self, seat: GhostSeatId, source: TextSource, reason: &str) {
        let Self::Region { scope, region } = self;
        let source = match source {
            TextSource::None => "none",
            TextSource::Definition => "definition",
            TextSource::Shiori => "shiori",
        };
        debug!(
            event = "shell_tooltip_opportunity",
            seat = %seat,
            scope,
            region,
            source,
            shown = reason.is_empty(),
            reason,
            "ツールチップを出す機会の結果"
        );
    }
}

/// `\n` の 2 字と CR・CRLF を改行の文字にする（ほかは触らない・純粋）。
pub(crate) fn display_text(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace("\\n", "\n")
}

/// カーソルの点を中心に、上下左右へ `extent` ずつ取った矩形（純粋）。
pub(crate) fn cursor_box(at: (i32, i32), extent: i32) -> TooltipRect {
    let (x, y) = at;
    TooltipRect {
        left: x.saturating_sub(extent),
        top: y.saturating_sub(extent),
        right: x.saturating_add(extent),
        bottom: y.saturating_add(extent),
    }
}

#[cfg(test)]
#[path = "tooltip_turn_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tooltip_turn_state_tests.rs"]
pub(super) mod state_tests;
