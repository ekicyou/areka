//! 組み込みの条件（`cfg`）を 3 値で計算する。

use super::lex::Token;

/// 条件の値。本番の組み立てで決まらない物は `Unknown`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Truth {
    True,
    False,
    Unknown,
}

/// `cfg( … )` のかっこの中を計算する。`False` ならテストの部分。
pub fn eval(predicate: &[Token<'_>]) -> Truth {
    match arguments(predicate).as_slice() {
        [one] => eval_one(one),
        _ => Truth::Unknown,
    }
}

fn eval_one(predicate: &[Token<'_>]) -> Truth {
    match predicate {
        [name] if name.text == "test" => Truth::False,
        [name, equal, value]
            if name.text == "feature" && equal.text == "=" && value.text == "\"test-support\"" =>
        {
            Truth::False
        }
        [operator, open, inner @ .., _] if open.text == "(" => match operator.text {
            "not" => negate(eval(inner)),
            "all" => combine(inner, Truth::False, Truth::True),
            "any" => combine(inner, Truth::True, Truth::False),
            _ => Truth::Unknown,
        },
        _ => Truth::Unknown,
    }
}

fn negate(value: Truth) -> Truth {
    match value {
        Truth::True => Truth::False,
        Truth::False => Truth::True,
        Truth::Unknown => Truth::Unknown,
    }
}

/// 1 つでも `decisive` ならその値、全部が `otherwise` ならその値、ほかは `Unknown`。
fn combine(list: &[Token<'_>], decisive: Truth, otherwise: Truth) -> Truth {
    let values: Vec<Truth> = arguments(list).into_iter().map(eval_one).collect();
    if values.contains(&decisive) {
        decisive
    } else if values.contains(&Truth::Unknown) {
        Truth::Unknown
    } else {
        otherwise
    }
}

/// かっこの外の `,` で分ける。最後の `,` の後の空は落とす。
pub(super) fn arguments<'t, 'a>(list: &'t [Token<'a>]) -> Vec<&'t [Token<'a>]> {
    // `mate` はファイル全体の番号なので、切り出した並びでは深さを数える。
    let mut depth = 0;
    list.split(|token| {
        match token.text {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        depth == 0 && token.text == ","
    })
    .filter(|argument| !argument.is_empty())
    .collect()
}

#[cfg(test)]
#[path = "cond_tests.rs"]
mod tests;
