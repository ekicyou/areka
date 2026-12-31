//! ベースウェアの根の並び。
//!
//! 決め方の判断は [`resolve`]（環境変数と記憶は値で受け、根が在るかと相対の解決だけはその場で見る）。プロセスの環境変数と
//! 起動前の記憶を読むのは、この下の薄い口だけ。

pub mod alias;
pub mod report;
mod resolve;
pub mod user_root;

#[cfg(any(test, feature = "test-support"))]
use areka_interface::boot_context::RootsOrigin;
pub use resolve::*;

use std::ffi::OsString;
use std::path::Path;

use areka_ghost::AliasKind;
use areka_ghost::catalog_roots::vet_aliases;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{PersistKey, PersistScope, ScopeRoots, load_scope, load_scope_raw};

use alias::{ALIAS_SPECS, decode_aliases};

/// 起動前の記憶の直読み（App スコープの `[baseware] roots`）。鍵が無ければ `None`、空文字は空文字のまま。
pub fn read_memory(app_profile_dir: &Path) -> Option<String> {
    load_scope(
        PersistScope::App,
        &app_roots(app_profile_dir),
        &fs_backend(),
    )
    .into_iter()
    .find_map(|(k, v)| (k == PersistKey::BasewareRoots).then_some(v))
}

fn app_roots(app_profile_dir: &Path) -> ScopeRoots {
    ScopeRoots {
        app: Some(app_profile_dir.to_path_buf()),
        ..ScopeRoots::default()
    }
}

/// 薄い読み口: `AREKA_ROOT`・記憶・実行ファイルのフォルダ・並びに入れる書ける根を読んで [`resolve_roots_from`] へ渡し、
/// 並びが決まったときだけエイリアスの表（環境変数 3 本と記憶の 3 つの鍵）を読んで付ける。
/// プロセスの環境変数を読むのはここだけ。
pub fn resolve_roots(app_profile_dir: &Path) -> Result<ResolvedRoots, RootError> {
    let resolved = resolve_roots_from(
        std::env::var_os(ROOTS_ENV),
        read_memory(app_profile_dir),
        user_root::exe_dir(),
        user_root::listed_user_root(),
    )?;
    Ok(attach_aliases(
        resolved,
        ALIAS_SPECS.map(|spec| std::env::var_os(spec.env)),
        read_alias_memory(app_profile_dir),
    ))
}

/// その種類のエイリアスの環境変数が在るか（空の値も在る）。
pub fn alias_env_set(kind: AliasKind) -> bool {
    ALIAS_SPECS
        .iter()
        .any(|spec| spec.kind == kind && std::env::var_os(spec.env).is_some())
}

/// 起動前の記憶の直読み（App スコープのエイリアスの 3 つの鍵・`ALIAS_SPECS` の順）。
fn read_alias_memory(app_profile_dir: &Path) -> [Option<String>; 3] {
    let raw = load_scope_raw(
        PersistScope::App,
        &app_roots(app_profile_dir),
        &fs_backend(),
    );
    ALIAS_SPECS.map(|spec| {
        raw.iter()
            .find_map(|(k, v)| (k == spec.key).then(|| v.clone()))
    })
}

/// 表を読み、先を調べ、使える行を並びに付けて記録する。読めない行・使えない先は飛ばすだけで起動を止めない。
fn attach_aliases(
    mut resolved: ResolvedRoots,
    env: [Option<OsString>; 3],
    memory: [Option<String>; 3],
) -> ResolvedRoots {
    let decoded = decode_aliases(env, memory);
    let (usable, unusable) = vet_aliases(&resolved.roots, decoded.aliases.clone());
    report::log_aliases(&decoded, &unusable);
    resolved.roots = resolved.roots.with_aliases(usable);
    resolved
}

/// テストの組み立て: 根 1 つ（`AREKA_ROOT` から・見つかった）で決まった並び。
#[cfg(any(test, feature = "test-support"))]
pub fn single_env(dir: std::path::PathBuf) -> Result<ResolvedRoots, RootError> {
    Ok(ResolvedRoots {
        roots: areka_ghost::BasewareRoots::single(dir.clone()),
        origin: RootsOrigin::EnvVar,
        status: vec![RootStatus { dir, found: true }],
        skipped: Vec::new(),
        memory_fell_back: false,
    })
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod read_tests;
