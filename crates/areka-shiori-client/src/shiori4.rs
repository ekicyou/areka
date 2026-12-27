//! SHIORI4 の要求の組み立てと応答の読み（v4 の線の形）。

use crate::error::ShioriError;
use crate::shiori3::{self, EncodedRequest, HeaderFields, Method, ParsedResponse, ShioriRequest};
use areka_shiori_host_ipc::frames::{V4Method, decode_v4_reply, encode_v4_call};

/// v4 の要求の枠（呼び方 1 バイト＋ヘッダ部分）を組む。開始行・`Charset`・終わりの空行は持たない。
#[must_use]
pub fn build_request(req: &ShioriRequest<'_>) -> EncodedRequest {
    let method = match req.method {
        Method::Get => V4Method::Request,
        Method::Notify => V4Method::Notify,
    };
    let mut headers = String::new();
    shiori3::push_header_lines(&mut headers, req);
    EncodedRequest {
        bytes: encode_v4_call(method, &headers),
        replaced: 0,
    }
}

/// v4 の応答の枠（状態＋本文）を読む。
///
/// # Errors
/// 枠が短い・状態が `u16` に入らない・本文が UTF-8 でない → [`ShioriError::Parse`]、
/// 状態が負 → [`ShioriError::Abi`]。
pub fn parse_response(frame: &[u8]) -> Result<ParsedResponse, ShioriError> {
    let (status, body) = decode_v4_reply(frame).map_err(|_| ShioriError::Parse)?;
    if status < 0 {
        return Err(ShioriError::Abi { status });
    }
    let status = u16::try_from(status).map_err(|_| ShioriError::Parse)?;
    let text = core::str::from_utf8(body).map_err(|_| ShioriError::Parse)?;
    let HeaderFields {
        value,
        error_level,
        error_description,
        security_level,
        pass_thru,
    } = shiori3::read_header_fields(text.split("\r\n").flat_map(|l| l.split('\n')), "Value");
    Ok(ParsedResponse {
        status,
        value,
        error_level,
        error_description,
        charset_header: None,
        decode_had_errors: false,
        security_level,
        pass_thru,
    })
}

#[cfg(test)]
#[path = "shiori4_tests.rs"]
mod tests;
