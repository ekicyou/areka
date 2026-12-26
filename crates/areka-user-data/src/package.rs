//! プロセスの package identity を OS に聞き、MSIX 版の起動かを判定して記録する。

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows_core::PWSTR;

use crate::bindings::{
    APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER, GetCurrentPackageFamilyName,
    GetCurrentPackageFullName, GetCurrentPackagePath,
};
use crate::within::is_same_or_below;

/// package identity についての OS の答え。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentityAnswer {
    None,
    Found {
        full_name: String,
        family_name: String,
        package_dir: PathBuf,
    },
    Failed {
        call: &'static str,
        code: u32,
    },
}

/// 自分のパッケージの名前。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageIdentity {
    pub full_name: String,
    pub family_name: String,
}

/// プロセスが MSIX 版の起動か zip 版の起動かの判定の結果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackageRun {
    Msix(PackageIdentity),
    /// `in_package_folder`: 実行ファイルの隣に `AppxManifest.xml` が在る。
    Zip {
        why: ZipWhy,
        in_package_folder: bool,
    },
}

/// zip 版の起動と判定した理由。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZipWhy {
    NoIdentity,
    /// 別のアプリのパッケージの identity を持っている。
    Foreign {
        full_name: String,
    },
    Unreadable {
        call: &'static str,
        code: u32,
    },
}

impl PackageRun {
    /// identity を調べない呼び手とテストのための、ふつうの zip 版の起動。
    pub const UNPACKAGED: PackageRun = PackageRun::Zip {
        why: ZipWhy::NoIdentity,
        in_package_folder: false,
    };

    /// MSIX 版の起動なら、自分のパッケージの名前。
    pub fn identity(&self) -> Option<&PackageIdentity> {
        match self {
            PackageRun::Msix(identity) => Some(identity),
            PackageRun::Zip { .. } => None,
        }
    }
}

type ReadText = unsafe extern "system" fn(*mut u32, PWSTR) -> i32;

/// このプロセスの package identity を OS から読む。
pub fn read_identity() -> IdentityAnswer {
    read_with(
        GetCurrentPackageFullName,
        GetCurrentPackageFamilyName,
        GetCurrentPackagePath,
    )
}

/// このプロセスが MSIX 版の起動か zip 版の起動かを判定し、記録する。
///
/// 答えは覚えない。呼び手がプロセスで 1 回だけ呼ぶ。
pub fn detect_package_run(exe_dir: Option<&Path>) -> PackageRun {
    detect_with(read_identity(), exe_dir)
}

/// パッケージ専用のフォルダ（`LocalState`）の場所。在るかは見ない。
pub fn package_data_dir(local_app_data: &Path, family_name: &str) -> PathBuf {
    local_app_data
        .join("Packages")
        .join(family_name)
        .join("LocalState")
}

fn detect_with(answer: IdentityAnswer, exe_dir: Option<&Path>) -> PackageRun {
    let manifest_beside = exe_dir.is_some_and(|dir| dir.join("AppxManifest.xml").exists());
    let run = judge(answer, exe_dir, manifest_beside);
    log_run(&run, exe_dir);
    run
}

pub(crate) fn judge(
    answer: IdentityAnswer,
    exe_dir: Option<&Path>,
    manifest_beside: bool,
) -> PackageRun {
    let why = match answer {
        IdentityAnswer::Found {
            full_name,
            family_name,
            package_dir,
        } => {
            if exe_dir.is_some_and(|dir| is_same_or_below(dir, &package_dir)) {
                return PackageRun::Msix(PackageIdentity {
                    full_name,
                    family_name,
                });
            }
            ZipWhy::Foreign { full_name }
        }
        IdentityAnswer::None => ZipWhy::NoIdentity,
        IdentityAnswer::Failed { call, code } => ZipWhy::Unreadable { call, code },
    };
    PackageRun::Zip {
        why,
        in_package_folder: manifest_beside,
    }
}

fn log_run(run: &PackageRun, exe_dir: Option<&Path>) {
    let (why, in_package_folder) = match run {
        PackageRun::Msix(identity) => {
            tracing::info!(
                event = "package_run",
                run = "msix",
                package = identity.full_name.as_str(),
                "running as the installed package"
            );
            return;
        }
        PackageRun::Zip {
            why,
            in_package_folder,
        } => (why, *in_package_folder),
    };
    let why = match why {
        ZipWhy::NoIdentity => {
            let why = "no_identity";
            tracing::info!(
                event = "package_run",
                run = "zip",
                why,
                "running without package identity"
            );
            why
        }
        ZipWhy::Foreign { full_name } => {
            let why = "foreign";
            tracing::info!(
                event = "package_run",
                run = "zip",
                why,
                package = full_name.as_str(),
                "package identity belongs to another app; running as zip"
            );
            why
        }
        ZipWhy::Unreadable { call, code } => {
            let why = "unreadable";
            tracing::warn!(
                event = "package_run",
                run = "zip",
                why,
                call,
                code,
                "package identity could not be read; running as zip"
            );
            why
        }
    };
    if let (true, Some(exe_dir)) = (in_package_folder, exe_dir) {
        tracing::warn!(
            event = "package_folder_without_identity",
            exe_dir = %exe_dir.display(),
            why,
            "started from a package folder without its package identity"
        );
    }
}

fn read_with(full_name: ReadText, family_name: ReadText, path: ReadText) -> IdentityAnswer {
    let failed = |call| {
        move |code: i32| IdentityAnswer::Failed {
            call,
            code: code as u32,
        }
    };
    let read = || {
        let full_name = read_text(full_name).map_err(|code| match code {
            APPMODEL_ERROR_NO_PACKAGE => IdentityAnswer::None,
            _ => failed("GetCurrentPackageFullName")(code),
        })?;
        let family_name = read_text(family_name).map_err(failed("GetCurrentPackageFamilyName"))?;
        let path = read_text(path).map_err(failed("GetCurrentPackagePath"))?;
        Ok(IdentityAnswer::Found {
            full_name: full_name.to_string_lossy().into_owned(),
            family_name: family_name.to_string_lossy().into_owned(),
            package_dir: path.into(),
        })
    };
    read().unwrap_or_else(|answer| answer)
}

fn read_text(call: ReadText) -> Result<OsString, i32> {
    let mut length = 0;
    // SAFETY: `length` は呼び出しの間生きている。長さ 0 なので、null の書き込み先へは書かれない。
    let code = unsafe { call(&mut length, PWSTR::null()) };
    if code != ERROR_INSUFFICIENT_BUFFER {
        return Err(code);
    }
    let mut buffer = vec![0u16; length as usize];
    // SAFETY: `buffer` は `length` 個の u16 を書ける長さで、どちらも呼び出しの間生きている。
    let code = unsafe { call(&mut length, PWSTR(buffer.as_mut_ptr())) };
    if code != 0 {
        return Err(code);
    }
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Ok(OsString::from_wide(&buffer[..end]))
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
