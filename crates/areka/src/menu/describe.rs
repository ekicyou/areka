//! メニューの計画から部品の記述への写しと、項目名の `&` の読み解き。
//!
//! 計画（[`PlanEntry`]）を `areka-reactor` の記述へ 1 対 1 で写し、Win32 の綴りの項目名を
//! 表示の文字とアクセスキーに分ける純粋な計算を置く。World にも OS にも触れない。

use areka_reactor::{
    ItemId, MenuDescription, MenuEntry, MenuItemDescription, MenuLabel, PopupBounds,
    SubmenuDescription,
};

use super::plan::PlanEntry;

/// 計画を記述へ写す。順を変えず、足しも引きもしない。
pub(crate) fn describe(entries: &[PlanEntry], bounds: PopupBounds) -> MenuDescription {
    MenuDescription {
        entries: describe_entries(entries),
        bounds,
    }
}

fn describe_entries(entries: &[PlanEntry]) -> Vec<MenuEntry> {
    entries
        .iter()
        .map(|entry| match entry {
            PlanEntry::Item {
                id,
                label,
                enabled,
                checked,
                icon,
            } => MenuEntry::Item(MenuItemDescription {
                id: ItemId(*id),
                label: parse_label(label),
                enabled: *enabled,
                checked: *checked,
                icon: icon.clone(),
            }),
            PlanEntry::Submenu {
                label,
                enabled,
                children,
                icon,
            } => MenuEntry::Submenu(SubmenuDescription {
                label: parse_label(label),
                enabled: *enabled,
                entries: describe_entries(children),
                icon: icon.clone(),
            }),
            PlanEntry::Separator => MenuEntry::Separator,
        })
        .collect()
}

/// Win32 の綴りの項目名を、表示の文字と最初の 1 つのアクセスキーに読み解く。
pub(crate) fn parse_label(win32_text: &str) -> MenuLabel {
    let mut text = String::with_capacity(win32_text.len());
    let mut access_key = None;
    let mut chars = win32_text.chars();
    while let Some(c) = chars.next() {
        if c != '&' {
            text.push(c);
            continue;
        }
        match chars.next() {
            None => {}
            Some('&') => text.push('&'),
            Some(x) => {
                text.push(x);
                access_key.get_or_insert_with(|| upper(x));
            }
        }
    }
    MenuLabel { text, access_key }
}

/// 大文字 1 文字へそろえる。大文字が複数文字になる文字は元のまま。
fn upper(c: char) -> char {
    let mut it = c.to_uppercase();
    match (it.next(), it.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

#[cfg(test)]
#[path = "describe_tests.rs"]
mod describe_tests;
