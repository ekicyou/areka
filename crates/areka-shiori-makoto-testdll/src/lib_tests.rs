use super::*;

const BAD_REQUEST: &[u8] = b"MAKOTO/2.0 400 Bad Request\r\n\r\n";

/// `request` を呼び手と同じ形（入力を確保して渡し、応答を読んで解放する）で呼ぶ。
fn roundtrip(input: &[u8]) -> Vec<u8> {
    // SAFETY: GlobalAlloc の null は下の assert で落とす。
    let hreq = unsafe { GlobalAlloc(GMEM_FIXED, input.len()) };
    assert!(!hreq.is_null());
    // SAFETY: hreq は input.len() バイトの確保済みの領域。
    unsafe { std::ptr::copy_nonoverlapping(input.as_ptr(), hreq as *mut u8, input.len()) };
    let mut len = input.len();
    // SAFETY: hreq は len バイトの入力、&mut len は有効な入出力ポインタ。
    let hresp = unsafe { request(hreq, &mut len) };
    assert!(!hresp.is_null());
    // SAFETY: hresp は len バイトの応答。
    let response = unsafe { std::slice::from_raw_parts(hresp as *const u8, len) }.to_vec();
    // SAFETY: 応答の所有は呼び手（ここ）にある。
    unsafe {
        GlobalFree(hresp);
    }
    response
}

#[test]
fn execute_echoes_the_script_with_200() {
    let response = roundtrip(
        b"EXECUTE MAKOTO/2.0\r\nSender: areka\r\nString: \\0\\s[0]a: b\\e\r\nCharset: UTF-8\r\n\r\n",
    );
    assert_eq!(
        response,
        b"MAKOTO/2.0 200 OK\r\nCharset: UTF-8\r\nString: \\0\\s[0]a: b\\e\r\n\r\n"
    );
}

#[test]
fn script_bytes_and_leading_spaces_are_kept() {
    // Shift_JIS の「表」（2 バイト目が 0x5C）と、区切りの後の 2 つ目の空白。
    let response =
        roundtrip(b"EXECUTE MAKOTO/2.0\r\nString:  \x95\x5c \r\nCharset: Shift_JIS\r\n\r\n");
    assert_eq!(
        response,
        b"MAKOTO/2.0 200 OK\r\nCharset: Shift_JIS\r\nString:  \x95\x5c \r\n\r\n"
    );
}

#[test]
fn a_request_that_is_not_makoto_execute_gets_400() {
    for input in [
        &b"GET SHIORI/3.0\r\nString: a\r\nCharset: UTF-8\r\n\r\n"[..],
        &b"EXECUTE MAKOTO/2.0\r\nCharset: UTF-8\r\n\r\n"[..],
        &b"EXECUTE MAKOTO/2.0\r\n\r\nString: a\r\nCharset: UTF-8\r\n"[..],
    ] {
        assert_eq!(roundtrip(input), BAD_REQUEST, "{input:?}");
    }
}

#[test]
fn load_and_unload_succeed() {
    // SAFETY: GlobalAlloc した 1 バイトを渡し、所有は load へ移る。
    assert!(unsafe { load(GlobalAlloc(GMEM_FIXED, 1), 1) });
    // SAFETY: 引数を取らない書き出し口。
    assert!(unsafe { unload() });
}
