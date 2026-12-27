use super::*;
use crate::charset::Charset;
use crate::request_headers::RequestHeaders;
use areka_shiori_host_ipc::frames::encode_v4_reply;

fn request<'a>(method: Method, references: &'a [String], charset: Charset) -> ShioriRequest<'a> {
    ShioriRequest {
        method,
        id: "OnBoot",
        references,
        headers: RequestHeaders::internal("areka"),
        status: Some("talking"),
        charset,
    }
}

fn v3_without_start_charset_and_end(req: &ShioriRequest<'_>) -> Vec<u8> {
    let text = String::from_utf8(shiori3::build_request(req).bytes).expect("UTF-8");
    let mut lines = text.split_inclusive("\r\n");
    lines.next();
    let charset_line = lines.next().expect("Charset line");
    assert!(charset_line.starts_with("Charset: "));
    let rest: String = lines.collect();
    rest.strip_suffix("\r\n")
        .expect("closing blank line")
        .into()
}

#[test]
fn build_request_is_method_byte_and_the_v3_header_lines() {
    let references = vec![
        "こんにちは".to_string(),
        "\u{0}".to_string(),
        "x".to_string(),
    ];
    for (method, byte) in [(Method::Get, 0u8), (Method::Notify, 1u8)] {
        let req = request(method, &references, Charset::UTF_8);
        let encoded = build_request(&req);
        assert_eq!(encoded.replaced, 0);
        assert_eq!(encoded.bytes[0], byte);
        assert_eq!(encoded.bytes[1..], v3_without_start_charset_and_end(&req));
    }
}

#[test]
fn build_request_ignores_charset() {
    let references = vec!["①".to_string()];
    let sjis = build_request(&request(Method::Get, &references, Charset::SHIFT_JIS));
    let utf8 = build_request(&request(Method::Get, &references, Charset::UTF_8));
    assert_eq!(sjis, utf8);
    assert_eq!(sjis.replaced, 0);
}

fn reply(status: i32, body: &str) -> Vec<u8> {
    encode_v4_reply(status, body.as_bytes())
}

#[test]
fn parse_200_reads_value_and_security_level() {
    let parsed = parse_response(&reply(
        200,
        "Charset: Shift_JIS\r\nValue: \\h\\s[0]やあ\\e\r\nSecurityLevel: local\r\n",
    ))
    .expect("200");
    assert_eq!(
        parsed,
        ParsedResponse {
            status: 200,
            value: Some("\\h\\s[0]やあ\\e".into()),
            error_level: None,
            error_description: None,
            charset_header: None,
            decode_had_errors: false,
            security_level: Some("local".into()),
            pass_thru: vec![],
        }
    );
}

#[test]
fn parse_204_has_no_value() {
    let parsed = parse_response(&reply(204, "")).expect("204");
    assert_eq!(parsed.status, 204);
    assert_eq!(parsed.value, None);
}

#[test]
fn parse_400_and_500_keep_the_status() {
    for status in [400, 500] {
        let parsed = parse_response(&reply(status, "Sender: ghost\r\n")).expect("status");
        assert_eq!(parsed.status, u16::try_from(status).unwrap());
        assert_eq!(parsed.value, None);
    }
}

#[test]
fn parse_reads_error_level_and_description() {
    let parsed = parse_response(&reply(
        200,
        "Value: x\nErrorLevel: warning\nErrorDescription: oops\n",
    ))
    .expect("200");
    assert_eq!(parsed.error_level.as_deref(), Some("warning"));
    assert_eq!(parsed.error_description.as_deref(), Some("oops"));
    assert_eq!(parsed.value.as_deref(), Some("x"));
}

#[test]
fn negative_status_is_abi_error() {
    assert!(matches!(
        parse_response(&reply(-3, "")),
        Err(ShioriError::Abi { status: -3 })
    ));
}

#[test]
fn status_over_u16_is_parse_error() {
    assert!(matches!(
        parse_response(&reply(65_536, "")),
        Err(ShioriError::Parse)
    ));
}

#[test]
fn non_utf8_body_is_parse_error() {
    assert!(matches!(
        parse_response(&encode_v4_reply(200, b"Value: \x82\xa0\r\n")),
        Err(ShioriError::Parse)
    ));
}

#[test]
fn short_frame_is_parse_error() {
    assert!(matches!(
        parse_response(&[200, 0, 0]),
        Err(ShioriError::Parse)
    ));
    assert!(matches!(parse_response(&[]), Err(ShioriError::Parse)));
}
