use std::collections::BTreeMap;
use std::ptr::null_mut;

use log_capture_kit::capture;
use windows_core::{PCWSTR, w};

use super::*;
use crate::api::{
    SettingControl, SettingValue, SettingsItem, SettingsPage, SettingsSection, SettingsSubject,
};
use crate::bindings::{
    CreateWindowExW, DestroyWindow, GetModuleHandleW, RECT, WS_EX_TOOLWINDOW, WS_POPUP,
};

fn page(id: u32, key: Option<u64>, items: &[(u32, u64)]) -> SettingsPage {
    SettingsPage {
        id: SettingsPageId(id),
        label: "頁".to_string(),
        subject: key.map(|key| SettingsSubject {
            label: "相手".to_string(),
            options: vec!["一".to_string(), "二".to_string()],
            selected: 0,
            key,
            acked: EditSerial(0),
        }),
        sections: vec![SettingsSection {
            heading: "見出し".to_string(),
            notes: Vec::new(),
            items: items
                .iter()
                .map(|&(id, acked)| SettingsItem {
                    id: SettingId(id),
                    label: "項目".to_string(),
                    control: SettingControl::Toggle {
                        on: true,
                        on_label: "入".to_string(),
                        off_label: "切".to_string(),
                    },
                    enabled: true,
                    notes: Vec::new(),
                    hint: None,
                    acked: EditSerial(acked),
                })
                .collect(),
        }],
    }
}

fn window(pages: Vec<SettingsPage>) -> SettingsWindowDescription {
    SettingsWindowDescription {
        title: "設定".to_string(),
        pages,
        banner: None,
    }
}

fn drafts(entries: &[(u32, u64, u32)]) -> BTreeMap<SettingId, (EditSerial, u32)> {
    entries
        .iter()
        .map(|&(id, serial, value)| (SettingId(id), (EditSerial(serial), value)))
        .collect()
}

#[test]
fn shown_takes_the_draft_only_while_its_serial_is_above_acked() {
    assert_eq!(shown(100, Some((EditSerial(3), 150)), EditSerial(2)), 150);
    assert_eq!(shown(100, Some((EditSerial(3), 150)), EditSerial(3)), 100);
    assert_eq!(shown(100, Some((EditSerial(3), 150)), EditSerial(4)), 100);
    assert_eq!(shown(100, None, EditSerial(0)), 100);
}

#[test]
fn settle_drops_drafts_at_or_below_acked_and_keeps_newer_ones() {
    let old = window(vec![page(1, Some(7), &[(1, 0), (2, 0), (3, 0)])]);
    let new = window(vec![page(1, Some(7), &[(1, 4), (2, 5), (3, 2)])]);
    let mut kept = drafts(&[(1, 5, 10), (2, 5, 20), (3, 1, 30)]);
    settle_drafts(&mut kept, &old, &new);
    assert_eq!(kept, drafts(&[(1, 5, 10)]));
}

#[test]
fn settle_drops_drafts_of_items_no_longer_described() {
    let old = window(vec![page(1, None, &[(1, 0), (2, 0)])]);
    let new = window(vec![page(1, None, &[(1, 0)])]);
    let mut kept = drafts(&[(1, 3, 10), (2, 3, 20)]);
    settle_drafts(&mut kept, &old, &new);
    assert_eq!(kept, drafts(&[(1, 3, 10)]));
}

#[test]
fn settle_drops_every_item_draft_when_a_subject_key_changes() {
    let old = window(vec![page(1, Some(7), &[(1, 0)]), page(2, None, &[(2, 0)])]);
    let new = window(vec![page(1, Some(8), &[(1, 0)]), page(2, None, &[(2, 0)])]);
    let mut kept = drafts(&[(1, 3, 10), (2, 3, 20)]);
    settle_drafts(&mut kept, &old, &new);
    assert!(kept.is_empty());
}

#[test]
fn settle_keeps_drafts_when_subject_keys_are_unchanged() {
    let old = window(vec![page(1, Some(7), &[(1, 0)])]);
    let new = window(vec![page(1, Some(7), &[(1, 0)])]);
    let mut kept = drafts(&[(1, 3, 10)]);
    settle_drafts(&mut kept, &old, &new);
    assert_eq!(kept, drafts(&[(1, 3, 10)]));
}

#[test]
fn slider_value_rounds_and_clamps_into_range() {
    assert_eq!(slider_value(149.4, 25, 400), 149);
    assert_eq!(slider_value(149.5, 25, 400), 150);
    assert_eq!(slider_value(10.0, 25, 400), 25);
    assert_eq!(slider_value(1e9, 25, 400), 400);
    assert_eq!(slider_value(f64::NAN, 25, 400), 25);
    assert_eq!(slider_value(f64::INFINITY, 25, 400), 400);
    assert_eq!(slider_value(f64::NEG_INFINITY, 25, 400), 25);
}

#[test]
fn integer_entry_accepts_only_non_negative_integers_of_up_to_ten_digits() {
    assert_eq!(integer_entry(Some(0.0)), IntegerEntry::Value(0));
    assert_eq!(integer_entry(Some(1.0)), IntegerEntry::Value(1));
    assert_eq!(
        integer_entry(Some(9_999_999_999.0)),
        IntegerEntry::Value(9_999_999_999)
    );
    assert_eq!(
        integer_entry(Some(10_000_000_000.0)),
        IntegerEntry::NotInteger
    );
    assert_eq!(
        integer_entry(Some((1u64 << 53) as f64)),
        IntegerEntry::NotInteger
    );
    assert_eq!(integer_entry(Some(f64::NAN)), IntegerEntry::NotInteger);
    assert_eq!(integer_entry(Some(f64::INFINITY)), IntegerEntry::NotInteger);
    assert_eq!(integer_entry(Some(1.5)), IntegerEntry::NotInteger);
    assert_eq!(integer_entry(Some(-1.0)), IntegerEntry::NotInteger);
    assert_eq!(integer_entry(None), IntegerEntry::NotInteger);
}

#[test]
fn slider_choices_put_a_missing_value_in_ascending_order() {
    let presets = [100, 125, 150, 200];
    let choices = |value| slider_choices(value, &presets, None);
    assert_eq!(choices(150), (presets.to_vec(), 2));
    assert_eq!(choices(137), (vec![100, 125, 137, 150, 200], 2));
    assert_eq!(choices(25), (vec![25, 100, 125, 150, 200], 0));
    assert_eq!(choices(400), (vec![100, 125, 150, 200, 400], 4));
    assert_eq!(slider_choices(100, &[], None), (vec![100], 0));
}

/// 今の一覧から `picked` を選んだ後に残る値と、選んだ値。
fn pick(shown: u32, held: Option<(u32, u32)>, picked: u32) -> Option<(u32, u32)> {
    let (choices, _) = slider_choices(shown, &PRESETS, held);
    extra_choice(&choices, &PRESETS).map(|extra| (extra, picked))
}

const PRESETS: [u32; 4] = [100, 125, 150, 200];

#[test]
fn every_pick_from_the_list_keeps_the_list() {
    let with_102 = vec![100, 102, 125, 150, 200];
    let mut held = pick(102, None, 125);
    assert_eq!(slider_choices(125, &PRESETS, held), (with_102.clone(), 2));
    held = pick(125, held, 150);
    assert_eq!(slider_choices(150, &PRESETS, held), (with_102.clone(), 3));
    held = pick(150, held, 102);
    assert_eq!(slider_choices(102, &PRESETS, held), (with_102.clone(), 1));
    held = pick(102, held, 200);
    assert_eq!(slider_choices(200, &PRESETS, held), (with_102, 4));
    assert_eq!(pick(100, None, 125), None);
}

#[test]
fn any_other_value_drops_the_held_choice() {
    let held = pick(102, None, 125);
    let choices = |value| slider_choices(value, &PRESETS, held);
    assert_eq!(choices(126), (vec![100, 125, 126, 150, 200], 2));
    assert_eq!(choices(102), (vec![100, 102, 125, 150, 200], 1));
    assert_eq!(choices(150), (PRESETS.to_vec(), 2));
    // The list no longer shows 102, so a pick from it must not bring 102 back.
    assert_eq!(pick(150, held, 125), None);
}

#[test]
fn a_position_means_the_value_shown_there_with_a_held_choice() {
    let (choices, index) = slider_choices(125, &PRESETS, pick(102, None, 125));
    let values: Vec<_> = (0..5).map(|i| preset_value(&choices, Some(i))).collect();
    assert_eq!(values, [100, 102, 125, 150, 200].map(Some));
    assert_eq!(preset_value(&choices, Some(index)), Some(125));
}

#[test]
fn only_another_ghost_forgets_the_held_choice() {
    let id = SettingId(1);
    let ghost = |key, value| {
        let mut shown = page(1, Some(key), &[]);
        shown.sections[0].items = vec![item(zoom(value), 0)];
        window(vec![shown])
    };
    let held = Some((102, 125));
    let mut choosers = BTreeMap::from([(id, Chooser::default())]);
    choosers.get_mut(&id).unwrap().held = held;
    let mut settle = |old, new| {
        settle_items(&mut BTreeMap::new(), &mut choosers, &old, &new);
        (choosers[&id].held, choosers[&id].rebuilds)
    };
    assert_eq!(settle(ghost(7, 125), ghost(7, 125)), (held, 0));
    assert_eq!(settle(ghost(7, 125), ghost(8, 125)), (None, 0));
}

#[test]
fn new_window_opens_on_the_requested_page_either_way() {
    assert_eq!(
        requested_page(PageRequest::Keep(SettingsPageId(2)), None),
        SettingsPageId(2)
    );
    assert_eq!(
        requested_page(PageRequest::Select(SettingsPageId(2)), None),
        SettingsPageId(2)
    );
}

#[test]
fn open_window_changes_page_only_on_select() {
    let open = Some(SettingsPageId(1));
    assert_eq!(
        requested_page(PageRequest::Keep(SettingsPageId(2)), open),
        SettingsPageId(1)
    );
    assert_eq!(
        requested_page(PageRequest::Select(SettingsPageId(2)), open),
        SettingsPageId(2)
    );
}

#[test]
fn page_tag_round_trips() {
    for id in [0, 1, 42, u32::MAX] {
        assert_eq!(
            page_of_tag(&page_tag(SettingsPageId(id))),
            Some(SettingsPageId(id))
        );
    }
    assert_eq!(page_of_tag(""), None);
    assert_eq!(page_of_tag("x"), None);
    assert_eq!(page_of_tag("-1"), None);
}

#[test]
fn page_shown_falls_back_to_the_first_page() {
    let pages = vec![page(1, None, &[]), page(2, None, &[])];
    assert_eq!(
        page_shown(&pages, SettingsPageId(2)).map(|p| p.id),
        Some(SettingsPageId(2))
    );
    assert_eq!(
        page_shown(&pages, SettingsPageId(9)).map(|p| p.id),
        Some(SettingsPageId(1))
    );
    assert!(page_shown(&[], SettingsPageId(1)).is_none());
}

#[test]
fn subject_shown_takes_the_draft_and_reads_out_of_range_as_first() {
    let mut subject = page(1, Some(7), &[]).subject.unwrap();
    assert_eq!(subject_shown(&subject, Some((EditSerial(1), 1))), 1);
    assert_eq!(subject_shown(&subject, Some((EditSerial(0), 1))), 0);
    assert_eq!(subject_shown(&subject, Some((EditSerial(1), 5))), 0);
    subject.selected = 5;
    assert_eq!(subject_shown(&subject, None), 0);
}

#[test]
fn settle_subject_drafts_keeps_only_newer_than_acked_on_described_subjects() {
    let mut acked = page(1, Some(7), &[]);
    acked.subject.as_mut().unwrap().acked = EditSerial(3);
    let new = window(vec![acked, page(2, None, &[])]);
    let mut kept: BTreeMap<SettingsPageId, (EditSerial, usize)> = [
        (SettingsPageId(1), (EditSerial(4), 1)),
        (SettingsPageId(2), (EditSerial(9), 1)),
        (SettingsPageId(3), (EditSerial(9), 1)),
    ]
    .into();
    settle_subject_drafts(&mut kept, &new);
    assert_eq!(kept, [(SettingsPageId(1), (EditSerial(4), 1))].into());
    let mut stale: BTreeMap<_, _> = [(SettingsPageId(1), (EditSerial(3), 1))].into();
    settle_subject_drafts(&mut stale, &new);
    assert!(stale.is_empty());
}

fn ghosts(selected: usize, acked: u64) -> SettingsWindowDescription {
    let mut shown = page(1, Some(selected as u64), &[]);
    let subject = shown.subject.as_mut().unwrap();
    subject.selected = selected;
    subject.acked = EditSerial(acked);
    window(vec![shown])
}

/// 記述を順に渡した後の、ゴーストの選び替えを作り直した回数。
fn ghost_rebuilds(picked: Option<(u64, usize)>, described: &[(usize, u64)]) -> Vec<u64> {
    let id = SettingsPageId(1);
    let mut drafts = BTreeMap::new();
    let mut choosers = BTreeMap::from([(id, Chooser::default())]);
    if let Some((serial, index)) = picked {
        drafts.insert(id, (EditSerial(serial), index));
        choosers.entry(id).or_default().waiting = Some(index);
    }
    let mut old = ghosts(0, 0);
    described
        .iter()
        .map(|&(selected, acked)| {
            let new = ghosts(selected, acked);
            settle_subjects(&mut drafts, &mut choosers, &old, &new);
            old = new;
            choosers[&id].rebuilds
        })
        .collect()
}

#[test]
fn the_ghost_chooser_is_rebuilt_once_per_outside_change() {
    assert_eq!(
        ghost_rebuilds(None, &[(0, 0), (1, 0), (1, 0), (0, 0)]),
        [0, 1, 1, 2]
    );
}

#[test]
fn the_ghost_chooser_is_kept_when_the_user_picks() {
    // Unanswered, answered before the value arrives, the value itself, and a repeat of it.
    assert_eq!(
        ghost_rebuilds(Some((1, 1)), &[(0, 0), (0, 1), (1, 1), (1, 1)]),
        [0, 0, 0, 0]
    );
    // The same value coming back later is an outside change again.
    assert_eq!(
        ghost_rebuilds(Some((1, 1)), &[(1, 1), (0, 1), (1, 1)]),
        [0, 1, 2]
    );
}

fn item(control: SettingControl, acked: u64) -> SettingsItem {
    SettingsItem {
        id: SettingId(1),
        label: "項目".to_string(),
        control,
        enabled: true,
        notes: Vec::new(),
        hint: None,
        acked: EditSerial(acked),
    }
}

fn zoom(value: u32) -> SettingControl {
    SettingControl::Slider {
        min: 25,
        max: 400,
        value,
        suffix: "%".to_string(),
        presets: vec![100, 125, 150, 200],
    }
}

#[test]
fn item_shown_takes_a_newer_draft_of_the_same_kind() {
    let slider = item(zoom(100), 2);
    let draft = (EditSerial(3), SettingValue::Slider(150));
    assert_eq!(item_shown(&slider, Some(&draft)), SettingValue::Slider(150));
    let acked = (EditSerial(2), SettingValue::Slider(150));
    assert_eq!(item_shown(&slider, Some(&acked)), SettingValue::Slider(100));
    assert_eq!(item_shown(&slider, None), SettingValue::Slider(100));

    let toggle = item(
        SettingControl::Toggle {
            on: true,
            on_label: "入".to_string(),
            off_label: "切".to_string(),
        },
        0,
    );
    let off = (EditSerial(1), SettingValue::Toggle(false));
    assert_eq!(item_shown(&toggle, Some(&off)), SettingValue::Toggle(false));
    let other_kind = (EditSerial(1), SettingValue::Slider(150));
    assert_eq!(
        item_shown(&toggle, Some(&other_kind)),
        SettingValue::Toggle(true)
    );
}

#[test]
fn item_shown_keeps_the_declared_integer_over_a_rejected_entry() {
    let limit = item(
        SettingControl::Integer {
            value: 64,
            unit: "枚".to_string(),
        },
        0,
    );
    let typed = (EditSerial(1), SettingValue::Integer(IntegerEntry::Value(0)));
    assert_eq!(
        item_shown(&limit, Some(&typed)),
        SettingValue::Integer(IntegerEntry::Value(0))
    );
    let rejected = (
        EditSerial(2),
        SettingValue::Integer(IntegerEntry::NotInteger),
    );
    assert_eq!(
        item_shown(&limit, Some(&rejected)),
        SettingValue::Integer(IntegerEntry::Value(64))
    );
}

#[test]
fn a_picked_position_means_the_value_shown_there() {
    let (choices, _) = slider_choices(137, &[100, 125, 150, 200], None);
    let picked: Vec<_> = (0..5).map(|i| preset_value(&choices, Some(i))).collect();
    assert_eq!(picked, [100, 125, 137, 150, 200].map(Some));
    assert_eq!(preset_value(&choices, Some(5)), None);
    assert_eq!(preset_value(&choices, None), None);
}

enum Step {
    /// 利用者がスライダーか選択欄で送った値（番号・値）。
    Own(u64, u32),
    /// 届いた記述（ゴーストの鍵・値・受け取った番号）。
    Described(u64, u32, u64),
}
use Step::{Described, Own};

/// 100 を出している窓で、記述が届くたびに読んだ、表示倍率の選択欄を作り直した回数。
fn zoom_rebuilds(steps: &[Step]) -> Vec<u64> {
    let id = SettingId(1);
    let ghost = |key, value, acked| {
        let mut shown = page(1, Some(key), &[]);
        shown.sections[0].items = vec![item(zoom(value), acked)];
        window(vec![shown])
    };
    let (mut drafts, mut choosers) = (BTreeMap::new(), BTreeMap::new());
    let mut old = ghost(7, 100, 0);
    let mut rebuilds = Vec::new();
    for step in steps {
        match *step {
            Own(serial, value) => {
                drafts.insert(id, (EditSerial(serial), SettingValue::Slider(value)));
                let chooser: &mut Chooser<u32> = choosers.entry(id).or_default();
                chooser.waiting = Some(value);
            }
            Described(key, value, acked) => {
                let new = ghost(key, value, acked);
                settle_items(&mut drafts, &mut choosers, &old, &new);
                old = new;
                rebuilds.push(choosers.get(&id).map_or(0, |c| c.rebuilds));
            }
        }
    }
    rebuilds
}

#[test]
fn the_zoom_chooser_is_kept_while_the_user_drags() {
    // Answered one behind, received with the old value, then the value itself and a repeat of it.
    let steps = [
        Own(1, 110),
        Own(2, 120),
        Described(7, 110, 1),
        Described(7, 110, 2),
        Described(7, 120, 2),
        Described(7, 120, 2),
    ];
    assert_eq!(zoom_rebuilds(&steps), [0, 0, 0, 0]);
}

#[test]
fn the_zoom_chooser_is_kept_when_the_user_picks() {
    let steps = [
        Own(1, 150),
        Described(7, 100, 0),
        Described(7, 100, 1),
        Described(7, 150, 1),
        Described(7, 150, 1),
    ];
    assert_eq!(zoom_rebuilds(&steps), [0, 0, 0, 0]);
}

#[test]
fn the_zoom_chooser_is_rebuilt_once_per_outside_change() {
    assert_eq!(
        zoom_rebuilds(&[Described(7, 137, 0), Described(7, 137, 0)]),
        [1, 1]
    );
    let after_a_pick = [
        Described(7, 125, 0),
        Own(1, 100),
        Described(7, 100, 1),
        Described(7, 137, 1),
        Described(7, 100, 1),
    ];
    assert_eq!(zoom_rebuilds(&after_a_pick), [1, 1, 2, 3]);
}

#[test]
fn the_zoom_chooser_is_kept_when_a_refused_value_goes_back() {
    let steps = [Own(1, 150), Described(7, 100, 0), Described(7, 100, 1)];
    assert_eq!(zoom_rebuilds(&steps), [0, 0]);
}

#[test]
fn an_outside_change_ends_the_wait_for_a_refused_value() {
    let steps = [
        Own(1, 150),
        Described(7, 100, 1),
        Described(7, 137, 1),
        Described(7, 150, 1),
    ];
    assert_eq!(zoom_rebuilds(&steps), [0, 1, 2]);
}

#[test]
fn another_ghost_at_the_awaited_zoom_rebuilds_the_zoom_chooser() {
    let steps = [Own(1, 150), Described(7, 100, 1), Described(8, 150, 1)];
    assert_eq!(zoom_rebuilds(&steps), [0, 1]);
}

#[test]
fn value_text_puts_the_suffix_right_after_the_number() {
    assert_eq!(with_suffix(125, "%"), "125%");
    assert_eq!(with_suffix(25, ""), "25");
}

#[test]
fn find_item_looks_through_every_page_and_section() {
    let described = window(vec![page(1, None, &[(1, 0)]), page(2, None, &[(7, 0)])]);
    assert_eq!(
        find_item(&described, SettingId(7)).map(|i| i.id),
        Some(SettingId(7))
    );
    assert!(find_item(&described, SettingId(9)).is_none());
}

#[test]
fn a_description_without_pages_does_not_open() {
    assert!(!has_pages(&window(Vec::new())));
    assert!(has_pages(&window(vec![page(0, None, &[])])));
}

#[test]
fn each_page_call_advances_the_serial_and_carries_the_new_request() {
    let first = next_page_call(None, PageRequest::Keep(SettingsPageId(0)));
    assert_eq!(
        first,
        PageCall {
            serial: 1,
            request: PageRequest::Keep(SettingsPageId(0)),
        }
    );
    let second = next_page_call(Some(first), PageRequest::Select(SettingsPageId(2)));
    assert_eq!(
        second,
        PageCall {
            serial: 2,
            request: PageRequest::Select(SettingsPageId(2)),
        }
    );
}

#[test]
fn the_open_settings_window_counts_among_open_window_handles() {
    assert!(super::super::open_hwnds().is_empty());
    let hwnd = 7usize as HWND;
    OPEN_HWND.set(Some(hwnd));
    assert_eq!(super::super::open_hwnds(), vec![hwnd]);
    forget(Some(hwnd));
    assert!(super::super::open_hwnds().is_empty());
}

#[test]
fn edit_serials_keep_rising_across_a_reopened_window() {
    let before_close = next_serial();
    let after_reopen = next_serial();
    assert!(after_reopen > before_close);
    assert!(before_close > EditSerial(0));
}

struct Hidden(HWND);

impl Hidden {
    fn at(window: RECT) -> Self {
        // SAFETY: "STATIC" is a system class and every pointer is null or a static
        // NUL-terminated string; the window is never shown.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW as u32,
                w!("STATIC"),
                PCWSTR::null(),
                WS_POPUP,
                window.left,
                window.top,
                window.right - window.left,
                window.bottom - window.top,
                null_mut(),
                null_mut(),
                GetModuleHandleW(PCWSTR::null()),
                null_mut(),
            )
        };
        assert!(!hwnd.is_null());
        Self(hwnd)
    }

    fn rect(&self) -> RECT {
        let mut rect = RECT::default();
        // SAFETY: the window is alive and `rect` is writable.
        assert!(unsafe { GetWindowRect(self.0, &mut rect) }.as_bool());
        rect
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        // SAFETY: the window was created by this thread.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

fn primary_work_area() -> RECT {
    // SAFETY: a null window only selects a monitor.
    work_area_of(unsafe { MonitorFromWindow(null_mut(), MONITOR_DEFAULTTONEAREST as u32) })
        .expect("a monitor")
}

fn fit_warnings(events: &[log_capture_kit::CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| {
            e.level == tracing::Level::WARN
                && e.field_str("event") == Some("reactor_settings_window_failed")
                && e.field_str("step") == Some("fit")
        })
        .count()
}

#[test]
fn an_opened_window_that_fits_is_not_moved_even_when_partly_outside() {
    let work = primary_work_area();
    let window = Hidden::at(RECT {
        left: work.left + 20,
        top: work.bottom - 100,
        right: work.left + 320,
        bottom: work.bottom + 60,
    });
    let before = window.rect();
    let (minimum, events) = capture(|| fit_open_window(window.0, 1.0));
    assert_eq!(window.rect(), before);
    assert_eq!(fit_warnings(&events), 0, "{events:?}");
    assert!(minimum.0 <= 300.0 && minimum.1 <= 160.0, "{minimum:?}");
}

#[test]
fn an_opened_window_larger_than_the_work_area_is_fitted_into_it() {
    let work = primary_work_area();
    let window = Hidden::at(RECT {
        left: work.left + 200,
        top: work.top + 150,
        right: work.right + 300,
        bottom: work.bottom + 250,
    });
    let expected = fit_to_work_area(window.rect(), work).expect("larger than the work area");
    let (minimum, events) = capture(|| fit_open_window(window.0, 1.0));
    assert_eq!(window.rect(), expected);
    assert_eq!(fit_warnings(&events), 0, "{events:?}");
    assert!(minimum.0 <= 480.0 && minimum.1 <= 240.0, "{minimum:?}");
}

#[test]
fn a_window_that_cannot_be_read_is_recorded_and_gets_the_standard_minimum() {
    let (minimum, events) = capture(|| fit_open_window(null_mut(), 2.0));
    assert_eq!(minimum, (960.0, 240.0));
    assert_eq!(fit_warnings(&events), 1, "{events:?}");
}

// Upstream panics on a constraint that is not positive.
#[test]
fn a_window_without_a_client_area_gets_the_standard_minimum() {
    let work = primary_work_area();
    let window = Hidden::at(RECT {
        left: work.left,
        top: work.top,
        right: work.left,
        bottom: work.top,
    });
    let (minimum, events) = capture(|| fit_open_window(window.0, 1.0));
    assert_eq!(minimum, (480.0, 240.0));
    assert_eq!(fit_warnings(&events), 1, "{events:?}");
}
