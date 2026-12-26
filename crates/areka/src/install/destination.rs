//! 並びでインストールの宛先の根に答える部品。
//!
//! 答えは `catalog_roots::install_root` から取る（新しいものは見つかるいちばん上の根・すでにあるものは
//! 見えている根）。どの答えも並びの写しの綴りのまま返す（`areka-nar` は作業フォルダを根の綴りの
//! 完全一致でまとめるため）。行き先を尋ねる画面は出さない。

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};

use areka_ghost::catalog_roots::{
    StoreKind, find_balloon, find_ghost, install_root, is_alias_origin, overlaps_alias,
    same_folder_name, same_root, survey,
};
use areka_ghost::catalog_shells::find_shared_shell;
use areka_ghost::{BasewareRoot, BasewareRoots};
use areka_nar::{
    InstallKind, InstallManifest, InstallOutcome, InstallRequest, InstalledElement, IoPhase,
    NarArchive, NarError,
};
use areka_session::package::InstallSide;
use areka_session::roots::user_root::{CopyPlan, plan_copy, refuses_install_folder};

/// 並びの写しで `InstallRoots` に答える。見つかる根が 1 つも無ければ作れない。
pub(crate) struct CatalogDestinations {
    /// 並びの写しから一時の置き場を除いたもの（一時の置き場は入れ先にしない）。
    roots: BasewareRoots,
    /// 除いた一時の置き場（起動中のゴーストがそこにいるかを見る）。
    temporary: Vec<PathBuf>,
    /// 渡された元の並び（エイリアスの層つき・起動中のゴーストがエイリアス由来かを見る）。
    original: BasewareRoots,
    /// 作ったときの見つかるいちばん上の根（ゴーストとバルーンの答えが出ないときに答える）。
    first: PathBuf,
    /// 起動中のゴーストの場所（`<根>\ghost\<フォルダ>`・根の下のゴーストのときだけ）。
    running: Option<PathBuf>,
    /// 実行ファイルのフォルダ（写す判断に渡す・テストは [`Self::with_exe_dir`] で差し替える）。
    exe_dir: Option<PathBuf>,
    /// 入れ先を守るか（テストは [`Self::with_install_side`] で差し替える）。
    install_side: InstallSide,
    /// 守る入れ先の中なので断った根（[`Self::install`] が失敗の値に載せる）。
    refused: RefCell<Option<PathBuf>>,
}

impl CatalogDestinations {
    /// 見つかる根が無ければ `None`（呼び手が error `install_no_root` を残し、書く前の I/O の失敗として返す）。
    /// 一時の置き場は並びから除く（同じフォルダ名の相手・控えの根・記録の根に使わない）。
    pub(crate) fn new(original: BasewareRoots) -> Option<Self> {
        let (temporary, kept): (Vec<_>, Vec<_>) = original
            .roots()
            .iter()
            .cloned()
            .partition(BasewareRoot::is_temporary);
        let roots = original.without_aliases().with_roots(kept);
        let first = roots.present().next()?.dir().to_path_buf();
        Some(Self {
            roots,
            temporary: temporary.iter().map(|r| r.dir().to_path_buf()).collect(),
            original,
            first,
            running: None,
            exe_dir: areka_session::roots::user_root::exe_dir(),
            install_side: areka_session::package::install_side(),
            refused: RefCell::new(None),
        })
    }

    #[cfg(test)]
    pub(crate) fn with_exe_dir(mut self, exe_dir: Option<PathBuf>) -> Self {
        self.exe_dir = exe_dir;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_install_side(mut self, install_side: InstallSide) -> Self {
        self.install_side = install_side;
        self
    }

    /// 起動中のゴーストの場所を渡す（起動中のゴーストへの上書きはその根へ書く）。
    /// 一時の置き場にいるゴーストは渡さなかったことにする（`<一時の置き場>\<フォルダ>` の 2 つ上は
    /// 置き場の外なので、入れ先は並びの答え＝覚える置き場に任せる）。エイリアス由来のゴーストも同じ。
    pub(crate) fn with_running(mut self, running: Option<PathBuf>) -> Self {
        self.running = running.filter(|dir| {
            !is_alias_origin(&self.original, dir)
                && !dir
                    .parent()
                    .is_some_and(|p| self.temporary.iter().any(|t| same_root(t, p)))
        });
        self
    }

    /// 尋ねたフォルダ名が起動中のゴーストと同じ（`same_folder_name`）なら、起動中のゴーストの根。
    /// 並びに在ればその綴り、無ければ場所から導いた綴り（並びから外れても切替と同じゴーストへ書く）。
    fn running_root(&self, folder: &str) -> Option<PathBuf> {
        let dir = self.running.as_deref()?;
        let running = dir.file_name()?.to_str()?;
        if !same_folder_name(running, folder) {
            return None;
        }
        let derived = dir.parent()?.parent()?;
        let root = self
            .roots
            .roots()
            .iter()
            .map(|r| r.dir())
            .find(|d| same_root(d, derived))
            .unwrap_or(derived)
            .to_path_buf();
        tracing::info!(
            event = "install_running_ghost_root_kept",
            folder = %running,
            root = %root.display(),
            "[install] 起動中のゴーストのフォルダ名なので、起動中のゴーストの根へ入れる"
        );
        Some(root)
    }

    /// 見えている物（`dir`）が実行ファイルの隣の根に在れば写し、写しになったら書ける根の綴り。
    /// 並びに印の付いた項目が無ければ写さない。1 配置につき 1 回尋ねられるので写すのも 1 回。
    fn copied_root(&self, kind: StoreKind, dir: &Path) -> Option<PathBuf> {
        let user = self.roots.user_root()?.dir();
        let used = areka_session::roots::user_root::copy_for_write(
            &self.roots,
            self.exe_dir.as_deref(),
            kind,
            dir,
        );
        (used != dir).then(|| user.to_path_buf())
    }

    /// すでにある物はその項目の根（写したら書ける根）、新しい物は `install_root` の答え。
    fn answer(&self, kind: StoreKind, folder: &str) -> PathBuf {
        let found = match kind {
            StoreKind::Ghost => find_ghost(&self.roots, folder).map(|e| (e.dir, e.root)),
            StoreKind::Balloon => find_balloon(&self.roots, folder).map(|e| (e.dir, e.root)),
            StoreKind::Shell => {
                find_shared_shell(&self.roots, folder).map(|s| (s.entry.dir, s.root))
            }
        };
        if let Some((dir, root)) = found {
            return self.copied_root(kind, &dir).unwrap_or(root);
        }
        // 答えが出ないときは、在りえない根を答える。`areka-nar` が作業フォルダを掘れずに失敗として
        // 返し、記録は `areka-nar` の `error!`。ゴーストとバルーンは、尋ねた間に全部の根が消えたとき
        // なので作ったときの根。シェルは、残る根がゴーストのフォルダだけのときもあり、作ったときの根を
        // 答えるとそのゴースト自身の `shell/` を上書きしうるので空のパス。
        let Some(dest) = install_root(&self.roots, kind, folder) else {
            return match kind {
                StoreKind::Ghost | StoreKind::Balloon => self.first.clone(),
                StoreKind::Shell => PathBuf::new(),
            };
        };
        if let Some(head) = &dest.head_skipped {
            log_head_skipped(head, &dest.root);
        }
        dest.root
    }

    /// 答える根が守る入れ先の中なら、断った根を覚えて、在りえない根（空のパス）にする。`areka-nar` は
    /// 何も作らずに失敗を返す。
    fn outside_install(&self, root: PathBuf) -> PathBuf {
        if refuses_install_folder(&self.install_side, &self.roots, &root) {
            self.refused.replace(Some(root));
            PathBuf::new()
        } else {
            root
        }
    }

    /// フリーシェルの入れ先のうち、エイリアスのフォルダと重なる物。何も書かない。
    /// 書ける根へ写すときは写し先も見る（写しに失敗すれば元へ書くので、元も見る）。
    pub(crate) fn alias_overlap(&self, manifest: &InstallManifest) -> Option<PathBuf> {
        let folder = &manifest.directory;
        let mut roots = vec![install_root(&self.roots, StoreKind::Shell, folder)?.root];
        if let Some(shell) = find_shared_shell(&self.roots, folder)
            && let CopyPlan::Copy { user_dir, .. } = plan_copy(
                &self.roots,
                self.exe_dir.as_deref(),
                StoreKind::Shell,
                &shell.entry.dir,
            )
        {
            roots.push(user_dir);
        }
        roots
            .into_iter()
            .map(BasewareRoot::new)
            .flat_map(|root| {
                let balloons = manifest
                    .companions
                    .iter()
                    .map(|companion| root.balloon_store().join(&companion.directory));
                std::iter::once(root.shell_store().join(folder))
                    .chain(balloons)
                    .collect::<Vec<_>>()
            })
            .find(|dir| overlaps_alias(&self.original, dir))
    }

    /// 書庫を入れ、入れ終えたら要素ごとに info `install_placed` を残す。フリーシェルなら、変わった名前と
    /// 同梱のバルーンの隠れも残す。
    pub(super) fn install(
        &self,
        archive: &NarArchive,
        target_ghost: Option<&str>,
    ) -> Result<InstallOutcome, NarError> {
        let manifest = archive.manifest();
        let free_shell = matches!(manifest.kind, InstallKind::FreeShell { .. });
        // 写しへ書くときも、入れる前の名前は見えている元の物。
        let before = free_shell
            .then(|| find_shared_shell(&self.roots, &manifest.directory))
            .flatten();
        self.refused.take();
        let outcome = archive
            .install(&InstallRequest {
                roots: self,
                target_ghost,
            })
            .map_err(|error| self.refused_or(error))?;
        for element in &outcome.installed {
            // 答えは並びの写しの綴りなので、置いたパスはどれかの根の綴りで始まる（並びから外れた
            // 起動中のゴーストの根へ入れたときだけ、その場所から導いた根）。
            let root = self
                .roots
                .roots()
                .iter()
                .map(|r| r.dir())
                .chain(self.running.as_deref().and_then(|d| d.parent()?.parent()))
                .find(|dir| element.path.starts_with(dir));
            tracing::info!(
                event = "install_placed",
                kind = ?element.kind,
                root = %root.map(|d| d.display().to_string()).unwrap_or_default(),
                folder = %element.path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(),
                "[install] 入れた先"
            );
        }
        if free_shell && let Some((body, companions)) = outcome.installed.split_first() {
            if let Some(before) = before {
                log_shell_name_change(&before.entry.identity.name, &body.path);
            }
            if !companions.is_empty() {
                self.log_companion_overlap(companions);
            }
        }
        Ok(outcome)
    }

    /// 入れ先を断ったための失敗なら、書けない失敗にする。`areka-nar` は、ゴーストへ足す物では
    /// 在りえない根を「宛先のゴーストが無い」と読む。
    fn refused_or(&self, error: NarError) -> NarError {
        let Some(root) = self.refused.take() else {
            return error;
        };
        let (NarError::Io { archive, .. } | NarError::Refused { archive, .. }) = error;
        let source = io::Error::new(io::ErrorKind::PermissionDenied, "入れ先の中には書かない");
        unwritten(archive, root, source)
    }

    /// 同梱のバルーンがほかの根の同じフォルダ名を隠すか隠されるなら info `shared_companion_overlap`。
    fn log_companion_overlap(&self, companions: &[InstalledElement]) {
        for h in survey(&self.roots).hidden {
            let involved =
                |c: &InstalledElement| same_root(&c.path, &h.hidden) || same_root(&c.path, &h.by);
            if h.kind == StoreKind::Balloon && companions.iter().any(involved) {
                tracing::info!(
                    event = "shared_companion_overlap",
                    folder = h.folder.as_str(),
                    hidden = %h.hidden.display(),
                    by = %h.by.display(),
                    "[install] フリーシェルに同梱のバルーンと、ほかの根の同じフォルダ名のバルーンの片方が隠れます"
                );
            }
        }
    }
}

impl areka_nar::InstallRoots for CatalogDestinations {
    fn ghost_root(&self, folder: &str) -> PathBuf {
        self.outside_install(
            self.running_root(folder)
                .unwrap_or_else(|| self.answer(StoreKind::Ghost, folder)),
        )
    }

    fn balloon_root(&self, folder: &str) -> PathBuf {
        self.outside_install(self.answer(StoreKind::Balloon, folder))
    }

    fn shell_root(&self, folder: &str) -> PathBuf {
        self.outside_install(self.answer(StoreKind::Shell, folder))
    }
}

/// フリーシェルの本体か同梱のバルーンの入れ先が、エイリアスのフォルダと重なるときのその入れ先
/// （書く直前に呼ぶ）。見つかる根が 1 つも無いときは [`install_into`] の失敗に任せる。
pub(crate) fn free_shell_alias_overlap(
    manifest: &InstallManifest,
    roots: &BasewareRoots,
) -> Option<PathBuf> {
    CatalogDestinations::new(roots.clone())?.alias_overlap(manifest)
}

/// フリーシェルなのに、見つかる根がどれもゴーストのフォルダそのもので、最上位の `shell/` の置き場に
/// できないか（書く前に断る）。見つかる根が 1 つも無いときは [`install_into`] の失敗に任せる。
pub(crate) fn no_shell_root(manifest: &InstallManifest, roots: &BasewareRoots) -> bool {
    matches!(manifest.kind, InstallKind::FreeShell { .. })
        && roots.present().any(|root| !root.is_temporary())
        && install_root(roots, StoreKind::Shell, &manifest.directory).is_none()
}

/// 並びの写しを宛先にして書庫を入れる（背景のスレッドと起動中のゴーストへ入れる一周の共通の口）。
/// `running` は起動中のゴーストの場所（根の下のゴーストのときだけ・[`CatalogDestinations::with_running`]）。
/// 見つかる根が無ければ入れずに error `install_no_root` を残し、書く前の I/O の失敗として返す
/// （手続きの失敗の経路へ倒す）。入れ終えたら要素ごとに info `install_placed`。
pub(crate) fn install_into(
    roots: &BasewareRoots,
    archive: &NarArchive,
    target_ghost: Option<&str>,
    running: Option<&Path>,
) -> Result<InstallOutcome, NarError> {
    let Some(dest) = CatalogDestinations::new(roots.clone())
        .map(|d| d.with_running(running.map(Path::to_path_buf)))
    else {
        let dirs: Vec<_> = roots
            .roots()
            .iter()
            .map(|r| r.dir().display().to_string())
            .collect();
        tracing::error!(
            event = "install_no_root",
            roots = ?dirs,
            directory = %archive.manifest().directory,
            "[install] 見つかる根が 1 つも無いので、入れられません"
        );
        let path = roots
            .roots()
            .first()
            .map(|r| r.dir().to_path_buf())
            .unwrap_or_default();
        let source = io::Error::new(io::ErrorKind::NotFound, "見つかる根が無い");
        return Err(unwritten(PathBuf::new(), path, source));
    };
    dest.install(archive, target_ghost)
}

/// 書く前の I/O の失敗（失敗理由の語は `fileio`）。
fn unwritten(archive: PathBuf, path: PathBuf, source: io::Error) -> NarError {
    NarError::Io {
        archive,
        phase: IoPhase::Stage,
        path,
        source,
        committed: Vec::new(),
        rolled_back: true,
        survivors: Box::default(),
    }
}

/// 上書きした最上位のシェル（`dir`）の `name` が入れる前と違えば warn `shared_shell_name_changed`。
fn log_shell_name_change(before: &Option<String>, dir: &Path) {
    let after = shell_name(dir);
    if *before != after {
        tracing::warn!(
            event = "shared_shell_name_changed",
            dir = %dir.display(),
            before = before.as_deref().unwrap_or_default(),
            after = after.as_deref().unwrap_or_default(),
            "[install] 上書きした最上位のシェルの名前が変わりました"
        );
    }
}

/// `<根>/shell/<名>` の `descript.txt` の `name`。
fn shell_name(dir: &Path) -> Option<String> {
    let root = dir.parent()?.parent()?.to_path_buf();
    let folder = dir.file_name()?.to_str()?;
    let shell = find_shared_shell(&BasewareRoots::single(root), folder)?;
    shell.entry.identity.name
}

fn log_head_skipped(head: &Path, root: &Path) {
    tracing::warn!(
        event = "install_head_root_skipped",
        head_root = %head.display(),
        root = %root.display(),
        "[install] 先頭の根が見つからないので、見つかるいちばん上の根へ入れる"
    );
}

#[cfg(test)]
#[path = "destination_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "destination_temporary_tests.rs"]
mod temporary_tests;
