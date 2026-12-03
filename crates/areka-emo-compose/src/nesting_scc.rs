//! 循環の組: 入れ子の辺の強連結成分を 1 度に求め、（親 → 子）の辺が循環かを引く。

use std::collections::{BTreeMap, HashMap};

/// 循環の判定の表（面 → 成分の番号。未決の面は載らない）。
pub(crate) struct CycleClasses {
    class: HashMap<u32, usize>,
}

/// `edges` の強連結成分を求める（手間は面と辺の数に比例）。
pub(crate) fn cycle_classes(edges: &BTreeMap<u32, Vec<u32>>) -> CycleClasses {
    /// 開いた面の印（Tarjan の番号・届く最小の番号・積みに居るか）。
    struct Mark {
        index: usize,
        low: usize,
        on_stack: bool,
    }
    fn open(
        v: u32,
        marks: &mut HashMap<u32, Mark>,
        stack: &mut Vec<u32>,
        calls: &mut Vec<(u32, usize)>,
    ) {
        #[cfg(test)]
        WORK.with(|w| w.set((w.get().0 + 1, w.get().1)));
        let index = marks.len();
        marks.insert(
            v,
            Mark {
                index,
                low: index,
                on_stack: true,
            },
        );
        stack.push(v);
        calls.push((v, 0));
    }
    let out = |v: u32| edges.get(&v).map_or(&[][..], Vec::as_slice);
    let mut marks: HashMap<u32, Mark> = HashMap::new();
    let mut class = HashMap::new();
    let mut stack: Vec<u32> = Vec::new();
    // 再帰の代わりの積み: （面, 次になめる辺の位置）。
    let mut calls: Vec<(u32, usize)> = Vec::new();
    for &root in edges.keys() {
        if marks.contains_key(&root) {
            continue;
        }
        open(root, &mut marks, &mut stack, &mut calls);
        while let Some(&(v, i)) = calls.last() {
            if let Some(&w) = out(v).get(i) {
                #[cfg(test)]
                WORK.with(|c| c.set((c.get().0, c.get().1 + 1)));
                if let Some(top) = calls.last_mut() {
                    top.1 += 1;
                }
                match marks.get(&w) {
                    None => open(w, &mut marks, &mut stack, &mut calls),
                    Some(m) if m.on_stack => {
                        let wi = m.index;
                        if let Some(mv) = marks.get_mut(&v) {
                            mv.low = mv.low.min(wi);
                        }
                    }
                    Some(_) => {}
                }
                continue;
            }
            calls.pop();
            let (index, low) = marks.get(&v).map_or((0, 0), |m| (m.index, m.low));
            if let Some(&(parent, _)) = calls.last()
                && let Some(mp) = marks.get_mut(&parent)
            {
                mp.low = mp.low.min(low);
            }
            if low == index {
                let id = class.len();
                while let Some(x) = stack.pop() {
                    if let Some(m) = marks.get_mut(&x) {
                        m.on_stack = false;
                    }
                    class.insert(x, id);
                    if x == v {
                        break;
                    }
                }
            }
        }
    }
    CycleClasses { class }
}

impl CycleClasses {
    /// （親 `parent` → 子 `child`）の辺が循環か: 子と親が同じ成分か `child == parent`。どちらかが未決なら偽。
    pub(crate) fn closes(&self, parent: u32, child: u32) -> bool {
        match (self.class.get(&parent), self.class.get(&child)) {
            (Some(p), Some(c)) => child == parent || p == c,
            _ => false,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// テストの数え口: この糸で [`cycle_classes`] が開いた面の数と、なめた辺の数。
    pub(crate) static WORK: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

#[cfg(test)]
#[path = "nesting_scc_tests.rs"]
mod tests;
