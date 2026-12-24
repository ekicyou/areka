//! 字の絵の置き場（COM 層）。

/// 字形の種類（描く場所・拡大率・筆に依らない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GlyphClass {
    /// 色つきで、どの部分も、覚えた絵の画素の一致を確かめた形式。
    Color,
    /// 色つきだが、確かめていない形式を含む（か聞けない）。
    Unproven,
    /// 色の形式の部分が無い。
    Plain,
}

#[cfg(test)]
#[path = "viewbox_draw_pictures_tests.rs"]
mod tests;
