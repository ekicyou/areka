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

fn settings(text: &str) -> Settings {
    Settings::parse(text).unwrap()
}

/// Shift_JIS で「表」（`95 5C`）を送る要求。
const SJIS_REQUEST: &[u8] =
    b"EXECUTE MAKOTO/2.0\r\nString: \\0\x95\x5c\r\nCharset: Shift_JIS\r\n\r\n";
const UTF8_REQUEST: &[u8] =
    b"EXECUTE MAKOTO/2.0\r\nString: \\0\xe8\xa1\xa8\r\nCharset: UTF-8\r\n\r\n";

#[test]
fn append_adds_the_word_in_the_charset_of_the_request() {
    assert_eq!(
        respond(&settings("append=語"), SJIS_REQUEST),
        b"MAKOTO/2.0 200 OK\r\nCharset: Shift_JIS\r\nString: \\0\x95\x5c\x8c\xea\r\n\r\n"
    );
    assert_eq!(
        respond(&settings("append=語"), UTF8_REQUEST),
        b"MAKOTO/2.0 200 OK\r\nCharset: UTF-8\r\nString: \\0\xe8\xa1\xa8\xe8\xaa\x9e\r\n\r\n"
    );
}

#[test]
fn reply_charset_reencodes_the_script_and_names_itself() {
    assert_eq!(
        respond(&settings("reply_charset=Shift_JIS"), UTF8_REQUEST),
        b"MAKOTO/2.0 200 OK\r\nCharset: Shift_JIS\r\nString: \\0\x95\x5c\r\n\r\n"
    );
    assert_eq!(
        respond(&settings("reply_charset=UTF-8"), SJIS_REQUEST),
        b"MAKOTO/2.0 200 OK\r\nCharset: UTF-8\r\nString: \\0\xe8\xa1\xa8\r\n\r\n"
    );
    assert_eq!(
        respond(
            &settings("reply_charset=Shift_JIS\nappend=語"),
            UTF8_REQUEST
        ),
        b"MAKOTO/2.0 200 OK\r\nCharset: Shift_JIS\r\nString: \\0\x95\x5c\x8c\xea\r\n\r\n"
    );
}

#[test]
fn a_script_that_cannot_be_converted_gets_400() {
    for (text, request) in [
        // Shift_JIS に無い字。
        ("append=😀", SJIS_REQUEST),
        (
            "append=a",
            b"EXECUTE MAKOTO/2.0\r\nString: \xff\r\nCharset: UTF-8\r\n\r\n",
        ),
        (
            "append=a",
            b"EXECUTE MAKOTO/2.0\r\nString: a\r\nCharset: nothing\r\n\r\n",
        ),
    ] {
        assert_eq!(respond(&settings(text), request), BAD_REQUEST, "{text}");
    }
}

#[test]
fn status_answers_with_the_number_and_no_string() {
    for (text, expected) in [
        ("status=204", "MAKOTO/2.0 204 No Content\r\n\r\n"),
        ("status=500", "MAKOTO/2.0 500 Internal Server Error\r\n\r\n"),
        ("status=311", "MAKOTO/2.0 311 Test Status\r\n\r\n"),
        ("status=204\nappend=a", "MAKOTO/2.0 204 No Content\r\n\r\n"),
    ] {
        assert_eq!(
            respond(&settings(text), UTF8_REQUEST),
            expected.as_bytes(),
            "{text}"
        );
    }
    assert_eq!(respond(&settings("status=204"), b"broken"), BAD_REQUEST);
}

#[test]
fn load_and_unload_succeed_without_a_settings_file() {
    let dir = b"C:\\";
    // SAFETY: GlobalAlloc の null は下の assert で落とす。
    let hdir = unsafe { GlobalAlloc(GMEM_FIXED, dir.len()) };
    assert!(!hdir.is_null());
    // SAFETY: hdir は dir.len() バイトの確保済みの領域で、所有は load へ移る。
    unsafe {
        std::ptr::copy_nonoverlapping(dir.as_ptr(), hdir as *mut u8, dir.len());
        assert!(load(hdir, dir.len()));
    }
    // SAFETY: 引数を取らない書き出し口。
    assert!(unsafe { unload() });
}

/// `target/` の下の空のフォルダ。
fn work_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/makoto-testdll-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_settings_file_decides_whether_load_succeeds() {
    let dir = work_dir("load");
    let file = dir.join("makoto.testcfg");
    let open = || Loaded::open(&file, b"C:\\".to_vec());

    assert_eq!(open().unwrap().settings, Settings::default());
    std::fs::write(&file, "append=語\n").unwrap();
    assert_eq!(open().unwrap().settings, settings("append=語"));
    for broken in [&b"load=fail"[..], b"apend=a", b"append=\x95\x5c"] {
        std::fs::write(&file, broken).unwrap();
        assert!(open().is_err(), "{broken:?}");
    }
}

#[test]
fn a_mark_writes_the_received_path_into_the_received_folder() {
    let dir = work_dir("mark");
    let received = dir.to_str().unwrap().as_bytes().to_vec();
    let file = dir.join("makoto.testcfg");
    std::fs::write(&file, "unload_mark=down.txt").unwrap();

    let loaded = Loaded::open(&file, received.clone()).unwrap();
    assert!(!dir.join("down.txt").exists());
    loaded.write_mark(None).unwrap();
    assert!(!dir.join("down.txt").exists());
    loaded
        .write_mark(loaded.settings.unload_mark.as_deref())
        .unwrap();
    assert_eq!(std::fs::read(dir.join("down.txt")).unwrap(), received);
}
