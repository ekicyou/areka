use super::*;

fn ms(value: u32) -> TimeSpan {
    TimeSpan::from_millis(value)
}

fn ticks(value: i64) -> TimeSpan {
    TimeSpan::try_from_ticks(value).unwrap()
}

fn rate(value: f64) -> TimeScale {
    TimeScale::new(value).unwrap()
}

fn range(min: u32, max: u32) -> IterationDelay {
    IterationDelay::Range {
        min: ms(min),
        max: ms(max),
    }
}

/// 数の字句として読めない書き方。時間・割合のどちらでも読めない。
const NOT_NUMBERS: &[&str] = &[
    "",
    "+",
    "-",
    ".",
    "1.",
    "1.ms",
    ".e3",
    "+-1",
    "inf",
    "infinity",
    "NaN",
    "0x10",
    "1_000",
    "1 ",
    " 1",
    "1.5.2",
    "６００",
    "1０",
    "1e99999999999999999999",
    "0e99999999999999999999",
    "1e2147483648",
    "1e400",
];

#[test]
fn the_same_time_reads_the_same_in_every_unit() {
    for text in [
        "600ms", "0.6s", "600", ".6s", "+600", "600.0ms", "6e2", "6E+2ms", "6e-1s", "600MS", "0.6S",
    ] {
        assert_eq!(read_time(text), Ok(ms(600)), "{text}");
    }
    assert_eq!(read_time("1e3ms"), Ok(ms(1000)));
    assert_eq!(read_time("0"), Ok(TimeSpan::ZERO));
    assert_eq!(read_time("-0"), Ok(TimeSpan::ZERO));
}

#[test]
fn a_time_keeps_fractions_down_to_the_time_type() {
    assert_eq!(read_time(".5"), Ok(ticks(5_000)));
    assert_eq!(read_time("33.3333ms"), Ok(ticks(333_333)));
    assert_eq!(read_time("0.0001"), Ok(ticks(1)));
    assert_eq!(read_time("0.00004"), Ok(TimeSpan::ZERO));
}

#[test]
fn a_time_rejects_other_units_negatives_and_leftovers() {
    for text in [
        "-1ms", "-0.5s", "1px", "1%", "1em", "1sec", "1 ms", "1ms ", "1ms2", "2-6", "1ｍｓ",
    ] {
        assert_eq!(read_time(text), Err(Unreadable), "{text}");
    }
    for text in NOT_NUMBERS {
        assert_eq!(read_time(text), Err(Unreadable), "{text}");
        assert_eq!(read_delay(text), Err(Unreadable), "{text}");
    }
}

#[test]
fn a_time_beyond_the_time_type_is_unreadable() {
    assert!(read_time("922337203685s").is_ok());
    for text in ["922337203686s", "1e15", "1e300s"] {
        assert_eq!(read_time(text), Err(Unreadable), "{text}");
        assert_eq!(read_delay(text), Err(Unreadable), "{text}");
        assert_eq!(read_delay(&format!("-{text}")), Err(Unreadable), "-{text}");
    }
}

#[test]
fn a_delay_may_be_negative() {
    assert_eq!(read_delay("0.2s"), Ok(TimeDelta::from(ms(200))));
    assert_eq!(read_delay("-200"), Ok(-TimeDelta::from(ms(200))));
    assert_eq!(read_delay("-.2s"), Ok(-TimeDelta::from(ms(200))));
    assert_eq!(read_delay("200px"), Err(Unreadable));
}

#[test]
fn an_iteration_delay_reads_one_time_or_a_range() {
    for (text, expected) in [
        ("2s", IterationDelay::Fixed(ms(2000))),
        ("2", IterationDelay::Fixed(ms(2))),
        ("2s-6s", range(2000, 6000)),
        ("2-6s", range(2000, 6000)),
        ("2-6S", range(2000, 6000)),
        ("500ms-2s", range(500, 2000)),
        ("2-6", range(2, 6)),
        ("0-6s", range(0, 6000)),
        ("2s-2s", range(2000, 2000)),
        ("0.6s-600ms", range(600, 600)),
        (".5s-1e3ms", range(500, 1000)),
        ("2e-1s", IterationDelay::Fixed(ms(200))),
    ] {
        assert_eq!(read_iteration_delay(text), Ok(expected), "{text}");
    }
}

#[test]
fn a_zero_iteration_delay_is_no_delay() {
    for text in ["0", "0s", "0-0", "0-0s", "0ms-0s"] {
        assert_eq!(
            read_iteration_delay(text),
            Ok(IterationDelay::None),
            "{text}"
        );
    }
}

#[test]
fn an_iteration_delay_rejects_broken_ranges() {
    for text in [
        "2s-6",
        "2s - 6s",
        "2 - 6",
        "2s -6s",
        "2s- 6s",
        "2s-",
        "-6s",
        "-2s-6s",
        "-2-6s",
        "2s--6s",
        "6s-2s",
        "1s-500ms",
        "2s-6s-8s",
        "2s-6px",
        "2px-6s",
        "2-6%",
        "2s~6s",
        "2s-922337203686s",
        "２-６",
        "",
    ] {
        assert_eq!(read_iteration_delay(text), Err(Unreadable), "{text}");
    }
}

#[test]
fn a_percentage_and_a_fraction_read_as_the_same_number() {
    for (percent, fraction) in [
        ("50%", "0.5"),
        ("33.3%", "0.333"),
        ("100%", "1"),
        ("150%", "1.5"),
        ("7%", ".07"),
        ("-10%", "-0.1"),
        ("1e1%", "1e-1"),
        ("0%", "0"),
    ] {
        let expected: f64 = fraction.parse().unwrap();
        assert_eq!(read_ratio(percent), Ok(expected), "{percent}");
        assert_eq!(read_ratio(fraction), Ok(expected), "{fraction}");
    }
    for text in ["1s", "50%%", "50 %", "50％", "1e-2147483648%"] {
        assert_eq!(read_ratio(text), Err(Unreadable), "{text}");
    }
    for text in NOT_NUMBERS {
        assert_eq!(read_ratio(text), Err(Unreadable), "{text}");
    }
}

#[test]
fn a_rate_is_a_positive_ratio() {
    assert_eq!(read_rate("150%"), Ok(rate(1.5)));
    assert_eq!(read_rate("1.5"), Ok(rate(1.5)));
    assert_eq!(read_rate("33.3%"), read_rate("0.333"));
    for text in ["0", "0%", "-50%", "-1", "1s", "1e-400"] {
        assert_eq!(read_rate(text), Err(Unreadable), "{text}");
    }
}

#[test]
fn an_iteration_count_is_a_positive_integer_or_infinite() {
    for (text, count) in [("1", 1), ("+3", 3), ("007", 7), ("4294967295", u32::MAX)] {
        let expected = IterationCount::Finite(count.try_into().unwrap());
        assert_eq!(read_iteration_count(text), Ok(expected), "{text}");
    }
    for text in ["infinite", "INFINITE", "Infinite"] {
        assert_eq!(read_iteration_count(text), Ok(IterationCount::Infinite));
    }
    for text in [
        "0",
        "-1",
        "3.0",
        "1e1",
        "4294967296",
        "３",
        "inf",
        "infinity",
        "",
        "+",
        "2 ",
        "50%",
    ] {
        assert_eq!(read_iteration_count(text), Err(Unreadable), "{text}");
    }
}

#[test]
fn a_fill_mode_is_one_of_four_words_in_any_case() {
    for (text, expected) in [
        ("none", FillMode::None),
        ("forwards", FillMode::Forwards),
        ("Backwards", FillMode::Backwards),
        ("BOTH", FillMode::Both),
    ] {
        assert_eq!(read_fill_mode(text), Ok(expected), "{text}");
    }
    for text in ["", "forward", "auto", "both "] {
        assert_eq!(read_fill_mode(text), Err(Unreadable), "{text}");
    }
}

#[test]
fn an_easing_is_what_the_css_reader_accepts() {
    for text in ["ease-in", "cubic-bezier(.3, 0, .7, 1)", "steps(4, end)"] {
        assert_eq!(read_easing(text), Ok(text.parse().unwrap()), "{text}");
    }
    assert_eq!(read_easing("EASE"), read_easing("ease"));
    assert_ne!(read_easing("ease"), read_easing("linear"));
    for text in ["", "bounce", "cubic-bezier(2, 0, 1, 1)"] {
        assert_eq!(read_easing(text), Err(Unreadable), "{text}");
    }
}

#[test]
fn a_scan_leaves_what_follows_the_unit() {
    for (text, value, unit, rest) in [
        ("2s-6s", 2.0, "s", "-6s"),
        ("1em", 1.0, "em", ""),
        ("1e3ms", 1000.0, "ms", ""),
        ("1e+x", 1.0, "e", "+x"),
        ("50%%", 50.0, "%", "%"),
        ("-.5px 2px", -0.5, "px", " 2px"),
        ("1.", 1.0, "", "."),
    ] {
        let (number, left) = scan_number(text).unwrap();
        assert_eq!(number.value(0), Ok(value), "{text}");
        assert_eq!((number.unit, left), (unit, rest), "{text}");
    }
}
