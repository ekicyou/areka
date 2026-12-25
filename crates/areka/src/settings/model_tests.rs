use super::*;

use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use bevy_ecs::world::World;

fn seats(n: usize) -> Vec<GhostSeatId> {
    let mut world = World::new();
    (0..n)
        .map(|i| {
            GhostSeatIndex::allocate(
                &mut world,
                GhostSeatNames {
                    name: format!("g{i}"),
                    sakura_name: format!("s{i}"),
                },
            )
            .0
        })
        .collect()
}

fn item(value: u64, source: LimitSource) -> LimitItem {
    LimitItem { value, source }
}

fn default_limits() -> LimitsReport {
    LimitsReport {
        frames: item(1024, LimitSource::Default),
        pixels: item(67_108_864, LimitSource::Default),
        total_pixels: item(268_435_456, LimitSource::Default),
    }
}

fn view(n: usize) -> SettingsView {
    let ids = seats(n);
    SettingsView {
        seats: ids
            .iter()
            .enumerate()
            .map(|(i, id)| (*id, format!("ゴースト{i}")))
            .collect(),
        shown: ids[0],
        zoom: DisplayZoom::FULL,
        balloon_sync: true,
        raise_on_talk: true,
        character_dpis: vec![96],
        limits: default_limits(),
        keep_days: 7,
        readonly: false,
        acked: BTreeMap::new(),
        subject_acked: EditSerial(0),
    }
}

fn all_items(desc: &SettingsWindowDescription) -> Vec<&SettingsItem> {
    desc.pages
        .iter()
        .flat_map(|p| p.sections.iter())
        .flat_map(|s| s.items.iter())
        .collect()
}

fn find(desc: &SettingsWindowDescription, id: SettingId) -> &SettingsItem {
    all_items(desc).into_iter().find(|i| i.id == id).unwrap()
}

#[test]
fn pages_headings_items_follow_the_map() {
    let desc = build_description(&view(1));
    assert_eq!(desc.title, "設定");
    assert_eq!(desc.banner, None);
    let pages: Vec<_> = desc
        .pages
        .iter()
        .map(|p| (p.id, p.label.as_str()))
        .collect();
    assert_eq!(
        pages,
        [
            (page_id(PageKind::ThisGhost), "このゴースト"),
            (page_id(PageKind::Advanced), "詳しい設定"),
        ]
    );
    assert_ne!(page_id(PageKind::ThisGhost), page_id(PageKind::Advanced));

    let this = &desc.pages[0];
    assert_eq!(this.sections.len(), 2);
    assert_eq!(this.sections[0].heading, "大きさ");
    let items: Vec<_> = this.sections[0]
        .items
        .iter()
        .map(|i| (i.id, i.label.as_str(), i.control.clone(), i.enabled))
        .collect();
    assert_eq!(
        items,
        [
            (
                ZOOM,
                "表示倍率",
                SettingControl::Slider {
                    min: 25,
                    max: 400,
                    value: 100,
                    suffix: "%".into(),
                    presets: vec![100, 125, 150, 200],
                },
                true,
            ),
            (
                BALLOON_SYNC,
                "バルーンも連携する",
                SettingControl::Toggle {
                    on: true,
                    on_label: "入".into(),
                    off_label: "切".into(),
                },
                true,
            ),
        ]
    );

    let placing = &this.sections[1];
    assert_eq!(placing.heading, "置き方");
    assert!(placing.notes.is_empty());
    assert_eq!(
        placing.items,
        [SettingsItem {
            id: RAISE_ON_TALK,
            label: "話すときに手前に出る".into(),
            control: SettingControl::Toggle {
                on: true,
                on_label: "入".into(),
                off_label: "切".into(),
            },
            enabled: true,
            notes: Vec::new(),
            hint: None,
            acked: EditSerial(0),
        }]
    );

    let adv = &desc.pages[1];
    assert_eq!(adv.subject, None);
    assert_eq!(adv.sections.len(), 2);
    assert_eq!(adv.sections[0].heading, "動く絵の上限");
    assert_eq!(
        adv.sections[0].notes,
        ["変えた値は、次に絵を読み込むときから効きます。"]
    );
    let items: Vec<_> = adv.sections[0]
        .items
        .iter()
        .map(|i| (i.id, i.label.as_str(), i.control.clone(), i.enabled))
        .collect();
    let int = |value: u64, unit: &str| SettingControl::Integer {
        value,
        unit: unit.into(),
    };
    assert_eq!(
        items,
        [
            (MAX_FRAMES, "動く絵のコマ数の上限", int(1024, "枚"), true),
            (
                MAX_PIXELS,
                "動く絵 1 枚の大きさの上限",
                int(67_108_864, "画素"),
                true
            ),
            (
                MAX_TOTAL_PIXELS,
                "動く絵全体の大きさの上限",
                int(268_435_456, "画素"),
                true
            ),
        ]
    );

    let log = &adv.sections[1];
    assert_eq!(log.heading, "記録");
    assert_eq!(
        log.notes,
        ["日数を減らすと、次の起動か翌日に古いログが消えます。"]
    );
    assert_eq!(
        log.items,
        [SettingsItem {
            id: KEEP_DAYS,
            label: "記録を残す日数".into(),
            control: int(7, "日"),
            enabled: true,
            notes: Vec::new(),
            hint: Some("1〜9999999999 の整数".into()),
            acked: EditSerial(0),
        }]
    );
}

#[test]
fn values_and_acked_come_from_the_view() {
    let mut v = view(1);
    v.zoom = DisplayZoom::new(175).unwrap();
    v.balloon_sync = false;
    v.acked.insert(ZOOM, EditSerial(7));
    v.acked.insert(MAX_PIXELS, EditSerial(3));
    v.raise_on_talk = false;
    v.acked.insert(RAISE_ON_TALK, EditSerial(9));
    v.keep_days = 30;
    v.acked.insert(KEEP_DAYS, EditSerial(5));
    let desc = build_description(&v);
    let zoom = find(&desc, ZOOM);
    assert!(matches!(
        zoom.control,
        SettingControl::Slider { value: 175, .. }
    ));
    assert_eq!(zoom.acked, EditSerial(7));
    assert!(matches!(
        find(&desc, BALLOON_SYNC).control,
        SettingControl::Toggle { on: false, .. }
    ));
    let raise = find(&desc, RAISE_ON_TALK);
    assert!(matches!(
        raise.control,
        SettingControl::Toggle { on: false, .. }
    ));
    assert_eq!(raise.acked, EditSerial(9));
    assert_eq!(find(&desc, MAX_PIXELS).acked, EditSerial(3));
    assert_eq!(find(&desc, MAX_FRAMES).acked, EditSerial(0));
    let days = find(&desc, KEEP_DAYS);
    assert!(matches!(
        days.control,
        SettingControl::Integer { value: 30, .. }
    ));
    assert_eq!(days.acked, EditSerial(5));
}

#[test]
fn subject_names_the_shown_ghost_and_offers_choices_only_with_two_or_more() {
    let one = build_description(&view(1));
    let subject = one.pages[0].subject.as_ref().unwrap();
    assert_eq!(subject.label, "表示中のゴースト");
    assert_eq!(subject.options, ["ゴースト0"]);
    assert_eq!(subject.selected, 0);

    let mut v = view(3);
    v.shown = v.seats[2].0;
    v.subject_acked = EditSerial(4);
    let three = build_description(&v);
    let subject = three.pages[0].subject.as_ref().unwrap();
    assert_eq!(subject.options, ["ゴースト0", "ゴースト1", "ゴースト2"]);
    assert_eq!(subject.selected, 2);
    assert_eq!(subject.key, u64::from(v.shown.get()));
    assert_eq!(subject.acked, EditSerial(4));
}

#[test]
fn readonly_disables_every_item_and_shows_the_banner() {
    let mut v = view(2);
    v.readonly = true;
    let desc = build_description(&v);
    assert!(all_items(&desc).iter().all(|i| !i.enabled));
    let banner = desc.banner.unwrap();
    assert_eq!(banner.message, "値は変えられません。");
    assert_eq!(banner.title, "読み取りだけ");
    // 相手の選び替えは見るための操作なので残る。
    assert_eq!(desc.pages[0].subject.as_ref().unwrap().options.len(), 2);
}

#[test]
fn env_sourced_limit_is_disabled_and_names_the_variable() {
    let mut v = view(1);
    v.limits.pixels = item(5, LimitSource::Env("AREKA_ANIMATED_IMAGE_MAX_PIXELS"));
    v.limits.frames = item(9, LimitSource::Remembered);
    let desc = build_description(&v);
    let pixels = find(&desc, MAX_PIXELS);
    assert!(!pixels.enabled);
    assert_eq!(
        pixels.notes,
        ["環境変数 AREKA_ANIMATED_IMAGE_MAX_PIXELS で決まっています"]
    );
    assert_eq!(pixels.hint.as_deref(), Some("1〜9999999999 の整数"));
    assert!(matches!(
        pixels.control,
        SettingControl::Integer { value: 5, .. }
    ));
    let frames = find(&desc, MAX_FRAMES);
    assert!(frames.enabled);
    assert!(frames.notes.is_empty());
    assert!(find(&desc, MAX_TOTAL_PIXELS).enabled);
}

#[test]
fn only_integer_items_carry_the_range_as_a_hint_not_a_note() {
    let desc = build_description(&view(1));
    for id in [MAX_FRAMES, MAX_PIXELS, MAX_TOTAL_PIXELS, KEEP_DAYS] {
        let item = find(&desc, id);
        assert_eq!(item.hint.as_deref(), Some("1〜9999999999 の整数"), "{id:?}");
        assert!(item.notes.is_empty(), "{id:?}");
    }
    for id in [ZOOM, BALLOON_SYNC, RAISE_ON_TALK] {
        assert_eq!(find(&desc, id).hint, None, "{id:?}");
    }
}

#[test]
fn zoom_item_carries_the_capped_notes() {
    let mut v = view(1);
    v.zoom = DisplayZoom::new(400).unwrap();
    v.character_dpis = vec![96, 144];
    let desc = build_description(&v);
    assert_eq!(
        find(&desc, ZOOM).notes,
        ["拡大率 150% の画面では 267% で描いています"]
    );
    assert!(find(&desc, BALLOON_SYNC).notes.is_empty());
}

#[test]
fn capped_notes_never_lower_at_or_below_100_percent() {
    assert!(capped_notes(DisplayZoom::FULL, &[96, 192, 480]).is_empty());
    assert!(capped_notes(DisplayZoom::new(25).unwrap(), &[960]).is_empty());
}

#[test]
fn capped_notes_boundary_is_exactly_400_percent_total() {
    let z400 = DisplayZoom::new(400).unwrap();
    assert!(capped_notes(z400, &[96]).is_empty());
    assert_eq!(
        capped_notes(z400, &[97]),
        ["拡大率 101% の画面では 396% で描いています"]
    );
    let z200 = DisplayZoom::new(200).unwrap();
    assert!(capped_notes(z200, &[192]).is_empty());
    assert_eq!(
        capped_notes(z200, &[193]),
        ["拡大率 201% の画面では 199% で描いています"]
    );
}

#[test]
fn capped_notes_above_384_dpi_draw_at_100_percent() {
    assert_eq!(
        capped_notes(DisplayZoom::new(150).unwrap(), &[480]),
        ["拡大率 500% の画面では 100% で描いています"]
    );
}

#[test]
fn capped_notes_one_line_per_distinct_dpi() {
    assert_eq!(
        capped_notes(DisplayZoom::new(400).unwrap(), &[144, 96, 144, 192]),
        [
            "拡大率 150% の画面では 267% で描いています",
            "拡大率 200% の画面では 200% で描いています",
        ]
    );
}

#[test]
fn dialog_id_maps_only_ghost2_and_developer() {
    assert_eq!(
        page_for_dialog_id(Some("ghost2")),
        Some(PageKind::ThisGhost)
    );
    assert_eq!(
        page_for_dialog_id(Some("developer")),
        Some(PageKind::Advanced)
    );
    for id in [
        "setup",
        "ghost",
        "folder",
        "dictation",
        "network",
        "biff",
        "application",
        "messenger",
        "ipmessenger",
        "international",
        "display",
        "talk",
        "network2",
        "unknown",
        "",
        "GHOST2",
    ] {
        assert_eq!(page_for_dialog_id(Some(id)), None, "{id}");
    }
    assert_eq!(page_for_dialog_id(None), None);
}

#[test]
fn next_shown_seat_is_the_first_awake_other_than_the_ended() {
    let s = seats(3);
    assert_eq!(next_shown_seat(&s, s[0]), Some(s[1]));
    assert_eq!(next_shown_seat(&s, s[1]), Some(s[0]));
    assert_eq!(next_shown_seat(&s[1..], s[0]), Some(s[1]));
    assert_eq!(next_shown_seat(&s[..1], s[0]), None);
    assert_eq!(next_shown_seat(&[], s[0]), None);
}

#[test]
fn a_page_id_maps_back_to_its_kind() {
    for kind in [PageKind::ThisGhost, PageKind::Advanced] {
        assert_eq!(page_kind(page_id(kind)), Some(kind));
    }
    assert_eq!(page_kind(SettingsPageId(0)), None);
}
