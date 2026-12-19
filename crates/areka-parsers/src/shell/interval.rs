//! interval の欄の読み方: 単独の語と、`+` でつないだ組み合わせを値へ写す。

use super::decode::field_u32;
use super::model::{
    CollisionName, CombinationFault, CombinedInterval, HoverInterval, Interval, RefusedCombination,
};

/// 組み合わせに使える語。
const WORDS: [&str; 9] = [
    "bind",
    "always",
    "runonce",
    "random",
    "sometimes",
    "rarely",
    "periodic",
    "talk",
    "hover",
];

/// `animationN.interval` の行（旧書式の `Ninterval` を含む）の欄を `Interval` へ写す。失敗せず記録も出さない。
pub(super) fn read_interval(fields: &[String]) -> Interval {
    let column = fields.get(1).map_or("", String::as_str);
    let read = if column.contains('+') {
        read_combination(column, fields)
    } else if column == "hover" {
        read_hover(fields, false)
    } else if takes_number(column) && word_after_number(fields) {
        Err(CombinationFault::WordAfterNumber)
    } else {
        Ok(read_word(column, fields))
    };
    read.unwrap_or_else(|fault| {
        Interval::RefusedCombination(Box::new(RefusedCombination {
            spelling: fields[1..].join(","),
            fault,
        }))
    })
}

/// `+` を含む語の欄を読む。理由は `CombinationFault` の並びの順に調べ、最初に当たったものを返す。
fn read_combination(column: &str, fields: &[String]) -> Result<Interval, CombinationFault> {
    let words: Vec<&str> = column.split('+').collect();
    let has = |word: &str| words.contains(&word);
    let (bind, once) = (has("bind"), has("runonce"));
    if has("") {
        return Err(CombinationFault::EmptyWord);
    }
    if words.iter().any(|word| !WORDS.contains(word)) {
        return Err(CombinationFault::UnknownWord);
    }
    if (1..words.len()).any(|i| words[..i].contains(&words[i])) {
        return Err(CombinationFault::DuplicateWord);
    }
    if has("hover") {
        if words
            .iter()
            .any(|word| !matches!(*word, "hover" | "runonce"))
        {
            return Err(CombinationFault::HoverWithOther);
        }
        return read_hover(fields, true);
    }
    if has("always") && words.iter().any(|word| !matches!(*word, "always" | "bind")) {
        return Err(CombinationFault::AlwaysWithOther);
    }
    if words.iter().filter(|word| takes_number(word)).count() > 1 {
        return Err(CombinationFault::NumberedWordsTwice);
    }
    let mut starts = words
        .iter()
        .copied()
        .filter(|word| !matches!(*word, "bind" | "runonce"));
    let start = starts.next();
    if starts.next().is_some() {
        return Err(CombinationFault::StartWordsTwice);
    }
    if start.is_some_and(takes_number) {
        if word_after_number(fields) {
            return Err(CombinationFault::WordAfterNumber);
        }
        if field_u32(fields, 2) == 0 {
            return Err(CombinationFault::BadNumber);
        }
    }
    let word = read_word(start.unwrap_or("runonce"), fields);
    Ok(match word {
        Interval::Random { k } if bind && !once => Interval::BindRandom { k },
        word => Interval::Combined(Box::new(CombinedInterval {
            bind,
            once: once && start.is_some(),
            word,
        })),
    })
}

/// `hover` の語の後ろの欄（当たり判定の名前 1 つ）を読む。
fn read_hover(fields: &[String], once: bool) -> Result<Interval, CombinationFault> {
    match fields.get(2) {
        None => Err(CombinationFault::HoverWithoutName),
        Some(name) if name.is_empty() => Err(CombinationFault::HoverWithoutName),
        Some(_) if fields.len() > 3 => Err(CombinationFault::HoverExtraField),
        Some(name) => Ok(Interval::Hover(Box::new(HoverInterval {
            region: CollisionName::new(name.clone()),
            once,
        }))),
    }
}

/// 後ろの欄に数値を取る語か。
fn takes_number(word: &str) -> bool {
    matches!(word, "random" | "periodic" | "talk")
}

/// 数値の欄に `+` と語が続くか（`+5` は数として読めるので当たらない）。
fn word_after_number(fields: &[String]) -> bool {
    fields
        .get(2)
        .is_some_and(|value| value.contains('+') && value.parse::<u32>().is_err())
}

/// 単独の語 1 つを読む。語は小文字の完全一致で見分け、知らない語は原文のまま運ぶ。
fn read_word(word: &str, fields: &[String]) -> Interval {
    match word {
        "bind" => Interval::Bind,
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#random_2c_6570_5024:1
        "random" => Interval::Random {
            k: field_u32(fields, 2),
        },
        "runonce" => Interval::Runonce,
        // `field_u32` は欠落・非数値を 0 へ倒すので、0 が「正の整数として読めない」の全部。
        "talk" | "periodic" => match (word, field_u32(fields, 2)) {
            (_, 0) => Interval::Other(fields[1..].join(",").into()),
            ("talk", n) => Interval::Talk { n },
            (_, secs) => Interval::Periodic { secs },
        },
        other => Interval::Other(other.into()),
    }
}

#[cfg(test)]
#[path = "interval_hover_tests.rs"]
mod hover_tests;
