//! 右クリックメニューの並び・まとめの見出し・区切り線の表。
//!
//! 画面の並びを決める場所はここだけで、計画（[`super::plan`]）はこの表を上から読む。
//! 枠を足すときは [`Frame::ALL`] と、この表のちょうど 1 か所に書く。

use super::{Frame, icons};

/// 1 段目の 1 行。
pub(super) enum Row {
    Frame(Frame),
    Group(&'static Group),
}

/// まとめの見出し。動作もリソース名も持たず、いつも `label` の名前で出す。
pub(super) struct Group {
    pub label: &'static str,
    pub glyph: &'static str,
    pub frames: &'static [Frame],
}

static RESET_POSITIONS: Group = Group {
    label: "位置を戻す",
    glyph: icons::RESET_POSITIONS,
    frames: &[Frame::ResetPosition, Frame::ResetBalloonPosition],
};

static ROOTS: Group = Group {
    label: "置き場",
    glyph: icons::ROOTS,
    frames: &[Frame::RootAdd, Frame::RootFront, Frame::RootRemove],
};

/// 上から順のまとまり。まとまりの間に区切り線が入る。
pub(super) static SECTIONS: &[&[Row]] = &[
    &[
        Row::Frame(Frame::Ghost),
        Row::Frame(Frame::CallGhost),
        Row::Frame(Frame::GhostSwap),
    ],
    &[
        Row::Frame(Frame::Shell),
        Row::Frame(Frame::Balloon),
        Row::Group(&RESET_POSITIONS),
    ],
    &[
        Row::Frame(Frame::Update),
        Row::Frame(Frame::Install),
        Row::Group(&ROOTS),
    ],
    &[
        Row::Frame(Frame::OsNotification),
        Row::Frame(Frame::StartMenu),
        Row::Frame(Frame::Settings),
        Row::Frame(Frame::Info),
    ],
    &[Row::Frame(Frame::Close), Row::Frame(Frame::CloseAll)],
];

#[cfg(test)]
#[path = "layout_tests.rs"]
pub(super) mod layout_tests;
