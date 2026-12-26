//! Windows App Runtime の在否の確かめ。

use windows_core::{HRESULT, PCWSTR, PWSTR, w};

use crate::api::{REQUIRED_RUNTIME, RuntimeCheck, RuntimeVersion};
use crate::bindings::{
    AddPackageDependency, GetPackagesByPackageFamily, GetProcessHeap, HeapFree, PACKAGE_VERSION,
    PACKAGE_VERSION_0, PACKAGEDEPENDENCY_CONTEXT, PackageDependencyLifetimeKind_Process,
    PackageDependencyProcessorArchitectures, PackageDependencyProcessorArchitectures_Arm64,
    PackageDependencyProcessorArchitectures_Neutral, PackageDependencyProcessorArchitectures_X64,
    PackageDependencyProcessorArchitectures_X86, STATEREPOSITORY_E_DEPENDENCY_NOT_RESOLVED,
    TryCreatePackageDependency,
};

/// 上流 `windows-reactor` の `FRAMEWORK_FAMILY` と同じ族の名。
pub(crate) const FRAMEWORK_FAMILY: PCWSTR = w!("Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe");

/// 確かめの答え。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RuntimeReport {
    Present { found: RuntimeVersion },
    Missing,
    TooOld { found: RuntimeVersion },
    CheckFailed { detail: String },
    Skipped,
}

/// パッケージの CPU の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arch {
    X64,
    X86,
    Arm64,
    Neutral,
}

/// 在否を確かめる（OS の答えは窓を出さない呼び出しだけから得る）。
pub(crate) fn check(mode: RuntimeCheck) -> RuntimeReport {
    check_with(mode, check_os)
}

fn check_with(mode: RuntimeCheck, os: impl FnOnce() -> RuntimeReport) -> RuntimeReport {
    match mode {
        RuntimeCheck::Os => os(),
        RuntimeCheck::PretendAbsent => RuntimeReport::Missing,
        RuntimeCheck::SkipPackaged => RuntimeReport::Skipped,
    }
}

/// 純粋: 族の正式名の並びと CPU の種別から、門が「解決できない」と答えた理由を読む。
pub(crate) fn classify(
    full_names: &[String],
    arch: Arch,
    required: RuntimeVersion,
) -> RuntimeReport {
    let best = full_names
        .iter()
        .filter_map(|name| parse_full_name(name))
        .filter(|&(_, a)| a == arch || a == Arch::Neutral)
        .map(|(version, _)| version)
        .max();
    match best {
        None => RuntimeReport::Missing,
        Some(found) if found < required => RuntimeReport::TooOld { found },
        Some(found) => RuntimeReport::CheckFailed {
            detail: format!(
                "dependency not resolved although {found} (required {required}) is installed"
            ),
        },
    }
}

/// 純粋: "Microsoft.WindowsAppRuntime.2_2.7.2.0_x64__8wekyb3d8bbwe" → (版, CPU の種別)。
pub(crate) fn parse_full_name(full_name: &str) -> Option<(RuntimeVersion, Arch)> {
    let parts: Vec<&str> = full_name.split('_').collect();
    let [_name, version, arch, _resource, _publisher] = parts[..] else {
        return None;
    };
    let mut nums = [0u16; 4];
    let mut fields = version.split('.');
    for n in &mut nums {
        *n = fields.next()?.parse().ok()?;
    }
    if fields.next().is_some() {
        return None;
    }
    let arch = match arch {
        "x64" => Arch::X64,
        "x86" => Arch::X86,
        "arm64" => Arch::Arm64,
        "neutral" => Arch::Neutral,
        _ => return None,
    };
    Some((RuntimeVersion(nums), arch))
}

fn process_arch() -> Option<Arch> {
    match std::env::consts::ARCH {
        "x86_64" => Some(Arch::X64),
        "x86" => Some(Arch::X86),
        "aarch64" => Some(Arch::Arm64),
        _ => None,
    }
}

fn arch_flags(arch: Arch) -> PackageDependencyProcessorArchitectures {
    match arch {
        Arch::X64 => PackageDependencyProcessorArchitectures_X64,
        Arch::X86 => PackageDependencyProcessorArchitectures_X86,
        Arch::Arm64 => PackageDependencyProcessorArchitectures_Arm64,
        Arch::Neutral => PackageDependencyProcessorArchitectures_Neutral,
    }
}

fn pack_version(version: RuntimeVersion) -> u64 {
    version
        .0
        .iter()
        .fold(0, |packed, &part| (packed << 16) | part as u64)
}

fn failed(what: &str, hr: HRESULT) -> RuntimeReport {
    RuntimeReport::CheckFailed {
        detail: format!("{what} failed: {:#010x}", hr.0 as u32),
    }
}

fn check_os() -> RuntimeReport {
    let Some(arch) = process_arch() else {
        return RuntimeReport::CheckFailed {
            detail: format!("unsupported process arch {}", std::env::consts::ARCH),
        };
    };
    let mut dependency_id = PWSTR::null();
    // SAFETY: 上流の bootstrap と同じ引数。族の名は静的な NUL 終端の文字列で、
    // 出力の `dependency_id` は呼び出しの間だけ生きる局所の変数を指す。
    let hr = unsafe {
        TryCreatePackageDependency(
            std::ptr::null_mut(),
            FRAMEWORK_FAMILY,
            PACKAGE_VERSION {
                Anonymous: PACKAGE_VERSION_0 {
                    Version: pack_version(REQUIRED_RUNTIME),
                },
            },
            arch_flags(arch) | PackageDependencyProcessorArchitectures_Neutral,
            PackageDependencyLifetimeKind_Process,
            PCWSTR::null(),
            0,
            &mut dependency_id,
        )
    };
    if hr == STATEREPOSITORY_E_DEPENDENCY_NOT_RESOLVED {
        return classify_installed(arch);
    }
    if hr.is_err() {
        return failed("TryCreatePackageDependency", hr);
    }

    let mut context: PACKAGEDEPENDENCY_CONTEXT = std::ptr::null_mut();
    let mut full_name = PWSTR::null();
    // SAFETY: `dependency_id` は直前の成功した呼び出しが返した NUL 終端の文字列。
    // 出力の 2 つは局所の変数を指す。
    let hr = unsafe {
        AddPackageDependency(PCWSTR(dependency_id.0), 0, 0, &mut context, &mut full_name)
    };
    let found = if hr.is_ok() && !full_name.is_null() {
        // SAFETY: 成功のときの `full_name` は OS が書いた NUL 終端の文字列で、下で解放するまで生きる。
        unsafe { full_name.to_string() }.ok()
    } else {
        None
    };
    for owned in [dependency_id, full_name] {
        if !owned.is_null() {
            // SAFETY: OS がプロセスのヒープに取った文字列で（上流も同じく解放する）、ここより後では使わない。
            let _ = unsafe { HeapFree(GetProcessHeap(), 0, owned.0.cast()) };
        }
    }
    if hr == STATEREPOSITORY_E_DEPENDENCY_NOT_RESOLVED {
        return classify_installed(arch);
    }
    if hr.is_err() {
        return failed("AddPackageDependency", hr);
    }
    match found.as_deref().and_then(parse_full_name) {
        Some((found, _)) => RuntimeReport::Present { found },
        None => RuntimeReport::CheckFailed {
            detail: format!("unreadable package full name {found:?}"),
        },
    }
}

fn classify_installed(arch: Arch) -> RuntimeReport {
    match family_full_names() {
        Ok(names) => classify(&names, arch, REQUIRED_RUNTIME),
        Err(code) => RuntimeReport::CheckFailed {
            detail: format!("GetPackagesByPackageFamily failed: {code}"),
        },
    }
}

fn family_full_names() -> Result<Vec<String>, i32> {
    let mut count = 0u32;
    let mut buffer_len = 0u32;
    // SAFETY: 長さだけを問う呼び出し。並びと文字の置き場は null、長さの出力は局所の変数を指す。
    let rc = unsafe {
        GetPackagesByPackageFamily(
            FRAMEWORK_FAMILY,
            &mut count,
            std::ptr::null_mut(),
            &mut buffer_len,
            std::ptr::null_mut(),
        )
    };
    if count == 0 {
        return if rc == 0 { Ok(Vec::new()) } else { Err(rc) };
    }
    let mut names = vec![PWSTR::null(); count as usize];
    let mut buffer = vec![0u16; buffer_len as usize];
    // SAFETY: 並びは `count` 個、文字の置き場は `buffer_len` 文字で、どちらも直前に OS が返した長さで取った。
    let rc = unsafe {
        GetPackagesByPackageFamily(
            FRAMEWORK_FAMILY,
            &mut count,
            names.as_mut_ptr(),
            &mut buffer_len,
            buffer.as_mut_ptr(),
        )
    };
    if rc != 0 {
        return Err(rc);
    }
    names.truncate(count as usize);
    Ok(names
        .iter()
        // SAFETY: 成功のとき各要素は `buffer` の中の NUL 終端の文字列を指し、`buffer` はここで生きている。
        .filter_map(|name| unsafe { name.to_string() }.ok())
        .collect())
}

#[cfg(test)]
#[path = "runtime_check_tests.rs"]
mod tests;
