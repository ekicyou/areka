//! 借りたサーフェスの番号と、相手の着せ替えの鍵の割り当て。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use areka_parsers::shell::LenderId;

/// 借り口 1 つが取り込むもの。見つからない相手は空にして、席だけを置く。
#[derive(Default)]
pub(crate) struct Taken {
    /// 使うサーフェスの、相手での番号。
    pub surfaces: BTreeSet<u32>,
    /// 相手のその側の着せ替えの番号。
    pub dresses: BTreeSet<u32>,
}

/// 割り当ての結果。
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Numbered {
    /// （借り口, 相手での番号）→ 割り当てた番号。
    pub numbers: BTreeMap<(LenderId, u32), u32>,
    /// 番号が入りきらないか、[`MAX_BORROWED`] 個を超えたサーフェス。
    pub unfit: Vec<(LenderId, u32)>,
    /// （借り口, 着せ替えの番号）→ 鍵。
    pub gates: BTreeMap<(LenderId, u32), u32>,
}

/// 自分の位置に置けない番号を詰める所。上の端は、符号つき 32 ビットで読める最大。
const SPILL: RangeInclusive<u32> = 2_000_000_000..=i32::MAX as u32;

/// 借りるサーフェスの上限。行の少ないサーフェスでも 1 つにつき約 1.6 KB 使うので、写す行の上限とは別に数える。
const MAX_BORROWED: usize = 1 << 18;

/// 借り口の並び（直に借りた分が書いた順、相手の相手が見つけた順）の順に番号と鍵を割り当てる。
/// `forbidden` は借りたサーフェスに使えない番号の全部、`own_dresses` は自前の着せ替えの番号。
pub(crate) fn assign(
    lenders: &[Taken],
    forbidden: &BTreeSet<u32>,
    own_dresses: &BTreeSet<u32>,
) -> Numbered {
    assign_within(lenders, forbidden, own_dresses, SPILL, MAX_BORROWED)
}

fn assign_within(
    lenders: &[Taken],
    forbidden: &BTreeSet<u32>,
    own_dresses: &BTreeSet<u32>,
    spill: RangeInclusive<u32>,
    limit: usize,
) -> Numbered {
    let mut free = spill.filter(|number| !forbidden.contains(number));
    // `u32::MAX` は「誰も着ない鍵」なので使わない。
    let mut keys = (3_000_000_000..u32::MAX).filter(|key| !own_dresses.contains(key));
    let mut out = Numbered::default();
    for (k, taken) in lenders.iter().enumerate() {
        let lender = LenderId(k as u32 + 1);
        for &n in &taken.surfaces {
            if out.numbers.len() >= limit {
                out.unfit.push((lender, n));
                continue;
            }
            let place = (k < 1_000 && n < 1_000_000)
                .then(|| 1_000_000_000 + k as u32 * 1_000_000 + n)
                .filter(|number| !forbidden.contains(number));
            match place.or_else(|| free.next()) {
                Some(number) => {
                    out.numbers.insert((lender, n), number);
                }
                None => out.unfit.push((lender, n)),
            }
        }
        let gates = taken.dresses.iter().map(|&dress| (lender, dress));
        out.gates.extend(gates.zip(keys.by_ref()));
    }
    out
}

#[cfg(test)]
#[path = "shell_weave_number_tests.rs"]
mod tests;
