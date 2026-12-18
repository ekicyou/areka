//! タスクバーの縮小図の題名と、絵を描くか空にするかの判断。

/// 判断の材料（World から読んだ事実）。
pub(crate) struct PictureFacts {
    pub exiting: bool,
    pub ghost: bool,
    pub main_window: bool,
    pub wiring: WiringFacts,
}

pub(crate) enum WiringFacts {
    Missing,
    NotAttached,
    Attached { target_visible: Option<bool> },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PictureDecision {
    Draw,
    Empty(EmptyReason),
}

/// 空の理由。記録の `reason` 欄に `as_str` で載る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EmptyReason {
    Exiting,
    NoGhost,
    NoWindow,
    NoWiring,
    NotAttached,
    Hidden,
    NotShownYet,
}

impl EmptyReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Exiting => "exiting",
            Self::NoGhost => "no_ghost",
            Self::NoWindow => "no_window",
            Self::NoWiring => "no_wiring",
            Self::NotAttached => "not_attached",
            Self::Hidden => "hidden",
            Self::NotShownYet => "not_shown_yet",
        }
    }
}

/// 判断の順は 終了中 → ゴーストなし → 窓なし → 結線なし → 装着前 → 本体が隠れている → 描く。
pub(crate) fn decide_picture(facts: &PictureFacts) -> PictureDecision {
    let empty = PictureDecision::Empty;
    if facts.exiting {
        return empty(EmptyReason::Exiting);
    }
    if !facts.ghost {
        return empty(EmptyReason::NoGhost);
    }
    if !facts.main_window {
        return empty(EmptyReason::NoWindow);
    }
    match facts.wiring {
        WiringFacts::Missing => empty(EmptyReason::NoWiring),
        WiringFacts::NotAttached => empty(EmptyReason::NotAttached),
        WiringFacts::Attached {
            target_visible: Some(true),
        } => PictureDecision::Draw,
        WiringFacts::Attached { .. } => empty(EmptyReason::Hidden),
    }
}

/// 制御文字を除いた名前。除いた結果が空なら "areka"。前置きは付けない。
pub(crate) fn thumbnail_title(name: &str) -> String {
    let title: String = name.chars().filter(|c| !c.is_control()).collect();
    if title.is_empty() {
        "areka".to_owned()
    } else {
        title
    }
}

#[cfg(test)]
#[path = "thumbnail_tests.rs"]
mod tests;
