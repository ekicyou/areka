//! メニューの 1 行の組み立てと、行の寸法。

use windows_core::{EventRevoker, Interface};

use crate::api::{MenuItemDescription, MenuLabel, SubmenuDescription};
use crate::bindings::{
    IControl, IMenuFlyoutItem, IUIElement, MenuFlyoutItem, MenuFlyoutItemBase, MenuFlyoutSeparator,
    MenuFlyoutSubItem, Thickness, ToggleMenuFlyoutItem,
};

// WinUI overwrites the row padding with these same values after mouse or keyboard input, so any
// other value would make the row pitch depend on the last input device.
const ROW_PADDING: Thickness = Thickness {
    left: 11.0,
    top: 4.0,
    right: 11.0,
    bottom: 5.0,
};
const SEPARATOR_PADDING: Thickness = Thickness {
    left: -4.0,
    top: 4.0,
    right: -4.0,
    bottom: 4.0,
};

pub(super) fn call(name: &'static str) -> impl Fn(windows_core::Error) -> String {
    move |e| format!("{name}: {e}")
}

/// 項目の行。チェックつきの項目もここで組む。
pub(super) fn item(
    item: &MenuItemDescription,
    on_click: impl Fn() + Send + Sync + 'static,
) -> Result<(MenuFlyoutItemBase, EventRevoker), String> {
    let element: IMenuFlyoutItem = if item.checked {
        let toggle = ToggleMenuFlyoutItem::new().map_err(call("ToggleMenuFlyoutItem::new"))?;
        toggle.SetIsChecked(true).map_err(call("SetIsChecked"))?;
        toggle.cast().map_err(call("cast IMenuFlyoutItem"))?
    } else {
        MenuFlyoutItem::new()
            .map_err(call("MenuFlyoutItem::new"))?
            .cast()
            .map_err(call("cast IMenuFlyoutItem"))?
    };
    element.SetText(&item.label.text).map_err(call("SetText"))?;
    let click = element
        .Click(move |_, _| on_click())
        .map_err(call("add Click"))?;
    let row = dress(&element, ROW_PADDING)?;
    enabled_and_access_key(&row, &item.label, item.enabled)?;
    Ok((row, click))
}

/// 見出しの行と、子の行を入れる並び。
pub(super) fn submenu(
    submenu: &SubmenuDescription,
) -> Result<
    (
        MenuFlyoutItemBase,
        windows_collections::IVector<MenuFlyoutItemBase>,
    ),
    String,
> {
    let element = MenuFlyoutSubItem::new().map_err(call("MenuFlyoutSubItem::new"))?;
    element
        .SetText(&submenu.label.text)
        .map_err(call("SetText"))?;
    let children = element.Items().map_err(call("Items"))?;
    let row = dress(&element, ROW_PADDING)?;
    enabled_and_access_key(&row, &submenu.label, submenu.enabled)?;
    Ok((row, children))
}

/// 区切り線の行。
pub(super) fn separator() -> Result<MenuFlyoutItemBase, String> {
    let element = MenuFlyoutSeparator::new().map_err(call("MenuFlyoutSeparator::new"))?;
    dress(&element, SEPARATOR_PADDING)
}

fn dress(element: &impl Interface, padding: Thickness) -> Result<MenuFlyoutItemBase, String> {
    element
        .cast::<IControl>()
        .and_then(|control| control.SetPadding(padding))
        .map_err(call("SetPadding"))?;
    element
        .cast::<MenuFlyoutItemBase>()
        .map_err(call("cast MenuFlyoutItemBase"))
}

fn enabled_and_access_key(
    element: &MenuFlyoutItemBase,
    label: &MenuLabel,
    enabled: bool,
) -> Result<(), String> {
    element
        .cast::<IControl>()
        .and_then(|control| control.SetIsEnabled(enabled))
        .map_err(call("SetIsEnabled"))?;
    if let Some(key) = access_key_text(label.access_key) {
        element
            .cast::<IUIElement>()
            .and_then(|element| element.SetAccessKey(&key))
            .map_err(call("SetAccessKey"))?;
    }
    Ok(())
}

fn access_key_text(key: Option<char>) -> Option<String> {
    key.map(String::from)
}

#[cfg(test)]
#[path = "menu_row_tests.rs"]
mod tests;
