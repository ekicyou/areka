//! 窓の組（`\![set,sticky-window,...]`・descript の `seriko.sticky-window`）の帳簿と、
//! ID の並びの読み（純・Win32 非依存）。
//!
//! 拒否は値（[`StickyReject`]）で返し、記録は World の側の薄い関数が出す。
//! 台本の指令と descript の値は同じ読み（[`parse_sticky_tokens`]）を通る。
//!
//! 不変条件: どの ID も高々 1 つの組に入る。組は 2 つ以上の ID を持つ。descript の組は
//! 高々 1 つ（descript のキーは 1 つ）。

use std::collections::BTreeSet;

use bevy_ecs::prelude::*;
use tracing::{info, warn};

use super::follow::sync_drag_writer;
use super::seat::{GhostSeatId, seat_ghost_name};
use super::seat_windows::{put_seat_state, seat_state, seat_state_mut};
use super::spawn::{CharWindowMarker, GhostWindowMarker};
use super::zorder_group_ledger::parse_scope_id;

/// 組の出どころ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickySource {
    /// 台本の `\![set,sticky-window,...]`。
    Script,
    /// シェルの descript の `seriko.sticky-window`。
    Descript,
}

/// 窓の組 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickyGroup {
    /// 並び順に意味を持たせない。
    pub members: BTreeSet<u32>,
    pub source: StickySource,
}

/// 組を作らずに捨てた理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StickyReject {
    /// 数として読めない ID（受け取ったままの綴り）。
    UnparsableToken { token: String },
    /// 同じ ID の重ね書き。
    DuplicateScope { scope: u32 },
    /// 異なる ID が 2 つ未満。
    TooFewScopes { count: usize },
    /// 既にほかの組（descript の組を含む）に入っている ID（昇順）。
    AlreadyGrouped { scopes: Vec<u32> },
}

/// ID の並びを読む。各 ID は前後の空白を除いて `parse_scope_id`（ASCII の数字だけ・あふれは
/// 拒否）で読む。検査の順: 数でない → 同じ ID の重ね書き → 異なる ID が 2 つ未満。
/// 上限は置かない。
pub fn parse_sticky_tokens<S: AsRef<str>>(tokens: &[S]) -> Result<BTreeSet<u32>, StickyReject> {
    let mut scopes = Vec::with_capacity(tokens.len());
    for token in tokens {
        let token = token.as_ref();
        let scope = parse_scope_id(token.trim()).ok_or_else(|| StickyReject::UnparsableToken {
            token: token.to_string(),
        })?;
        scopes.push(scope);
    }
    let mut members = BTreeSet::new();
    for scope in scopes {
        if !members.insert(scope) {
            return Err(StickyReject::DuplicateScope { scope });
        }
    }
    if members.len() < 2 {
        return Err(StickyReject::TooFewScopes {
            count: members.len(),
        });
    }
    Ok(members)
}

/// 窓の組の帳簿（席の entity に付く）。
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct StickyGroupLedger {
    /// 作った順。
    groups: Vec<StickyGroup>,
}

impl StickyGroupLedger {
    /// 台本の組を足す。重なりがあれば何も変えずに拒否。
    pub fn try_add_script_group(&mut self, members: BTreeSet<u32>) -> Result<(), StickyReject> {
        self.reject_overlap(&members)?;
        self.groups.push(StickyGroup {
            members,
            source: StickySource::Script,
        });
        Ok(())
    }

    /// 台本の組をすべて解く。解いた組の数を返す。
    pub fn reset_to_descript(&mut self) -> usize {
        let before = self.groups.len();
        self.groups
            .retain(|group| group.source == StickySource::Descript);
        before - self.groups.len()
    }

    /// descript の組を取り替える（起動は空の帳簿へ、シェルの切り替えは今の帳簿へ）。値が無い・
    /// 空なら組なし。台本の組と重なれば作らず拒否を返す。台本の組は触らない。
    /// 拒否のときも前の descript の組は外れたままにする（新しいシェルの値に取り替えたので）。
    pub fn replace_descript(&mut self, raw: Option<&str>) -> Result<(), StickyReject> {
        self.groups
            .retain(|group| group.source == StickySource::Script);
        let Some(raw) = raw.filter(|raw| !raw.trim().is_empty()) else {
            return Ok(());
        };
        let tokens: Vec<&str> = raw.split(',').collect();
        let members = parse_sticky_tokens(&tokens)?;
        // 上の retain の後に残るのは台本の組だけ。
        self.reject_overlap(&members)?;
        self.groups.push(StickyGroup {
            members,
            source: StickySource::Descript,
        });
        Ok(())
    }

    pub fn groups(&self) -> &[StickyGroup] {
        &self.groups
    }

    /// 他の機能が「この窓はどの組か」を確かめる口。
    pub fn group_of(&self, scope: u32) -> Option<&StickyGroup> {
        self.groups
            .iter()
            .find(|group| group.members.contains(&scope))
    }

    /// 組の相手（自分を除く・昇順）。組に無ければ空。
    pub fn partners_of(&self, scope: u32) -> Vec<u32> {
        self.group_of(scope)
            .map(|group| {
                group
                    .members
                    .iter()
                    .copied()
                    .filter(|&member| member != scope)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 帳簿の組と `members` が重なれば、重なった ID（昇順）で拒否する。
    fn reject_overlap(&self, members: &BTreeSet<u32>) -> Result<(), StickyReject> {
        let scopes: BTreeSet<u32> = self
            .groups
            .iter()
            .flat_map(|group| group.members.intersection(members).copied())
            .collect();
        if scopes.is_empty() {
            Ok(())
        } else {
            Err(StickyReject::AlreadyGrouped {
                scopes: scopes.into_iter().collect(),
            })
        }
    }
}

// ---- World の側の薄い関数（記録を出す） ----
//
// 記録はここだけで出す（帳簿は拒否を値で返す）。どの関数も最後に `DragConfig.move_window` を
// 付け直す。

/// 組を変えた／変えようとした後の共通の後始末: その時点の席のすべての組を記録し、書き手を付け直す。
fn log_groups_and_resync(world: &mut World, seat: GhostSeatId, action: &'static str) {
    if let Some(ledger) = seat_state::<StickyGroupLedger>(world, seat) {
        info!(
            event = "sticky_groups",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            action,
            groups = ?ledger.groups(),
            "sticky: 窓の組の一覧"
        );
    }
    sync_drag_writer(world);
}

/// 拒否を記録する。
fn warn_rejected<S: AsRef<str> + std::fmt::Debug>(
    world: &World,
    seat: GhostSeatId,
    source: &'static str,
    tokens: &[S],
    reason: &StickyReject,
) {
    warn!(
        event = "sticky_group_rejected",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        source,
        tokens = ?tokens,
        reason = ?reason,
        "sticky: 窓の組を作らずに捨てた"
    );
}

/// 受け付けた組のうち窓の無いスコープを記録する（受け付けたまま）。
fn warn_absent_members(
    world: &mut World,
    seat: GhostSeatId,
    members: &BTreeSet<u32>,
    when: &'static str,
) {
    let present: BTreeSet<u32> = world
        .query::<(&CharWindowMarker, &GhostWindowMarker)>()
        .iter(world)
        .filter(|(_, owner)| owner.seat == seat)
        .filter_map(|(marker, _)| u32::try_from(marker.scope).ok())
        .collect();
    for &scope in members.difference(&present) {
        warn!(
            event = "sticky_member_absent",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            when,
            "sticky: 組に窓の無いスコープがある（受け付けたまま）"
        );
    }
}

/// 帳簿が無いときの指令を捨てる記録（取り出しの相は窓が無いと読まないので、起きないはず）。
fn warn_no_ledger(world: &World, seat: GhostSeatId, directive: &'static str) {
    warn!(
        event = "sticky_skipped",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        directive,
        reason = "no_ledger",
        "sticky: 窓の組の帳簿が無いので捨てた"
    );
}

/// 台本の `\![set,sticky-window,ID,ID,...]` を席に当てる。組を作れば真。
pub fn apply_set_sticky(world: &mut World, seat: GhostSeatId, tokens: &[String]) -> bool {
    let Some(mut ledger) = seat_state_mut::<StickyGroupLedger>(world, seat) else {
        warn_no_ledger(world, seat, "set");
        return false;
    };
    let added = parse_sticky_tokens(tokens).and_then(|members| {
        ledger.try_add_script_group(members.clone())?;
        Ok(members)
    });
    let ok = match added {
        Ok(members) => {
            warn_absent_members(world, seat, &members, "set");
            true
        }
        Err(reason) => {
            warn_rejected(world, seat, "script", tokens, &reason);
            false
        }
    };
    log_groups_and_resync(world, seat, "set");
    ok
}

/// 台本の `\![reset,sticky-window]` を席に当てる（台本の組だけを解く）。帳簿があれば真。
pub fn apply_reset_sticky(world: &mut World, seat: GhostSeatId) -> bool {
    let Some(mut ledger) = seat_state_mut::<StickyGroupLedger>(world, seat) else {
        warn_no_ledger(world, seat, "reset");
        return false;
    };
    ledger.reset_to_descript();
    log_groups_and_resync(world, seat, "reset");
    true
}

/// 席の帳簿の descript の組を取り替え、拒否と窓の無いスコープを記録する。
fn apply_descript(
    world: &mut World,
    seat: GhostSeatId,
    raw: Option<&str>,
    action: &'static str,
    when: &'static str,
) {
    let Some(result) =
        seat_state_mut::<StickyGroupLedger>(world, seat).map(|mut l| l.replace_descript(raw))
    else {
        warn_no_ledger(world, seat, action);
        return;
    };
    match result {
        Ok(()) => {
            let members = seat_state::<StickyGroupLedger>(world, seat).and_then(|ledger| {
                ledger
                    .groups()
                    .iter()
                    .find(|group| group.source == StickySource::Descript)
                    .map(|group| group.members.clone())
            });
            if let Some(members) = members {
                warn_absent_members(world, seat, &members, when);
            }
        }
        Err(reason) => {
            let tokens: Vec<&str> = raw.unwrap_or_default().split(',').collect();
            warn_rejected(world, seat, "descript", &tokens, &reason);
        }
    }
    log_groups_and_resync(world, seat, action);
}

/// 起動で席に帳簿を据え、descript の `seriko.sticky-window` の組を入れる。
pub fn seed_sticky_descript(world: &mut World, seat: GhostSeatId, raw: Option<&str>) {
    put_seat_state(world, seat, StickyGroupLedger::default());
    apply_descript(world, seat, raw, "descript_seed", "seed");
}

/// シェルの切り替えで席の descript の組だけを取り替える（台本の組は保つ）。
pub fn replace_sticky_descript(world: &mut World, seat: GhostSeatId, raw: Option<&str>) {
    if seat_state::<StickyGroupLedger>(world, seat).is_none() {
        warn_no_ledger(world, seat, "descript_replace");
        return;
    }
    apply_descript(world, seat, raw, "descript_replace", "replace");
}

#[cfg(test)]
#[path = "sticky_group_ledger_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "sticky_group_ledger_world_tests.rs"]
mod world_tests;
