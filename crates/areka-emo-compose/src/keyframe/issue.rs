//! キーフレームの読み込みの記録の種類と文言。

use std::collections::HashSet;
use std::mem::discriminant;
use std::sync::Arc;

use areka_emo_atlas::SetId;
use areka_parsers::shell::KeyframeRow;

/// キーフレームの読み込みの記録 1 件。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeIssue {
    /// 行を書いたシェル（0 は自前）。
    pub shell: SetId,
    pub row: Arc<KeyframeRow>,
    pub fault: KeyframeFault,
    /// サーフェスへ割り当ててから分かった間違いだけが持つ。
    pub surfaces: Option<IssueSurfaces>,
}

/// 記録に当たるサーフェスの、一番小さい番号と個数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IssueSurfaces {
    pub first: u32,
    pub count: u32,
}

/// 定義が使えない理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnusableReason {
    NoTarget,
    UnknownTarget,
    NotYetUsable,
    NoPoints,
    NoUsableNames,
}

/// キーフレームの間違いの種類。
///
/// `Vec<String>` は、1 行の同じ種類の、定義かオプションの名前をまとめた物。`String` は固有名 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyframeFault {
    // ブレスと定義
    EmptyName,
    NameHasComma,
    NameStartsWithDashes,
    HeadingNotLowercase,
    HeadingWithoutName,
    Replaced,
    Unusable(UnusableReason),
    TimeMissing,
    // 定義の行
    UnknownLine,
    RepeatedLine,
    ExtraFields,
    LineInComposite,
    /// 代わりに使う「書かないとき」の値の綴り（`ease`・`100%` など）。`option` の行は `None`。
    UnreadableLine {
        fallback: Option<&'static str>,
    },
    CompositionUnused,
    EasingUnused,
    SharedNotInfinite,
    PointUnreadable,
    PointWithoutHead,
    PointRepeated,
    PointEasingUnreadable,
    // 名前
    CompositeCycle(Vec<String>),
    MissingName(Vec<String>),
    UnusableName(Vec<String>),
    EmptyNameField,
    // 参照の行のオプション
    OptionUnreadable(Vec<String>),
    RepeatedOption(Vec<String>),
    UnknownOption(Vec<String>),
    OptionBeforeKeyframe(Vec<String>),
    OptionNotOverridable(Vec<String>),
    /// element の行の座標の欄に、`--name`・`--keyframe`・`--transform-origin` のどれかが在る。
    OptionInCoordinates,
    NamelessKeyframe,
    EmptyElementName,
    ReservedName,
    SharedPlayOptions(Vec<String>),
    OnBalloon,
    NoPattern,
    /// 頭の `keyframe` か `animation*.keyframe` に大文字が在る。
    RowNotLowercase,
    // 相手の中の重なりと上限
    TooManyApplied,
    AppliedTwice(Vec<String>),
    OriginOverridden,
    NameTaken(String),
    NameSharedWithAnimation(String),
}

/// 割り当てた後にも出る 5 種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MergedKind {
    AppliedTwice,
    OriginOverridden,
    NameTaken,
    NameSharedWithAnimation,
    TooManyApplied,
}

impl KeyframeIssue {
    /// 記録の文言。`file` は読んだファイルの名前、`surface` はサーフェスの番号を記録に書く綴りにする。
    pub fn message_in(&self, file: &str, surface: impl Fn(u32) -> String) -> String {
        let KeyframeRow {
            heading,
            line,
            text,
            ..
        } = &*self.row;
        let (reason, action) = self.fault.explain();
        let surfaces = match self.surfaces {
            None => String::new(),
            Some(IssueSurfaces { first, count: 1 }) => format!("（サーフェス {}）", surface(first)),
            Some(IssueSurfaces { first, count }) => format!(
                "（サーフェス {} ほか {} 個）",
                surface(first),
                count.saturating_sub(1)
            ),
        };
        format!(
            "shell: {file} の {line} 行目（ブレス `{heading}`）の `{text}` は{reason}ので{action}{surfaces}"
        )
    }
}

impl KeyframeFault {
    /// 理由（「ので」に続く形）と、どうしたか。
    fn explain(&self) -> (String, String) {
        use KeyframeFault as F;
        match self {
            F::EmptyName => ("名前が空な".into(), "このブレスを使いません".into()),
            F::NameHasComma => ("名前にカンマがある".into(), "このブレスを使いません".into()),
            F::NameStartsWithDashes => (
                "名前が `--` で始まる".into(),
                "このブレスを使いません".into(),
            ),
            F::HeadingNotLowercase => (
                "見出しの `keyframe.` に大文字がある".into(),
                "このブレスを使いません。`keyframe.名前` と小文字で書いてください".into(),
            ),
            F::HeadingWithoutName => (
                "見出しに `.名前` が無い".into(),
                "このブレスを使いません。`keyframe.名前` と小文字で書いてください".into(),
            ),
            F::Replaced => (
                "後に同じ名前のブレスがある".into(),
                "このブレスを使いません".into(),
            ),
            F::Unusable(why) => (
                match why {
                    UnusableReason::NoTarget => "`target` の行が無い",
                    UnusableReason::UnknownTarget => "`target` が知らない種類な",
                    UnusableReason::NotYetUsable => "`target` がまだ使えない種類な",
                    UnusableReason::NoPoints => "使える点が 1 つも無い",
                    UnusableReason::NoUsableNames => "使える名前が 1 つも無い",
                }
                .into(),
                "この定義を使いません".into(),
            ),
            F::TimeMissing => ("`time` の行が無い".into(), "長さを 0 にします".into()),
            F::UnknownLine => ("知らない名前の行な".into(), "この行を無視します".into()),
            F::RepeatedLine => (
                "後に同じ名前の行がある".into(),
                "この行を使わず、後の行を使います".into(),
            ),
            F::ExtraFields => ("欄が多い".into(), "余った欄を無視します".into()),
            F::LineInComposite => (
                "合成の定義には `keyframe` の行しか書けない".into(),
                "この行を無視します".into(),
            ),
            F::UnreadableLine { fallback } => (
                "値が読めない".into(),
                match fallback {
                    Some(value) => format!("この行を無視して `{value}` として扱います"),
                    None => "この行を無視します".into(),
                },
            ),
            F::CompositionUnused => (
                "この `target` の値がいつも置き換えになる".into(),
                "この行を無視します".into(),
            ),
            F::EasingUnused => (
                "`target` が `image` の定義では形を使わない".into(),
                "この行を無視します".into(),
            ),
            F::SharedNotInfinite => (
                "`iteration-count` が `infinite` でない".into(),
                "この行を無視します".into(),
            ),
            F::PointUnreadable => ("点の時刻か値が読めない".into(), "この点を無視します".into()),
            F::PointWithoutHead => (
                "点の行の頭に `frame` が無い".into(),
                "この行を無視します".into(),
            ),
            F::PointRepeated => (
                "後に同じ時刻の点がある".into(),
                "この点を使わず、後の点を使います".into(),
            ),
            F::PointEasingUnreadable => (
                "点の形が読めない".into(),
                "点の値は使い、この区間の形を `ease` にします".into(),
            ),
            F::CompositeCycle(names) => (
                format!("合成をたどると {} で自分に戻る", quoted(names)),
                "戻る所の名前を無視します".into(),
            ),
            F::MissingName(names) => (
                format!("{} という名前の定義が無い", quoted(names)),
                "その名前を無視します".into(),
            ),
            F::UnusableName(names) => (
                format!("{} が使えない定義な", quoted(names)),
                "その名前を無視します".into(),
            ),
            F::EmptyNameField => ("名前の欄が空な".into(), "その欄を無視します".into()),
            F::OptionUnreadable(options) => (
                format!("{} の値が読めない", quoted(options)),
                format!("{} を無視します", quoted(options)),
            ),
            F::RepeatedOption(options) => (
                format!("{} が 2 つ以上ある", quoted(options)),
                "後の物を使い、前の物を無視します".into(),
            ),
            F::UnknownOption(options) => (
                format!("{} が知らないオプションな", quoted(options)),
                "そのオプションを無視します".into(),
            ),
            F::OptionBeforeKeyframe(options) => (
                format!("{} が最初の `--keyframe` より前にある", quoted(options)),
                format!("{} を無視します", quoted(options)),
            ),
            F::OptionNotOverridable(options) => (
                format!(
                    "{} が動きの中身で、当てる側から上書きできない",
                    quoted(options)
                ),
                format!("{} を無視します", quoted(options)),
            ),
            F::OptionInCoordinates => (
                "座標の欄に `--name`・`--keyframe`・`--transform-origin` のどれかがある".into(),
                "そのオプションを使いません。座標を 2 つ書いた後ろに書いてください".into(),
            ),
            F::NamelessKeyframe => (
                "`keyframe` か `--keyframe` の後ろに名前が無い".into(),
                "その `keyframe` を、次の `--keyframe` までの再生のオプションごと無視します".into(),
            ),
            F::EmptyElementName => (
                "`--name` の後ろに名前が無い".into(),
                "`--name` を無視します".into(),
            ),
            F::ReservedName => (
                "固有名 `balloon` が台本で使う語な".into(),
                "この固有名を無視します".into(),
            ),
            F::SharedPlayOptions(names) => (
                format!("{} が `option,shared` の定義な", quoted(names)),
                "その定義には再生のオプションを効かせません".into(),
            ),
            F::OnBalloon => (
                "バルーンを置く行な".into(),
                "`--name`・`--keyframe`・`--transform-origin` を使わず、バルーンだけを置きます"
                    .into(),
            ),
            F::NoPattern => (
                "このブレスの同じ番号に pattern が無い".into(),
                "この行を無視します".into(),
            ),
            F::RowNotLowercase => (
                "行の頭に大文字がある".into(),
                "この行を使いません。小文字で書いてください".into(),
            ),
            F::TooManyApplied => (
                "当てるキーフレームの名前が、合成の中も数えると多すぎて上限を越える".into(),
                "この行の参照を使いません。固有名と変形の中心は使います".into(),
            ),
            F::AppliedTwice(names) => (
                format!("{} を後でもう 1 度当てる", quoted(names)),
                "前に当てた方を無視します".into(),
            ),
            F::OriginOverridden => (
                "後にも `--transform-origin` がある".into(),
                "この変形の中心を使わず、後の物を使います".into(),
            ),
            F::NameTaken(name) => (
                format!("固有名 `{name}` を先の行が使っている"),
                "この element には固有名を付けません".into(),
            ),
            F::NameSharedWithAnimation(name) => (
                format!("`{name}` が element の固有名と同じな"),
                "キーフレームの相手は element にします。アニメーションの名前は残します".into(),
            ),
        }
    }
}

/// 記録に載せる名前の並び。同じ名前は最初の 1 つだけにしてから、それぞれを頭の 64 字で切る。
///
/// 長い名前 1 つを含む合成は短い行で何度でも参照できるので、全文を写すと記録が膨らむ。
pub(super) fn names_in_record<S: AsRef<str>>(names: &[S]) -> Vec<String> {
    const CAP: usize = 64;
    let mut seen = HashSet::new();
    names
        .iter()
        .map(AsRef::as_ref)
        .filter(|name| seen.insert(*name))
        .map(|name| match name.char_indices().nth(CAP) {
            Some((at, _)) => format!("{}…", &name[..at]),
            None => name.to_string(),
        })
        .collect()
}

/// 1 行の間違いを種類ごとに最初の 1 件にまとめ、オプションの名前をそこへ並べる。
///
/// 1 件ごとに行の全文が文言に入るので、オプションの数だけ残すと記録が行の長さの 2 乗で膨らむ。
pub(super) fn one_per_kind(faults: Vec<KeyframeFault>) -> Vec<KeyframeFault> {
    let mut kept: Vec<KeyframeFault> = Vec::new();
    for mut fault in faults {
        let kind = discriminant(&fault);
        let Some(first) = kept.iter_mut().find(|first| discriminant(*first) == kind) else {
            kept.push(fault);
            continue;
        };
        if let (Some(names), Some(more)) = (option_names(first), option_names(&mut fault)) {
            names.append(more);
        }
    }
    for names in kept.iter_mut().filter_map(option_names) {
        *names = names_in_record(names);
    }
    kept
}

fn option_names(fault: &mut KeyframeFault) -> Option<&mut Vec<String>> {
    use KeyframeFault as F;
    match fault {
        F::OptionUnreadable(names)
        | F::RepeatedOption(names)
        | F::UnknownOption(names)
        | F::OptionBeforeKeyframe(names)
        | F::OptionNotOverridable(names) => Some(names),
        _ => None,
    }
}

fn quoted(names: &[String]) -> String {
    names
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join("・")
}

#[cfg(test)]
#[path = "issue_tests.rs"]
mod tests;
