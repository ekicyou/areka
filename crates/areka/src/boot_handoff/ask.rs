//! 起動オプションから、引き渡す頼みを組む。

use std::path::{Path, PathBuf};

use areka_interface::boot_context::ModulePolicy;
use areka_session::boot_guard::settle;
use areka_session::boot_guard::wire::{BootAsk, GhostPoint, RequestId};
use areka_session::boot_request::BootRequest;

use crate::cli::{ListenPlan, StartupOptions};
use crate::install::startup::InstallRequest;

/// 起動オプションと借りた `--install` の中身から、引き渡す頼みを組む。
pub(crate) fn build_ask(
    opts: &StartupOptions,
    install: InstallRequest<'_>,
    id: RequestId,
) -> BootAsk {
    let boot = &opts.boot;
    let ghost = match (&boot.ghost, &boot.positional_ghost) {
        (Some(value), _) if Path::new(value).is_absolute() => {
            Some(GhostPoint::Path(settle(Path::new(value))))
        }
        (Some(value), _) => Some(GhostPoint::Name(value.clone())),
        (None, positional) => positional
            .as_deref()
            .map(|written| GhostPoint::Path(settle(&from_current_folder(written)))),
    };
    BootAsk {
        id,
        ghost,
        archives: install.archives.to_vec(),
        call_ghost: install.call_ghost,
        delete_source: install.delete_source,
    }
}

/// 1 つ目は今のフォルダが違うので、こちらで絶対に直す。
fn from_current_folder(written: &Path) -> PathBuf {
    std::path::absolute(written).unwrap_or_else(|error| {
        tracing::warn!(
            event = "boot_request_path_not_absolute",
            ghost = %written.display(),
            %error,
            "[boot_handoff] 位置の引数のゴーストを絶対に直せないので、書いた綴りのまま渡します"
        );
        written.to_owned()
    })
}

/// 引き渡しで使わない起動オプションの名前。
pub(crate) fn unused_names(opts: &StartupOptions) -> Vec<&'static str> {
    // `..` を使わない分解: 欄が増えたら、頼みに入れるか名前を挙げるかを決めるまで組み立たない。
    let StartupOptions {
        boot,
        listen,
        modules,
        // `--help`・`--offline-dump` は引き渡しより前に戻り、`readonly` は引き渡さない。
        help: _,
        offline: _,
        readonly: _,
        // `bootunlock`・`standalone` は引き渡し方を決める語。
        guard: _,
        // 頼みに入る。
        install: _,
        extra_ghosts,
    } = opts;
    let BootRequest {
        positional_ghost: _,
        positional_balloon,
        ghost: _,
        random,
        no_boot_check,
        // 起動オプションからは入らない（起動の前に入れたパッケージが決める）。
        package_ghost: _,
    } = boot;
    [
        ("positional_balloon", positional_balloon.is_some()),
        ("random", *random),
        ("sstp-listen", *listen != ListenPlan::NotGiven),
        ("nobootcheck", *no_boot_check),
        ("dontloadmodule", *modules == ModulePolicy::Skip),
        ("test-extra-ghost", !extra_ghosts.is_empty()),
    ]
    .into_iter()
    .filter_map(|(name, given)| given.then_some(name))
    .collect()
}

#[cfg(test)]
#[path = "ask_tests.rs"]
mod tests;
