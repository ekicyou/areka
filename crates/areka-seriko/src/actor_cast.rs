//! アクターの登場と退場の腕（`\![actor,…]` の引数の読み分け）。

use dola::cue::ActorKey;

/// 読み取った命令。
#[cfg_attr(not(test), expect(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub(super) enum CastDirective<'a> {
    Enter { who: &'a str, scope: ActorKey },
    Leave { who: &'a str },
    LeaveAll,
    Malformed,
}

/// 第 1 引数が `enter` でも `leave` でもなければ `None`（この命令の担当外）。
#[cfg_attr(not(test), expect(dead_code))]
pub(super) fn parse<'a>(tokens: &[&'a str]) -> Option<CastDirective<'a>> {
    Some(match *tokens {
        ["enter", who, scope, ..] => match (name_of(who), scope.trim().parse::<u32>()) {
            (Some(who), Ok(scope)) => CastDirective::Enter {
                who,
                scope: ActorKey::from(scope.to_string()),
            },
            _ => CastDirective::Malformed,
        },
        ["leave"] => CastDirective::LeaveAll,
        ["leave", who, ..] => {
            name_of(who).map_or(CastDirective::Malformed, |who| CastDirective::Leave { who })
        }
        ["enter", ..] => CastDirective::Malformed,
        _ => return None,
    })
}

#[cfg_attr(not(test), expect(dead_code))]
fn name_of(token: &str) -> Option<&str> {
    Some(token.trim()).filter(|name| !name.is_empty())
}

#[cfg(test)]
#[path = "actor_cast_tests.rs"]
mod tests;
