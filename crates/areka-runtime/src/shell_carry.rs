//! ghost の読み直しでシェルの状態（スコープごとの表示中の面と着せ替え）を作り直した窓へ持ち越す。
//!
//! ghost の読み直しは自分自身への切替と同じく窓を閉じて作り直す。新しい窓のシェルは
//! 最初の `\s` まで出さない決まりで、読み直しは起動の挨拶を送らないので、
//! 控えが無いと姿が出ないまま残り、着せ替えも既定へ戻る。そこで、窓口自身の ghost の読み直しのときだけ:
//!
//! 1. 降ろす前に、表示層が最後に確立した各スコープのシェルの面と着せ替えの集合を控える
//!    （[`capture_for_reload`]）。
//! 2. 起こし直しが成功したら、控えを新しい結線（`RuntimeWiring`）へ渡す（[`hand_over`]）。
//! 3. 装着の相が、読み直したシェルにその面が在るかを確かめ（[`decide`]）、無ければ descript の既定の面
//!    （それも無ければ組み込みの既定の面）へ戻す。
//!    着せ替えは、読み直しの前のシェルの既定との差（台本で着た・脱いだ分）だけを、読み直したシェルの
//!    既定の上に、読み直したシェルの名前で `\![bind,カテゴリ,パーツ,1|0]` にし（[`decide_binds`]）、
//!    名前の無くなった着せ替えは落とす（シェルの descript の既定の書き換えは読み直しで効く）。
//! 4. 新しい seriko へ、着せ替えを `\![bind,…]` と、面を `\s[面]` と同じ合図で、着せ替えから先に送る
//!    （[`replay`]・面の出ていないスコープの着せ替えは状態だけが変わるので、最初の `Show` から着せ替えた
//!    姿になる）。seriko の状態・ループのアニメも台本と同じ道で立つ。
//!
//! 読み直しの前か後のシェルが合成シェルなら、着せ替えは借り口ごとの名前で控え、`\![bind,…]` を使わずに
//! 同じ借り口だけへ戻す（[`decide_dress`]・[`restore_dress`]）。
//!
//! シェル側のパターン（アニメ）の進行は持ち越さない（新しい seriko で最初から動く）。バルーンの面も
//! 持ち越さない（バルーンは台詞の外では見えず、次の台詞の `\b` が決める）。

use std::collections::BTreeMap;

use areka_emo_compose::{BindSet, SettledSurface, SurfaceRenumber};
use areka_seriko::{BIND_COMMAND, BindChoicePolicy, BindResolver, DefaultBinds, scope_namespace};
use bevy_ecs::world::World;
use dola::cue::{ActorKey, CueCommand, CueSink, TalkCue};
use dola::{DynamicValue, TimePoint, TimeSpan};
use tracing::{error, info, warn};

use super::frame::{RuntimeWiring, resolve_frame_now};
use super::session_hooks::SessionHooks;
use super::target_map::shell_target;
use areka_placement::descript_window_keys::fallback_candidates;
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;

#[path = "shell_carry_dress.rs"]
mod dress;
use dress::CarriedDress;
pub(crate) use dress::{decide_dress, restore_dress};

/// 控えたシェルの状態（スコープ → 表示中の面・最後に表示したときの着せ替えの集合）。
/// 非表示・未表示のスコープは `surfaces` に載らない。一度も表示していないスコープは `binds` にも載らない。
// 公開の `capture_for_reload`・`hand_over` が名指すので開ける
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellCarry {
    surfaces: BTreeMap<u32, u32>,
    binds: BTreeMap<u32, BindSet>,
    /// 合成シェルで面の出ていないスコープの、最後に出した面。
    hidden: BTreeMap<u32, u32>,
    /// 借り口ごとの名前に直した着せ替え（読み直しの前か後が合成シェルのときだけ使う）。隠れているスコープ・
    /// 一度も表示していないスコープ・窓の無いスコープの分も載る。
    dress: BTreeMap<u32, CarriedDress>,
    /// 読み直しの前のシェルの静的な着せ替えの既定（控えた着せ替えとの差が台本で着た・脱いだ分）。
    old_static: DefaultBinds,
}

impl ShellCarry {
    /// スコープの控えた面（無ければ `None`＝出し直さない）。
    pub(crate) fn surface(&self, scope: u32) -> Option<u32> {
        self.surfaces.get(&scope).copied()
    }

    /// スコープの控えた着せ替えの集合（無ければ `None`＝出し直さない）。
    pub(crate) fn binds(&self, scope: u32) -> Option<&BindSet> {
        self.binds.get(&scope)
    }

    /// 控えた番号を、読み直したシェル（既定 `new_static`）の番号へ直す表。
    pub(crate) fn renumber(&self, new_static: &DefaultBinds) -> SurfaceRenumber {
        SurfaceRenumber::between(self.old_static.lenders(), new_static.lenders())
    }

    /// 面の出ていないスコープの最後に出した面（無ければ `None`）。
    pub(crate) fn hidden(&self, scope: u32) -> Option<u32> {
        self.hidden.get(&scope).copied()
    }

    /// 着せ替えを借り口ごとの名前で戻すか（読み直しの前か後が合成シェル）。
    pub(crate) fn restores_by_lender(&self, new_static: &DefaultBinds) -> bool {
        self.old_static.lenders().is_composite() || new_static.lenders().is_composite()
    }

    /// 借り口ごとの名前に直したスコープごとの着せ替え（既定のままのスコープは載らない）。
    pub(crate) fn dress(&self) -> &BTreeMap<u32, CarriedDress> {
        &self.dress
    }

    /// 読み直しの前のシェルの静的な着せ替えの既定。
    pub(crate) fn old_static(&self) -> &DefaultBinds {
        &self.old_static
    }
}

/// 控えた面を読み直したシェルで出し直すときの決め方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarriedShow {
    /// 控えた面が読み直したシェルにも在る（番号は読み直したシェルのもの）。
    Carried(u32),
    /// 控えた面が無くなっていたので候補の並びの最初に在る面へ戻した。`passed_over` は、descript の
    /// 既定の面も無くて組み込みの既定の面へ落ちたときの descript の面。
    FellBack {
        missing: u32,
        to: u32,
        passed_over: Option<u32>,
    },
    /// 控えた面も候補の並びのどの面も無い（出さない）。`descript` は候補の先頭（descript の既定の面）で、
    /// 記録に候補の並びを載せるために持つ。
    Skipped { missing: u32, descript: u32 },
    /// 控えた面が無く、合成シェルに出せる候補も無い（出さない）。
    NoCandidate { missing: u32 },
}

impl CarriedShow {
    /// 出す面（出さないなら `None`）。
    pub(crate) fn surface(self) -> Option<u32> {
        match self {
            Self::Carried(id) | Self::FellBack { to: id, .. } => Some(id),
            Self::Skipped { .. } | Self::NoCandidate { .. } => None,
        }
    }
}

/// 出し直す着せ替え 1 件（`\![bind,category,part,1|0]` と同じ合図になる）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindReplay {
    pub category: String,
    pub part: String,
    pub on: bool,
}

/// 控えた着せ替えを読み直したシェルで出し直すときの決め方。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CarriedBinds {
    /// 出し直す着せ替え（着る方が先・脱ぐ方が後）。
    pub replays: Vec<BindReplay>,
    /// 読み直したシェルに名前が無く、出し直せない着せ替えの ID（`warn!` で残す）。
    pub dropped: Vec<u32>,
}

/// 控えた面 `carried` を読み直したシェルで出せるか決める（純粋）。同じ絵が在ればその番号、無ければ戻り先の
/// 候補の並び `candidates`（`areka_placement::measure::first_surfaces`）の最初に在る面、どれも無ければ出さない。
pub(crate) fn decide(
    renumber: &SurfaceRenumber,
    carried: u32,
    candidates: &[u32],
    exists: impl Fn(u32) -> bool,
) -> CarriedShow {
    let missing = carried;
    let descript = candidates.first().copied();
    match (renumber.settle(carried, candidates, exists), descript) {
        (SettledSurface::Carried(id), _) => CarriedShow::Carried(id),
        (SettledSurface::FellBack(to), _) => CarriedShow::FellBack {
            missing,
            to,
            passed_over: descript.filter(|&d| d != to),
        },
        (SettledSurface::Hidden, Some(descript)) => CarriedShow::Skipped { missing, descript },
        (SettledSurface::Hidden, None) => CarriedShow::NoCandidate { missing },
    }
}

/// 控えた着せ替えの集合 `carried` のうち、読み直しの前の既定 `old_static` との差（台本で着た・脱いだ分）
/// だけを、読み直したシェルの既定 `new_static` の上に名前表 `resolver` で出し直す合図にする（純粋）。
/// 着せ替えは ID（シェルの bindgroup の番号）で同じものとみなす。既定そのものの違い（descript の
/// `*.bindgroupN.default` の書き換え）は持ち越さない＝読み直したシェルの既定がそのまま効く。
///
/// - 台本で着た ID（`carried − old_static`）のうち新しい既定に無いもの → 名前があれば着る（`on`）・
///   無ければ落とす。
/// - 台本で脱いだ ID（`old_static − carried`）のうち新しい既定にあるもの → 名前があれば脱ぐ（`off`）・
///   無ければ落とす。ただし同じカテゴリを着る合図があり、そのカテゴリが複数可（`multiple`）でなければ
///   送らない（着る方の排他の置き換えが外す・mustselect の脱衣の警告を出さない）。
/// - 名前は scope の名前空間（0＝`sakura.*`・1＝`kero.*`・2 以上＝`char{N}.*`）の表で引く。名前空間が
///   無ければ違いは全部落とす（数の scope は必ず名前空間を持つので、今は起きない）。
pub fn decide_binds(
    scope: u32,
    carried: &BindSet,
    old_static: &BindSet,
    new_static: &BindSet,
    resolver: &BindResolver,
) -> CarriedBinds {
    let wear: Vec<u32> = carried
        .ids()
        .iter()
        .copied()
        .filter(|id| !old_static.contains(*id) && !new_static.contains(*id))
        .collect();
    let shed: Vec<u32> = old_static
        .ids()
        .iter()
        .copied()
        .filter(|id| !carried.contains(*id) && new_static.contains(*id))
        .collect();
    let Some(ns) = scope_namespace(&ActorKey::from(scope.to_string())) else {
        return CarriedBinds {
            replays: Vec::new(),
            dropped: wear.into_iter().chain(shed).collect(),
        };
    };
    let mut out = CarriedBinds::default();
    for id in wear {
        match resolver.name_of(ns, id) {
            Some((category, part)) => out.replays.push(BindReplay {
                category: category.to_owned(),
                part: part.to_owned(),
                on: true,
            }),
            None => out.dropped.push(id),
        }
    }
    let worn: Vec<String> = out.replays.iter().map(|r| r.category.clone()).collect();
    for id in shed {
        match resolver.name_of(ns, id) {
            Some((category, _))
                if worn.iter().any(|c| c == category)
                    && resolver.policy(ns, category) != BindChoicePolicy::Multiple => {}
            Some((category, part)) => out.replays.push(BindReplay {
                category: category.to_owned(),
                part: part.to_owned(),
                on: false,
            }),
            None => out.dropped.push(id),
        }
    }
    out
}

/// スコープの並びと「スコープ → 表示中の面」「スコープ → 最後に表示した着せ替え」の読み手と、
/// 読み直しの前のシェルの既定 `old_static` から控えを組む（純粋）。
pub fn snapshot(
    scopes: impl IntoIterator<Item = u32>,
    current: impl Fn(u32) -> Option<u32>,
    binds: impl Fn(u32) -> Option<BindSet>,
    old_static: DefaultBinds,
) -> ShellCarry {
    let mut carry = ShellCarry {
        old_static,
        ..ShellCarry::default()
    };
    for scope in scopes {
        if let Some(id) = current(scope) {
            carry.surfaces.insert(scope, id);
        }
        if let Some(set) = binds(scope) {
            carry.binds.insert(scope, set);
        }
    }
    carry
}

/// 窓口自身の ghost の読み直しのときだけ、降ろす前に表示中の面と着せ替えを控える（それ以外は
/// `None`＝今までどおり）。結線か窓の一覧が無ければ空の控え（`warn!` を 1 件）。
/// 前の読み直しの控えがまだ装着に使われていなければ、それをそのまま返す。
/// 門の答え `carries`（`reload::carries_shell_state`）は呼び手が渡す。
pub fn capture_for_reload(
    world: &World,
    seat: Option<GhostSeatId>,
    carries: bool,
) -> Option<ShellCarry> {
    if !carries {
        return None;
    }
    let wiring = seat.and_then(|seat| in_seat_map::<RuntimeWiring>(world, seat));
    if let Some(pending) = wiring.and_then(|wiring| wiring.shell_carry.clone()) {
        info!(
            event = "reload_shell_carry_kept",
            seat = seat.map(GhostSeatId::get),
            ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
            "前の読み直しの控えがまだ使われていないので、そのまま持ち越す"
        );
        return Some(pending);
    }
    let (Some(wiring), Some(windows)) = (wiring, seat.and_then(|seat| seat_windows(world, seat)))
    else {
        warn!(
            event = "reload_shell_carry_unavailable",
            seat = seat.map(GhostSeatId::get),
            ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
            "表示の結線か窓の一覧が無いので、読み直しの前の面を控えられない"
        );
        return Some(ShellCarry::default());
    };
    let presenter = wiring.presenter();
    let sink = seat.and_then(|seat| (SessionHooks::of(world).seriko_sink)(world, seat));
    if sink.is_none() {
        warn!(
            event = "reload_shell_carry_unavailable",
            seat = seat.map(GhostSeatId::get),
            ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
            "seriko の送り手が無いので、読み直しの前の着せ替えを控えられない（面だけ持ち越す）"
        );
    }
    let scopes = || windows.scopes().filter_map(|s| u32::try_from(s).ok());
    let mut carry = snapshot(
        scopes(),
        |scope| presenter.current_surface_id(shell_target(scope)),
        |scope| {
            presenter.last_binds(shell_target(scope))?;
            sink.and_then(|s| s.worn_binds(scope))
        },
        wiring.static_binds.clone(),
    );
    if let Some(sink) = sink {
        carry.hidden = scopes()
            .filter(|&scope| carry.surface(scope).is_none())
            .filter_map(|scope| Some((scope, sink.last_surface(scope)?)))
            .collect();
        carry.dress = (sink.dressed_scopes().into_iter())
            .filter_map(|scope| {
                let (defaults, names) = (&wiring.static_binds, &wiring.bind_resolver);
                Some((scope, CarriedDress::capture(sink, scope, defaults, names)?))
            })
            .collect();
    }
    info!(
        event = "reload_shell_captured",
        seat = seat.map(GhostSeatId::get),
        ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
        surfaces = ?carry.surfaces,
        binds = ?carry.binds,
        old_static = ?carry.old_static,
        "読み直しの前に表示中の面と着せ替えを控えた"
    );
    Some(carry)
}

/// 起こし直しが成功した後に、控えを新しい結線へ渡す（装着の相が 1 度だけ使う）。`None` なら何もしない。
pub fn hand_over(world: &mut World, seat: Option<GhostSeatId>, carry: Option<ShellCarry>) {
    let Some(carry) = carry else {
        return;
    };
    match seat.and_then(|seat| in_seat_map_mut::<RuntimeWiring>(world, seat)) {
        Some(wiring) => wiring.shell_carry = Some(carry),
        None => warn!(
            event = "reload_shell_carry_unavailable",
            seat = seat.map(GhostSeatId::get),
            ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
            "新しい表示の結線が無いので、読み直しの前の面を渡せない"
        ),
    }
}

/// 面の出ていないスコープの最後に出した面 `hidden`（読み直したシェルの番号）を、置き場のゴーストの seriko へ、
/// 表示を変えずに送る。今の借り口を引く着せ替えの合図より前（[`replay`] の前）に呼ぶ。
pub(crate) fn restore_hidden(world: &World, seat: GhostSeatId, hidden: &[(u32, u32)]) {
    if hidden.is_empty() {
        return;
    }
    let Some(sink) = (SessionHooks::of(world).seriko_sink)(world, seat) else {
        warn!(
            event = "reload_shell_replay_unavailable",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "置き場のゴーストの seriko が無いので、隠れているスコープの最後の面を渡せない"
        );
        return;
    };
    for &(scope, surface) in hidden {
        sink.send_last_surface(scope, surface);
    }
}

/// 装着の相で決めた面と着せ替えを置き場のゴーストの seriko へ、着せ替えは `\![bind,…]`・面は
/// `\s[面]` と同じ合図で送る（着せ替えが先: 面の出ていないスコープの着せ替えは状態だけが変わり、
/// 続く面の最初の `Show` が着せ替えた集合を載せる＝既定の姿が 1 度も出ない）。決め方ごとに記録を 1 件残す（戻した・出さない・落とした
/// は `warn!`）。送り手が無ければ決め方の記録は出さず、`reload_shell_replay_unavailable` の `warn!` を 1 件だけ残す。
pub fn replay(
    world: &World,
    seat: GhostSeatId,
    shows: &[(u32, CarriedShow)],
    binds: &[(u32, CarriedBinds)],
) {
    if shows.is_empty() && binds.is_empty() {
        return;
    }
    // 送り手を先に確かめる: 無いのに「出し直す」と書かない。
    let Some(sink) = (SessionHooks::of(world).seriko_sink)(world, seat) else {
        warn!(
            event = "reload_shell_replay_unavailable",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "置き場のゴーストの seriko が無いので、読み直しの前の面を出し直せない"
        );
        return;
    };
    let mut sink = sink.clone();
    let Some(frame_now) = resolve_frame_now(None, world) else {
        error!(
            event = "reload_shell_replay_no_frame_time",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "フレームの時刻が無いので、読み直しの前の面を出し直せない"
        );
        return;
    };
    for (scope, decided) in binds {
        for r in &decided.replays {
            info!(
                event = "reload_shell_bind_restored",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                category = %r.category,
                part = %r.part,
                on = r.on,
                "読み直しの前の着せ替えを出し直す"
            );
        }
        for id in &decided.dropped {
            warn!(
                event = "reload_shell_bind_dropped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope, id, "読み直しの前の着せ替えが読み直したシェルで名前を持たない——持ち越さない"
            );
        }
    }
    for &(scope, show) in shows {
        match show {
            CarriedShow::Carried(id) => info!(
                event = "reload_shell_restored",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                surface = id,
                "読み直しの前の面を出し直す"
            ),
            CarriedShow::FellBack {
                missing,
                to,
                passed_over,
            } => warn!(
                event = "reload_shell_fell_back",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                missing,
                to,
                ?passed_over,
                "読み直しの前の面が読み直したシェルに無い——既定の面を出す"
            ),
            CarriedShow::Skipped { missing, descript } => warn!(
                event = "reload_shell_skipped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                missing,
                candidates = ?fallback_candidates(scope as usize, descript),
                "読み直しの前の面も既定の面も読み直したシェルに無い——面を出さない"
            ),
            CarriedShow::NoCandidate { missing } => warn!(
                event = "reload_shell_skipped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                missing,
                candidates = %"[]",
                "読み直しの前の面も既定の面も読み直したシェルに無い——面を出さない"
            ),
        }
    }
    emit_binds(&mut sink, frame_now, binds);
    emit_shows(&mut sink, frame_now, shows);
}

/// 出す面ごとに解いた面を出す合図（起点はフレームの時刻・at 0・長さ 0）を送る（出さないものは送らない）。
pub(crate) fn emit_shows(sink: &mut impl CueSink, origin: TimePoint, shows: &[(u32, CarriedShow)]) {
    for &(scope, show) in shows {
        if let Some(id) = show.surface() {
            sink.emit(cue(origin, scope, CueCommand::ShowSurface { id }));
        }
    }
}

/// 出し直す着せ替えごとに `\![bind,カテゴリ,パーツ,1|0]` と同じ合図（起点はフレームの時刻・at 0・長さ 0）を送る。
pub(crate) fn emit_binds(
    sink: &mut impl CueSink,
    origin: TimePoint,
    binds: &[(u32, CarriedBinds)],
) {
    for (scope, decided) in binds {
        for r in &decided.replays {
            let params = [
                r.category.as_str(),
                r.part.as_str(),
                if r.on { "1" } else { "0" },
            ]
            .into_iter()
            .map(|t| DynamicValue::String(t.to_owned()))
            .collect();
            sink.emit(cue(
                origin,
                *scope,
                CueCommand::Custom {
                    command: BIND_COMMAND.to_owned(),
                    params: DynamicValue::Array(params),
                },
            ));
        }
    }
}

fn cue(origin: TimePoint, scope: u32, command: CueCommand) -> TalkCue {
    TalkCue::scheduled(
        origin,
        TimeSpan::ZERO,
        ActorKey::from(scope.to_string()),
        command,
        TimeSpan::ZERO,
    )
}

#[cfg(test)]
#[path = "shell_carry_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "shell_carry_reload_tests.rs"]
mod reload_tests;

// areka-runtime のテストと本体のテストの両方が使う補助。
#[cfg(any(test, feature = "test-support"))]
#[path = "shell_carry_test_support.rs"]
pub mod test_support;
