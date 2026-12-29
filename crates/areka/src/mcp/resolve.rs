//! 宛先のゴーストの解決。World から起きているゴーストを読む薄い配線と、`ghost_name` を解く純粋な判断と、宛先の kanade へ 1 通送って後から答える配線（[`ask_kanade`]）を置く。

use std::path::PathBuf;

use areka_actor::{ReplyError, ReplySender, reply_channel};
use areka_kanade::KanadeMsg;
use areka_mcp::ToolOutcome;
use areka_mcp::tools::{ReplyTo, outcome};
use bevy_ecs::world::World;

use areka_interface::reload_in_flight::ReloadInFlight;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, in_seat_map};
use areka_session::ghost_session::GhostSeats;

/// 起動中のゴースト 1 体（World も実行系も持たない値）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ActiveGhost {
    /// そのゴーストの席。
    pub seat: GhostSeatId,
    /// descript の `name`（無い・空なら None）。
    pub name: Option<String>,
    /// descript の `sakura.name`＝本体側名（無い・空なら None）。
    pub sakura_name: Option<String>,
    /// ルートフォルダ（`ghost/<フォルダ名>`）の絶対パス。
    pub root: PathBuf,
}

/// `ghost_name` が無いときの扱い（空文字は含まない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Omitted {
    UseActive,
    /// `NG:Specified ghost is not active`。
    Reject,
}

pub(crate) const NOT_ACTIVE: &str = "Specified ghost is not active";
pub(crate) const CANNOT_FIND: &str = "Cannot find active ghost from specified name";

/// World から起動中のゴーストを起きた順に読む（実行系の無い席・空の席は数えない）。
/// LogSink へ倒れた単位も実行系があれば数える。切替の途中の席は空。
pub(crate) fn active(world: &World) -> Vec<ActiveGhost> {
    let (Some(index), Some(seats)) = (
        world.get_resource::<GhostSeatIndex>(),
        world.get_non_send::<GhostSeats>(),
    ) else {
        return Vec::new();
    };
    index
        .in_boot_order()
        .filter_map(|seat| {
            let session = seats.get(seat)?;
            session.runtime()?;
            let names = session.names();
            let name = names.and_then(|n| n.name.clone()).filter(|n| !n.is_empty());
            let sakura_name = names
                .and_then(|n| n.sakura_name.clone())
                .filter(|n| !n.is_empty());
            Some(ActiveGhost {
                seat,
                name,
                sakura_name,
                root: absolute(session.ghost_dir()),
            })
        })
        .collect()
}

/// 起きた順の席のうち、`actives` に在る席と、実行系が無くても読み直しの印のある席を数える（get_status の宛先）。
///
/// 印だけの席の名前は印の `ghost` 欄（本体側名は無し）、ルートフォルダは席の `ghost_dir`（席が無ければ空）。
pub(crate) fn active_or_reloading(world: &World, actives: &[ActiveGhost]) -> Vec<ActiveGhost> {
    let Some(index) = world.get_resource::<GhostSeatIndex>() else {
        return actives.to_vec();
    };
    let seats = world.get_non_send::<GhostSeats>();
    index
        .in_boot_order()
        .filter_map(|seat| {
            if let Some(ghost) = actives.iter().find(|g| g.seat == seat) {
                return Some(ghost.clone());
            }
            let mark = in_seat_map::<ReloadInFlight>(world, seat)?;
            Some(ActiveGhost {
                seat,
                name: Some(mark.ghost.clone()),
                sakura_name: None,
                root: seats
                    .and_then(|s| s.get(seat))
                    .map(|s| absolute(s.ghost_dir()))
                    .unwrap_or_default(),
            })
        })
        .collect()
}

fn absolute(dir: &std::path::Path) -> PathBuf {
    std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// kanade へ 1 通送って返事を `later` で覗くツールの、名・答えの文言・記録の `event`。
#[derive(Clone, Copy)]
pub(crate) struct KanadeAsk {
    /// 記録の文の頭に付けるツールの名。
    pub tool: &'static str,
    /// 送るものの呼び名（送れないときの記録の文に入れる）。
    pub what: &'static str,
    /// 置き場に送り口が無いときの本文。
    pub unavailable: &'static str,
    /// 送り口が無いとき（`warn!`）。
    pub unavailable_event: &'static str,
    /// kanade が止まっていて送れないとき（`debug!`）。
    pub gone_event: &'static str,
    /// 返事の前に返信端が落ちたとき（`debug!`）。
    pub dropped_event: &'static str,
}

/// 宛先の kanade へ `msg` が組んだ 1 通を送り、返事は待たずに `later` へ預けて届いたら `answer` で答える。
///
/// 送り口が無い・送れない・返事の前に返信端が落ちたときは記録を残して `NG:` で答える（落ちたときと
/// 送れないときは「降りた」の文言）。`ghost` は送り口が無いときの `warn!` の欄にだけ使う。
pub(crate) fn ask_kanade<T: Send + 'static>(
    world: &mut World,
    ghost: &ActiveGhost,
    ghost_name: Option<&str>,
    ask: KanadeAsk,
    reply: ReplyTo,
    msg: impl FnOnce(ReplySender<T>) -> KanadeMsg,
    answer: impl FnMut(T, &'static str) -> ToolOutcome + 'static,
) {
    ask_kanade_covered(world, ghost, ghost_name, ask, reply, msg, answer, |_| None);
}

/// `ask_kanade` に覆いを足したもの。`cover` が `Some` を返したら、その場でそれを答えにする。
///
/// 覆いは送る前（送り口が無い・送れない場合を含む）と、返事を覗く毎フレームに確かめる。覗く枝では返事を
/// 先に受け取ってから覆いを確かめる（返事より先に送られた変化を覆いが見落とさないため）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn ask_kanade_covered<T: Send + 'static>(
    world: &mut World,
    ghost: &ActiveGhost,
    ghost_name: Option<&str>,
    ask: KanadeAsk,
    reply: ReplyTo,
    msg: impl FnOnce(ReplySender<T>) -> KanadeMsg,
    mut answer: impl FnMut(T, &'static str) -> ToolOutcome + 'static,
    mut cover: impl FnMut(&mut World) -> Option<ToolOutcome> + 'static,
) {
    if let Some(covered) = cover(world) {
        reply.send(covered);
        return;
    }
    let gone = resolve(&[], ghost_name, Omitted::UseActive)
        .err()
        .unwrap_or(NOT_ACTIVE);
    let kanade = world
        .get_non_send::<GhostSeats>()
        .and_then(|seats| seats.get(ghost.seat))
        .and_then(|session| session.kanade())
        .cloned();
    let Some(kanade) = kanade else {
        tracing::warn!(
            event = ask.unavailable_event,
            ghost = listed_value(ghost).as_str(),
            "[mcp] {}: 宛先のゴーストの kanade の送り口が見つからない",
            ask.tool
        );
        reply.send(outcome::ng(ask.unavailable));
        return;
    };
    let (tx, rx) = reply_channel::<T>();
    if kanade.send(msg(tx)).is_err() {
        tracing::debug!(
            event = ask.gone_event,
            "[mcp] {}: kanade が止まっていて{}を送れない",
            ask.tool,
            ask.what
        );
        reply.send(outcome::ng(gone));
        return;
    }
    super::later(world, reply, move |world| {
        let got = rx.try_recv();
        if let Some(covered) = cover(world) {
            return Some(covered);
        }
        match got {
            Ok(None) => None,
            Ok(Some(value)) => Some(answer(value, gone)),
            // `Timeout` は `try_recv` からは返らない。型の上の腕は「降りた」に倒す。
            Err(ReplyError::Dropped | ReplyError::Timeout) => {
                tracing::debug!(
                    event = ask.dropped_event,
                    "[mcp] {}: 返事の前に kanade の返信端が落ちた",
                    ask.tool
                );
                Some(outcome::ng(gone))
            }
        }
    });
}

/// 解決の判断（純粋）。`actives` は起きた順。省けば最も後に起きた席、渡されれば一覧の順で最初に
/// 当たった席（2 つ以上当たれば記録する）。失敗は `NG:` の後ろに付ける理由。
/// 名前と本体側名は、渡された文字列の前後の空白を除き半角の英字の大小を同じとみなして比べる。
/// フルパスは渡された文字列のまま比べ、絶対化しない（相対パス・フォルダ名だけは一致しない）。
/// 相方の名前・`sakura.name2` は見ない。空文字・空白だけは何にも当たらず `CANNOT_FIND`。
/// 返すのは起動中のゴーストの値そのもの（綴りは残らない）。
pub(crate) fn resolve<'a>(
    actives: &'a [ActiveGhost],
    ghost_name: Option<&str>,
    omitted: Omitted,
) -> Result<&'a ActiveGhost, &'static str> {
    resolve_displayed(actives, ghost_name, omitted, None)
}

/// [`resolve`] に、交代モードの表示中の席を足したもの。省いたときだけ、その席が `actives` に
/// 在れば最も後の席より先に宛先にする（無ければ最も後の席）。
pub(crate) fn resolve_displayed<'a>(
    actives: &'a [ActiveGhost],
    ghost_name: Option<&str>,
    omitted: Omitted,
    displayed: Option<GhostSeatId>,
) -> Result<&'a ActiveGhost, &'static str> {
    let Some(given) = ghost_name else {
        return match omitted {
            Omitted::Reject => Err(NOT_ACTIVE),
            Omitted::UseActive => actives
                .iter()
                .find(|g| Some(g.seat) == displayed)
                .or_else(|| actives.last())
                .ok_or(NOT_ACTIVE),
        };
    };
    let trimmed = given.trim();
    let same_name = |n: &Option<String>| {
        n.as_deref()
            .is_some_and(|n| n.eq_ignore_ascii_case(trimmed))
    };
    let mut hits = actives
        .iter()
        .filter(|g| same_name(&g.name) || same_name(&g.sakura_name) || same_path(given, &g.root));
    let first = hits.next().ok_or(CANNOT_FIND)?;
    let others: Vec<String> = hits.map(listed_value).collect();
    if !others.is_empty() {
        tracing::warn!(
            event = "mcp_ghost_name_ambiguous",
            seat = %first.seat,
            ghost = listed_value(first).as_str(),
            others = ?others,
            "[mcp] ghost_name が 2 体以上に当たった——起きた順で先の席を宛先にする"
        );
    }
    Ok(first)
}

/// 一覧に出す値（`name`、無ければルートフォルダのフルパス・末尾の区切りなし）。
/// script の記録の名と同じ作り（`areka_ghost::config::listed_name`）。
pub(crate) fn listed_value(ghost: &ActiveGhost) -> String {
    areka_ghost::config::listed_name(ghost.name.as_deref(), &ghost.root)
}

/// フルパスの照合（大文字小文字・区切り・末尾の区切りの差を同じとみなす）。
fn same_path(given: &str, root: &std::path::Path) -> bool {
    areka_session::ghost_session::ghost_seats::same_folder(given, &root.to_string_lossy())
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod resolve_tests;

#[cfg(test)]
#[path = "resolve_seats_tests.rs"]
pub(super) mod resolve_seats_tests;
