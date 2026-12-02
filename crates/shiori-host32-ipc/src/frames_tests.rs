use core::time::Duration;

use crate::frames::*;

#[test]
fn load_ack_roundtrip_and_errors() {
    for ack in [
        LoadAck::Failed,
        LoadAck::Legacy,
        LoadAck::V3Compat,
        LoadAck::V4,
    ] {
        assert_eq!(LoadAck::from_frame(&[ack.as_byte()]), Ok(ack));
    }
    assert_eq!(
        LoadAck::from_frame(&[]),
        Err(FrameError::TooShort { need: 1, actual: 0 })
    );
    assert_eq!(LoadAck::from_frame(&[2]), Err(FrameError::UnknownValue(2)));
    assert_eq!(LoadAck::from_frame(&[5]), Err(FrameError::UnknownValue(5)));
}

#[test]
fn load_params_roundtrip_and_odd_lengths_mean_none() {
    assert_eq!(decode_load_params(&encode_load_params(None)), Ok(None));
    for hwnd in [0u32, 1, 0xDEAD_BEEF, u32::MAX] {
        let frame = encode_load_params(Some(hwnd));
        assert_eq!(frame, hwnd.to_le_bytes());
        assert_eq!(decode_load_params(&frame), Ok(Some(hwnd)));
    }
    assert_eq!(decode_load_params(&[1, 2, 3]), Ok(None));
    assert_eq!(decode_load_params(&[1, 2, 3, 4, 5]), Ok(None));
}

#[test]
fn v4_call_roundtrip_and_errors() {
    for method in [V4Method::Request, V4Method::Notify] {
        for text in ["", "GET SHIORI/3.0\r\n\r\n", "日本語\r\n"] {
            let frame = encode_v4_call(method, text);
            assert_eq!(decode_v4_call(&frame), Ok((method, text)));
        }
    }
    assert_eq!(encode_v4_call(V4Method::Notify, "x"), [1, b'x']);
    assert_eq!(
        decode_v4_call(&[]),
        Err(FrameError::TooShort { need: 1, actual: 0 })
    );
    assert_eq!(decode_v4_call(&[2, b'x']), Err(FrameError::UnknownValue(2)));
    assert_eq!(
        decode_v4_call(&[0, 0xFF, 0xFE]),
        Err(FrameError::InvalidUtf8)
    );
}

#[test]
fn v4_reply_roundtrip_keeps_raw_body() {
    for status in [0, 200, -1, i32::MIN, i32::MAX] {
        for body in [&b""[..], b"abc", &[0xFF, 0x00, 0xFE]] {
            let frame = encode_v4_reply(status, body);
            assert_eq!(decode_v4_reply(&frame), Ok((status, body)));
        }
    }
    assert_eq!(encode_v4_reply(1, b"z")[..4], 1i32.to_le_bytes());
    assert_eq!(
        decode_v4_reply(&[1, 2, 3]),
        Err(FrameError::TooShort { need: 4, actual: 3 })
    );
}

#[test]
fn host_query_roundtrip_and_errors() {
    for (seq, deadline, text) in [
        (0u32, 0u64, ""),
        (7, u64::MAX, "GET\r\n"),
        (u32::MAX, 1 << 40, "あ"),
    ] {
        let frame = encode_host_query(seq, deadline, text);
        assert_eq!(decode_host_query(&frame), Ok((seq, deadline, text)));
    }
    let frame = encode_host_query(1, 2, "a");
    assert_eq!(frame[..4], 1u32.to_le_bytes());
    assert_eq!(frame[4..12], 2u64.to_le_bytes());
    assert_eq!(
        decode_host_query(&frame[..11]),
        Err(FrameError::TooShort {
            need: 12,
            actual: 11
        })
    );
    let mut bad = encode_host_query(1, 2, "");
    bad.push(0xFF);
    assert_eq!(decode_host_query(&bad), Err(FrameError::InvalidUtf8));
}

#[test]
fn host_reply_roundtrip_and_errors() {
    for (seq, status, body) in [(0u32, 0i32, ""), (9, 200, "ok"), (u32::MAX, -1, "あ")] {
        let frame = encode_host_reply(seq, status, body);
        assert_eq!(decode_host_reply(&frame), Ok((seq, status, body)));
    }
    assert_eq!(
        decode_host_reply(&[0; 7]),
        Err(FrameError::TooShort { need: 8, actual: 7 })
    );
    let mut bad = encode_host_reply(1, 2, "");
    bad.extend([0xC0, 0x80]);
    assert_eq!(decode_host_reply(&bad), Err(FrameError::InvalidUtf8));
}

#[test]
fn host_log_roundtrip_and_errors() {
    for (level, text) in [(0i32, ""), (3, "log"), (-1, "ログ")] {
        let frame = encode_host_log(level, text);
        assert_eq!(decode_host_log(&frame), Ok((level, text)));
    }
    assert_eq!(
        decode_host_log(&[0; 3]),
        Err(FrameError::TooShort { need: 4, actual: 3 })
    );
    let mut bad = encode_host_log(0, "");
    bad.push(0x80);
    assert_eq!(decode_host_log(&bad), Err(FrameError::InvalidUtf8));
}

#[test]
fn query_deadline_is_before_the_send_limit_by_the_guard() {
    assert_eq!(
        query_deadline(1_000, QUERY_TIMEOUT),
        1_000 + 10_000 - QUERY_GUARD.as_millis() as u64
    );
    assert_eq!(query_deadline(5, Duration::from_millis(50)), 5);
    assert_eq!(query_deadline(u64::MAX - 1, QUERY_TIMEOUT), u64::MAX);
}

#[test]
fn remaining_splits_before_exact_after() {
    assert_eq!(remaining(99, 100), Some(Duration::from_millis(1)));
    assert_eq!(remaining(100, 100), None);
    assert_eq!(remaining(101, 100), None);
    assert_eq!(remaining(0, 10_000), Some(Duration::from_secs(10)));
}
