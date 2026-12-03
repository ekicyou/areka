//! 発見の順（v4 → v3 → 従来の口）を DLL を読まずに決める純粋な判定。

use shiori4_host::EntryKind;

const X86_ENTRIES: &[EntryKind] = &[
    EntryKind::V4,
    EntryKind::V3,
    EntryKind::Loadu,
    EntryKind::Load,
];
const NATIVE_ENTRIES: &[EntryKind] = &[EntryKind::V4, EntryKind::V3];

/// arch ごとに許す口（x86 は 4 つ全部・ほかは V4 と V3）。
pub const fn allowed_entries(is_x86: bool) -> &'static [EntryKind] {
    if is_x86 { X86_ENTRIES } else { NATIVE_ENTRIES }
}

/// v4・v3 の読み込みの結果の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tried {
    NotShiori4,
    Unsupported,
    InvalidPath,
    LoadFailed,
}

/// 次に試すもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    TryV3,
    TryLegacy,
    Fail(FailReason),
}

/// 発見が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailReason {
    LoadFailed,
    InvalidPath,
    NoAllowedEntry,
}

/// v4 を試した後の次の一手。
pub fn after_v4(tried: Tried, allowed: &[EntryKind]) -> Step {
    match tried {
        Tried::NotShiori4 => Step::TryLegacy,
        Tried::Unsupported if allowed.contains(&EntryKind::V3) => Step::TryV3,
        Tried::Unsupported => Step::Fail(FailReason::NoAllowedEntry),
        Tried::InvalidPath => Step::Fail(FailReason::InvalidPath),
        Tried::LoadFailed => Step::Fail(FailReason::LoadFailed),
    }
}

/// v3 を試した後の次の一手。
pub fn after_v3(tried: Tried, _allowed: &[EntryKind]) -> Step {
    match tried {
        Tried::NotShiori4 => Step::TryLegacy,
        Tried::Unsupported | Tried::LoadFailed => Step::Fail(FailReason::LoadFailed),
        Tried::InvalidPath => Step::Fail(FailReason::InvalidPath),
    }
}

/// 従来の口の選び（`loadu` が `load` より先）。
pub fn legacy_entry(
    has_loadu: bool,
    has_load: bool,
    allowed: &[EntryKind],
) -> Result<EntryKind, FailReason> {
    [(EntryKind::Loadu, has_loadu), (EntryKind::Load, has_load)]
        .into_iter()
        .find(|(entry, has)| *has && allowed.contains(entry))
        .map(|(entry, _)| entry)
        .ok_or(FailReason::NoAllowedEntry)
}

#[cfg(test)]
#[path = "discover_tests.rs"]
mod tests;
