//! インストールの終わり方の値（書庫 1 本とパッケージの中身ごと）。

use std::path::Path;

use areka_nar::SkippedCompanion;

use super::judge::{FailureWord, InstalledItem};

/// パッケージの識別子。
const PACKAGE: &str = "package";

/// 書庫 1 本の終わり方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArchiveEnd {
    Installed(Vec<InstalledItem>),
    Refused,
    Declined,
    Failed(FailureWord),
    /// 入れ終える前に口が閉じたので途中でやめた（入れ終えた物は無い。断り・失敗の知らせで閉じたときもここ）。
    Abandoned,
    /// パッケージの中身を扱い始めた（1 つも入らなかったときもここ）。
    Package(PackageEnd),
}

impl ArchiveEnd {
    /// 全部・一部だけ・なし（単体の書庫は入ったか入らないかの 2 つ）。
    pub(crate) fn completion(&self) -> Completion {
        match self {
            ArchiveEnd::Installed(_) => Completion::All,
            ArchiveEnd::Package(package) => package.completion(),
            _ => Completion::None,
        }
    }

    /// 入った物の複製（入れた順）。
    pub(crate) fn items(&self) -> Vec<InstalledItem> {
        match self {
            ArchiveEnd::Installed(items) => items.clone(),
            ArchiveEnd::Package(package) => package.items(),
            _ => Vec::new(),
        }
    }

    /// 完了のイベントに載せる並び（単体の書庫は [`Self::items`] と同じ）。
    pub(crate) fn event_items(&self, archive: &Path) -> Vec<InstalledItem> {
        match self {
            ArchiveEnd::Package(package) => package.event_items(archive),
            _ => self.items(),
        }
    }
}

/// パッケージ 1 本の終わり方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PackageEnd {
    pub name: String,
    pub bootghost: Option<String>,
    /// 扱い終えた中身（扱った順）。
    pub contents: Vec<ContentReport>,
    /// 途中でやめたので入らなかった中身のフォルダ名（扱いかけの 1 つと、始めていない物）。
    pub unhandled: Vec<String>,
    pub skipped_folders: Vec<String>,
}

impl PackageEnd {
    /// 全部・一部だけ・なし（飛ばしたフォルダは数えない）。
    pub(crate) fn completion(&self) -> Completion {
        let installed = self.installed().count();
        if installed == 0 {
            Completion::None
        } else if installed < self.contents.len() || !self.unhandled.is_empty() {
            Completion::Partial
        } else {
            Completion::All
        }
    }

    /// 入った物の複製（入れた順）。
    pub(crate) fn items(&self) -> Vec<InstalledItem> {
        self.installed()
            .flat_map(|content| content.items.iter().cloned())
            .collect()
    }

    /// 完了のイベントに載せる並び（先頭はパッケージ自身・続けて入った物）。
    pub(crate) fn event_items(&self, archive: &Path) -> Vec<InstalledItem> {
        let package = InstalledItem {
            kind: PACKAGE,
            name: self.name.clone(),
            place: archive.display().to_string(),
        };
        std::iter::once(package).chain(self.items()).collect()
    }

    /// 1 つも入らなかったときに知らせる 1 件（入った物があるか、全部が利用条件の拒否なら None）。
    ///
    /// 最後の `accept` 違いを選び、無ければ最後の失敗を選ぶ。失敗の `invalid type` は `unsupported` に替える。
    pub(crate) fn summary_miss(&self) -> Option<Miss> {
        if self.installed().next().is_some() {
            return None;
        }
        let latest_first = || {
            self.contents
                .iter()
                .rev()
                .filter_map(|report| match &report.end {
                    ContentEnd::Missed { miss, .. } => Some(miss),
                    ContentEnd::Installed(_) => None,
                })
        };
        let refused = latest_first().find_map(|miss| match miss {
            Miss::Refused { accept, .. } => Some(Miss::Refused {
                accept: accept.clone(),
                refs: vec![accept.clone(), PACKAGE.to_owned(), self.name.clone()],
            }),
            _ => None,
        });
        refused.or_else(|| {
            latest_first().find_map(|miss| match *miss {
                Miss::Failed { word, rolled_back } => Some(Miss::Failed {
                    word: match word {
                        FailureWord::InvalidType => FailureWord::Unsupported,
                        other => other,
                    },
                    rolled_back,
                }),
                _ => None,
            })
        })
    }

    fn installed(&self) -> impl Iterator<Item = &InstalledContent> {
        self.contents.iter().filter_map(|report| match &report.end {
            ContentEnd::Installed(content) => Some(content),
            ContentEnd::Missed { .. } => None,
        })
    }
}

/// 扱い終えた中身 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContentReport {
    pub folder: String,
    pub end: ContentEnd,
}

/// 入った程度。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Completion {
    All,
    Partial,
    None,
}

impl Completion {
    /// 記録に載せる、パッケージの終わり方の語。
    pub(super) fn word(&self) -> &'static str {
        match self {
            Completion::All => "installed",
            Completion::Partial => "partial",
            Completion::None => "none_installed",
        }
    }
}

/// 入った中身 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstalledContent {
    /// `install.txt` の `name`。
    pub name: String,
    pub items: Vec<InstalledItem>,
    pub skipped: Vec<SkippedCompanion>,
}

/// 中身 1 つの終わり方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ContentEnd {
    Installed(InstalledContent),
    /// `name` は `install.txt` を読めたときだけ。
    Missed {
        name: Option<String>,
        miss: Miss,
    },
}

/// 中身が入らなかった訳。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Miss {
    /// `refs` は `OnInstallRefuse` の Reference0〜2。
    Refused {
        accept: String,
        refs: Vec<String>,
    },
    Declined,
    Failed {
        word: FailureWord,
        rolled_back: bool,
    },
}

#[cfg(test)]
#[path = "ends_tests.rs"]
pub(super) mod tests;
