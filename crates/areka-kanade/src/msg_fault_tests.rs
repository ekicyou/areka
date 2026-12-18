//! 失敗の種類への写し（[`ShioriFault::from_failure`]／[`ShioriFault::from_down`]／
//! [`ShioriFault::unknown`]）のテスト。
//!
//! 入口ごとに種類と理由が決まることを固定する。理由は呼出失敗なら `Display` の文言、
//! 死活報告なら受け取った理由そのもの。エラー応答（`ShioriFailure::Shiori`）の腕は
//! 送出点で「返事なし」へ写され、ここへは届かない契約なので判断のテストにしない。

use super::{ShioriDownKind, ShioriFailure, ShioriFault, ShioriFaultKind};

fn fault(kind: ShioriFaultKind, reason: &str) -> ShioriFault {
    ShioriFault {
        kind,
        reason: reason.to_string(),
    }
}

#[test]
fn from_failure_maps_each_reachable_arm_to_its_kind_and_display_reason() {
    let cases = [
        (
            ShioriFailure::Handshake("boom".to_string()),
            fault(
                ShioriFaultKind::ConnectFailed,
                "shiori handshake failure: boom",
            ),
        ),
        (
            ShioriFailure::Timeout("30s".to_string()),
            fault(ShioriFaultKind::Timeout, "shiori request timeout: 30s"),
        ),
        (
            ShioriFailure::Ipc("pipe closed".to_string()),
            fault(
                ShioriFaultKind::Disconnected,
                "shiori ipc failure: pipe closed",
            ),
        ),
        (
            ShioriFailure::Internal("event_id_not_allowed: OnTalk".to_string()),
            fault(
                ShioriFaultKind::Internal,
                "kanade internal violation: event_id_not_allowed: OnTalk",
            ),
        ),
    ];
    for (failure, expected) in cases {
        assert_eq!(ShioriFault::from_failure(&failure), expected, "{failure:?}");
    }
}

/// エラー応答の腕は写しの判断には届かないが、記録に出る文言はほかの腕と同じ語彙で固定する。
#[test]
fn shiori_error_response_display_wording() {
    assert_eq!(
        ShioriFailure::Shiori("400".to_string()).to_string(),
        "shiori error response: 400"
    );
}

/// 状態の番号つきのエラー応答も、番号の無いエラー応答と同じ種類へ写す。
#[test]
fn status_error_response_maps_like_the_plain_error_response() {
    let status = ShioriFailure::Status {
        status: 400,
        detail: "SHIORI error status 400".to_string(),
    };
    assert_eq!(
        ShioriFault::from_failure(&status),
        fault(
            ShioriFaultKind::Internal,
            "shiori error response: SHIORI error status 400"
        ),
    );
    assert_eq!(
        ShioriFault::from_failure(&ShioriFailure::Shiori("x".to_string())).kind,
        ShioriFaultKind::Internal,
    );
}

#[test]
fn from_down_maps_both_kinds_and_keeps_reason_verbatim() {
    assert_eq!(
        ShioriFault::from_down(ShioriDownKind::ConnectFailed, "no helper".to_string()),
        fault(ShioriFaultKind::ConnectFailed, "no helper"),
    );
    assert_eq!(
        ShioriFault::from_down(ShioriDownKind::HelperExited, "exit 3".to_string()),
        fault(ShioriFaultKind::Disconnected, "exit 3"),
    );
}

#[test]
fn unknown_is_kind_unknown_with_fixed_reason() {
    assert_eq!(
        ShioriFault::unknown(),
        fault(ShioriFaultKind::Unknown, "stop cause unknown"),
    );
}
