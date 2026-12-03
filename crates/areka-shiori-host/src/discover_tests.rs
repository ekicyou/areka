use super::*;
use EntryKind::{Load, Loadu, V3, V4};

const ALL_TRIED: [Tried; 4] = [
    Tried::NotShiori4,
    Tried::Unsupported,
    Tried::InvalidPath,
    Tried::LoadFailed,
];

#[test]
fn allowed_entries_x86_has_all_four_in_order() {
    assert_eq!(allowed_entries(true), &[V4, V3, Loadu, Load]);
}

#[test]
fn allowed_entries_native_has_v4_and_v3_only() {
    assert_eq!(allowed_entries(false), &[V4, V3]);
}

#[test]
fn after_v4_table_on_both_arches() {
    for is_x86 in [true, false] {
        let a = allowed_entries(is_x86);
        assert_eq!(after_v4(Tried::NotShiori4, a), Step::TryLegacy);
        assert_eq!(after_v4(Tried::Unsupported, a), Step::TryV3);
        assert_eq!(
            after_v4(Tried::InvalidPath, a),
            Step::Fail(FailReason::InvalidPath)
        );
        assert_eq!(
            after_v4(Tried::LoadFailed, a),
            Step::Fail(FailReason::LoadFailed)
        );
    }
}

#[test]
fn after_v4_unsupported_without_v3_allowed_fails() {
    assert_eq!(
        after_v4(Tried::Unsupported, &[V4]),
        Step::Fail(FailReason::NoAllowedEntry)
    );
}

#[test]
fn after_v3_table_on_both_arches() {
    for is_x86 in [true, false] {
        let a = allowed_entries(is_x86);
        assert_eq!(after_v3(Tried::NotShiori4, a), Step::TryLegacy);
        assert_eq!(
            after_v3(Tried::Unsupported, a),
            Step::Fail(FailReason::LoadFailed)
        );
        assert_eq!(
            after_v3(Tried::InvalidPath, a),
            Step::Fail(FailReason::InvalidPath)
        );
        assert_eq!(
            after_v3(Tried::LoadFailed, a),
            Step::Fail(FailReason::LoadFailed)
        );
    }
}

#[test]
fn shiori_get_api_failure_never_falls_back_to_legacy() {
    for is_x86 in [true, false] {
        let a = allowed_entries(is_x86);
        for t in ALL_TRIED {
            if t != Tried::NotShiori4 {
                assert_ne!(after_v4(t, a), Step::TryLegacy, "v4 {t:?}");
                assert_ne!(after_v3(t, a), Step::TryLegacy, "v3 {t:?}");
            }
        }
    }
}

#[test]
fn legacy_entry_x86_prefers_loadu_over_load() {
    let a = allowed_entries(true);
    assert_eq!(legacy_entry(true, true, a), Ok(Loadu));
    assert_eq!(legacy_entry(true, false, a), Ok(Loadu));
    assert_eq!(legacy_entry(false, true, a), Ok(Load));
    assert_eq!(
        legacy_entry(false, false, a),
        Err(FailReason::NoAllowedEntry)
    );
}

#[test]
fn legacy_entry_native_is_always_no_allowed_entry() {
    let a = allowed_entries(false);
    for (u, l) in [(true, true), (true, false), (false, true), (false, false)] {
        assert_eq!(legacy_entry(u, l, a), Err(FailReason::NoAllowedEntry));
    }
}

#[test]
fn legacy_entry_respects_partial_allow_list() {
    assert_eq!(legacy_entry(true, true, &[V4, V3, Load]), Ok(Load));
    assert_eq!(legacy_entry(true, true, &[Loadu]), Ok(Loadu));
    assert_eq!(
        legacy_entry(false, true, &[Loadu]),
        Err(FailReason::NoAllowedEntry)
    );
}
