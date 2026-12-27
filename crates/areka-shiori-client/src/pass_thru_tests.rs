use super::*;
use crate::charset::{Charset, CharsetPolicy};
use crate::request_headers::RequestHeaders;
use crate::shiori3::{Method, ParsedResponse, ShioriRequest};
use crate::{shiori2, shiori3, shiori4};
use areka_shiori_host_ipc::frames::encode_v4_reply;

#[test]
fn has_prefix_table() {
    for (name, prefix, expected) in [
        ("X-MCP-PassThru-Result", MCP_PASS_THRU, true),
        ("x-mcp-passthru-Result", MCP_PASS_THRU, true),
        ("X-MCP-PASSTHRU-結果", MCP_PASS_THRU, true),
        ("X-MCP-PassThru-", MCP_PASS_THRU, true),
        ("X-SSTP-PassThru-Result", SSTP_PASS_THRU, true),
        ("X-SSTP-PassThru-Result", MCP_PASS_THRU, false),
        ("X-MCP-PassThru", MCP_PASS_THRU, false),
        ("", MCP_PASS_THRU, false),
        ("Value", MCP_PASS_THRU, false),
        ("My-X-MCP-PassThru-Result", MCP_PASS_THRU, false),
        // 頭の長さ（15 バイト）の所が「あ」の途中に当たる。
        ("X-MCP-PassThruあ", MCP_PASS_THRU, false),
        ("あああああああ", SSTP_PASS_THRU, false),
    ] {
        assert_eq!(has_prefix(name, prefix), expected, "{name} / {prefix}");
    }
}

/// 同じ状態とヘッダ行を、3 つの話し方の応答にして読む（2.x は `GET Sentence` と `GET String`）。
fn read_in_every_dialect(status: u16, headers: &str) -> Vec<(&'static str, ParsedResponse)> {
    let policy = CharsetPolicy::Negotiate(Charset::UTF_8);
    let v3 = format!("SHIORI/3.0 {status} X\r\n{headers}\r\n");
    let v2 = format!("SHIORI/2.6 {status} X\r\n{headers}\r\n");
    let v4 = encode_v4_reply(i32::from(status), headers.as_bytes());
    let read2 = |id, is_resource| {
        shiori2::parse_response(v2.as_bytes(), policy, Method::Get, id, is_resource)
    };
    [
        ("3.0", shiori3::parse_response(v3.as_bytes(), policy)),
        ("SHIORI4", shiori4::parse_response(&v4)),
        ("2.x Sentence", read2("OnMcpProbe", false)),
        ("2.x String", read2("username", true)),
    ]
    .map(|(dialect, parsed)| (dialect, parsed.expect(dialect)))
    .into()
}

#[test]
fn every_dialect_collects_pass_thru_headers_in_order_and_as_written() {
    let headers = concat!(
        "X-MCP-PassThru-Result: \t一つ目 \r\n",
        "Sender: ghost\r\n",
        "x-mcp-PASSTHRU-result: 二つ目\r\n",
        " X-SSTP-PassThru-Hidden\t: h\r\n",
        "X-MCP-PassThru-Result: a:b\r\n",
        "X-MCP-PassThru-Empty:\r\n",
        "X-MCP-PassThru-Wide: \u{3000}値\u{3000}\r\n",
        "X-MCP-PassThru: 頭より短い\r\n",
        "X-MCP-PassThruあ: 文字の途中\r\n",
        "Reference0: r\r\n",
    );
    let expected = [
        ("X-MCP-PassThru-Result", "一つ目 "),
        ("x-mcp-PASSTHRU-result", "二つ目"),
        ("X-SSTP-PassThru-Hidden", "h"),
        ("X-MCP-PassThru-Result", "a:b"),
        ("X-MCP-PassThru-Empty", ""),
        ("X-MCP-PassThru-Wide", "\u{3000}値\u{3000}"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()));
    for status in [200, 204] {
        for (dialect, parsed) in read_in_every_dialect(status, headers) {
            assert_eq!(parsed.status, status, "{dialect}");
            assert_eq!(parsed.value, None, "{dialect}");
            assert_eq!(parsed.pass_thru, expected, "{dialect} {status}");
        }
    }
}

#[test]
fn a_response_without_pass_thru_headers_allocates_nothing_for_them() {
    let headers = "Value: v\r\nSentence: v\r\nString: v\r\nX-Other: x\r\n";
    for (dialect, parsed) in read_in_every_dialect(200, headers) {
        assert_eq!(parsed.value.as_deref(), Some("v"), "{dialect}");
        assert_eq!(parsed.pass_thru.capacity(), 0, "{dialect}");
    }
}

#[test]
fn every_dialect_writes_extra_headers_after_the_name_line() {
    let sjis = Charset::for_label("Shift_JIS").expect("Shift_JIS");
    let extra = [
        ("X-MCP-PassThru-Mood".to_owned(), "a😀".to_owned()),
        ("X-SSTP-PassThru-Empty".to_owned(), String::new()),
    ];
    let pairs = "X-MCP-PassThru-Mood: a😀\r\nX-SSTP-PassThru-Empty: \r\n";
    let replaced_pairs = pairs.replace('😀', "&#128512;");
    // 2.x の翻訳は名前の行が無いので、`Sender` の直後。
    for (id, is_resource, before) in [
        ("OnMcpProbe", false, "Event: OnMcpProbe\r\n"),
        ("username", true, "ID: username\r\n"),
        ("OnTranslate", false, "Sender: areka\r\n"),
    ] {
        let mut req = ShioriRequest {
            method: Method::Get,
            id,
            references: &[],
            headers: RequestHeaders::internal("areka"),
            status: Some("talking"),
            charset: sjis,
        };
        req.headers.extra = &extra;

        let v2 = shiori2::build_request(&req, is_resource).expect("2.x");
        let v3 = shiori3::build_request(&req);
        for (dialect, encoded, before) in [
            ("2.x", v2, before.to_owned()),
            ("3.0", v3, format!("ID: {id}\r\n")),
        ] {
            let text = String::from_utf8(encoded.bytes).expect("ASCII");
            let expected = format!("{before}{replaced_pairs}");
            assert!(text.contains(&expected), "{dialect} {id}: {text}");
            assert_eq!(encoded.replaced, 1, "{dialect} {id}");
        }

        let v4 = shiori4::build_request(&req);
        let text = String::from_utf8_lossy(&v4.bytes);
        let expected = format!("ID: {id}\r\n{pairs}");
        assert!(text.contains(&expected), "SHIORI4 {id}: {text}");
    }
}
