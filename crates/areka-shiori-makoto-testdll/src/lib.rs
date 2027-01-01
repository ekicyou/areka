//! 試験用の MAKOTO/2.0 の DLL（出力名 `makoto.dll`）。受けた台詞をそのまま返す。
//!
//! HGLOBAL の所有は SHIORI の DLL と同じで、入力はこの DLL が解放し、応答は呼び手が解放する。

#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
use bindings::{GlobalAlloc, GlobalFree, HGLOBAL};

const GMEM_FIXED: u32 = 0;

/// 要求のバイト列から応答のバイト列を作る。
fn respond(request: &[u8]) -> Vec<u8> {
    let mut lines = request
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line));
    let is_execute = lines.next() == Some(b"EXECUTE MAKOTO/2.0".as_slice());
    let headers: Vec<&[u8]> = lines.take_while(|line| !line.is_empty()).collect();
    let value = |name: &[u8]| headers.iter().find_map(|line| line.strip_prefix(name));
    match (is_execute, value(b"String: "), value(b"Charset: ")) {
        (true, Some(script), Some(charset)) => [
            b"MAKOTO/2.0 200 OK\r\nCharset: ".as_slice(),
            charset,
            b"\r\nString: ",
            script,
            b"\r\n\r\n",
        ]
        .concat(),
        _ => b"MAKOTO/2.0 400 Bad Request\r\n\r\n".to_vec(),
    }
}

/// MAKOTO の load: 受けた HGLOBAL を解放して `true` を返す。
///
/// # Safety
/// `hdir` は呼び手が `GlobalAlloc(GMEM_FIXED)` した有効なハンドルで、所有はここへ移る。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(hdir: HGLOBAL, _len: usize) -> bool {
    // SAFETY: 呼び手の契約により hdir は有効で、所有はこの DLL にある。
    unsafe {
        GlobalFree(hdir);
    }
    true
}

/// MAKOTO の unload: 常に `true`。
///
/// # Safety
/// 引数を取らない flat-C の書き出し口。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unload() -> bool {
    true
}

/// MAKOTO の request: 入力を解放し、新しく確保した応答を返す。
///
/// # Safety
/// `len` は null か有効な入出力ポインタ。`req` は `GlobalAlloc(GMEM_FIXED)` した
/// `*len` バイト以上のハンドルか null で、所有はここへ移る。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn request(req: HGLOBAL, len: *mut usize) -> HGLOBAL {
    // SAFETY: len は null でなければ有効（呼び手の契約）。
    let in_len = unsafe { len.as_ref() }.copied().unwrap_or(0);
    let response = if req.is_null() {
        respond(&[])
    } else {
        // SAFETY: req は in_len バイト以上の有効な領域（GMEM_FIXED ゆえハンドル＝先頭）。
        let response = respond(unsafe { std::slice::from_raw_parts(req as *const u8, in_len) });
        // SAFETY: 所有はこの DLL にあり、上の借用はもう使わない。
        unsafe {
            GlobalFree(req);
        }
        response
    };

    // SAFETY: GlobalAlloc は失敗すると null を返す（下で分ける）。
    let handle = unsafe { GlobalAlloc(GMEM_FIXED, response.len() + 1) };
    let mut out_len = 0;
    if !handle.is_null() {
        // SAFETY: handle は response.len()+1 バイトの確保済みの領域。
        unsafe {
            let dst = handle as *mut u8;
            std::ptr::copy_nonoverlapping(response.as_ptr(), dst, response.len());
            *dst.add(response.len()) = 0;
        }
        out_len = response.len();
    }
    // SAFETY: len は null でなければ有効（呼び手の契約）。
    if let Some(len) = unsafe { len.as_mut() } {
        *len = out_len;
    }
    handle
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
