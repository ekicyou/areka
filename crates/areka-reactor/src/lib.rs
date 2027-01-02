//! windows-reactor の上に置く WinUI3 の部品の土台。

mod api;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod bindings;
mod bridge;
mod foundation;
mod ledger;
mod reactor_thread;
mod runtime_check;

pub use api::{
    Block, BlockBody, BlockImage, CellAlign, CopyButton, EditSerial, FoundationConfig,
    FoundationState, HiddenWindow, IconId, IconPixels, IntegerEntry, ItemId, MAX_INTEGER_ENTRY,
    MenuDescription, MenuEntry, MenuIcon, MenuItemDescription, MenuLabel, MenuPicture, Notice,
    NotifyIconSource, Outcome, PageRequest, PartDescription, PictureSource, PointedRow,
    PopupBounds, REQUIRED_RUNTIME, RuntimeCheck, RuntimeVersion, ScreenPoint, ScreenRect,
    SettingControl, SettingId, SettingValue, SettingsBanner, SettingsItem, SettingsNotice,
    SettingsPage, SettingsPageId, SettingsSection, SettingsSubject, SettingsWindowDescription,
    StartFailure, SubmenuDescription, TabBody, TextRun, TextTab, TextWindowDescription,
    TextWindowId, TooltipDescription, TrayIcon, TraySource, UnavailableReason, UnusablePicture,
};
pub use foundation::{Foundation, PendingOutcome, StopReport};
pub use reactor_thread::{probe_icon, tooltip_window};

#[cfg(test)]
mod lib_tests;
