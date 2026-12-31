//! `ErrorLevel` の付いた応答を、値を使う応答とエラー応答に分ける判定の表のテスト。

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
    let negotiator = CharsetNegotiator::new(Charset::UTF_8, false);
    let req = a_request(Method::Notify);
    read_notify_status(version, &negotiator, &req, resp, false)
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
                    let got = get(version, &response(version, status, value, level, ""));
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
                    let got = notify(version, &response(version, status, value, level, ""));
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
    let reply = get(ShioriVersion::Shiori2, resp).expect("2.x の 200 は成功");
    assert_eq!(reply.map(|r| r.value).as_deref(), Some("hi"));
    assert!(notify(ShioriVersion::Shiori2, resp).is_ok());
}
