//! ゴーストの実行系を起こす入口のうち、バルーンのフォルダつき・再生の開始の門つき・差し込みつきの派生。

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use areka_kanade::{BootOrigin, KanadeNotice};

use crate::makoto_wiring::MakotoWiring;
use crate::runtime::{GhostBootError, GhostBootOptions, GhostRuntime, boot_wired};
use crate::talk_gate::TalkGate;

/// 起こすシェルと、その層の記憶の置き場。
#[derive(Default)]
pub struct BootShell<'a> {
    /// シェルのフォルダ名（`None` の扱いは [`boot_with_origin`](crate::boot_with_origin) の `shell` と同じ）。
    pub name: Option<&'a str>,
    /// `None` なら `<シェル>/profile/areka/`。
    pub memory_root: Option<PathBuf>,
}

/// 起動の派生が差し込むもの。既定は、門なし・本番の鎖。
#[derive(Default)]
pub struct BootHooks {
    /// 再生の開始の門。`None` なら全部通す。
    pub gate: Option<Box<dyn TalkGate>>,
    /// MAKOTO の鎖の作り方。
    pub makoto: MakotoWiring,
}

/// バルーンのフォルダつきで ghost を起動する。
///
/// [`boot_with_origin`](crate::boot_with_origin) に `balloon_dir` が 1 つ増えるだけの派生
/// （`boot_with_origin` は `None` を渡す）。
/// `Some(フォルダ)` なら sylphya のバルーンの層の置き場を `<フォルダ>/profile/areka/` にする。
/// `None` ならバルーンの層の置き場は無い。
pub fn boot_with_balloon(
    options: GhostBootOptions,
    kanade_stop: Option<Sender<KanadeNotice>>,
    origin: BootOrigin,
    shell: Option<&str>,
    balloon_dir: Option<&Path>,
    persist_failures: Option<Sender<areka_sylphya::PersistFailure>>,
) -> Result<GhostRuntime, GhostBootError> {
    boot_with_gate(
        options,
        kanade_stop,
        origin,
        BootShell {
            name: shell,
            memory_root: None,
        },
        balloon_dir,
        persist_failures,
        None,
    )
}

/// 再生の開始の門つきで ghost を起動する。
///
/// [`boot_with_balloon`] に `gate` とシェルの層の記憶の置き場が増えるだけの派生
/// （[`boot_with_balloon`] はどちらも `None` を渡す）。
/// 門は dispatcher を起こす時に渡るので、起動の台本の開始から門に問う。`None` なら全部通す。
pub fn boot_with_gate(
    options: GhostBootOptions,
    kanade_stop: Option<Sender<KanadeNotice>>,
    origin: BootOrigin,
    shell: BootShell<'_>,
    balloon_dir: Option<&Path>,
    persist_failures: Option<Sender<areka_sylphya::PersistFailure>>,
    gate: Option<Box<dyn TalkGate>>,
) -> Result<GhostRuntime, GhostBootError> {
    boot_with_hooks(
        options,
        kanade_stop,
        origin,
        shell,
        balloon_dir,
        persist_failures,
        BootHooks {
            gate,
            ..BootHooks::default()
        },
    )
}

/// 差し込みの束つきで ghost を起動する。
///
/// [`boot_with_gate`] の `gate` を [`BootHooks`] に替えた入口
/// （[`boot_with_gate`] は門のほかに既定を渡す）。
pub fn boot_with_hooks(
    options: GhostBootOptions,
    kanade_stop: Option<Sender<KanadeNotice>>,
    origin: BootOrigin,
    shell: BootShell<'_>,
    balloon_dir: Option<&Path>,
    persist_failures: Option<Sender<areka_sylphya::PersistFailure>>,
    hooks: BootHooks,
) -> Result<GhostRuntime, GhostBootError> {
    boot_wired(
        options,
        kanade_stop,
        origin,
        shell,
        balloon_dir,
        persist_failures,
        hooks,
    )
}

#[cfg(test)]
#[path = "runtime_gate_tests.rs"]
mod tests;
