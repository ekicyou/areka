//! インストールの手続きの判断の分かれ目。
//!
//! `accept` の照合・宛先の種類・失敗理由の語・イベントの Reference の組み立て・台本の引数の検査を、
//! 渡された値だけから決める。World は読まず、fs を読むのはフリーシェルの入れ先とエイリアスの重なりだけ。
//! 記録も出さない（出すのは呼び手）。

use std::path::{Path, PathBuf};

use areka_ghost::catalog_roots::is_alias_origin;
use areka_ghost::{BasewareRoots, same_folder_name};
use areka_nar::{ElementKind, InstallKind, InstallManifest, IoPhase, NarError, RefuseReason};

use super::destination::free_shell_alias_overlap;

/// 複数の値の区切り（byte 値 1）。
pub(crate) const SEPARATOR: &str = "\u{1}";

/// 照合と宛先の判断に要る、今のゴーストの素性。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GhostFacts {
    /// ベースウェアの根の並びの写し（入れる根と、すでにあるものの引き当てに使う）。
    pub roots: BasewareRoots,
    /// 今のゴーストの場所（`sakura_name`・`install_accept` を読む descript の在りか）。
    pub dir: PathBuf,
    /// 根の下のフォルダ名（argv で根の外から起こしたゴーストは None）。
    pub folder: Option<String>,
    /// 起動中のゴーストの場所（`folder` が在るときだけ・起動中のゴーストへの上書きの宛先）。
    pub running_dir: Option<PathBuf>,
    pub name: String,
    /// 窓口は読まずに空で答え、背景のスレッドが `dir` の descript から埋める。
    pub sakura_name: Option<String>,
    pub install_accept: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AcceptVerdict {
    /// 受け取る。`shell`／`supplement` は宛先のゴーストのフォルダ名つき。
    Accepted { target_ghost: Option<String> },
    /// 宛先違い（`accept` の値つき）。
    Refused { accept: String },
    /// `accept` の無い `supplement`（`accept` の無い `shell` はフリーシェルとして読まれる）。
    AcceptMissing,
}

/// `install.txt` の `accept` を、起動中のゴーストの `sakura.name` と `install.accept` の各名前に
/// 完全一致（大文字小文字を区別）で照合する。フリーシェルは `accept` を持たないので、今のゴーストを見ずに受け取る。
pub(crate) fn judge_accept(manifest: &InstallManifest, ghost: &GhostFacts) -> AcceptVerdict {
    let named = matches!(manifest.kind, InstallKind::Shell | InstallKind::Supplement);
    let Some(accept) = &manifest.accept else {
        return if named {
            AcceptVerdict::AcceptMissing
        } else {
            AcceptVerdict::Accepted { target_ghost: None }
        };
    };
    let matched = ghost.sakura_name.as_deref() == Some(accept.as_str())
        || ghost.install_accept.iter().any(|name| name == accept);
    if !matched {
        return AcceptVerdict::Refused {
            accept: accept.clone(),
        };
    }
    AcceptVerdict::Accepted {
        target_ghost: if named { ghost.folder.clone() } else { None },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Destination {
    /// 起動中のゴーストのフォルダそのもの（`ghost` の上書き・`supplement`）。
    RunningGhost,
    Elsewhere,
}

/// 宛先が起動中のゴーストのフォルダそのものか。
/// エイリアスで動いているゴーストは降ろして上書きせず、置き場の方へ入れる。
pub(crate) fn destination_of(manifest: &InstallManifest, ghost: &GhostFacts) -> Destination {
    if runs_from_alias(ghost) {
        return Destination::Elsewhere;
    }
    let Some(folder) = &ghost.folder else {
        // argv で根の外から起こしたゴーストは根の下に居ない＝降ろして入れる一周へは入らない。
        return Destination::Elsewhere;
    };
    match manifest.kind {
        InstallKind::Supplement => Destination::RunningGhost,
        InstallKind::Ghost if same_folder_name(&manifest.directory, folder) => {
            Destination::RunningGhost
        }
        InstallKind::Ghost
        | InstallKind::Shell
        | InstallKind::FreeShell { .. }
        | InstallKind::Balloon => Destination::Elsewhere,
    }
}

/// 書き込まずに断る宛先のフォルダ。シェル・追加ファイルはエイリアス由来の今のゴースト、フリーシェルは
/// エイリアスのフォルダと重なる入れ先（今のゴーストは見ない）。断らないなら None。
pub(crate) fn alias_target_refused(
    manifest: &InstallManifest,
    ghost: &GhostFacts,
) -> Option<PathBuf> {
    match manifest.kind {
        InstallKind::Shell | InstallKind::Supplement => {
            runs_from_alias(ghost).then(|| ghost.dir.clone())
        }
        InstallKind::FreeShell { .. } => free_shell_alias_overlap(manifest, &ghost.roots),
        InstallKind::Ghost | InstallKind::Balloon => None,
    }
}

fn runs_from_alias(ghost: &GhostFacts) -> bool {
    is_alias_origin(&ghost.roots, &ghost.dir)
}

/// 正典の失敗理由の語（3 値と、書けない失敗の `fileio`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureWord {
    Extraction,
    InvalidType,
    Unsupported,
    /// インストールの失敗理由の一覧に「書けない」の語が無いので、ukadoc の「ネットワーク失敗理由」の
    /// `fileio` を借りる（`doc/compat-architecture.md`）。
    FileIo,
}

impl FailureWord {
    /// `OnInstallFailure` の Reference0 に載せる語。
    pub(crate) fn as_ref_str(self) -> &'static str {
        match self {
            FailureWord::Extraction => "extraction",
            FailureWord::InvalidType => "invalid type",
            FailureWord::Unsupported => "unsupported",
            FailureWord::FileIo => "fileio",
        }
    }
}

/// `areka-nar` の失敗を正典の失敗理由の語へ写す。
///
/// ワイルドカードの腕を置かない＝`areka-nar` の拒否の種類や読み書きの段が増えたらここでビルドが止まる。
pub(crate) fn failure_word(error: &NarError) -> FailureWord {
    let reason = match error {
        // `.nar` そのものを読めないときだけ書庫の失敗。作業フォルダ・入れる先・確定・巻き戻しは
        // 書けない側（根が無い失敗も `Stage`）。
        NarError::Io { phase, .. } => {
            return match phase {
                IoPhase::Read => FailureWord::Extraction,
                IoPhase::Stage | IoPhase::Commit | IoPhase::Rollback => FailureWord::FileIo,
            };
        }
        NarError::Refused { reason, .. } => reason,
    };
    match reason {
        RefuseReason::CorruptArchive { .. }
        | RefuseReason::IntegrityMismatch { .. }
        | RefuseReason::NameUndecodable { .. } => FailureWord::Extraction,
        RefuseReason::MissingInstallTxt { .. }
        | RefuseReason::UnsupportedType { found: None }
        | RefuseReason::MissingRequiredKey { .. }
        | RefuseReason::InvalidDirectoryName { .. }
        | RefuseReason::MissingShellDescript { .. }
        | RefuseReason::TargetGhostMissing { .. } => FailureWord::InvalidType,
        RefuseReason::UnsupportedEntry { .. }
        | RefuseReason::UnsupportedType { found: Some(_) }
        | RefuseReason::SymlinkEntry { .. }
        | RefuseReason::UnsafePath { .. }
        | RefuseReason::ReservedDirectory { .. }
        | RefuseReason::EmptyPackage { .. }
        | RefuseReason::PathTooLong { .. }
        | RefuseReason::CaseCollision { .. } => FailureWord::Unsupported,
    }
}

/// 入れた物の識別子（正典の 4 語だけ）。
pub(crate) fn kind_word(kind: &ElementKind) -> &'static str {
    match kind {
        ElementKind::Ghost => "ghost",
        ElementKind::Shell => "shell",
        ElementKind::Balloon => "balloon",
        ElementKind::Supplement => "supplement",
    }
}

/// 入れた物 1 つ（識別子・名前・場所）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstalledItem {
    pub kind: &'static str,
    pub name: String,
    pub place: String,
}

/// 値を byte 値 1 で繋ぐ（並びは渡された順）。
fn join<'a>(values: impl Iterator<Item = &'a str>) -> String {
    values.collect::<Vec<_>>().join(SEPARATOR)
}

/// `OnInstallCompleteEx` の Reference0〜2。並びは `items` の順（本体が先・同梱バルーンが後）。
pub(crate) fn complete_ex_refs(items: &[InstalledItem]) -> Vec<String> {
    vec![
        join(items.iter().map(|item| item.kind)),
        join(items.iter().map(|item| item.name.as_str())),
        join(items.iter().map(|item| item.place.as_str())),
    ]
}

/// `OnInstallComplete` の Reference0〜2。
///
/// 正典の旧仕様どおり、同時に入った物のうち先頭の 2 件だけを載せる（byte 値 1 で繋がない）。
/// Reference0 は先頭の物の識別子。単体の書庫なら本体（同梱バルーンつきのゴーストでも `ghost`）、
/// パッケージなら `package`。
/// Reference2 は 2 件目の物の名前で、無ければ空。単体の書庫なら最初の同梱バルーン、パッケージなら
/// 最初に入った中身。
pub(crate) fn complete_legacy_refs(manifest_name: &str, items: &[InstalledItem]) -> Vec<String> {
    let first = items.first().map_or("", |item| item.kind);
    let second = items.get(1).map_or("", |item| item.name.as_str());
    vec![
        first.to_owned(),
        manifest_name.to_owned(),
        second.to_owned(),
    ]
}

/// `OnInstallRefuse` の Reference0〜2（`accept` の値・識別子・`install.txt` の `name`）。
pub(crate) fn refuse_refs(accept: &str, manifest: &InstallManifest) -> Vec<String> {
    let kind = match manifest.kind {
        InstallKind::Ghost => ElementKind::Ghost,
        InstallKind::Shell | InstallKind::FreeShell { .. } => ElementKind::Shell,
        InstallKind::Supplement => ElementKind::Supplement,
        InstallKind::Balloon => ElementKind::Balloon,
    };
    vec![
        accept.to_owned(),
        kind_word(&kind).to_owned(),
        manifest.name.clone(),
    ]
}

/// 台本の引数が通ったときの 2 つの腕。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScriptRequest {
    /// `path` の腕: 手元の書庫の絶対パス。
    Path(PathBuf),
    /// `url` の腕: `http://`／`https://` で始まる URL（種別は `nar` か省略）。
    ///
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bexecute_2cinstall_2curl_2cURL_2c_28feed_7cnar_7chomeurl_306e_3044_305a_308c_304b_29_5d:1
    Url(String),
}

/// 台本の引数を断った理由（受け口が記録の語を選ぶ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScriptRefusal {
    NotPath {
        found: String,
    },
    Empty,
    Relative {
        path: String,
    },
    /// URL が空か `http://`／`https://` で始まらない。
    BadUrl {
        found: String,
    },
    /// `url` の種別が `nar` でも省略でもない（`feed`・`homeurl`・`ical`・`ssf`・知らない語）。
    UnsupportedKind {
        found: String,
    },
}

/// `\![execute,install,…]` の 2 番目以降の引数を `path` か `url` の腕へ分ける。
///
/// `path` の腕はパスより後ろ、`url` の腕は種別より後ろの引数を読まない（残っていれば受け口が
/// 記録する）。`url` は種別を先に見る（種別と URL の両方が悪ければ種別の断り）。
pub(crate) fn script_request(arguments: &[&str]) -> Result<ScriptRequest, ScriptRefusal> {
    match arguments {
        ["path"] | ["path", "", ..] => Err(ScriptRefusal::Empty),
        ["path", path, ..] if !Path::new(path).is_absolute() => Err(ScriptRefusal::Relative {
            path: (*path).to_owned(),
        }),
        ["path", path, ..] => Ok(ScriptRequest::Path(PathBuf::from(path))),
        ["url", _, kind, ..] if *kind != "nar" => Err(ScriptRefusal::UnsupportedKind {
            found: (*kind).to_owned(),
        }),
        ["url", url, ..] if is_http(url) => Ok(ScriptRequest::Url((*url).to_owned())),
        ["url", rest @ ..] => Err(ScriptRefusal::BadUrl {
            found: rest.first().copied().unwrap_or_default().to_owned(),
        }),
        _ => Err(ScriptRefusal::NotPath {
            found: arguments.first().copied().unwrap_or_default().to_owned(),
        }),
    }
}

/// `http://`／`https://` で始まるか（スキームは大文字小文字を問わない）。
fn is_http(url: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(scheme))
    })
}

#[cfg(test)]
#[path = "judge_tests.rs"]
mod tests;
