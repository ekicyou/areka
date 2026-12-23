//! 画面の部品の寸法。

/// アプリ全体に当てる小さい部品の寸法の辞書（XAML）。
pub(super) const COMPACT_SIZES: &str = r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
    <x:Double x:Key="ComboBoxMinHeight">24</x:Double>
    <Thickness x:Key="ComboBoxPadding">12,1,0,3</Thickness>
    <x:Double x:Key="TextControlThemeMinHeight">24</x:Double>
    <Thickness x:Key="TextControlThemePadding">2,2,6,1</Thickness>
    <x:Double x:Key="NavigationViewItemOnLeftMinHeight">32</x:Double>
</ResourceDictionary>"#;

#[cfg(test)]
#[path = "metrics_tests.rs"]
mod tests;
