//! 実ソケットのテスト: `params` がオブジェクトでない要求への受け口の答え。
//!
//! 5 つの版の話し方で送る。旧式の 4 版は `MCP-Protocol-Version` を付け、`2026-07-28` は
//! `Mcp-Method` も付ける（`params` がオブジェクトでないので `_meta` は入れられない）。
//! 差の一覧（`doc/ssp-mcp/transport-diff-areka.md`）に写す値は各 assert に具体の値で固定する。
//! 測った版は rmcp 3.12.1。

use std::net::SocketAddr;

use serde_json::{Value, json};

use super::server_protocol_tests::{SUPPORTED_VERSIONS, speak};
use crate::ToolRegistry;
use crate::testkit::{MCP_V1, RPC_ACCEPT, Response, STATELESS, post_rpc, serve};

/// rmcp が読めない本文（JSON として読めた 1 件の形でないとき）に返す `-32600` の文。
const RMCP_UNRECOGNIZED: &str = "Invalid request: unrecognized JSON-RPC message";
const SCALAR_MESSAGE: &str = "Invalid Request: params must be an array or an object";
const ARRAY_MESSAGE: &str = "Invalid params: params must be an object";

/// 本文 `body` を版 `version` の話し方で送る（`method` は `2026-07-28` の `Mcp-Method` に使う）。
fn send(addr: SocketAddr, version: &str, method: &str, body: &str) -> Response {
    let mut headers = vec![("MCP-Protocol-Version", version)];
    if version == STATELESS {
        headers.push(("Mcp-Method", method));
    }
    post_rpc(addr, &headers, body)
}

fn request(id: &Value, method: &str, params: &Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string()
}

/// 数・文字列・真偽値は `-32600`、配列は `-32602` の、要求の `id`
/// （数・文字列）を付けた 1 件（`application/json`）。知らない名前のメソッドでも同じ。
/// HTTP の状態は旧式の 4 版が 200、`2026-07-28` は `-32600` が 200・`-32602` が 400。
/// 答えた後に同じサーバへ送る `tools/list` はいつもどおり通る。
#[test]
fn non_object_params_answer_with_the_id_in_every_version() {
    let (_server, addr) = serve(ToolRegistry::default());
    let cases = [
        (json!(7), -32600, SCALAR_MESSAGE),
        (json!(1.5), -32600, SCALAR_MESSAGE),
        (json!("x"), -32600, SCALAR_MESSAGE),
        (json!(true), -32600, SCALAR_MESSAGE),
        (json!(false), -32600, SCALAR_MESSAGE),
        (json!([1]), -32602, ARRAY_MESSAGE),
        (json!([]), -32602, ARRAY_MESSAGE),
    ];
    let mut n = 0u64;
    for version in SUPPORTED_VERSIONS {
        for method in ["tools/list", "no/such"] {
            for (params, code, message) in &cases {
                n += 1;
                let id = if n.is_multiple_of(2) {
                    json!(n)
                } else {
                    json!(format!("s{n}"))
                };
                let response = send(addr, version, method, &request(&id, method, params));
                let expected_status = if version == STATELESS && *code == -32602 {
                    400
                } else {
                    200
                };
                let at = format!("{version} {method} {params}");
                assert_eq!(response.status, expected_status, "{at}: {response:?}");
                assert_eq!(
                    response.header("content-type"),
                    Some("application/json"),
                    "{at}"
                );
                assert_eq!(
                    response.json(),
                    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
                    "{at}"
                );
                let next = speak(addr, version, n, "tools/list", None);
                assert_eq!(next.status, 200, "{at}: {next:?}");
                assert_eq!(next.json()["result"]["tools"], json!([]), "{at}: {next:?}");
            }
        }
    }
}

/// `Content-Type` に `charset` が付いても同じ表の答え（rmcp の 415 の平文にしない）。
#[test]
fn a_charset_in_the_content_type_keeps_the_shape_answer() {
    let (_server, addr) = serve(ToolRegistry::default());
    let response = crate::testkit::request(
        addr,
        "POST",
        MCP_V1,
        &[
            ("Content-Type", "application/json; charset=utf-8"),
            ("Accept", RPC_ACCEPT),
        ],
        request(&json!(1), "tools/list", &json!([1])).as_bytes(),
    );
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(
        response.json(),
        json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32602, "message": ARRAY_MESSAGE } }),
    );
}

/// 当たらないものは rmcp の答えのまま: 通知・`id` が `null` の要求・JSON でない本文は rmcp の
/// `id` の無い 400 の JSON-RPC のエラー、`params` が `null` の要求は rmcp の答え（旧式は成功・
/// `2026-07-28` は `_meta` の欠落の 400・`-32602`）。
#[test]
fn requests_outside_the_shape_keep_current_answers_in_every_version() {
    let (_server, addr) = serve(ToolRegistry::default());
    for version in SUPPORTED_VERSIONS {
        let refused = [
            (
                "tools/list",
                json!({ "jsonrpc": "2.0", "method": "tools/list", "params": 7 }).to_string(),
                -32600,
                RMCP_UNRECOGNIZED,
            ),
            (
                "notifications/initialized",
                json!({ "jsonrpc": "2.0", "method": "notifications/initialized", "params": [1] })
                    .to_string(),
                -32600,
                RMCP_UNRECOGNIZED,
            ),
            (
                "tools/list",
                request(&Value::Null, "tools/list", &json!(7)),
                -32600,
                RMCP_UNRECOGNIZED,
            ),
            (
                "ping",
                "{".to_owned(),
                -32700,
                "Parse error: EOF while parsing an object at line 1 column 1",
            ),
        ];
        for (method, body, code, message) in refused {
            let response = send(addr, version, method, &body);
            assert_eq!(response.status, 400, "{version} {body}: {response:?}");
            assert_eq!(
                response.header("content-type"),
                Some("application/json"),
                "{version} {body}"
            );
            assert_eq!(
                response.json(),
                json!({ "jsonrpc": "2.0", "error": { "code": code, "message": message } }),
                "{version} {body}"
            );
        }
        let response = send(
            addr,
            version,
            "tools/list",
            &request(&json!(1), "tools/list", &Value::Null),
        );
        if version == STATELESS {
            assert_eq!(response.status, 400, "{response:?}");
            assert_eq!(response.json()["error"]["code"], -32602, "{response:?}");
        } else {
            assert_eq!(response.status, 200, "{version}: {response:?}");
            assert_eq!(response.json()["result"]["tools"], json!([]), "{version}");
        }
    }
}

/// rmcp が読める要求は rmcp の答えのまま（`tools/list` は成功、知らない名前は `-32601`）。
#[test]
fn rmcp_readable_requests_keep_rmcp_answers_in_every_version() {
    let (_server, addr) = serve(ToolRegistry::default());
    for version in SUPPORTED_VERSIONS {
        let list = speak(addr, version, 1, "tools/list", Some(json!({})));
        assert_eq!(list.status, 200, "{version}: {list:?}");
        assert_eq!(list.json()["result"]["tools"], json!([]), "{version}");
        let unknown = speak(addr, version, 2, "no/such", Some(json!({})));
        let expected_status = if version == STATELESS { 404 } else { 200 };
        assert_eq!(unknown.status, expected_status, "{version}: {unknown:?}");
        assert_eq!(
            unknown.json()["error"],
            json!({ "code": -32601, "message": "no/such" }),
            "{version}"
        );
    }
}

/// 状態の写し（`shape_error_status`）が rmcp とずれていない: 同じ版・同じメソッドで
/// rmcp 自身が返す `-32602`（`2026-07-28` は `params: null` の `_meta` の欠落、旧式は未登録の名前の
/// `tools/call`）と、areka の配列の `params` への `-32602` が同じ HTTP の状態。
/// rmcp の版を上げて対応が変わればここが赤になる。
#[test]
fn invalid_params_status_matches_rmcp_own_in_every_version() {
    let (_server, addr) = serve(ToolRegistry::default());
    for version in SUPPORTED_VERSIONS {
        let rmcp_own = if version == STATELESS {
            send(
                addr,
                version,
                "tools/list",
                &request(&json!(1), "tools/list", &Value::Null),
            )
        } else {
            speak(
                addr,
                version,
                1,
                "tools/call",
                Some(json!({ "name": "no_such_tool", "arguments": {} })),
            )
        };
        assert_eq!(
            rmcp_own.json()["error"]["code"],
            -32602,
            "{version}: {rmcp_own:?}"
        );
        let areka = send(
            addr,
            version,
            "tools/list",
            &request(&json!(2), "tools/list", &json!([1])),
        );
        assert_eq!(
            areka.json()["error"]["code"],
            -32602,
            "{version}: {areka:?}"
        );
        assert_eq!(areka.status, rmcp_own.status, "{version}");
    }
}
