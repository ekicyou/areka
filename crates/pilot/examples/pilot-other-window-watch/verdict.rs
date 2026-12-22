//! 届いた知らせの数から結果 A・B を決める純粋な関数と、引数の読み。

use std::fmt;

/// 調べ 1 項の結果。`Partial` は、届くが相手のスレッドに絞った登録では足りない時（項 1 だけ）。
/// `Unknown` は、起きるはずのことが起きず決められない時。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    A,
    B,
    Partial,
    Unknown,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::A => "A",
            Self::B => "B",
            Self::Partial => "PARTIAL",
            Self::Unknown => "INCONCLUSIVE",
        })
    }
}

pub fn a_if(ok: bool) -> Verdict {
    if ok { Verdict::A } else { Verdict::B }
}

/// 1 つでも B なら B、無ければ決められないものを優先する。空は決められない。
pub fn all(verdicts: impl IntoIterator<Item = Verdict>) -> Verdict {
    verdicts
        .into_iter()
        .reduce(|a, b| match (a, b) {
            (Verdict::B, _) | (_, Verdict::B) => Verdict::B,
            (Verdict::A, Verdict::A) => Verdict::A,
            _ => Verdict::Unknown,
        })
        .unwrap_or(Verdict::Unknown)
}

/// 同じ操作で、相手のスレッドに絞った登録と全体の登録に届いた数。
pub struct ScopeRow {
    pub kind: &'static str,
    pub actor: &'static str,
    pub thread: usize,
    pub global: usize,
}

/// 絞った登録で足りる知らせは A。全体の登録より 1 つでも少なければ B。
pub fn kind_scope(rows: &[ScopeRow], kind: &str) -> Verdict {
    all(rows.iter().filter(|r| r.kind == kind).map(|r| {
        if r.global == 0 {
            Verdict::Unknown
        } else {
            a_if(r.thread >= r.global)
        }
    }))
}

/// 管理者の相手の結果と、絞った登録だけで窓ごとの知らせが全部届いたか。
/// 本番は窓ごとの知らせを絞って登録するので、全体の登録にだけ届く時は A にしない。
pub fn elevated_notices(framed: bool, foreground: usize, rows: &[ScopeRow]) -> (Verdict, bool) {
    let thread_enough = rows.iter().all(|r| r.thread > 0 && r.thread >= r.global);
    let arrived = framed
        && foreground > 0
        && rows
            .iter()
            .filter(|r| matches!(r.kind, "LOCATIONCHANGE" | "DESTROY"))
            .all(|r| r.thread + r.global > 0);
    let verdict = match (arrived, thread_enough) {
        (false, _) => Verdict::B,
        (true, true) => Verdict::A,
        (true, false) => Verdict::Partial,
    };
    (verdict, thread_enough)
}

/// 前面の知らせの後、これより長く最上に居なければ、すぐ後に来た刻みが見落とす。
const MAX_TOP_LAG_MS: f64 = 1.0;

/// 刻みは知らせの直後のどの時点にも来うるので、次の画面の更新で最上に居るだけでは足りない。
/// `top_lag_ms` は知らせから最上に居ると初めて読めるまでで、来なければ `None`。
pub fn switch_order(above_at_tick: usize, top_lag_ms: Option<f64>) -> Verdict {
    a_if(above_at_tick == 0 && top_lag_ms.is_some_and(|ms| ms < MAX_TOP_LAG_MS))
}

/// 重なりが変わった場面ごとの届いた数から、いつも届くかを答える。
pub fn reorder_arrives(counts: &[usize]) -> &'static str {
    match counts {
        [] => "not_tested",
        counts if counts.contains(&0) => "no",
        _ => "yes",
    }
}

const SHELL_EXES: [&str; 8] = [
    "explorer.exe",
    "StartMenuExperienceHost.exe",
    "SearchHost.exe",
    "SearchApp.exe",
    "ShellExperienceHost.exe",
    "ShellHost.exe",
    "TextInputHost.exe",
    "LockApp.exe",
];

pub fn is_shell_exe(exe: &str) -> bool {
    SHELL_EXES.iter().any(|s| s.eq_ignore_ascii_case(exe))
}

/// 前面になったシェルの窓のクラス名のうち、シェルでない実行ファイルも使っているもの。
/// エクスプローラのフォルダの窓は、ふつうのアプリの窓として扱う。
pub fn shell_overlap(
    seen: &[(String, String)],
    present: &[(String, String)],
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (class, _) in seen
        .iter()
        .filter(|(class, exe)| is_shell_exe(exe) && class != "CabinetWClass")
    {
        for pair in seen.iter().chain(present) {
            if pair.0 == *class && !is_shell_exe(&pair.1) && !out.contains(pair) {
                out.push(pair.clone());
            }
        }
    }
    out
}

/// 人の操作と管理者の相手を待つ時間の合計の上限（秒）。
const MAX_WAIT_SECS: u64 = 420;

#[derive(Debug, PartialEq, Eq)]
pub struct Args {
    pub items: Vec<u8>,
    /// 管理者の相手（項 1・3）が起きるのを待つ上限。
    pub wait_secs: u64,
    /// 項 5・7 で、道具の操作の後に人の操作を見続ける時間。
    pub manual_secs: u64,
}

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut out = Self {
            items: Vec::new(),
            wait_secs: 240,
            manual_secs: 0,
        };
        for arg in args {
            let secs = |v: &str| v.parse::<u64>().map_err(|e| format!("{arg}: {e}"));
            if let Some(v) = arg.strip_prefix("--wait-secs=") {
                out.wait_secs = secs(v)?;
            } else if let Some(v) = arg.strip_prefix("--manual-secs=") {
                out.manual_secs = secs(v)?;
            } else {
                for item in arg.split(',') {
                    match item.parse() {
                        Ok(n @ 1..=7) => out.items.push(n),
                        _ => return Err(format!("unknown argument: {arg}")),
                    }
                }
            }
        }
        if out.items.is_empty() {
            return Err("no item given".to_string());
        }
        let has = |n: &u8| out.items.contains(n);
        let wait = if has(&1) || has(&3) { out.wait_secs } else { 0 };
        let manual = out.items.iter().filter(|n| matches!(n, 5 | 7)).count() as u64;
        if wait.saturating_add(out.manual_secs.saturating_mul(manual)) > MAX_WAIT_SECS {
            return Err(format!("waits add up to more than {MAX_WAIT_SECS} s"));
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "verdict_tests.rs"]
mod tests;
