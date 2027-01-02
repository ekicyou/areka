//! 起動オプションの読み方。
//!
//! 引数の列を読む口と、読んだ中身の型。読んだ値は `main` が起動の解決・MCP の待受・
//! SHIORI の結線へ渡す。

pub(crate) mod bridge;
pub(crate) mod help;
pub(crate) mod listen;
pub(crate) mod parse;

use std::path::PathBuf;

use areka_interface::boot_context::ModulePolicy;
use areka_session::boot_guard::policy::GuardWords;
use areka_session::boot_request::BootRequest;
pub(crate) use listen::ListenPlan;

/// 起動オプションの中身。
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct StartupOptions {
    pub boot: BootRequest,
    pub listen: ListenPlan,
    pub modules: ModulePolicy,
    /// `--help` が渡された（値は使わない）。
    pub help: bool,
    /// `--offline-dump` が（値の有無に関わらず）渡されたら Some。
    pub offline: Option<OfflineDumpRequest>,
    /// `--option readonly` が渡された。既定は偽。
    pub readonly: bool,
    /// `--option` の `bootunlock`・`standalone`。
    pub guard: GuardWords,
    /// `--install` の値と語。
    pub install: InstallArgs,
    /// `--test-extra-ghost` の値（書いた順・空の値は入らない）。1 体目の後に 2 体目以降として起こす。
    pub extra_ghosts: Vec<PathBuf>,
}

/// 起動の引数で入れる書庫と語（読むのは `install::startup`）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct InstallArgs {
    /// `--install` の値（書いた順・書いた綴りのまま・空の値は入らない）。
    pub archives: Vec<PathBuf>,
    /// `--option callghost`（値が 0 本なら偽に下ろす）。
    pub call_ghost: bool,
    /// `--option deletesource`（値が 0 本なら偽に下ろす）。
    pub delete_source: bool,
}

/// オフラインの書き出しの生の値（空の値は None）。解釈は offline_dump が写しの中で行う。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct OfflineDumpRequest {
    pub ghost_dir: Option<String>,
    pub shell: Option<String>,
    pub scope: Option<String>,
    pub surface_list: Option<String>,
    pub output_dir: Option<String>,
    pub output_prefix: Option<String>,
    pub error_log: Option<String>,
    pub bind: Option<String>,
}

/// 本物の口: OS の引数を読み、読み方を通し、記録を出して中身を返す。
/// 記録の初期化の後に呼ぶ。
pub(crate) fn read() -> StartupOptions {
    read_from(&std::env::args_os().collect::<Vec<_>>())
}

/// `read` の中身（テストは OS の引数の代わりに列を渡す）。まとめは最後に出る。
fn read_from(args: &[std::ffi::OsString]) -> StartupOptions {
    let (args, os_notes) = parse::from_os(args);
    let parsed = parse::parse(&args);
    for note in os_notes.iter().chain(&parsed.notes) {
        note.log();
    }
    parsed.options
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod mod_tests;
