//! 本物のツールチップの測りの読みと答えの決めの試験（子を起こさない・常時のテストで走る）。

use super::order::{order_of, raised_answer};
use super::*;

const LEFT: Screen = Screen {
    work: [-2560, 195, 0, 1795],
    dpi: 144,
    primary: false,
};
const PRIMARY: Screen = Screen {
    work: [0, 0, 2880, 1704],
    dpi: 192,
    primary: true,
};

#[test]
fn coverage_follows_the_real_screens_and_the_cursor() {
    let missing = |screens: &[Screen], cursor| -> Vec<String> {
        coverage(screens, cursor)
            .into_iter()
            .filter(|l| !l.ends_with(" yes"))
            .collect()
    };
    assert_eq!(
        missing(&[PRIMARY, LEFT], Some(64)),
        [
            "can_measure item=look_at_100% no(no_screen_at_100%)",
            "can_measure item=place_above_the_primary no(no_screen_with_negative_y)",
            "can_measure item=scales_100%_and_150%_or_more no(needs_both)",
            "can_measure item=standard_cursor no(the_cursor_is_enlarged)",
        ]
    );
    let above = Screen {
        work: [0, -1080, 1920, 0],
        dpi: 96,
        primary: false,
    };
    assert_eq!(
        missing(&[PRIMARY, above], None),
        [
            "can_measure item=place_left_of_the_primary no(no_screen_with_negative_x)",
            "can_measure item=enlarged_cursor no(the_cursor_has_the_standard_size)",
        ]
    );
}

/// 帯と文字を、本体が読むのと同じ読み手で読み返す。
#[test]
fn the_sample_shell_gets_every_region_with_its_text_and_cursor() {
    let sample = sample_ghost_kit::SampleRoot::acquire("emo2").expect("検体 emo2");
    let ghost = sample.root().join(r"ghost\emo2");
    let read = |path: &str| std::fs::read_to_string(ghost.join(path)).unwrap();
    let parsed = areka_parsers::shell::parse_all(&banded(&read(r"shell\master\surfaces.txt")));
    let braces = &parsed.tooltip_braces;
    assert_eq!(braces.len(), 1);
    let names: Vec<&str> = braces[0]
        .lines
        .iter()
        .filter_map(|l| Some(l.split_once(',')?.0))
        .collect();
    assert_eq!(
        names,
        [
            "TipShort", "TipLines", "TipLong", "TipTall", "TipCur", "TipTalk", "TipFoot"
        ]
    );
    assert_eq!(
        braces[0].lines[1],
        "TipLines,1 行目\\n2 行目の文\\n3 行目の少し長い文"
    );
    assert_eq!(parsed.cursor_braces.len(), 1);
    let collisions = format!("{:?}", parsed.shell);
    for region in &REGIONS {
        let (x, y) = region.at;
        assert!((region.band.0..region.band.1).contains(&y) && (0..BODY.0).contains(&x));
        assert!(collisions.contains(region.name), "{}", region.name);
    }
    let lua = with_answers(&read(r"ghost\master\scripts\pasta\shiori\event\boot.lua"));
    assert!(lua.contains(r#"return "ゴーストの答え\\n2 行目" end"#));
    assert_eq!(lua.matches("\nreturn REG").count(), 1);
}

const OPENED_LINE: &str = "2026-12-28T10:35:35.895800Z DEBUG x: [tooltip::on_opened] tooltip opened \
    event=\"reactor_part_opened\" ticket=0 x=-24 y=1157 rects=[[1, 2, 3, 4]] measured=(148, 64)";

#[test]
fn the_time_and_the_point_are_read_from_the_record() {
    assert_eq!(
        stamp_ms(OPENED_LINE),
        Some(((10 * 60 + 35) * 60 + 35) * 1000 + 895)
    );
    assert_eq!(stamp_ms("no time"), None);
    assert_eq!(asked_point(OPENED_LINE), Some((-24, 1157)));
}

#[test]
fn the_order_is_taken_at_the_first_reading() {
    let seen = [
        (5, Some(true)),
        (9, None),
        (12, Some(false)),
        (20, Some(false)),
    ];
    assert_eq!(order_of(&seen), (Some(true), Some(12)));
    assert_eq!(order_of(&seen[..2]), (Some(true), None));
    assert_eq!(order_of(&[]), (None, None));
}

#[test]
fn a_raise_is_met_only_when_the_tooltip_is_in_front_at_every_reading() {
    let front = [(5, Some(true)), (30, Some(true)), (50, Some(true))];
    let of = |raised, seen: &[_]| raised_answer(Some(4), raised, seen);
    assert_eq!(of(Some(30), &front), "met");
    for behind in 0..3 {
        let mut seen = front;
        seen[behind].1 = Some(false);
        assert_eq!(of(Some(30), &seen), "not_met", "{behind}");
        seen[behind].1 = None;
        let answer = of(Some(30), &seen);
        assert_eq!(answer, "unmeasured(no_single_window)", "{behind}");
    }
    assert_eq!(of(None, &front), "unmeasured(not_raised)");
    assert_eq!(
        raised_answer(None, Some(30), &front),
        "unmeasured(not_raised)"
    );
    assert_eq!(of(Some(3), &front), "unmeasured(raised_before_it_opened)");
    let late = "unmeasured(no_reading_after_the_raise)";
    assert_eq!(of(Some(50), &front), late);
    assert_eq!(of(Some(30), &[]), late);
}

#[test]
fn menus_are_met_only_when_no_window_of_a_tooltip_is_left() {
    let alone = MenuRound {
        tip_before: false,
        tips_gone: true,
        windows: Some(1),
        on_screen: 1,
        in_front: true,
    };
    let good = MenuRound {
        tip_before: true,
        ..alone
    };
    let of = |rounds: &[MenuRound], tip_first| menus_answer(&alone, rounds, tip_first, 20);
    assert_eq!(of(&[good; 20], true), "met");
    assert_eq!(of(&[good; 19], true), "unmeasured(rounds=19)");
    assert_eq!(of(&[alone; 20], false), "met");
    assert_eq!(
        of(&[alone; 20], true),
        "unmeasured(a_round_without_a_tooltip)"
    );
    for bad in [
        MenuRound {
            tips_gone: false,
            ..good
        },
        MenuRound {
            windows: Some(2),
            ..good
        },
        MenuRound {
            windows: None,
            ..good
        },
        MenuRound {
            on_screen: 2,
            ..good
        },
        MenuRound {
            in_front: false,
            ..good
        },
    ] {
        let mut rounds = [good; 20];
        rounds[3] = bad;
        assert_eq!(of(&rounds, true), "not_met", "{bad:?}");
    }
    let no_menu = MenuRound {
        windows: None,
        ..alone
    };
    assert_eq!(
        menus_answer(&no_menu, &[good; 20], true, 20),
        "unmeasured(no_menu_alone)"
    );
}
