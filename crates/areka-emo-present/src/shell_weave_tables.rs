//! 読んだ相手と割り当てた番号から、借り口の表と `\s` の鍵の表を組む。

use std::collections::BTreeMap;

use areka_emo_atlas::SetId;
use areka_emo_compose::{
    AssetColorSpace, BulkRef, KeyTable, LenderFacts, LenderKey, Lenders, LentKeys,
};
use areka_parsers::package::{ScopeBinds, overlay_binds};
use areka_parsers::shell::{AliasOwner, BulkAlias, LenderId, LenderName, LentAlias, LentText};

use super::copy::{Copied, found_targets};
use super::number::Numbered;
use super::read::ReadShell;
use super::{Side, Traced};

/// 借り口の表。絵の組は、合成シェルが 0、読んだ相手が `Traced.shells` の順に 1 から。
///
/// 相手の着せ替えに重ねるのは、それを借りたシェルの表だけで、さらに外側のシェルの表は重ねない。
/// 合成シェルが直に借りた分は、重ねる表がスコープで替わるのでそのままにする。相手が上書きした行の持ち主も、
/// 相手を単体で使うときの表のままにする。
pub(super) fn lenders(traced: &Traced, numbered: &Numbered) -> Lenders {
    let found = traced.lenders.iter().filter_map(|l| l.found.as_ref().ok());
    let folders: BTreeMap<&str, &ReadShell> = found
        .map(|b| (b.located.key.as_str(), &traced.shells[b.shell]))
        .collect();
    let facts = traced.lenders.iter().map(|lender| {
        let key = |folder: String| LenderKey {
            borrower: lender.borrower.clone(),
            lender: (folder, lender.side),
        };
        let Ok(borrowed) = &lender.found else {
            return LenderFacts {
                key: key(written_name(&lender.name)),
                // どの相手の組とも重ならない、絵の無い組。
                set: SetId(traced.shells.len() as u32 + 1),
                asset_space: AssetColorSpace::default(),
                animation_sort: None,
                binds: ScopeBinds::default(),
                direct: lender.direct,
            };
        };
        let read = &traced.shells[borrowed.shell];
        let mut binds = read.binds.get(&lender.side).cloned().unwrap_or_default();
        let (borrower, side) = &lender.borrower;
        let itself = *borrower == borrowed.located.key;
        if !lender.direct
            && !itself
            && let Some(over) = folders
                .get(borrower.as_str())
                .and_then(|r| r.binds.get(side))
        {
            binds = overlay_binds(&binds, over);
        }
        LenderFacts {
            key: key(borrowed.located.key.clone()),
            set: SetId(borrowed.shell as u32 + 1),
            asset_space: read.asset_space,
            animation_sort: read.shell.animation_sort.clone(),
            binds,
            direct: lender.direct,
        }
    });
    Lenders::new(
        traced.own.clone(),
        facts.collect(),
        numbered.numbers.iter().map(|(&at, &n)| (n, at)).collect(),
        numbered.gates.clone(),
    )
}

/// 使えない相手の、フォルダの代わりの字。`/` は多くて 1 つなので、フォルダの絶対パスとは重ならない。
fn written_name(name: &LenderName) -> String {
    let ghost = name.ghost().map(|ghost| format!("{ghost}/"));
    format!("{}{}", ghost.unwrap_or_default(), name.shell()).to_lowercase()
}

/// `\s` の鍵の表。`tables` の添字は `Traced.lenders` の添字と同じ。
pub(super) fn lent_keys(traced: &Traced, lent: &LentText, copied: &Copied) -> LentKeys {
    let numbers = &copied.numbered.numbers;
    let own = (traced.own.clone(), 0);
    let mut scope_bulks: BTreeMap<u32, Vec<BulkRef>> = BTreeMap::new();
    for bulk in &lent.bulks {
        if let AliasOwner::Character(scope) = bulk.owner {
            let row = bulk_refs([bulk], &own, traced);
            scope_bulks.entry(scope).or_default().extend(row);
        }
    }
    let shared = lent.bulks.iter().filter(|b| b.owner == AliasOwner::Shared);
    LentKeys {
        known: copied.own.iter().chain(numbers.values()).copied().collect(),
        shared_bulks: bulk_refs(shared, &own, traced),
        scope_bulks,
        tables: (0..traced.lenders.len())
            .map(|at| key_table(traced, at, copied))
            .collect(),
    }
}

/// まとめ書きのうち、使える相手を指すものだけを、書いた順に相手の表の添字へ直す。
fn bulk_refs<'a>(
    bulks: impl IntoIterator<Item = &'a BulkAlias>,
    borrower: &Side,
    traced: &Traced,
) -> Vec<BulkRef> {
    let refs = bulks.into_iter().filter_map(|bulk| {
        let table = traced.link(borrower, &bulk.lender, bulk.side)?;
        traced.lenders[table].found.is_ok().then(|| BulkRef {
            prefix: bulk.prefix.clone(),
            table,
        })
    });
    refs.collect()
}

/// 借り口 `at` の側で引く表。候補は、相手を単体で使うときと同じに選ぶ。
///
/// 相手が合成シェルなら、取り込んだサーフェスだけを残す。そうでなければ先頭だけを見て、
/// 無ければどこにも無い番号にする。
fn key_table(traced: &Traced, at: usize, copied: &Copied) -> KeyTable {
    let numbers = &copied.numbered.numbers;
    let lender = &traced.lenders[at];
    let Ok(borrowed) = &lender.found else {
        return KeyTable::default();
    };
    let ReadShell { shell, lent, .. } = &traced.shells[borrowed.shell];
    let borrower = (borrowed.located.key.clone(), lender.side);
    let id = LenderId(at as u32 + 1);
    let assigned = |n: u32| numbers.get(&(id, n)).copied();

    let mixed: BTreeMap<usize, &LentAlias> = lent.aliases.iter().map(|r| (r.alias, r)).collect();
    let mut table = KeyTable::default();
    for (index, row) in shell.aliases.iter().enumerate() {
        let keys = match row.owner {
            AliasOwner::Shared => &mut table.shared,
            AliasOwner::Character(side) if side == lender.side => &mut table.aliases,
            AliasOwner::SurfaceName => &mut table.names,
            _ => continue,
        };
        let ids = match mixed.get(&index) {
            Some(row) => found_targets(&row.targets, &borrower, assigned, traced, numbers),
            None if lent.uses_syntax => row.ids.iter().copied().filter_map(assigned).collect(),
            None => {
                let first = row.ids.iter().take(1);
                first
                    .map(|&n| assigned(n).unwrap_or(copied.nowhere))
                    .collect()
            }
        };
        keys.insert(row.key.as_str().to_string(), ids);
    }
    table.numbers = numbers
        .range((id, 0)..=(id, u32::MAX))
        .map(|(&(_, n), &number)| (n, number))
        .collect();
    let of = |owner| lent.bulks.iter().filter(move |b| b.owner == owner);
    let rows = of(AliasOwner::Shared).chain(of(AliasOwner::Character(lender.side)));
    table.bulks = bulk_refs(rows, &borrower, traced);
    table
}

#[cfg(test)]
#[path = "shell_weave_tables_tests.rs"]
mod tests;
