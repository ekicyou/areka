//! interval の `+` の組み合わせの読み分けと、種類の見分けの檻。
//!
//! 期待値はリテラル直書き。単独の 3 語（`talk`・`runonce`・`periodic`）の細かい読みは
//! `decode_interval_trigger_tests.rs` が固定している。

use super::{CombinationFault, CombinedInterval, Interval, RefusedCombination, parse};

/// 面 1 つに `animation0.interval,<rest>` の 1 行だけを書いて読む。
fn read(rest: &str) -> Interval {
    let shell = parse(&format!("surface0\n{{\nanimation0.interval,{rest}\n}}\n"));
    shell.surfaces[0].animations[0].interval.clone()
}

fn other(word: &str) -> Interval {
    Interval::Other(word.into())
}

fn combined(bind: bool, once: bool, word: Interval) -> Interval {
    Interval::Combined(Box::new(CombinedInterval { bind, once, word }))
}

fn refused(spelling: &str, fault: CombinationFault) -> Interval {
    Interval::RefusedCombination(Box::new(RefusedCombination {
        spelling: spelling.to_string(),
        fault,
    }))
}

/// 動く組み合わせは語の順を問わず、`bind` の有無・先の 1 回・始める語の値になる。
#[test]
fn accepted_combinations_read_the_same_in_any_word_order() {
    let cases: &[(&[&str], Interval)] = &[
        (
            &["bind+always", "always+bind"],
            combined(true, false, other("always")),
        ),
        (
            &["bind+runonce", "runonce+bind"],
            combined(true, false, Interval::Runonce),
        ),
        (
            &["bind+random,5", "random+bind,5"],
            Interval::BindRandom { k: 5 },
        ),
        (
            &["bind+sometimes", "sometimes+bind"],
            combined(true, false, other("sometimes")),
        ),
        (
            &["bind+rarely", "rarely+bind"],
            combined(true, false, other("rarely")),
        ),
        (
            &["bind+periodic,10", "periodic+bind,10"],
            combined(true, false, Interval::Periodic { secs: 10 }),
        ),
        (
            &["bind+talk,3", "talk+bind,3"],
            combined(true, false, Interval::Talk { n: 3 }),
        ),
        (
            &[
                "bind+runonce+random,5",
                "bind+random+runonce,5",
                "runonce+bind+random,5",
                "runonce+random+bind,5",
                "random+bind+runonce,5",
                "random+runonce+bind,5",
            ],
            combined(true, true, Interval::Random { k: 5 }),
        ),
        (
            &["bind+runonce+sometimes", "sometimes+runonce+bind"],
            combined(true, true, other("sometimes")),
        ),
        (
            &["bind+runonce+rarely", "rarely+bind+runonce"],
            combined(true, true, other("rarely")),
        ),
        (
            &["bind+runonce+periodic,10", "periodic+runonce+bind,10"],
            combined(true, true, Interval::Periodic { secs: 10 }),
        ),
        (
            &["bind+runonce+talk,3", "runonce+talk+bind,3"],
            combined(true, true, Interval::Talk { n: 3 }),
        ),
        (
            &["runonce+random,5", "random+runonce,5"],
            combined(false, true, Interval::Random { k: 5 }),
        ),
        (
            &["runonce+sometimes", "sometimes+runonce"],
            combined(false, true, other("sometimes")),
        ),
        (
            &["runonce+rarely", "rarely+runonce"],
            combined(false, true, other("rarely")),
        ),
        (
            &["runonce+periodic,10", "periodic+runonce,10"],
            combined(false, true, Interval::Periodic { secs: 10 }),
        ),
        (
            &["runonce+talk,3", "talk+runonce,3"],
            combined(false, true, Interval::Talk { n: 3 }),
        ),
    ];
    for (spellings, expected) in cases {
        for spelling in *spellings {
            assert_eq!(read(spelling), *expected, "{spelling}");
        }
    }
}

/// 数値を取る語が無い組み合わせは、後ろの欄を読まない。
#[test]
fn combinations_without_numbered_word_ignore_trailing_fields() {
    for spelling in [
        "bind+always,0",
        "bind+always,abc",
        "bind+always,5+random",
        "bind+always,1,2",
    ] {
        assert_eq!(
            read(spelling),
            combined(true, false, other("always")),
            "{spelling}"
        );
    }
    assert_eq!(
        read("bind+runonce,3+x"),
        combined(true, false, Interval::Runonce)
    );
}

/// 動かさない組み合わせは、元の綴りの全部の欄と理由を運ぶ。
#[test]
fn refused_combinations_carry_full_spelling_and_fault() {
    use CombinationFault::*;
    let cases = [
        ("bind+", EmptyWord),
        ("+always", EmptyWord),
        ("bind++always", EmptyWord),
        ("+", EmptyWord),
        ("bind+never", UnknownWord),
        ("bind+yen-e", UnknownWord),
        ("bind+starttalk", UnknownWord),
        ("bind+endtalk", UnknownWord),
        ("bind+hoge", UnknownWord),
        ("Bind+always", UnknownWord),
        ("bind+Random,5", UnknownWord),
        ("hover+runonce,name", UnknownWord),
        ("bind+bind", DuplicateWord),
        ("bind+always+always", DuplicateWord),
        ("bind+random+random,5", DuplicateWord),
        ("always+runonce", AlwaysWithOther),
        ("bind+always+runonce", AlwaysWithOther),
        ("bind+always+random,5", AlwaysWithOther),
        ("bind+random+periodic,5", NumberedWordsTwice),
        ("random+talk,5", NumberedWordsTwice),
        ("bind+sometimes+rarely", StartWordsTwice),
        ("bind+sometimes+talk,3", StartWordsTwice),
        ("sometimes+rarely", StartWordsTwice),
        ("bind+random,5+x", WordAfterNumber),
        ("runonce+periodic,5+bind", WordAfterNumber),
        ("random,5+bind", WordAfterNumber),
        ("periodic,10+bind", WordAfterNumber),
        ("talk,3+bind,7", WordAfterNumber),
        ("bind+periodic", BadNumber),
        ("bind+talk,0", BadNumber),
        ("bind+random", BadNumber),
        ("bind+random,0", BadNumber),
        ("bind+random,abc", BadNumber),
        ("random+bind,0", BadNumber),
        ("bind+random,-1,9", BadNumber),
        ("runonce+random", BadNumber),
    ];
    for (spelling, fault) in cases {
        assert_eq!(read(spelling), refused(spelling, fault), "{spelling}");
    }
}

/// 2 つ以上の理由に当たるときは、理由の並びの先のものを 1 つだけ載せる。
#[test]
fn first_fault_in_declaration_order_wins() {
    use CombinationFault::*;
    for (spelling, fault) in [
        ("hoge++hoge", EmptyWord),
        ("hoge+hoge", UnknownWord),
        ("always+always+runonce", DuplicateWord),
        ("always+random+talk,5", AlwaysWithOther),
        ("random+talk+sometimes,5", NumberedWordsTwice),
        ("sometimes+random,5+x", StartWordsTwice),
        ("bind+random,0+x", WordAfterNumber),
    ] {
        assert_eq!(read(spelling), refused(spelling, fault), "{spelling}");
    }
}

/// 同じ綴りは `surface*`・`surface.append*`・旧書式のどこに書いても同じ値になる。
#[test]
fn every_place_reads_the_same() {
    for (spelling, expected) in [
        ("bind+always", combined(true, false, other("always"))),
        (
            "random+runonce+bind,5",
            combined(true, true, Interval::Random { k: 5 }),
        ),
        ("bind+random,4", Interval::BindRandom { k: 4 }),
        (
            "bind+talk,0",
            refused("bind+talk,0", CombinationFault::BadNumber),
        ),
        (
            "random,5+bind",
            refused("random,5+bind", CombinationFault::WordAfterNumber),
        ),
    ] {
        assert_eq!(read(spelling), expected, "surface: {spelling}");
        let append = parse(&format!(
            "surface.append0\n{{\nanimation0.interval,{spelling}\n}}\n"
        ));
        assert_eq!(
            append.appends[0].animations[0].interval, expected,
            "append: {spelling}"
        );
        let legacy = parse(&format!("surface0\n{{\n0interval,{spelling}\n}}\n"));
        assert_eq!(
            legacy.surfaces[0].animations[0].interval, expected,
            "legacy: {spelling}"
        );
    }
}

/// `+` を含まない語と、`+` つきでも数として読める `random,+5` は単独の語のまま。
#[test]
fn single_words_are_unchanged() {
    for (spelling, expected) in [
        ("bind", Interval::Bind),
        ("random,5", Interval::Random { k: 5 }),
        ("random,+5", Interval::Random { k: 5 }),
        ("random", Interval::Random { k: 0 }),
        ("random,abc", Interval::Random { k: 0 }),
        ("runonce,5+bind", Interval::Runonce),
        ("periodic,+5", Interval::Periodic { secs: 5 }),
        ("periodic,abc", other("periodic,abc")),
        ("talk,0", other("talk,0")),
        ("sometimes", other("sometimes")),
        ("rarely,5+bind", other("rarely")),
        ("always", other("always")),
        ("never", other("never")),
        ("yen-e", other("yen-e")),
        ("starttalk", other("starttalk")),
        ("endtalk", other("endtalk")),
        ("", other("")),
    ] {
        assert_eq!(read(spelling), expected, "{spelling}");
    }
}

/// 綴りごとの 3 つの見分け（着せ替えが要る・`always`・着せ替えと抽選だけ）。
#[test]
fn kinds_follow_the_table() {
    for (spelling, needs_bind, is_always, is_bind_lottery) in [
        ("bind", true, false, false),
        ("bind+random,5", true, false, true),
        ("always", false, true, false),
        ("bind+always", true, true, false),
        ("bind+sometimes", true, false, true),
        ("bind+rarely", true, false, true),
        ("bind+runonce", true, false, false),
        ("bind+periodic,10", true, false, false),
        ("bind+talk,3", true, false, false),
        ("bind+runonce+random,5", true, false, false),
        ("bind+runonce+sometimes", true, false, false),
        ("runonce+random,5", false, false, false),
        ("runonce+sometimes", false, false, false),
        // 今までどおり外形に数えられる書き方（語の欄がちょうど `bind+random`）。
        ("bind+random,0", true, false, true),
        ("bind+random", true, false, true),
        ("bind+random,5+x", true, false, true),
        ("random+bind,0", false, false, false),
        ("bind+random+periodic,5", false, false, false),
        ("bind+always+always", false, false, false),
        ("bind+never", false, false, false),
        ("random,5+bind", false, false, false),
        ("random,5", false, false, false),
        ("runonce", false, false, false),
        ("periodic,5", false, false, false),
        ("talk,3", false, false, false),
        ("sometimes", false, false, false),
        ("rarely", false, false, false),
        ("never", false, false, false),
    ] {
        let interval = read(spelling);
        assert_eq!(
            (
                interval.needs_bind(),
                interval.is_always(),
                interval.is_bind_lottery()
            ),
            (needs_bind, is_always, is_bind_lottery),
            "{spelling}"
        );
    }
    let by_hand = combined(true, false, Interval::Random { k: 5 });
    assert!(by_hand.needs_bind() && by_hand.is_bind_lottery());
}
