//! プロセスの package identity を OS に聞く口。

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows_core::PWSTR;

use crate::bindings::{
    APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER, GetCurrentPackageFamilyName,
    GetCurrentPackageFullName, GetCurrentPackagePath,
};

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

type ReadText = unsafe extern "system" fn(*mut u32, PWSTR) -> i32;

/// このプロセスの package identity を OS から読む。
pub fn read_identity() -> IdentityAnswer {
    read_with(
        GetCurrentPackageFullName,
        GetCurrentPackageFamilyName,
        GetCurrentPackagePath,
    )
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
