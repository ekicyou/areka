//! helper の `[helper]` 行の出口（標準エラーへ 1 行）。

#[cfg(test)]
use std::cell::RefCell;

/// `[helper]` の行の出口。標準エラーへ 1 行書く（host の読み手が `warn` で記録へ回す。
/// `HELPER_DEBUG_PREFIX` で始まる行だけは `debug`）。
/// テストのときだけ同じスレッドの記録の列にも積む。
pub(crate) fn helper_log(line: &str) {
    use std::io::Write;
    // 書けない＝host の読み手が終わった。もう記録の行き先は無いので捨てる（eprintln! は窓の手続きの中で panic→abort）。
    let _ = writeln!(std::io::stderr().lock(), "{line}");
    #[cfg(test)]
    HELPER_LOG.with(|log| log.borrow_mut().push(line.to_string()));
}

#[cfg(test)]
thread_local! {
    static HELPER_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// このスレッドで `helper_log` が書いた行を取り出す（取り出した行は列から消える）。
#[cfg(test)]
pub(crate) fn take_helper_log() -> Vec<String> {
    HELPER_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

#[cfg(test)]
#[path = "log_helper_log_tests.rs"]
mod helper_log_tests;
