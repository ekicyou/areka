//! 席の名簿（起動中の印と「最後に使ったゴースト」の並び）。
//!
//! App の範囲の 2 つの鍵 `areka.last.running`（印）と `areka.last.ghost`（記憶）を書くのはこの名簿だけ。
//! どちらもフォルダ名を起きた順に `|` で並べた値（`|` は Windows のフォルダ名に使えない）。
//! 1 回の変更で 2 つの鍵を 1 回の保存で書く。

use std::path::Path;

use areka_placement::seat::GhostSeatId;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{
    PersistFailure, PersistKey, PersistOutcome, PersistScope, ScopeRoots, save_scope,
};
use bevy_ecs::prelude::*;

use crate::boot_resolve::DEFAULT_GHOST_FOLDER;

const SEPARATOR: char = '|';

/// 項目の状態。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryState {
    /// 起こす前に加えた・切り替えで入れ替えた（定常の前）。
    Booting,
    Running,
    /// `OnCloseAll` の握手・きれいなアプリの終わりで止まった（印から外れ、記憶に残る）。
    Ended,
    /// きれいでなく止まった（印に残る）。
    Fallen,
}

#[derive(Debug)]
struct RosterEntry {
    seat: Option<GhostSeatId>,
    folder: String,
    last: Option<String>,
    state: EntryState,
}

/// App の範囲の記憶の並びの名簿（UI スレッドの Resource）。
#[derive(Resource, Debug)]
pub struct SeatRoster {
    enabled: bool,
    entries: Vec<RosterEntry>,
    ended_at_exit: Option<(GhostSeatId, EntryState)>,
}

/// アプリの終わりの印の決め（アプリ全体の理由と、席ごとのきれいでない止まり）。
#[derive(Debug, Default)]
pub struct FinishOutcome {
    pub app_keep: Option<&'static str>,
    pub unclean_seats: Vec<GhostSeatId>,
}

/// 前回の並びの復元の計画（先頭は起動の席の候補）。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RestorePlan {
    pub first: Option<String>,
    pub rest: Vec<String>,
}

/// `OnBoot` の Reference7 に載せる名前と、載せずに記録したほかの名前。
#[derive(Debug, PartialEq, Eq)]
pub struct HaltedName {
    pub name: String,
    pub others: Vec<String>,
}

impl SeatRoster {
    /// 名簿を作る。`enabled` が偽（起動の引数・読み取りだけの起動）なら何も書かない。
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            entries: Vec::new(),
            ended_at_exit: None,
        }
    }

    /// ゴーストを起こす前に印へ加える。
    pub fn add(&mut self, dir: &Path, folder: &str) -> Result<(), PersistFailure> {
        self.entries.push(RosterEntry {
            seat: None,
            folder: folder.to_owned(),
            last: None,
            state: EntryState::Booting,
        });
        self.write(dir)
    }

    /// 加えた項目に据えた席を結ぶ（書き込みは無し）。
    pub fn bind(&mut self, folder: &str, seat: GhostSeatId) {
        match self
            .entries
            .iter_mut()
            .find(|e| e.seat.is_none() && e.folder == folder)
        {
            Some(entry) => entry.seat = Some(seat),
            None => tracing::warn!(
                event = "roster_bind_unknown",
                seat = %seat,
                folder,
                "[seat_roster] 加えていないゴーストに席を結ぼうとした（名簿に載らない）"
            ),
        }
    }

    /// 起こす前に加えたが席を据えずに断った項目を外す（残すと印に載り、同じフォルダの後の `bind` が結んでしまう）。
    pub fn withdraw(&mut self, dir: &Path, folder: &str) -> Result<(), PersistFailure> {
        let Some(i) = self
            .entries
            .iter()
            .rposition(|e| e.seat.is_none() && e.folder == folder)
        else {
            tracing::debug!(
                event = "roster_withdraw_unknown",
                folder,
                "[seat_roster] 加えていないゴーストを外そうとした（書かない）"
            );
            return Ok(());
        };
        self.entries.remove(i);
        self.write(dir)
    }

    /// 定常に入った（「最後に使ったゴースト」に載る）。
    pub fn running(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure> {
        self.change(dir, seat, "running", |entries, i| {
            entries[i].state = EntryState::Running;
            entries[i].last = Some(entries[i].folder.clone());
        })
    }

    /// 席ごとの切り替え: その位置のゴーストを `target` へ書き換える（定常までの記憶は既定）。
    /// 落ちた項目の席なら、落ちた項目を印に残したまま直後に入れる。
    pub fn replace(
        &mut self,
        dir: &Path,
        seat: GhostSeatId,
        target: &str,
    ) -> Result<(), PersistFailure> {
        let replaced = RosterEntry {
            seat: Some(seat),
            folder: target.to_owned(),
            last: Some(DEFAULT_GHOST_FOLDER.to_owned()),
            state: EntryState::Booting,
        };
        if let Some(i) = self.live(seat) {
            self.entries[i] = replaced;
        } else if let Some(i) = self
            .entries
            .iter()
            .rposition(|e| e.seat == Some(seat) && e.state == EntryState::Fallen)
        {
            self.entries.insert(i + 1, replaced);
        } else {
            Self::absent(seat, "replace");
            return Ok(());
        }
        self.write(dir)
    }

    /// 1 体だけの終了できれいに止まった: 印と記憶の両方から外す。
    pub fn remove_clean(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure> {
        self.change(dir, seat, "remove_clean", |entries, i| {
            entries.remove(i);
        })
    }

    /// `OnCloseAll` の握手で止まった: 印から外し、記憶の並びに残す。
    pub fn end_in_all(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure> {
        self.change(dir, seat, "end_in_all", |entries, i| {
            entries[i].state = EntryState::Ended;
        })
    }

    /// アプリの終わりの決めで止まった席を印から外し、記憶の並びに残す（外す前の状態を控える）。
    ///
    /// 印を書き換えたときだけ `true`（生きた項目が無い・argv・読み取りだけなら `false`）。
    pub fn end_at_exit(&mut self, dir: &Path, seat: GhostSeatId) -> Result<bool, PersistFailure> {
        let Some(i) = self.live(seat) else {
            Self::absent(seat, "end_at_exit");
            return Ok(false);
        };
        self.ended_at_exit = Some((seat, self.entries[i].state));
        self.entries[i].state = EntryState::Ended;
        self.save(dir)
    }

    /// きれいでなく止まった: 印に残す。
    pub fn fall(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure> {
        self.change(dir, seat, "fall", |entries, i| {
            entries[i].state = EntryState::Fallen;
        })
    }

    /// 降ろした席の後始末が背景で失敗した: 外した・止めた項目を落ちた項目として印へ戻す。
    pub fn fall_after_down(
        &mut self,
        dir: &Path,
        seat: GhostSeatId,
        folder: &str,
    ) -> Result<(), PersistFailure> {
        match self.entries.iter_mut().find(|e| e.seat == Some(seat)) {
            Some(entry) => entry.state = EntryState::Fallen,
            None => self.entries.push(RosterEntry {
                seat: Some(seat),
                folder: folder.to_owned(),
                last: None,
                state: EntryState::Fallen,
            }),
        }
        self.write(dir)
    }

    /// 既定へ戻して `OnBoot` の halt で落ちたことを伝え終えた: 落ちた項目を印から外す。
    pub fn told_by_halt(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure> {
        let before = self.entries.len();
        self.entries
            .retain(|e| !(e.seat == Some(seat) && e.state == EntryState::Fallen));
        if self.entries.len() == before {
            Self::absent(seat, "told_by_halt");
            return Ok(());
        }
        self.write(dir)
    }

    /// アプリの終わり: アプリ全体の理由が在れば印をそのまま残す（終わりの決めで外した項目は外す前の状態へ戻す）。
    /// 無ければ席ごとのきれいでない止まり（終わりの決めで外した項目も含む）と落ちた項目だけを印に残し、
    /// ほかを外す。記憶は止めた並びのまま。
    pub fn finish(&mut self, dir: &Path, outcome: &FinishOutcome) -> Result<(), PersistFailure> {
        let ended = self.ended_at_exit.take();
        if let Some(reason) = outcome.app_keep {
            let restored = ended.and_then(|(seat, before)| {
                let entry = self
                    .entries
                    .iter_mut()
                    .find(|e| e.seat == Some(seat) && e.state == EntryState::Ended)?;
                entry.state = before;
                Some(seat)
            });
            tracing::info!(
                event = "roster_finish_kept",
                reason,
                running = %self.value(Self::in_mark),
                restored = %restored.map_or(0, GhostSeatId::get),
                "[seat_roster] きれいに終わらなかったので起動中の印をそのまま残す"
            );
            return match restored {
                Some(_) => self.write(dir),
                None => Ok(()),
            };
        }
        let ended_seat = ended.map(|(seat, _)| seat);
        for entry in &mut self.entries {
            let live = matches!(entry.state, EntryState::Booting | EntryState::Running);
            let ended_here = entry.state == EntryState::Ended
                && entry.seat.is_some()
                && entry.seat == ended_seat;
            if live || ended_here {
                let unclean = entry
                    .seat
                    .is_some_and(|s| outcome.unclean_seats.contains(&s));
                entry.state = if unclean {
                    tracing::warn!(
                        event = "roster_seat_kept",
                        seat = %entry.seat.map_or(0, GhostSeatId::get),
                        ghost = %entry.folder,
                        "[seat_roster] きれいに止まらなかった席を起動中の印に残す"
                    );
                    EntryState::Fallen
                } else {
                    EntryState::Ended
                };
            }
        }
        self.write(dir)
    }

    fn live(&self, seat: GhostSeatId) -> Option<usize> {
        self.entries.iter().position(|e| {
            e.seat == Some(seat) && matches!(e.state, EntryState::Booting | EntryState::Running)
        })
    }

    fn change(
        &mut self,
        dir: &Path,
        seat: GhostSeatId,
        what: &'static str,
        apply: impl FnOnce(&mut Vec<RosterEntry>, usize),
    ) -> Result<(), PersistFailure> {
        let Some(i) = self.live(seat) else {
            Self::absent(seat, what);
            return Ok(());
        };
        apply(&mut self.entries, i);
        self.write(dir)
    }

    /// 名簿に載らない席（検査用の入口の席・既に外した席）。
    fn absent(seat: GhostSeatId, what: &'static str) {
        tracing::debug!(
            event = "roster_seat_absent",
            seat = %seat,
            what,
            "[seat_roster] 名簿に載っていない席なので書かない"
        );
    }

    fn in_mark(entry: &RosterEntry) -> Option<&str> {
        (entry.state != EntryState::Ended).then_some(entry.folder.as_str())
    }

    fn in_last(entry: &RosterEntry) -> Option<&str> {
        entry
            .last
            .as_deref()
            .filter(|_| entry.state != EntryState::Fallen)
    }

    fn value<'a>(&'a self, pick: fn(&'a RosterEntry) -> Option<&'a str>) -> String {
        let items: Vec<&str> = self.entries.iter().filter_map(pick).collect();
        items.join(&SEPARATOR.to_string())
    }

    fn write(&self, dir: &Path) -> Result<(), PersistFailure> {
        self.save(dir).map(drop)
    }

    /// 2 つの鍵を 1 回の保存で書く。印が空なら空文字（読みは「無し」）。記憶が空なら前回の値を残す。
    /// 書いたときだけ `true`。
    fn save(&self, dir: &Path) -> Result<bool, PersistFailure> {
        let running = self.value(Self::in_mark);
        let last = self.value(Self::in_last);
        if !self.enabled {
            tracing::debug!(
                event = "roster_untouched_argv",
                running = %running,
                last = %last,
                "[seat_roster] 起動の引数で始まったので App の範囲の記憶に触れない"
            );
            return Ok(false);
        }
        let mut entries = vec![(PersistKey::LastRunning, running.clone())];
        if !last.is_empty() {
            entries.push((PersistKey::LastGhost, last.clone()));
        }
        let roots = ScopeRoots {
            app: Some(dir.to_path_buf()),
            ..ScopeRoots::default()
        };
        match save_scope(PersistScope::App, &roots, &fs_backend(), entries) {
            PersistOutcome::Saved => {
                tracing::info!(
                    event = "roster_written",
                    running = %running,
                    last = %last,
                    "[seat_roster] 起動中の印と最後に使ったゴーストの並びを書いた"
                );
                Ok(true)
            }
            PersistOutcome::Withheld => {
                tracing::info!(
                    event = "roster_withheld",
                    running = %running,
                    last = %last,
                    "[seat_roster] 読み取りだけなので、起動中の印と最後に使ったゴーストの並びを書かなかった"
                );
                Ok(false)
            }
            PersistOutcome::Degraded(failure) => {
                tracing::error!(
                    event = "roster_write_failed",
                    running = %running,
                    last = %last,
                    dir = %dir.display(),
                    reason = ?failure.cause,
                    "[seat_roster] 起動中の印と最後に使ったゴーストの並びを書けなかった"
                );
                Err(failure)
            }
        }
    }
}

/// 起動の文脈の置き場で World の名簿を変える（名簿が無ければ起動の文脈の argv の旗で据える）。
/// 起動の文脈の無い World では何もしない。書けなければ失敗を返す（呼び手が終わり方を選ぶ）。
pub fn try_update(
    world: &mut World,
    change: impl FnOnce(&mut SeatRoster, &Path) -> Result<(), PersistFailure>,
) -> Result<(), PersistFailure> {
    let Some((dir, argv_session)) = world
        .get_resource::<areka_interface::boot_context::BootContext>()
        .map(|ctx| (ctx.app_profile_dir.clone(), ctx.argv_session))
    else {
        tracing::debug!(
            event = "roster_unavailable",
            "[seat_roster] 起動の文脈の無い World なので App の範囲の記憶に触れない"
        );
        return Ok(());
    };
    let mut roster = world.get_resource_or_insert_with(|| SeatRoster::new(!argv_session));
    change(&mut roster, &dir)
}

/// [`try_update`] の、書けなければ記憶を書けない終わり（`write_failure::fatal`）へ渡す形。
pub fn update(
    world: &mut World,
    change: impl FnOnce(&mut SeatRoster, &Path) -> Result<(), PersistFailure>,
) {
    if let Err(failure) = try_update(world, change) {
        crate::write_failure::fatal(world, failure);
    }
}

/// 鍵の値を並びへ読む。空の項目は無し・`|` を含まない古い値は 1 体の並び・重なりは最初の 1 度。
pub fn decode(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in value.split(SEPARATOR).filter(|s| !s.is_empty()) {
        if out.iter().any(|seen| seen == item) {
            tracing::info!(
                event = "restore_duplicate",
                ghost = item,
                "[seat_roster] 並びに同じゴーストが 2 度現れたので 1 度だけにする"
            );
        } else {
            out.push(item.to_owned());
        }
    }
    out
}

/// 「最後に使ったゴースト」の並びから復元の計画を作る。印が在れば復元しない。
pub fn restore_plan(last: &[String], mark_present: bool) -> RestorePlan {
    match last.split_first() {
        Some((first, rest)) if !mark_present => RestorePlan {
            first: Some(first.clone()),
            rest: rest.to_vec(),
        },
        _ => RestorePlan::default(),
    }
}

/// 印の並びから Reference7 の名前を選ぶ（最も先に起きた 1 つ・ほかは記録）。
/// `names` はフォルダから名前を引き、見つからなければ値をそのまま名前とする（古い値は名前）。
pub fn halted_name(mark: &[String], names: impl Fn(&str) -> Option<String>) -> Option<HaltedName> {
    let mut all = mark
        .iter()
        .map(|folder| names(folder).unwrap_or_else(|| folder.clone()));
    let name = all.next()?;
    let others: Vec<String> = all.collect();
    if !others.is_empty() {
        tracing::info!(
            event = "session_mark_others",
            ghost = %name,
            others = ?others,
            "[seat_roster] 前回きれいに止まらなかったゴーストがほかにも在った（Reference7 には最も先の 1 つだけを載せる）"
        );
    }
    Some(HaltedName { name, others })
}

#[cfg(test)]
#[path = "seat_roster_tests.rs"]
pub(crate) mod tests;
