//! 設定の窓の部品と、窓の中の値の決め方。

use std::collections::BTreeMap;

use crate::api::{
    EditSerial, IntegerEntry, MAX_EXACT_INTEGER, PageRequest, SettingId, SettingsPageId,
    SettingsWindowDescription,
};

#[cfg_attr(not(test), allow(dead_code))]
fn shown<T>(declared: T, draft: Option<(EditSerial, T)>, acked: EditSerial) -> T {
    match draft {
        Some((serial, value)) if serial > acked => value,
        _ => declared,
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn settle_drafts<T>(
    drafts: &mut BTreeMap<SettingId, (EditSerial, T)>,
    old: &SettingsWindowDescription,
    new: &SettingsWindowDescription,
) {
    if subject_keys(old) != subject_keys(new) {
        drafts.clear();
        return;
    }
    let acked: BTreeMap<SettingId, EditSerial> = new
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.items)
        .map(|item| (item.id, item.acked))
        .collect();
    drafts.retain(|id, (serial, _)| acked.get(id).is_some_and(|acked| *serial > *acked));
}

fn subject_keys(window: &SettingsWindowDescription) -> BTreeMap<SettingsPageId, u64> {
    window
        .pages
        .iter()
        .filter_map(|page| Some((page.id, page.subject.as_ref()?.key)))
        .collect()
}

#[cfg_attr(not(test), allow(dead_code))]
fn slider_value(value: f64, min: u32, max: u32) -> u32 {
    // f64::max/min return the other operand for NaN, so NaN lands on min.
    value.round().max(f64::from(min)).min(f64::from(max)) as u32
}

#[cfg_attr(not(test), allow(dead_code))]
fn integer_entry(value: Option<f64>) -> IntegerEntry {
    match value {
        Some(v) if v.fract() == 0.0 && (0.0..=MAX_EXACT_INTEGER as f64).contains(&v) => {
            IntegerEntry::Value(v as u64)
        }
        _ => IntegerEntry::NotInteger,
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn preset_index(value: u32, presets: &[u32]) -> Option<usize> {
    presets.iter().position(|&p| p == value)
}

#[cfg_attr(not(test), allow(dead_code))]
fn requested_page(request: PageRequest, open: Option<SettingsPageId>) -> SettingsPageId {
    match (request, open) {
        (PageRequest::Keep(_), Some(current)) => current,
        (PageRequest::Keep(page) | PageRequest::Select(page), _) => page,
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn page_tag(id: SettingsPageId) -> String {
    id.0.to_string()
}

#[cfg_attr(not(test), allow(dead_code))]
fn page_of_tag(tag: &str) -> Option<SettingsPageId> {
    tag.parse().ok().map(SettingsPageId)
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
