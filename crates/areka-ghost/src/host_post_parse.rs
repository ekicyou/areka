//! SHIORI の post の原文を読んで `HostPost` にする。

use areka_kanade::host_post::{HostPost, PostOptions};
use areka_kanade::sstp::validate_notify;
use areka_shiori_client::host_protocol::{
    COMMAND_NOTIFY, COMMAND_SEND, HEADER_COMMAND, HEADER_EVENT, HEADER_OPTION, HEADER_SCRIPT,
    HEADER_TAG, Headers, OPTION_NOBREAK, OPTION_NOTRANSLATE, OPTION_STRICT,
};

/// 番号の上限。大きな番号 1 つで巨大な列を確保しないための守り。
const MAX_REFERENCE: usize = 999;

/// 読んだ結果。`Invalid` は不正で `Tag` 付き（記録して 400 のために渡す）、`Unreportable` は不正で `Tag` も無い（記録だけして kanade へ渡さない）。
#[derive(Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum ParsedPost {
    Deliver(HostPost),
    Invalid {
        post: HostPost,
        reason: &'static str,
    },
    Unreportable {
        reason: &'static str,
    },
}

#[allow(dead_code)]
pub(crate) fn parse_post(message: &str) -> ParsedPost {
    let h = Headers::parse(message);
    let tag = h.get(HEADER_TAG);
    if tag.is_some_and(|t| t.contains('\r')) {
        return ParsedPost::Unreportable {
            reason: "tag_has_cr",
        };
    }
    let command = h.get(HEADER_COMMAND);
    let options = options_of(&h);
    let tag_owned = tag.map(str::to_owned);
    let read = match command {
        Some(COMMAND_SEND) => match h.get(HEADER_SCRIPT) {
            Some(script) if !script.is_empty() => Ok(HostPost::Send {
                script: script.to_owned(),
                options,
                tag: tag_owned,
            }),
            _ => Err("empty_script"),
        },
        Some(COMMAND_NOTIFY) => match h.get(HEADER_EVENT) {
            Some(event) => {
                let references = references_of(&h);
                match validate_notify(event, &references) {
                    Ok(()) => Ok(HostPost::Notify {
                        event: event.to_owned(),
                        references,
                        options,
                        tag: tag_owned,
                    }),
                    Err(_) => Err("bad_event"),
                }
            }
            None => Err("missing_event"),
        },
        _ => Err("unknown_command"),
    };
    match (read, tag) {
        (Ok(post), _) => ParsedPost::Deliver(post),
        (Err(reason), Some(tag)) => ParsedPost::Invalid {
            post: HostPost::Invalid {
                command: command.unwrap_or("").to_owned(),
                tag: tag.to_owned(),
            },
            reason,
        },
        (Err(reason), None) => ParsedPost::Unreportable { reason },
    }
}

fn options_of(h: &Headers<'_>) -> PostOptions {
    let mut o = PostOptions::default();
    for word in h.get(HEADER_OPTION).unwrap_or("").split(',').map(str::trim) {
        match word {
            OPTION_NOBREAK => o.nobreak = true,
            OPTION_NOTRANSLATE => o.notranslate = true,
            OPTION_STRICT => o.strict = true,
            _ => {}
        }
    }
    o
}

fn references_of(h: &Headers<'_>) -> Vec<String> {
    const PREFIX: &str = "reference";
    let mut slots: Vec<Option<&str>> = Vec::new();
    for (name, value) in h.iter() {
        let Some(digits) = name
            .get(..PREFIX.len())
            .filter(|p| p.eq_ignore_ascii_case(PREFIX))
            .and_then(|_| name.get(PREFIX.len()..))
            .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        let Some(n) = digits.parse::<usize>().ok().filter(|&n| n <= MAX_REFERENCE) else {
            tracing::warn!(
                target: "shiori4-host",
                event = "host_post_reference_out_of_range",
                name,
                "post の Reference の番号が範囲の外なので読まない"
            );
            continue;
        };
        if slots.len() <= n {
            slots.resize(n + 1, None);
        }
        slots[n].get_or_insert(value);
    }
    slots
        .into_iter()
        .map(|v| v.unwrap_or("").to_owned())
        .collect()
}

#[cfg(test)]
#[path = "host_post_parse_tests.rs"]
mod tests;
