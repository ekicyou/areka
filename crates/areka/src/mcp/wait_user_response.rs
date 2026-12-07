//! `wait_user_response` の処理（照会・答えの書式・協定世界時・待ちの置き場と覗き）。

use std::fmt::Write as _;
use std::time::Instant;

use areka_input::user_response::{
    self, KindSet, ResponseBody, ResponseKind, ResponseRecord, Snapshot,
};
use areka_kanade::{ClickButton, MouseButton, MouseEventKind};
use areka_mcp::tools::wait_user_response::Args;
use areka_mcp::tools::{ReplyTo, outcome};
use bevy_ecs::world::World;
use tracing::debug;
use wintf::ecs::world::TickWaker;

use super::resolve::{self, ActiveGhost, Omitted};

/// 0 件の答えの 2 行目。
pub(crate) const NO_RESPONSES: &str = "(no responses)";

/// 照会の条件（引数を検査の後の型へ詰め替えたもの）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Query {
    pub kinds: KindSet,
    /// 記録と同じ切り方をした一覧の名（無ければ全ゴースト）。
    pub ghost: Option<String>,
    pub since_id: u64,
    pub max_count: Option<usize>,
}

/// 待ちの置き場（World の NonSend・`mcp::install` が置き `mcp::close` が外す）。
pub(crate) struct ResponseWaits(Vec<Waiter>);

/// 合う記録か期限を待つ 1 件。
pub(super) struct Waiter {
    pub query: Query,
    pub deadline: Instant,
    /// 照会を済ませた最新の番号（これより後に積まれたら照会し直す）。
    pub checked_through: u64,
    pub reply: ReplyTo,
}

/// 入口。ゴースト名を解き、合う記録があるか待たない指定ならその場で答え、無ければ待ちを積む。
pub(super) fn handle(world: &mut World, actives: &[ActiveGhost], args: Args, reply: ReplyTo) {
    let query = match query_of(actives, &args) {
        Ok(query) => query,
        Err(reason) => return reply.send(outcome::ng(reason)),
    };
    let wait = args.wait();
    let watched = if wait.is_zero() {
        None
    } else {
        world
            .get_non_send::<ResponseWaits>()
            .map(|waits| kinds_of(&waits.0))
    };
    // 照会より先に起こす種別へ足す。照会の後・積む前に積まれた記録でも tick が起きる。
    if let Some(kinds) = watched {
        user_response::set_wake_kinds(union(kinds, query.kinds));
    }
    let snapshot = user_response::snapshot(query.kinds, query.since_id);
    if let Some(text) = answer(&snapshot, &query) {
        if let Some(kinds) = watched {
            user_response::set_wake_kinds(kinds);
        }
        return reply.send(outcome::value(text));
    }
    if wait.is_zero() {
        return reply.send(outcome::value(empty_answer(
            snapshot.latest_id,
            snapshot.missed,
        )));
    }
    // 置き場が無い（閉じた後）なら返事がここで落ちて "areka is shutting down" になる。
    let Some(mut waits) = world.get_non_send_mut::<ResponseWaits>() else {
        return;
    };
    debug!(
        since_id = query.since_id,
        checked_through = snapshot.latest_id,
        wait_ms = wait.as_millis() as u64,
        "MCP: wait_user_response の待ちを積んだ"
    );
    waits.0.push(Waiter {
        query,
        deadline: Instant::now() + wait,
        // 照会の後に `latest_id()` を引き直すと、その間に積まれた記録を期限まで見落とす。
        checked_through: snapshot.latest_id,
        reply,
    });
    TickWaker::new().wake_after(wait);
}

/// 待ちの置き場を置く。
pub(super) fn install(world: &mut World) {
    world.insert_non_send(ResponseWaits(Vec::new()));
}

/// 待ちの置き場を外す。預かった返事が落ちて "areka is shutting down" になる。
pub(super) fn close(world: &mut World) {
    world.remove_non_send::<ResponseWaits>();
    user_response::set_wake_kinds(KindSet::default());
}

/// 預かった待ちを覗く（`drain` の末尾で毎 tick）。待ちが無ければ置き場の取り出し 1 回だけ。
pub(super) fn poll(world: &mut World) {
    let Some(mut waits) = world.get_non_send_mut::<ResponseWaits>() else {
        return;
    };
    if waits.0.is_empty() {
        return;
    }
    let now = Instant::now();
    let (kinds, earliest) = poll_waits(
        &mut waits.0,
        now,
        user_response::latest_id(),
        user_response::snapshot,
    );
    user_response::set_wake_kinds(kinds);
    // 預かる期限は全体で最も早い 1 つだけで、来たら消えるので毎回入れ直す。
    if let Some(deadline) = earliest {
        TickWaker::new().wake_after(deadline.saturating_duration_since(now));
    }
}

/// 覗きの中核。答えた・期限の来た・待つ側の居ない待ちを外し、残る待ちの種別の和と最も早い期限を返す。
fn poll_waits(
    waits: &mut Vec<Waiter>,
    now: Instant,
    latest_id: u64,
    mut read: impl FnMut(KindSet, u64) -> Snapshot,
) -> (KindSet, Option<Instant>) {
    let mut kinds = KindSet::default();
    let mut earliest: Option<Instant> = None;
    let mut i = 0;
    while i < waits.len() {
        let waiter = &mut waits[i];
        if waiter.reply.is_abandoned() {
            waits.swap_remove(i);
            continue;
        }
        let expired = now >= waiter.deadline;
        if expired || waiter.checked_through < latest_id {
            let snapshot = read(waiter.query.kinds, waiter.query.since_id);
            waiter.checked_through = snapshot.latest_id;
            let text = answer(&snapshot, &waiter.query)
                .or_else(|| expired.then(|| empty_answer(snapshot.latest_id, snapshot.missed)));
            if let Some(text) = text {
                debug!(
                    latest_id = snapshot.latest_id,
                    expired, "MCP: wait_user_response の待ちに答えた"
                );
                waits.swap_remove(i).reply.send(outcome::value(text));
                continue;
            }
        }
        kinds = union(kinds, waiter.query.kinds);
        earliest = Some(earliest.map_or(waiter.deadline, |e| e.min(waiter.deadline)));
        i += 1;
    }
    (kinds, earliest)
}

fn kinds_of(waits: &[Waiter]) -> KindSet {
    waits
        .iter()
        .fold(KindSet::default(), |set, w| union(set, w.query.kinds))
}

fn union(a: KindSet, b: KindSet) -> KindSet {
    ResponseKind::ALL
        .into_iter()
        .filter(|&k| b.contains(k))
        .fold(a, KindSet::with)
}

/// 引数を照会の条件にする。動いていないゴースト名は `NG:` の理由。
fn query_of(actives: &[ActiveGhost], args: &Args) -> Result<Query, &'static str> {
    let ghost = match args.ghost_name.as_deref() {
        None => None,
        Some(given) => {
            let mut name =
                resolve::listed_value(resolve::resolve(actives, Some(given), Omitted::Reject)?);
            user_response::fit_text(&mut name);
            Some(name)
        }
    };
    let kinds = args
        .kinds
        .iter()
        .filter_map(|name| ResponseKind::from_name(name))
        .fold(KindSet::default(), KindSet::with);
    Ok(Query {
        kinds: if kinds.is_empty() {
            KindSet::ALL
        } else {
            kinds
        },
        ghost,
        since_id: args.since_id.map_or(0, |n| n.max(0).unsigned_abs()),
        max_count: args
            .max_count
            .map(|n| usize::try_from(n.max(0)).unwrap_or(usize::MAX)),
    })
}

/// 純粋な答え（照会の結果から書式まで）。合う記録が無ければ None。
/// `max_count` が 0 でも合う記録があれば記録 0 件の答えを返す（待たない）。
fn answer(snapshot: &Snapshot, query: &Query) -> Option<String> {
    let matched: Vec<&ResponseRecord> = snapshot
        .records
        .iter()
        .map(|r| &**r)
        .filter(|r| query.ghost.as_deref().is_none_or(|g| *r.ghost == *g))
        .collect();
    if matched.is_empty() {
        return None;
    }
    let keep = query.max_count.unwrap_or(usize::MAX);
    let shown = &matched[matched.len().saturating_sub(keep)..];
    if shown.is_empty() {
        return Some(empty_answer(snapshot.latest_id, snapshot.missed));
    }
    let mut text = header(snapshot.latest_id, snapshot.missed);
    for record in shown {
        text.push_str("\r\n");
        text.push_str(&render(record));
    }
    Some(text)
}

fn header(latest_id: u64, missed: bool) -> String {
    format!("latest_id={latest_id} missed={missed}")
}

/// 合う記録が無いときの答え（期限・待たない指定）。
pub(super) fn empty_answer(latest_id: u64, missed: bool) -> String {
    format!("{}\r\n{NO_RESPONSES}", header(latest_id, missed))
}

/// 記録 1 件を 1 行にする（文字列の値は引用して逃がすので改行を含まない）。
fn render(record: &ResponseRecord) -> String {
    let mut line = format!(
        "#{} {} [{}] {} : ",
        record.id,
        utc_text(record.at_unix_secs),
        record.kind().name(),
        record.ghost
    );
    match &record.body {
        ResponseBody::Answer(a) => {
            let _ = write!(
                line,
                "scope={} to_ghost={} id={} text={} refs=[{}]",
                a.scope,
                a.to_ghost,
                quoted(&a.id),
                quoted(&a.text),
                a.references
                    .iter()
                    .map(|r| quoted(r))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            if record.dropped_references > 0 {
                let _ = write!(line, " refs_truncated={}", record.dropped_references);
            }
        }
        ResponseBody::Mouse(m) => {
            let _ = write!(line, "scope={} x={} y={}", m.scope, m.x, m.y);
            let region = || m.region.as_deref().map_or("none".to_string(), quoted);
            let _ = match m.kind {
                MouseEventKind::ButtonUp {
                    button,
                    second_of_double,
                } => write!(
                    line,
                    " button={} region={} second_of_double={second_of_double}",
                    click_button(button),
                    region()
                ),
                MouseEventKind::DoubleClick { button } => {
                    let button = match button {
                        MouseButton::Left => "left",
                        MouseButton::Right => "right",
                    };
                    write!(line, " button={button} region={}", region())
                }
                MouseEventKind::Wheel { delta } => {
                    write!(line, " delta={delta} region={}", region())
                }
                MouseEventKind::DragStart => write!(line, " edge=start"),
                MouseEventKind::DragEnd => write!(line, " edge=end"),
                MouseEventKind::Move => write!(line, " region={}", region()),
                // 出入りは履歴に積まれない。
                MouseEventKind::Hover(_) => Ok(()),
            };
        }
    }
    line
}

fn click_button(button: ClickButton) -> &'static str {
    match button {
        ClickButton::Left => "left",
        ClickButton::Right => "right",
        ClickButton::Middle => "middle",
        ClickButton::XButton1 => "x1",
        ClickButton::XButton2 => "x2",
    }
}

/// `"` で囲み、`\`・`"`・CR・LF・TAB を逃がす。
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// UNIX 秒 → `YYYY-MM-DDTHH:MM:SSZ`（先発グレゴリオ暦。日数から年月日は Howard Hinnant の civil_from_days）。
fn utc_text(secs: u64) -> String {
    let days = secs / 86_400;
    let rest = secs % 86_400;
    // 1970-01-01 を 0000-03-01 起点の日数へずらし、400 年（146,097 日）の周期で割る。
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

#[cfg(test)]
#[path = "wait_user_response_tests.rs"]
mod wait_user_response_tests;
