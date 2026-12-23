//! メニューの 1 行の組み立てと、行の寸法。

use windows_core::{EventRevoker, Interface};

use super::menu_picture::{WaitingRow, call, warn_failed};
use crate::api::{MenuIcon, MenuItemDescription, MenuLabel, MenuPicture, SubmenuDescription};
use crate::bindings::{
    AutomationProperties, ElementHighContrastAdjustment, IControl, IMenuFlyoutItem, IUIElement,
    IconElement, ImageIcon, MenuFlyoutItem, MenuFlyoutItemBase, MenuFlyoutSeparator,
    MenuFlyoutSubItem, Thickness, ToggleMenuFlyoutItem, XamlReader,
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

/// 拡大率 100% での絵の一辺。
const ICON_SIDE: u32 = 16;

/// 選べない行の一覧の絵の濃さ。WinUI の選べない文字の濃さに合わせる。
const DISABLED_PICTURE_OPACITY: f64 = 0.36;

/// チェックの付いた図形の行に出す ✓。原本は `crates/areka/menu-icons/check.svg`。
const CHECK_GLYPH: &str = "M2.88,8.21L6.27,11.50L13.09,3.83C13.29,3.61 13.64,3.59 13.87,3.79C14.09,3.99 14.11,4.34 13.91,4.57L6.71,12.67C6.50,12.90 6.14,12.91 5.92,12.69L2.12,8.99C1.90,8.78 1.89,8.43 2.11,8.22C2.32,8.00 2.67,7.99 2.88,8.21Z";

/// 行の絵とチェックから決まる、行の型と出す物。
#[derive(Debug, PartialEq, Eq)]
struct Look<'a> {
    toggle: bool,
    glyph: Option<&'static str>,
    picture: Option<&'a MenuPicture>,
    status: Option<&'static str>,
}

fn look(icon: Option<&MenuIcon>, checked: bool) -> Look<'_> {
    match icon {
        // One toggle row makes WinUI indent every row of the same level.
        Some(MenuIcon::Glyph(_)) if checked => Look {
            toggle: false,
            glyph: Some(CHECK_GLYPH),
            picture: None,
            status: Some("オン"),
        },
        Some(MenuIcon::Glyph(path)) => Look {
            toggle: false,
            glyph: Some(path),
            picture: None,
            status: None,
        },
        Some(MenuIcon::Picture(picture)) => Look {
            toggle: checked,
            glyph: None,
            picture: Some(picture),
            status: None,
        },
        None => Look {
            toggle: checked,
            glyph: None,
            picture: None,
            status: None,
        },
    }
}

/// 項目の行。チェックつきの項目もここで組む。一覧の絵の行は `waiting` に足す。
pub(super) fn item(
    item: &MenuItemDescription,
    on_click: impl Fn() + Send + Sync + 'static,
    waiting: &mut Vec<WaitingRow>,
) -> Result<(MenuFlyoutItemBase, EventRevoker), String> {
    let look = look(item.icon.as_ref(), item.checked);
    let element: IMenuFlyoutItem = if look.toggle {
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
    if let Some(path) = look.glyph {
        put_glyph(&item.label.text, path, |icon| element.SetIcon(icon));
    }
    if let Some(picture) = look.picture {
        put_picture(
            &item.label.text,
            picture,
            item.enabled,
            |icon| element.SetIcon(icon),
            waiting,
        );
    }
    if let Some(status) = look.status {
        warn_failed(
            "menu_item_status_failed",
            &item.label.text,
            AutomationProperties::SetItemStatus(&row, status).map_err(call("SetItemStatus")),
        );
    }
    Ok((row, click))
}

/// 見出しの行と、子の行を入れる並び。一覧の絵の行は `waiting` に足す。
pub(super) fn submenu(
    submenu: &SubmenuDescription,
    waiting: &mut Vec<WaitingRow>,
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
    let look = look(submenu.icon.as_ref(), false);
    if let Some(path) = look.glyph {
        put_glyph(&submenu.label.text, path, |icon| element.SetIcon(icon));
    }
    if let Some(picture) = look.picture {
        put_picture(
            &submenu.label.text,
            picture,
            submenu.enabled,
            |icon| element.SetIcon(icon),
            waiting,
        );
    }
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
    // In high contrast WinUI recolors text but not icons and ignores Opacity, so an opened row would
    // show two colors and the picture of a disabled row would not fade.
    element
        .cast::<IUIElement>()
        .and_then(|element| element.SetHighContrastAdjustment(ElementHighContrastAdjustment::None))
        .map_err(call("SetHighContrastAdjustment"))?;
    element
        .cast::<MenuFlyoutItemBase>()
        .map_err(call("cast MenuFlyoutItemBase"))
}

/// 拡大率に合わせた一覧の絵の一辺。
pub(super) fn picture_side(dpi: u32) -> u32 {
    (ICON_SIDE * dpi + 48) / 96
}

/// 図形の文字列から `PathIcon` の XAML を作る。
fn glyph_xaml(path: &str) -> String {
    // F0 is the even-odd fill rule. The zero-length line at the end keeps the bounds at 16x16:
    // WinUI stretches a smaller figure to the icon size.
    format!(
        "<PathIcon xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" Data=\"F0 {path} M16,16L16,16\"/>"
    )
}

/// 図形を行に付ける。失敗は記録だけして、行は文字だけで残す。
fn put_glyph(label: &str, path: &str, set: impl FnOnce(&IconElement) -> windows_core::Result<()>) {
    let put = XamlReader::Load(&glyph_xaml(path))
        .map_err(call("XamlReader::Load"))
        .and_then(|icon| icon.cast::<IconElement>().map_err(call("cast IconElement")))
        .and_then(|icon| set(&icon).map_err(call("SetIcon")));
    warn_failed("menu_icon_failed", label, put);
}

/// 空の絵の部品を行に付け、絵を待つ行に足す。失敗は記録だけして、行は文字だけで残す。
fn put_picture(
    label: &str,
    picture: &MenuPicture,
    enabled: bool,
    set: impl FnOnce(&IconElement) -> windows_core::Result<()>,
    waiting: &mut Vec<WaitingRow>,
) {
    let put = empty_picture(enabled).and_then(|element| {
        let icon = element
            .cast::<IconElement>()
            .map_err(call("cast IconElement"))?;
        set(&icon).map_err(call("SetIcon"))?;
        waiting.push(WaitingRow {
            picture: picture.clone(),
            label: label.to_owned(),
            element,
        });
        Ok(())
    });
    warn_failed("menu_icon_failed", label, put);
}

fn empty_picture(enabled: bool) -> Result<ImageIcon, String> {
    let icon = ImageIcon::new().map_err(call("ImageIcon::new"))?;
    if let Some(opacity) = picture_opacity(enabled) {
        icon.cast::<IUIElement>()
            .and_then(|element| element.SetOpacity(opacity))
            .map_err(call("SetOpacity"))?;
    }
    Ok(icon)
}

/// 一覧の絵に当てる濃さ。選べる行には当てない。
fn picture_opacity(enabled: bool) -> Option<f64> {
    // WinUI fades the text and the glyphs of a disabled row, but not an ImageIcon.
    (!enabled).then_some(DISABLED_PICTURE_OPACITY)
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
