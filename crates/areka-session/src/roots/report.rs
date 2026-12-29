//! 並び・見つからない根・隠れの記録。
//!
//! 記録は起動と並びの変更のときだけ残す。判断の関数は失敗を値で返し、
//! 記録はここで残す（起動が失敗した値からも控えと「既定へ倒した」を warn に出す）。

use areka_ghost::catalog_roots::{BasewareRoots, ShellHidden};
use areka_ghost::shell_id::shell_id_clashes;
use areka_ghost::{AliasKind, AliasUnusable, Hidden, RootMark};
use areka_interface::boot_context::RootsOrigin;

use super::alias::{ALIAS_SPECS, AliasSkip, DecodedAliases};
use super::resolve::{ResolvedRoots, RootError, RootSkip};
use super::user_root::kind_name;

/// 記録の場面（起動・並びの変更・インストールの後）。どの行にも `occasion` 欄で添える。
#[derive(Clone, Copy, Debug)]
pub enum ReportOccasion {
    Boot,
    Change,
    Install,
}

impl ReportOccasion {
    fn as_str(self) -> &'static str {
        match self {
            Self::Boot => "boot",
            Self::Change => "change",
            Self::Install => "install",
        }
    }
}

fn origin_str(origin: RootsOrigin) -> &'static str {
    match origin {
        RootsOrigin::EnvVar => "env_var",
        RootsOrigin::Memory => "memory",
        RootsOrigin::Default => "default",
    }
}

/// 書ける根の出どころ（項目の印だけから）。印なしは空。
fn user_root_str(mark: RootMark) -> &'static str {
    match mark {
        RootMark::Plain => "",
        RootMark::UserRoot { from_env: false } => "default",
        RootMark::UserRoot { from_env: true } => "env_var",
        RootMark::Temporary => "temporary",
    }
}

/// 並びの 1 根ごとに info（絶対パス・出どころ・書ける根の出どころ・見つかったか）、見つからない根は warn、
/// 控え（`RootSkip`）と `memory_fell_back` は warn。
pub fn log_roots(resolved: &ResolvedRoots, occasion: ReportOccasion) {
    let occ = occasion.as_str();
    let origin = origin_str(resolved.origin);
    // `status` は `roots` と同じ順・同じ数（`ResolvedRoots` の約束）。
    for (s, root) in resolved.status.iter().zip(resolved.roots.roots()) {
        tracing::info!(
            event = "root_listed",
            path = %s.dir.display(),
            origin,
            user_root = user_root_str(root.mark()),
            found = s.found,
            occasion = occ,
            "[RootsReport] ベースウェアの根"
        );
        if !s.found {
            tracing::warn!(
                event = "root_missing",
                path = %s.dir.display(),
                origin,
                occasion = occ,
                "[RootsReport] 根が見つからないので飛ばす"
            );
        }
    }
    log_notes(&resolved.skipped, resolved.memory_fell_back, occasion);
}

/// 並びが決まらなかった値から、控えと「既定へ倒した」を warn に出す。
/// 失敗そのものの告知は呼び手が残す。
pub(crate) fn log_root_error(err: &RootError, occasion: ReportOccasion) {
    let (RootError::ExeLocationUnavailable {
        skipped,
        memory_fell_back,
    }
    | RootError::EnvAllEmpty {
        skipped,
        memory_fell_back,
    }
    | RootError::NoneFound {
        skipped,
        memory_fell_back,
        ..
    }) = err;
    log_notes(skipped, *memory_fell_back, occasion);
}

fn log_notes(skipped: &[RootSkip], memory_fell_back: bool, occasion: ReportOccasion) {
    let occ = occasion.as_str();
    for skip in skipped {
        match skip {
            RootSkip::Empty { index } => tracing::warn!(
                event = "root_skipped",
                reason = "empty",
                index,
                occasion = occ,
                "[RootsReport] AREKA_ROOT の空の項目を飛ばした"
            ),
            RootSkip::Unreadable { item, reason } => tracing::warn!(
                event = "root_skipped",
                reason = *reason,
                item = item.as_str(),
                occasion = occ,
                "[RootsReport] 記憶の読めない項目を飛ばした"
            ),
            RootSkip::Duplicate { dir, kept } => tracing::warn!(
                event = "root_skipped",
                reason = "duplicate",
                path = %dir.display(),
                kept = %kept.display(),
                occasion = occ,
                "[RootsReport] 上に同じ根があるので飛ばした"
            ),
        }
    }
    if memory_fell_back {
        tracing::warn!(
            event = "roots_memory_fell_back",
            occasion = occ,
            "[RootsReport] 記憶の並びに読める項目が無いので既定へ倒した"
        );
    }
}

/// 隠れを 1 件 1 行で info（種類・フォルダ名・隠れた場所・隠した場所）＋件数を info（0 件も）。
pub fn log_hidden(hidden: &[Hidden], occasion: ReportOccasion) {
    log_hidden_items(hidden, occasion);
    tracing::info!(
        event = "roots_hidden_count",
        count = hidden.len(),
        occasion = occasion.as_str(),
        "[RootsReport] 隠れの件数"
    );
}

/// 隠れを 1 件 1 行で info（目録を読まない起動では件数を出さない）。
pub fn log_hidden_items(hidden: &[Hidden], occasion: ReportOccasion) {
    let occ = occasion.as_str();
    for h in hidden {
        let kind = kind_name(h.kind);
        tracing::info!(
            event = "root_hidden_item",
            kind,
            folder = h.folder.as_str(),
            hidden = %h.hidden.display(),
            by = %h.by.display(),
            occasion = occ,
            "[RootsReport] 上の根の同じ名前に隠れた"
        );
    }
}

fn alias_kind_str(kind: AliasKind) -> &'static str {
    match kind {
        AliasKind::Ghost => "ghost",
        AliasKind::Balloon => "balloon",
        AliasKind::Shell => "shell",
    }
}

/// エイリアスの表の出どころを種類ごとに info、飛ばした行と使えない先を 1 件 1 行で warn。
pub fn log_aliases(decoded: &DecodedAliases, unusable: &[AliasUnusable]) {
    for (origin, spec) in decoded.origins.iter().zip(ALIAS_SPECS) {
        tracing::info!(
            event = "alias_table",
            kind = alias_kind_str(origin.kind),
            origin = if origin.from_env { "env" } else { "memory" },
            var = if origin.from_env { spec.env } else { spec.key },
            rows = origin.rows,
            "[RootsReport] エイリアスの表の出どころ"
        );
    }
    for skip in &decoded.skipped {
        match skip {
            AliasSkip::Unreadable { kind, row, reason } => tracing::warn!(
                event = "alias_row_skipped",
                kind = alias_kind_str(*kind),
                row = row.as_str(),
                reason = *reason,
                "[RootsReport] エイリアスの読めない行を飛ばした"
            ),
            AliasSkip::Duplicate {
                kind,
                name,
                row,
                kept,
            } => tracing::warn!(
                event = "alias_row_skipped",
                kind = alias_kind_str(*kind),
                name = name.as_str(),
                row = row.as_str(),
                reason = "duplicate",
                kept = %kept.display(),
                "[RootsReport] 上に同じ名前のエイリアスがあるので飛ばした"
            ),
        }
    }
    for u in unusable {
        tracing::warn!(
            event = "alias_unusable",
            kind = alias_kind_str(u.kind),
            name = u.name.as_str(),
            dir = %u.dir.display(),
            ghost = u.ghost.as_deref().unwrap_or(""),
            reason = u.reason,
            "[RootsReport] エイリアスの先が使えないので飛ばした"
        );
    }
}

/// シェルのエイリアスがゴーストのフォルダの下の同じ名前のシェルを隠したことを 1 件 1 行で info。
pub fn log_shell_hidden(hidden: &[ShellHidden]) {
    for h in hidden {
        tracing::info!(
            event = "shell_alias_hides_shell",
            ghost = h.ghost.as_str(),
            folder = h.folder.as_str(),
            hidden = %h.hidden.display(),
            by = %h.by.display(),
            "[RootsReport] シェルのエイリアスがゴーストの下の同じ名前のシェルを隠した"
        );
    }
}

/// 同じ識別子を持つ最上位のシェルを組ごとに 1 件 warn（両方とも使えるまま）。
pub fn log_shell_id_clashes(roots: &BasewareRoots, occasion: ReportOccasion) {
    for clash in shell_id_clashes(roots) {
        tracing::warn!(
            event = "shared_shell_id_clash",
            id = clash.id.as_str(),
            a = %clash.a.display(),
            b = %clash.b.display(),
            occasion = occasion.as_str(),
            "[RootsReport] 最上位のシェルの識別子がかぶっている（記憶を共有する）"
        );
    }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
