//! 設定の窓の記述を組む純粋な関数（ページ・項目の鍵・台本の ID・出すゴーストの決め方・下げた値の文）。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_atlas::{LimitItem, LimitSource, LimitsReport};
use areka_emo_present::DisplayZoom;
use areka_placement::seat::GhostSeatId;
use areka_reactor::{
    EditSerial, SettingControl, SettingId, SettingsBanner, SettingsItem, SettingsPage,
    SettingsPageId, SettingsSection, SettingsSubject, SettingsWindowDescription,
};

pub(crate) const ZOOM: SettingId = SettingId(1);
pub(crate) const BALLOON_SYNC: SettingId = SettingId(2);
pub(crate) const MAX_FRAMES: SettingId = SettingId(3);
pub(crate) const MAX_PIXELS: SettingId = SettingId(4);
pub(crate) const MAX_TOTAL_PIXELS: SettingId = SettingId(5);
pub(crate) const KEEP_DAYS: SettingId = SettingId(6);
pub(crate) const RAISE_ON_TALK: SettingId = SettingId(7);

const TITLE: &str = "設定";
const PAGE_THIS_GHOST: &str = "このゴースト";
const PAGE_ADVANCED: &str = "詳しい設定";
const SUBJECT_LABEL: &str = "表示中のゴースト";
const HEADING_SIZE: &str = "大きさ";
const LABEL_ZOOM: &str = "表示倍率";
const LABEL_BALLOON_SYNC: &str = "バルーンも連携する";
const HEADING_PLACING: &str = "置き方";
const LABEL_RAISE_ON_TALK: &str = "話すときに手前に出る";
const HEADING_LIMITS: &str = "動く絵の上限";
const LABEL_MAX_FRAMES: &str = "動く絵のコマ数の上限";
const LABEL_MAX_PIXELS: &str = "動く絵 1 枚の大きさの上限";
const LABEL_MAX_TOTAL_PIXELS: &str = "動く絵全体の大きさの上限";
const UNIT_FRAMES: &str = "枚";
const UNIT_PIXELS: &str = "画素";
const LIMITS_TAKE_EFFECT: &str = "変えた値は、次に絵を読み込むときから効きます。";
const LIMIT_RANGE: &str = "1〜9999999999 の整数";
const HEADING_LOG: &str = "記録";
const LABEL_KEEP_DAYS: &str = "記録を残す日数";
const UNIT_DAYS: &str = "日";
const KEEP_DAYS_TAKE_EFFECT: &str = "日数を減らすと、次の起動か翌日に古いログが消えます。";
const ON: &str = "入";
const OFF: &str = "切";
const PERCENT: &str = "%";
const ZOOM_PRESETS: [u32; 4] = [100, 125, 150, 200];
const READONLY_TITLE: &str = "読み取りだけ";
const READONLY_MESSAGE: &str = "値は変えられません。";
/// 画面の拡大率 100% に当たる DPI。
const BASE_DPI: u64 = 96;

/// 設定の窓のページの種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PageKind {
    ThisGhost,
    Advanced,
}

/// 記述を組むのに要る値（どれも呼び手が読んで渡す）。
pub(crate) struct SettingsView {
    /// 起きた順の席と名前。
    pub seats: Vec<(GhostSeatId, String)>,
    pub shown: GhostSeatId,
    /// 出しているゴーストの覚えた値（無ければ `FULL`）。
    pub zoom: DisplayZoom,
    /// 無ければ `true`。
    pub balloon_sync: bool,
    /// 出しているゴーストが話し始めに手前へ出るか。
    pub raise_on_talk: bool,
    /// 出しているゴーストのキャラクターの窓の DPI。
    pub character_dpis: Vec<u32>,
    pub limits: LimitsReport,
    /// ログを残す日数。
    pub keep_days: u64,
    pub readonly: bool,
    pub acked: BTreeMap<SettingId, EditSerial>,
    pub subject_acked: EditSerial,
}

/// 設定の窓の記述を組む。
pub(crate) fn build_description(view: &SettingsView) -> SettingsWindowDescription {
    let enabled = !view.readonly;
    let acked = |id| view.acked.get(&id).copied().unwrap_or(EditSerial(0));
    let this_ghost = SettingsPage {
        id: page_id(PageKind::ThisGhost),
        label: PAGE_THIS_GHOST.into(),
        subject: Some(SettingsSubject {
            label: SUBJECT_LABEL.into(),
            options: view.seats.iter().map(|(_, name)| name.clone()).collect(),
            selected: view
                .seats
                .iter()
                .position(|(seat, _)| *seat == view.shown)
                .unwrap_or(0),
            key: u64::from(view.shown.get()),
            acked: view.subject_acked,
        }),
        sections: vec![
            SettingsSection {
                heading: HEADING_SIZE.into(),
                notes: Vec::new(),
                items: vec![
                    SettingsItem {
                        id: ZOOM,
                        label: LABEL_ZOOM.into(),
                        control: SettingControl::Slider {
                            min: u32::from(DisplayZoom::MIN_PERCENT),
                            max: u32::from(DisplayZoom::MAX_PERCENT),
                            value: u32::from(view.zoom.percent()),
                            suffix: PERCENT.into(),
                            presets: ZOOM_PRESETS.to_vec(),
                        },
                        enabled,
                        notes: capped_notes(view.zoom, &view.character_dpis),
                        hint: None,
                        acked: acked(ZOOM),
                    },
                    SettingsItem {
                        id: BALLOON_SYNC,
                        label: LABEL_BALLOON_SYNC.into(),
                        control: SettingControl::Toggle {
                            on: view.balloon_sync,
                            on_label: ON.into(),
                            off_label: OFF.into(),
                        },
                        enabled,
                        notes: Vec::new(),
                        hint: None,
                        acked: acked(BALLOON_SYNC),
                    },
                ],
            },
            SettingsSection {
                heading: HEADING_PLACING.into(),
                notes: Vec::new(),
                items: vec![SettingsItem {
                    id: RAISE_ON_TALK,
                    label: LABEL_RAISE_ON_TALK.into(),
                    control: SettingControl::Toggle {
                        on: view.raise_on_talk,
                        on_label: ON.into(),
                        off_label: OFF.into(),
                    },
                    enabled,
                    notes: Vec::new(),
                    hint: None,
                    acked: acked(RAISE_ON_TALK),
                }],
            },
        ],
    };
    let limit = |id, label: &str, unit: &str, item: LimitItem| {
        let notes = match item.source {
            LimitSource::Env(name) => vec![format!("環境変数 {name} で決まっています")],
            _ => Vec::new(),
        };
        SettingsItem {
            id,
            label: label.into(),
            control: SettingControl::Integer {
                value: item.value,
                unit: unit.into(),
            },
            enabled: enabled && !matches!(item.source, LimitSource::Env(_)),
            notes,
            hint: Some(LIMIT_RANGE.into()),
            acked: acked(id),
        }
    };
    let advanced = SettingsPage {
        id: page_id(PageKind::Advanced),
        label: PAGE_ADVANCED.into(),
        subject: None,
        sections: vec![
            SettingsSection {
                heading: HEADING_LIMITS.into(),
                notes: vec![LIMITS_TAKE_EFFECT.into()],
                items: vec![
                    limit(
                        MAX_FRAMES,
                        LABEL_MAX_FRAMES,
                        UNIT_FRAMES,
                        view.limits.frames,
                    ),
                    limit(
                        MAX_PIXELS,
                        LABEL_MAX_PIXELS,
                        UNIT_PIXELS,
                        view.limits.pixels,
                    ),
                    limit(
                        MAX_TOTAL_PIXELS,
                        LABEL_MAX_TOTAL_PIXELS,
                        UNIT_PIXELS,
                        view.limits.total_pixels,
                    ),
                ],
            },
            SettingsSection {
                heading: HEADING_LOG.into(),
                notes: vec![KEEP_DAYS_TAKE_EFFECT.into()],
                items: vec![SettingsItem {
                    id: KEEP_DAYS,
                    label: LABEL_KEEP_DAYS.into(),
                    control: SettingControl::Integer {
                        value: view.keep_days,
                        unit: UNIT_DAYS.into(),
                    },
                    enabled,
                    notes: Vec::new(),
                    hint: Some(LIMIT_RANGE.into()),
                    acked: acked(KEEP_DAYS),
                }],
            },
        ],
    };
    SettingsWindowDescription {
        title: TITLE.into(),
        pages: vec![this_ghost, advanced],
        banner: view.readonly.then(|| SettingsBanner {
            title: READONLY_TITLE.into(),
            message: READONLY_MESSAGE.into(),
        }),
    }
}

/// ページの種類の鍵。
pub(crate) fn page_id(kind: PageKind) -> SettingsPageId {
    match kind {
        PageKind::ThisGhost => SettingsPageId(1),
        PageKind::Advanced => SettingsPageId(2),
    }
}

/// ページの鍵の種類（知らない鍵は `None`）。
pub(crate) fn page_kind(id: SettingsPageId) -> Option<PageKind> {
    [PageKind::ThisGhost, PageKind::Advanced]
        .into_iter()
        .find(|kind| page_id(*kind) == id)
}

/// 台本の ID が開くページ（`None` は ID なしと同じ扱い）。
pub(crate) fn page_for_dialog_id(id: Option<&str>) -> Option<PageKind> {
    match id? {
        "ghost2" => Some(PageKind::ThisGhost),
        "developer" => Some(PageKind::Advanced),
        _ => None,
    }
}

/// 出しているゴーストが終わったときの移り先（起きた順で最初の、終わった席でない席）。
pub(crate) fn next_shown_seat(awake: &[GhostSeatId], ended: GhostSeatId) -> Option<GhostSeatId> {
    awake.iter().copied().find(|seat| *seat != ended)
}

/// 合計の上限で下げて描いている画面ごとの文。
pub(crate) fn capped_notes(zoom: DisplayZoom, dpis: &[u32]) -> Vec<String> {
    dpis.iter()
        .copied()
        .filter(|dpi| zoom.is_capped(*dpi))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|dpi| {
            let (num, den) = zoom.applied(dpi).parts();
            let screen = rounded_percent(u64::from(dpi), BASE_DPI);
            let drawn = rounded_percent(u64::from(num), u64::from(den));
            format!("拡大率 {screen}% の画面では {drawn}% で描いています")
        })
        .collect()
}

fn rounded_percent(num: u64, den: u64) -> u64 {
    (num * 200 + den) / (den * 2)
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
