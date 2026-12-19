//! `limits.rs` の兄弟テスト。
//!
//! プロセスの環境変数は書き換えない。値は偽の引く関数（名前 → 値）で渡す。

use std::env::VarError;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

use super::*;

/// UTF-8 でない値（対になっていないサロゲート）。
fn not_unicode() -> VarError {
    VarError::NotUnicode(OsString::from_wide(&[0x0041, 0xD800]))
}

/// 3 つの名前それぞれに値を返す偽の引く関数（`None`＝未設定・`Some(None)`＝UTF-8 でない）。
fn lookup_of(
    frames: Option<Option<&'static str>>,
    pixels: Option<Option<&'static str>>,
    total: Option<Option<&'static str>>,
) -> impl Fn(&'static str) -> Result<String, VarError> {
    move |name| {
        let v = match name {
            MAX_FRAMES_ENV => frames,
            MAX_PIXELS_ENV => pixels,
            MAX_TOTAL_PIXELS_ENV => total,
            other => panic!("知らない名前を引いた: {other}"),
        };
        match v {
            None => Err(VarError::NotPresent),
            Some(None) => Err(not_unicode()),
            Some(Some(s)) => Ok(s.to_string()),
        }
    }
}

// ---- 名前と既定 ----

#[test]
fn names_and_defaults() {
    assert_eq!(MAX_FRAMES_ENV, "AREKA_ANIMATED_IMAGE_MAX_FRAMES");
    assert_eq!(MAX_PIXELS_ENV, "AREKA_ANIMATED_IMAGE_MAX_PIXELS");
    assert_eq!(
        MAX_TOTAL_PIXELS_ENV,
        "AREKA_ANIMATED_IMAGE_MAX_TOTAL_PIXELS"
    );
    assert_eq!(
        AnimationLimits::default(),
        AnimationLimits {
            max_frames: 1_024,
            max_pixels: 67_108_864,
            max_total_pixels: 268_435_456,
        }
    );
}

// ---- 覚えた値の文字の読み ----

#[test]
fn parse_limit_takes_only_positive_integers() {
    assert_eq!(parse_limit("42"), Some(42));
    // 前後の空白は除いて読む。
    assert_eq!(parse_limit(" 42 "), Some(42));
    assert_eq!(parse_limit("0"), None);
    assert_eq!(parse_limit("-3"), None);
    assert_eq!(parse_limit("abc"), None);
    assert_eq!(parse_limit(""), None);
}

// ---- 解き方の順 ----

#[test]
fn resolve_env_wins_over_remembered() {
    assert_eq!(
        resolve(MAX_FRAMES_ENV, Some(7), Some(9), 5),
        LimitItem {
            value: 7,
            source: LimitSource::Env(MAX_FRAMES_ENV)
        }
    );
}

#[test]
fn resolve_remembered_when_no_env() {
    assert_eq!(
        resolve(MAX_FRAMES_ENV, None, Some(9), 5),
        LimitItem {
            value: 9,
            source: LimitSource::Remembered
        }
    );
}

#[test]
fn resolve_default_when_neither() {
    assert_eq!(
        resolve(MAX_FRAMES_ENV, None, None, 5),
        LimitItem {
            value: 5,
            source: LimitSource::Default
        }
    );
}

// ---- 環境変数の読み ----

fn warned(name: &'static str, given: &str) -> Option<LimitWarning> {
    Some(LimitWarning {
        name,
        given: given.to_string(),
    })
}

#[test]
fn read_env_value_not_present_is_none_without_warning() {
    assert_eq!(read_env_value("N", Err(VarError::NotPresent)), (None, None));
}

#[test]
fn read_env_value_positive_number_is_taken() {
    assert_eq!(read_env_value("N", Ok(" 42 ".into())), (Some(42), None));
}

#[test]
fn read_env_value_unreadable_is_none_with_warning() {
    for bad in ["abc", "0", "-3"] {
        assert_eq!(
            read_env_value("N", Ok(bad.into())),
            (None, warned("N", bad)),
            "{bad}"
        );
    }
    assert_eq!(
        read_env_value("N", Err(not_unicode())),
        (None, warned("N", "A\u{FFFD}"))
    );
}

#[test]
fn env_values_assigns_each_name_to_its_item() {
    let (values, warnings) = env_values_from_lookup(lookup_of(
        Some(Some("7")),
        Some(Some("11")),
        Some(Some("13")),
    ));
    assert_eq!(values, [Some(7), Some(11), Some(13)]);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn env_values_unreadable_item_is_absent_alone() {
    let (values, warnings) =
        env_values_from_lookup(lookup_of(Some(Some("7")), Some(Some("x")), Some(None)));
    assert_eq!(values, [Some(7), None, None]);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(warnings[0], warned(MAX_PIXELS_ENV, "x").unwrap());
    assert_eq!(warnings[1].name, MAX_TOTAL_PIXELS_ENV);
}

/// 読めない環境変数は無いものとして扱われ、覚えた値があればそれが効く。
#[test]
fn unreadable_env_falls_through_to_remembered() {
    let (env, _) = env_values_from_lookup(lookup_of(Some(Some("0")), None, None));
    let state = LimitsState::new(env);
    state.set_remembered(LimitKind::Frames, Some(9));
    assert_eq!(
        state.report().frames,
        LimitItem {
            value: 9,
            source: LimitSource::Remembered
        }
    );
}

/// 読めない値を返す引き手では `WARN` が 1 行（変数の名と値を含む）。
#[test]
fn read_env_values_warns_once_for_the_unreadable_item() {
    let (values, log) = crate::log_capture::capture_logs(|| {
        read_env_values(lookup_of(Some(Some("7")), Some(Some("x")), None))
    });
    assert_eq!(values, [Some(7), None, None]);
    let warns: Vec<&str> = log.lines().filter(|l| l.contains("level=WARN")).collect();
    assert_eq!(warns.len(), 1, "{log}");
    assert!(
        warns[0].contains(MAX_PIXELS_ENV) && warns[0].contains("value=x"),
        "{log}"
    );
}

// ---- 覚えた値の差し替え ----

#[test]
fn state_report_follows_env_then_remembered_then_default() {
    let state = LimitsState::new([Some(7), None, None]);
    state.set_remembered(LimitKind::Frames, Some(100));
    state.set_remembered(LimitKind::Pixels, Some(11));
    let d = AnimationLimits::default();
    assert_eq!(
        state.report(),
        LimitsReport {
            frames: LimitItem {
                value: 7,
                source: LimitSource::Env(MAX_FRAMES_ENV)
            },
            pixels: LimitItem {
                value: 11,
                source: LimitSource::Remembered
            },
            total_pixels: LimitItem {
                value: d.max_total_pixels,
                source: LimitSource::Default
            },
        }
    );
}

#[test]
fn state_current_returns_new_value_after_set_and_default_after_forget() {
    let state = LimitsState::new([None, None, None]);
    assert_eq!(state.current(), AnimationLimits::default());
    state.set_remembered(LimitKind::TotalPixels, Some(13));
    assert_eq!(state.current().max_total_pixels, 13);
    state.set_remembered(LimitKind::TotalPixels, None);
    assert_eq!(state.current(), AnimationLimits::default());
}

/// 本物の状態でも、差し替えの後の `current` が新しい値を返す（既定より大きい値にして、
/// 並んで走るほかのテストの判定を変えない）。
#[test]
fn global_current_follows_set_remembered() {
    let bigger = AnimationLimits::default().max_total_pixels + 1;
    AnimationLimits::set_remembered(LimitKind::TotalPixels, Some(bigger));
    let seen = AnimationLimits::current();
    let reported = AnimationLimits::report().total_pixels;
    AnimationLimits::set_remembered(LimitKind::TotalPixels, None);
    if std::env::var_os(MAX_TOTAL_PIXELS_ENV).is_none() {
        assert_eq!(seen.max_total_pixels, bigger);
        assert_eq!(reported.source, LimitSource::Remembered);
    }
    assert_eq!(AnimationLimits::from_env(), AnimationLimits::current());
}

// ---- judge の 5 分岐とちょうど上限 ----

fn info(width: u32, height: u32, frame_count: u32) -> AnimationInfo {
    AnimationInfo {
        width,
        height,
        frame_count,
    }
}

/// 一辺 10・余白 1 のページ（絵の一辺は 8 まで入る）。
fn page() -> PackConfig {
    PackConfig {
        page_size: 10,
        padding: 1,
    }
}

/// 枚数 4・画素 4×8×8＝256・合計 1,000。
fn small() -> AnimationLimits {
    AnimationLimits {
        max_frames: 4,
        max_pixels: 256,
        max_total_pixels: 1_000,
    }
}

#[test]
fn judge_fits_returns_pixels() {
    assert_eq!(judge(info(2, 3, 2), small(), 0, page()), Ok(12));
}

#[test]
fn judge_exactly_at_every_limit_fits() {
    // 枚数 4（ちょうど）・画素 4×8×8＝256（ちょうど）・一辺 8＋2＝10（ちょうど）・合計 744＋256＝1,000（ちょうど）。
    assert_eq!(judge(info(8, 8, 4), small(), 744, page()), Ok(256));
}

#[test]
fn judge_frames_over() {
    assert_eq!(
        judge(info(1, 1, 5), small(), 0, page()),
        Err(Exceeded::Frames)
    );
}

#[test]
fn judge_pixels_over() {
    // 4×9×8＝288 > 256（一辺も超えるが、画素が先）。
    assert_eq!(
        judge(info(9, 8, 4), small(), 0, page()),
        Err(Exceeded::Pixels)
    );
}

#[test]
fn judge_page_side_over() {
    // 画素 2×9×1＝18 は収まるが、幅 9＋2＝11 > 10。高さの側も同じ。
    assert_eq!(
        judge(info(9, 1, 2), small(), 0, page()),
        Err(Exceeded::PageSide)
    );
    assert_eq!(
        judge(info(1, 9, 2), small(), 0, page()),
        Err(Exceeded::PageSide)
    );
}

#[test]
fn judge_total_over() {
    // 256 は絵 1 つには収まるが、745＋256＝1,001 > 1,000。
    assert_eq!(
        judge(info(8, 8, 4), small(), 745, page()),
        Err(Exceeded::TotalPixels)
    );
}

#[test]
fn judge_frames_checked_before_pixels() {
    assert_eq!(
        judge(info(100, 100, 5), small(), 0, page()),
        Err(Exceeded::Frames)
    );
}

#[test]
fn judge_page_side_checked_before_total() {
    // 幅 9＋2＝11 > 10 で、合計 1,000＋18 > 1,000 も超えるが、ページの一辺が先。
    assert_eq!(
        judge(info(9, 1, 2), small(), 1_000, page()),
        Err(Exceeded::PageSide)
    );
}

#[test]
fn judge_overflow_is_over() {
    let wide = AnimationLimits {
        max_frames: u64::MAX,
        max_pixels: u64::MAX,
        max_total_pixels: u64::MAX,
    };
    let huge_page = PackConfig {
        page_size: u32::MAX,
        padding: 0,
    };
    // 合計の足し算のあふれ（u64::MAX＋8）。
    assert_eq!(
        judge(info(2, 2, 2), wide, u64::MAX, huge_page),
        Err(Exceeded::TotalPixels)
    );
    // u32::MAX³ は u64 をあふれる。
    assert_eq!(
        judge(info(u32::MAX, u32::MAX, u32::MAX), wide, 0, huge_page),
        Err(Exceeded::Pixels)
    );
}
