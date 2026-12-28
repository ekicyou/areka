//! 合成シェルが借りる相手（ほかのシェル）のフォルダを探す口と、読み込みの対象。

use std::path::{Path, PathBuf};

use areka_emo_atlas::AnimationLimits;
use areka_parsers::shell::LenderName;

/// 相手のフォルダを探す口。
pub trait ShellLocator {
    /// 出すシェル自身の、同じフォルダかを比べる字と、属する入れ物。
    fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome);

    /// `home` に属するシェルが書いた名前から、相手のフォルダを探す。
    fn locate(&self, home: &ShellHome, name: &LenderName) -> Result<LocatedShell, LocateMiss>;
}

/// シェルが属する入れ物。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellHome {
    /// ゴーストのフォルダ。
    Ghost(PathBuf),
    /// 根の最上位の `shell/`。
    Shared,
}

/// 見つかった相手。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocatedShell {
    pub dir: PathBuf,
    /// 同じフォルダかを比べる字（[`ShellLocator::own_home`] の字と同じ畳み方）。
    pub key: String,
    pub tier: LentTier,
    /// 相手自身の入れ物（相手の相手を探す基準）。
    pub home: ShellHome,
}

/// 相手の見つかった段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LentTier {
    Alias,
    Home,
    Shared,
    OtherGhost,
}

/// 見つからなかった相手。`searched` は探したフォルダ（探した順）、`reason` は記録に載せる理由の語。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocateMiss {
    pub searched: Vec<PathBuf>,
    pub reason: &'static str,
}

/// 何も見つからない口。
pub struct NoLocator;

impl ShellLocator for NoLocator {
    fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome) {
        (
            shell_dir.to_string_lossy().into_owned(),
            ShellHome::Ghost(ghost_dir.to_path_buf()),
        )
    }

    fn locate(&self, _: &ShellHome, _: &LenderName) -> Result<LocatedShell, LocateMiss> {
        Err(LocateMiss {
            searched: Vec::new(),
            reason: "no_locator",
        })
    }
}

/// 読み込みの対象。
pub struct ShellSource<'a> {
    /// 読むシェルのフォルダ。
    pub dir: &'a Path,
    /// そのシェルを出すゴーストのフォルダ。
    pub ghost_dir: &'a Path,
    pub locator: &'a dyn ShellLocator,
}

impl<'a> ShellSource<'a> {
    /// 相手を探さずに読む対象。
    pub fn without_lenders(dir: &'a Path) -> Self {
        Self {
            dir,
            ghost_dir: dir,
            locator: &NoLocator,
        }
    }
}

/// 読み込みの種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadMode {
    /// 表示のための読み（動く絵の上限）。
    Display(AnimationLimits),
    /// 大きさの測りのための読み。読み込みの記録を出さない。
    Measure,
}
