use areka_reactor::{
    ItemId, MenuEntry, MenuItemDescription, MenuLabel, PopupBounds, SubmenuDescription,
};

use super::*;

fn label(text: &str, access_key: Option<char>) -> MenuLabel {
    MenuLabel {
        text: text.to_owned(),
        access_key,
    }
}

fn item(id: u32, name: &str, enabled: bool, checked: bool) -> PlanEntry {
    PlanEntry::Item {
        id,
        label: name.to_owned(),
        enabled,
        checked,
    }
}

#[test]
fn three_kinds_map_in_order_with_ids_and_flags() {
    let plan = vec![
        item(3, "&Ghost", true, false),
        PlanEntry::Separator,
        PlanEntry::Submenu {
            label: "Sub".to_owned(),
            enabled: true,
            children: vec![item(7, "A", false, true), PlanEntry::Separator],
        },
    ];
    let d = describe(&plan, PopupBounds::WorkArea);
    assert_eq!(
        d.entries,
        vec![
            MenuEntry::Item(MenuItemDescription {
                id: ItemId(3),
                label: label("Ghost", Some('G')),
                enabled: true,
                checked: false,
            }),
            MenuEntry::Separator,
            MenuEntry::Submenu(SubmenuDescription {
                label: label("Sub", None),
                enabled: true,
                entries: vec![
                    MenuEntry::Item(MenuItemDescription {
                        id: ItemId(7),
                        label: label("A", None),
                        enabled: false,
                        checked: true,
                    }),
                    MenuEntry::Separator,
                ],
            }),
        ]
    );
}

#[test]
fn disabled_empty_submenu_maps_as_is() {
    let plan = vec![PlanEntry::Submenu {
        label: "Head".to_owned(),
        enabled: false,
        children: vec![],
    }];
    let d = describe(&plan, PopupBounds::WorkArea);
    assert_eq!(
        d.entries,
        vec![MenuEntry::Submenu(SubmenuDescription {
            label: label("Head", None),
            enabled: false,
            entries: vec![],
        })]
    );
}

#[test]
fn bounds_are_carried() {
    assert_eq!(
        describe(&[], PopupBounds::WorkArea).bounds,
        PopupBounds::WorkArea
    );
    assert_eq!(
        describe(&[], PopupBounds::Monitor).bounds,
        PopupBounds::Monitor
    );
}

#[test]
fn parse_label_table() {
    let cases: &[(&str, &str, Option<char>)] = &[
        ("&Ghost", "Ghost", Some('G')),
        ("&ghost", "ghost", Some('G')),
        ("A&&B", "A&B", None),
        ("&&&X", "&X", Some('X')),
        ("Quit&", "Quit", None),
        ("&A&B", "AB", Some('A')),
        ("&&&A&B", "&AB", Some('A')),
        ("Plain", "Plain", None),
        ("", "", None),
        ("&ａ", "ａ", Some('Ａ')),
        ("&あ", "あ", Some('あ')),
        ("終了(&Q)", "終了(Q)", Some('Q')),
        ("&ß", "ß", Some('ß')),
    ];
    for (input, text, key) in cases {
        assert_eq!(parse_label(input), label(text, *key), "input {input:?}");
    }
}
