//! `ErrorLevel` の付いた応答を、値を使う応答とエラー応答に分ける判定と、その記録のテスト。

use log_capture_kit::CapturedEvent;
use tracing::Level;

use super::*;

use crate::charset::Charset;

/// 判定の期待値。`None` はエラー、`Some(None)` は値なしの成功、`Some(Some(v))` は値つきの成功。
type Judged = Option<Option<&'static str>>;

const ERR: Judged = None;
const NO_VALUE: Judged = Some(None);
const EMPTY: Judged = Some(Some(""));
const HI: Judged = Some(Some("hi"));

/// 応答の `Value` の列（表の期待値と同じ並び）。
const VALUES: [Option<&str>; 3] = [None, Some(""), Some("hi")];

/// 正典の 5 つ・空・知らない語・複数のエラーの並び。
const LEVELS: [&str; 8] = [
    "info",
    "notice",
    "warning",
    "error",
    "critical",
    "",
    "unknown",
    "warning\u{1}critical",
];

const VERSIONS: [ShioriVersion; 2] = [ShioriVersion::Shiori3, ShioriVersion::Shiori4];

fn response(
    version: ShioriVersion,
    status: u16,
    value: Option<&str>,
    level: Option<&str>,
    rest: &str,
) -> Vec<u8> {
    let mut headers = String::new();
    if let Some(value) = value {
        headers.push_str(&format!("Value: {value}\r\n"));
    }
    if let Some(level) = level {
        headers.push_str(&format!("ErrorLevel: {level}\r\n"));
    }
    headers.push_str(rest);
    match version {
        ShioriVersion::Shiori4 => {
            areka_shiori_host_ipc::frames::encode_v4_reply(status.into(), headers.as_bytes())
        }
        _ => format!("SHIORI/3.0 {status} X\r\nCharset: UTF-8\r\n{headers}\r\n").into_bytes(),
    }
}

fn a_request(method: Method) -> ShioriRequest<'static> {
    ShioriRequest {
        method,
        id: "OnBoot",
        references: &[],
        headers: RequestHeaders::internal(DEFAULT_SENDER),
        status: None,
        charset: Charset::UTF_8,
    }
}

fn get(version: ShioriVersion, resp: &[u8]) -> Result<Option<ValueReply>, RequestError> {
    let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
    let req = a_request(Method::Get);
    map_get_reply(parse_for(version, &mut negotiator, &req, resp, false)?)
}

fn notify(version: ShioriVersion, resp: &[u8]) -> Result<(), RequestError> {
    let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
    let req = a_request(Method::Notify);
    read_notify_status(version, &mut negotiator, &req, resp, false)
}

/// `f` の結果と、その間に出た「値を使った」記録を返す。
fn recorded<T>(f: impl FnOnce() -> T) -> (T, Vec<CapturedEvent>) {
    let (out, mut events) = log_capture_kit::capture(f);
    events.retain(|e| e.field_str("event") == Some("shiori_reply_with_error_level"));
    (out, events)
}

/// 値を使う 200 の応答を 1 つ流し、出た記録がちょうど 1 行であることを確かめて返す。
fn kept_record(
    version: ShioriVersion,
    negotiator: &mut CharsetNegotiator,
    method: Method,
    id: &str,
    level: &str,
    description: Option<&str>,
) -> CapturedEvent {
    let rest = description.map_or(String::new(), |d| format!("ErrorDescription: {d}\r\n"));
    let resp = response(version, 200, Some("hi"), Some(level), &rest);
    let req = ShioriRequest {
        id,
        ..a_request(method)
    };
    let (ok, mut records) = recorded(|| match method {
        Method::Get => parse_for(version, negotiator, &req, &resp, false).is_ok(),
        Method::Notify => read_notify_status(version, negotiator, &req, &resp, false).is_ok(),
    });
    let case = format!("{version:?} {method:?} {id} {level:?} {description:?}");
    assert!(ok, "{case}");
    assert_eq!(records.len(), 1, "{case}");
    records.remove(0)
}

fn assert_status_error(err: RequestError, status: u16, level: Option<&str>, case: &str) {
    match err {
        RequestError::Shiori(ShioriError::Status {
            status: got,
            error_level,
            ..
        }) => assert_eq!((got, error_level.as_deref()), (status, level), "{case}"),
        other => panic!("{case}: 状態の番号つきのエラーでない: {other:?}"),
    }
}

#[test]
fn get_uses_the_value_beside_an_error_level_only_in_the_200_range_except_204() {
    // (状態, `ErrorLevel` なしの期待, `ErrorLevel` ありの期待)
    let rows = [
        (200, [NO_VALUE, EMPTY, HI], [ERR, EMPTY, HI]),
        (201, [NO_VALUE, EMPTY, HI], [ERR, EMPTY, HI]),
        (299, [NO_VALUE, EMPTY, HI], [ERR, EMPTY, HI]),
        (204, [NO_VALUE, NO_VALUE, NO_VALUE], [ERR, ERR, ERR]),
        (300, [NO_VALUE, EMPTY, HI], [ERR, ERR, ERR]),
        (311, [NO_VALUE, EMPTY, HI], [ERR, ERR, ERR]),
        (403, [NO_VALUE, EMPTY, HI], [ERR, ERR, ERR]),
        (501, [NO_VALUE, EMPTY, HI], [ERR, ERR, ERR]),
        (400, [ERR, ERR, ERR], [ERR, ERR, ERR]),
        (500, [ERR, ERR, ERR], [ERR, ERR, ERR]),
    ];
    for version in VERSIONS {
        for (status, without_level, with_level) in rows {
            for level in std::iter::once(None).chain(LEVELS.map(Some)) {
                let wants = if level.is_some() {
                    with_level
                } else {
                    without_level
                };
                for (value, want) in VALUES.into_iter().zip(wants) {
                    let case = format!("{version:?} {status} {value:?} {level:?}");
                    let resp = response(version, status, value, level, "");
                    let (got, records) = recorded(|| get(version, &resp));
                    let kept = level.is_some() && want != ERR;
                    assert_eq!(records.len(), usize::from(kept), "{case}");
                    match (got, want) {
                        (Ok(reply), Some(want)) => {
                            assert_eq!(reply.map(|r| r.value).as_deref(), want, "{case}");
                        }
                        (Err(err), None) => assert_status_error(err, status, level, &case),
                        (got, _) => panic!("{case}: want {want:?}, got {got:?}"),
                    }
                }
            }
        }
    }
}

#[test]
fn get_keeps_the_security_level_beside_an_error_level() {
    for version in VERSIONS {
        let resp = response(
            version,
            200,
            Some("hi"),
            Some("warning"),
            "SecurityLevel: external\r\n",
        );
        assert_eq!(
            get(version, &resp).expect("値を使う応答"),
            Some(ValueReply {
                value: "hi".to_string(),
                security_level: Some("external".to_string()),
            }),
            "{version:?}"
        );
    }
}

#[test]
fn notify_accepts_an_error_level_only_where_get_uses_the_value() {
    const OK: bool = true;
    const NG: bool = false;
    // (状態, `ErrorLevel` なしで届いたか, `ErrorLevel` ありで届いたか)
    let rows = [
        (200, [OK, OK, OK], [NG, OK, OK]),
        (201, [OK, OK, OK], [NG, OK, OK]),
        (299, [OK, OK, OK], [NG, OK, OK]),
        (204, [OK, OK, OK], [NG, NG, NG]),
        (199, [OK, OK, OK], [NG, NG, NG]),
        (300, [OK, OK, OK], [NG, NG, NG]),
        (311, [OK, OK, OK], [NG, NG, NG]),
        (600, [OK, OK, OK], [NG, NG, NG]),
        (400, [NG, NG, NG], [NG, NG, NG]),
        (403, [NG, NG, NG], [NG, NG, NG]),
        (500, [NG, NG, NG], [NG, NG, NG]),
        (501, [NG, NG, NG], [NG, NG, NG]),
    ];
    for version in VERSIONS {
        for (status, without_level, with_level) in rows {
            for level in std::iter::once(None).chain(LEVELS.map(Some)) {
                let wants = if level.is_some() {
                    with_level
                } else {
                    without_level
                };
                for (value, want) in VALUES.into_iter().zip(wants) {
                    let case = format!("{version:?} {status} {value:?} {level:?}");
                    let resp = response(version, status, value, level, "");
                    let (got, records) = recorded(|| notify(version, &resp));
                    let kept = level.is_some() && want == OK;
                    assert_eq!(records.len(), usize::from(kept), "{case}");
                    assert_eq!(got.is_ok(), want, "{case}: {got:?}");
                    if let Err(err) = got {
                        assert_status_error(err, status, level, &case);
                    }
                }
            }
        }
    }
}

#[test]
fn a_2x_reply_ignores_the_error_level() {
    let resp = b"SHIORI/2.6 200 OK\r\nSentence: hi\r\nErrorLevel: critical\r\n\r\n";
    let ((reply, notified), records) = recorded(|| {
        (
            get(ShioriVersion::Shiori2, resp),
            notify(ShioriVersion::Shiori2, resp),
        )
    });
    let reply = reply.expect("2.x の 200 は成功");
    assert_eq!(reply.map(|r| r.value).as_deref(), Some("hi"));
    assert!(notified.is_ok());
    assert_eq!(records.len(), 0);
}

#[test]
fn a_kept_value_leaves_one_warning_with_the_level_and_the_description() {
    // (`ErrorLevel`, `ErrorDescription`, 記録の `error_level`, 記録の `error_description`)
    let rows = [
        ("info", None, r#""info""#, None),
        ("", Some(""), r#""""#, Some(r#""""#)),
        (
            "warning\u{1}critical",
            Some("a\rb\u{1}c"),
            r#""warning\u{1}critical""#,
            Some(r#""a\rb\u{1}c""#),
        ),
    ];
    for version in VERSIONS {
        for (method, name) in [(Method::Get, "GET"), (Method::Notify, "NOTIFY")] {
            for (level, description, want_level, want_description) in rows {
                let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
                let record = kept_record(
                    version,
                    &mut negotiator,
                    method,
                    "OnBoot",
                    level,
                    description,
                );
                let case = format!("{version:?} {name} {level:?}");
                assert_eq!(record.level, Level::WARN, "{case}");
                assert_eq!(record.target, "areka-shiori-host", "{case}");
                assert_eq!(
                    record.message(),
                    "SHIORI の応答に ErrorLevel が付いている",
                    "{case}"
                );
                assert_eq!(record.field_str("method"), Some(name), "{case}");
                assert_eq!(record.field_str("id"), Some("OnBoot"), "{case}");
                assert_eq!(record.field("status"), Some("200"), "{case}");
                assert_eq!(record.field("error_level"), Some(want_level), "{case}");
                assert_eq!(
                    record.field("error_description"),
                    want_description,
                    "{case}"
                );
            }
        }
    }
}

/// ふつうの NOTIFY の応答を 1 つ流し、その間に出た記録を全部返す。
fn plain_notify(
    version: ShioriVersion,
    negotiator: &mut CharsetNegotiator,
    resp: &[u8],
) -> Vec<CapturedEvent> {
    let req = a_request(Method::Notify);
    log_capture_kit::capture(|| warn_notify_error_level(version, negotiator, &req, resp, false)).1
}

#[test]
fn a_plain_notify_records_every_error_level_and_nothing_else() {
    for version in VERSIONS {
        for status in [200, 204, 400, 500] {
            for value in VALUES {
                for level in std::iter::once(None).chain(LEVELS.map(Some)) {
                    let case = format!("{version:?} {status} {value:?} {level:?}");
                    let resp = response(version, status, value, level, "ErrorDescription: a\r\n");
                    let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
                    let events = plain_notify(version, &mut negotiator, &resp);
                    assert_eq!(events.len(), usize::from(level.is_some()), "{case}");
                    let (Some(record), Some(level)) = (events.first(), level) else {
                        continue;
                    };
                    assert_eq!(
                        record.field_str("event"),
                        Some("shiori_reply_with_error_level"),
                        "{case}"
                    );
                    assert_eq!(record.level, Level::WARN, "{case}");
                    assert_eq!(record.field_str("method"), Some("NOTIFY"), "{case}");
                    assert_eq!(record.field_str("id"), Some("OnBoot"), "{case}");
                    let status = status.to_string();
                    assert_eq!(record.field("status"), Some(status.as_str()), "{case}");
                    let level = format!("{level:?}");
                    assert_eq!(record.field("error_level"), Some(level.as_str()), "{case}");
                    assert_eq!(record.field("error_description"), Some(r#""a""#), "{case}");
                    let again = plain_notify(version, &mut negotiator, &resp);
                    assert_eq!(again.len(), 1, "{case}");
                    assert_eq!(again[0].level, Level::DEBUG, "{case}");
                }
            }
        }
    }
}

#[test]
fn a_plain_notify_stays_silent_on_an_unreadable_or_2x_reply() {
    use areka_shiori_host_ipc::frames::encode_v4_reply;
    let rows = [
        (ShioriVersion::Shiori3, Vec::new()),
        (
            ShioriVersion::Shiori3,
            b"garbage\r\nErrorLevel: error\r\n\r\n".to_vec(),
        ),
        (ShioriVersion::Shiori4, vec![0]),
        (
            ShioriVersion::Shiori4,
            encode_v4_reply(200, b"ErrorLevel: error\r\nValue: \xff\r\n"),
        ),
        (
            ShioriVersion::Shiori4,
            encode_v4_reply(-1, b"ErrorLevel: error\r\n"),
        ),
        (
            ShioriVersion::Shiori2,
            b"SHIORI/2.6 200 OK\r\nErrorLevel: error\r\n\r\n".to_vec(),
        ),
    ];
    for (version, resp) in rows {
        let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
        let events = plain_notify(version, &mut negotiator, &resp);
        assert_eq!(events.len(), 0, "{version:?} {resp:?}");
    }
}

#[test]
fn a_plain_notify_never_adopts_the_charset_of_the_reply() {
    let resp = b"SHIORI/3.0 200 OK\r\nCharset: EUC-JP\r\nErrorLevel: error\r\n\r\n";
    let version = ShioriVersion::Shiori3;
    let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
    assert_eq!(plain_notify(version, &mut negotiator, resp).len(), 1);
    assert_eq!(negotiator.current(), Charset::UTF_8);

    let req = a_request(Method::Get);
    parse_for(version, &mut negotiator, &req, resp, false).expect("読める応答");
    assert_ne!(negotiator.current(), Charset::UTF_8);
}

#[test]
fn the_same_content_drops_to_debug_within_one_connection() {
    let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
    let steps = [
        (Method::Get, "OnBoot", "warning", Some("a"), Level::WARN),
        (Method::Get, "OnBoot", "warning", Some("a"), Level::DEBUG),
        (Method::Notify, "OnBoot", "warning", Some("a"), Level::DEBUG),
        (Method::Get, "OnClose", "warning", Some("a"), Level::WARN),
        (Method::Get, "OnBoot", "critical", Some("a"), Level::WARN),
        (Method::Get, "OnBoot", "warning", Some("b"), Level::WARN),
        (Method::Get, "OnBoot", "warning", Some(""), Level::WARN),
        (Method::Get, "OnBoot", "warning", None, Level::WARN),
        (Method::Get, "OnBoot", "warning", None, Level::DEBUG),
    ];
    for (i, (method, id, level, description, want)) in steps.into_iter().enumerate() {
        let version = ShioriVersion::Shiori3;
        let record = kept_record(version, &mut negotiator, method, id, level, description);
        assert_eq!(record.level, want, "{i} 番目");
    }
    let mut reloaded = CharsetNegotiator::new(Charset::UTF_8, false);
    let version = ShioriVersion::Shiori3;
    let record = kept_record(
        version,
        &mut reloaded,
        Method::Get,
        "OnBoot",
        "warning",
        Some("a"),
    );
    assert_eq!(record.level, Level::WARN);
}

#[test]
fn new_content_stays_a_warning_after_64_kinds_are_remembered() {
    let mut negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
    // 文字コードの警告の集まりが先に一杯でも、こちらの数には入らない。
    for i in 0..64 {
        negotiator.note_request(&format!("OnCharset{i}"), 1);
    }
    let mut level_of = |description: &str| {
        kept_record(
            ShioriVersion::Shiori3,
            &mut negotiator,
            Method::Get,
            "OnSecondChange",
            "warning",
            Some(description),
        )
        .level
    };
    for i in 0..64 {
        assert_eq!(level_of(&format!("{i}")), Level::WARN, "{i}");
    }
    for _ in 0..3 {
        assert_eq!(level_of("new"), Level::WARN);
    }
    for i in 0..64 {
        assert_eq!(level_of(&format!("{i}")), Level::DEBUG, "{i}");
    }
}
