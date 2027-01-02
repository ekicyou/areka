//! 試験用の MAKOTO/2.0 の DLL（出力名 `makoto.dll`）。働きは DLL の隣の設定ファイルで選ぶ。
//!
//! 設定ファイルは `<DLL の幹>.testcfg`（UTF-8・1 行に 1 つ）で、無ければ受けた台詞をそのまま 200 で返す。
//! 読めない行があれば `load` が偽を返し、理由を標準エラーへ書く。
//!
//! - `append=<語>`: 台詞の末尾に語を足す。
//! - `reply_charset=<名前>`: 応答をその文字コードで書き、`Charset` に名乗る。
//! - `status=<番号>`: その番号で答える（`String` なし）。
//! - `load=fail`: `load` が偽を返す。
//! - `hang=request`・`hang=unload`: 戻らない。
//! - `exit=request`: `request` の途中でプロセスを終わらせる。
//! - `request_mark=<ファイル名>`: `request` を受けたとき、`load` が受け取ったフォルダにその名前のファイルを書く。
//!   `hang=request` か `exit=request` があれば、書いてから止まるか終わる。
//! - `unload_mark=<ファイル名>`: `unload` で、`load` が受け取ったフォルダにその名前のファイルを書く。
//!   `hang=unload` があれば、書いてから止まる。
//!
//! 印のファイルの中身は、`load` が受け取ったパスのバイト列のまま。
//!
//! HGLOBAL の所有は SHIORI の DLL と同じで、入力はこの DLL が解放し、応答は呼び手が解放する。

use std::borrow::Cow;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use encoding_rs::Encoding;
use windows_core::{PCWSTR, PWSTR};

mod config;
use config::Settings;

#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
use bindings::{
    CP_ACP, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW, GlobalAlloc, GlobalFree, HGLOBAL, HMODULE,
    MultiByteToWideChar,
};

const GMEM_FIXED: u32 = 0;

static LOADED: Mutex<Option<Loaded>> = Mutex::new(None);

/// `load` から `unload` まで持つ値。
struct Loaded {
    settings: Settings,
    /// `load` が受け取ったパスのバイト列。
    received: Vec<u8>,
    dir: PathBuf,
}

impl Loaded {
    /// 設定ファイルと受け取ったパスを読む。`load` が偽を返すべきときはエラー。
    fn open(settings_file: &Path, received: Vec<u8>) -> Result<Self, String> {
        let text = match std::fs::read_to_string(settings_file) {
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            read => read.map_err(|e| format!("{}: {e}", settings_file.display()))?,
        };
        let settings = Settings::parse(&text)?;
        if settings.load_fail.is_some() {
            return Err("load=fail".into());
        }
        let dir = ansi_path(&received).ok_or("unreadable load path")?;
        Ok(Self {
            settings,
            received,
            dir,
        })
    }

    /// `name` があれば、受け取ったフォルダに印のファイルを書く。
    fn write_mark(&self, name: Option<&str>) -> std::io::Result<()> {
        match name {
            Some(name) => std::fs::write(self.dir.join(name), &self.received),
            None => Ok(()),
        }
    }
}

/// `load` が受け取る既定のコードページのパスを読む。空か変換できなければ `None`。
fn ansi_path(bytes: &[u8]) -> Option<PathBuf> {
    // 1 バイトが UTF-16 の 2 単位以上になるコードページは無い。
    let mut wide = vec![0u16; bytes.len()];
    let len = i32::try_from(bytes.len()).ok()?;
    // SAFETY: 入力と出力は、どちらも len 要素の有効な置き場。
    let n = unsafe {
        MultiByteToWideChar(
            CP_ACP as u32,
            0,
            bytes.as_ptr().cast(),
            len,
            PWSTR(wide.as_mut_ptr()),
            len,
        )
    };
    (n > 0).then(|| OsString::from_wide(&wide[..n as usize]).into())
}

/// いま走っているこのモジュールのファイルのパス。
fn own_module_path() -> Option<PathBuf> {
    let mut module: HMODULE = std::ptr::null_mut();
    // SAFETY: アドレスはこのモジュールの中の関数。module は有効な出力先。参照数を変えない旗で得た
    // モジュールは FreeLibrary へ渡さない（この関数が走る間、このモジュールは読まれたまま）。
    unsafe {
        GetModuleHandleExW(
            (GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT)
                as u32,
            PCWSTR(load as *const u16),
            &mut module,
        )
    }
    .as_bool()
    .then_some(())?;
    let mut buf = vec![0u16; 32_768];
    // SAFETY: module は上で得た読まれたままのモジュール。buf は書き込み可能な置き場。
    let n =
        unsafe { GetModuleFileNameW(module, PWSTR(buf.as_mut_ptr()), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len()).then(|| OsString::from_wide(&buf[..n]).into())
}

/// 要求のバイト列から応答のバイト列を作る。要求が読めないか、台詞を変換できなければ 400。
fn respond(settings: &Settings, request: &[u8]) -> Vec<u8> {
    let Some((script, charset)) = parse_request(request) else {
        return status_line(400);
    };
    if let Some(status) = settings.status {
        return status_line(status);
    }
    match convert(settings, script, charset) {
        Some((script, charset)) => [
            b"MAKOTO/2.0 200 OK\r\nCharset: ".as_slice(),
            charset,
            b"\r\nString: ",
            &script,
            b"\r\n\r\n",
        ]
        .concat(),
        None => status_line(400),
    }
}

/// 要求の `String` と `Charset` の値。
fn parse_request(request: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut lines = request
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line));
    let is_execute = lines.next() == Some(b"EXECUTE MAKOTO/2.0".as_slice());
    let headers: Vec<&[u8]> = lines.take_while(|line| !line.is_empty()).collect();
    let value = |name: &[u8]| headers.iter().find_map(|line| line.strip_prefix(name));
    is_execute
        .then(|| value(b"String: ").zip(value(b"Charset: ")))
        .flatten()
}

fn status_line(status: u16) -> Vec<u8> {
    let phrase = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        500 => "Internal Server Error",
        _ => "Test Status",
    };
    format!("MAKOTO/2.0 {status} {phrase}\r\n\r\n").into_bytes()
}

/// 返す台詞と、名乗る文字コードの名前。読めないか書けない字があれば `None`。
fn convert<'a>(
    settings: &'a Settings,
    script: &'a [u8],
    charset: &'a [u8],
) -> Option<(Cow<'a, [u8]>, &'a [u8])> {
    if settings.append.is_none() && settings.reply_charset.is_none() {
        return Some((script.into(), charset));
    }
    let from = Encoding::for_label(charset)?;
    let (name, to) = match &settings.reply_charset {
        Some((name, to)) => (name.as_bytes(), *to),
        None => (charset, from),
    };
    let mut text = from
        .decode_without_bom_handling_and_without_replacement(script)?
        .into_owned();
    text.push_str(settings.append.as_deref().unwrap_or_default());
    let (bytes, _, unmappable) = to.encode(&text);
    (!unmappable).then(|| (bytes.into_owned().into(), name))
}

/// 受けた HGLOBAL の中身を写し取り、ハンドルを解放する。null なら空。
///
/// # Safety
/// `handle` は null か、`GlobalAlloc(GMEM_FIXED)` した `len` バイト以上のハンドルで、所有はここへ移る。
unsafe fn take_global(handle: HGLOBAL, len: usize) -> Vec<u8> {
    if handle.is_null() {
        return Vec::new();
    }
    // SAFETY: handle は len バイト以上の有効な領域（GMEM_FIXED ゆえハンドル＝先頭）。
    let bytes = unsafe { std::slice::from_raw_parts(handle as *const u8, len) }.to_vec();
    // SAFETY: 所有はこの DLL にあり、上の借用はもう使わない。
    unsafe {
        GlobalFree(handle);
    }
    bytes
}

/// 呼び手がプロセスを終わらせるまで、CPU を使わずに止まる。
fn hang() -> ! {
    loop {
        std::thread::park();
    }
}

/// MAKOTO の load: 受けた HGLOBAL を解放し、設定ファイルを読めれば `true` を返す。
///
/// # Safety
/// `hdir` は呼び手が `GlobalAlloc(GMEM_FIXED)` した `len` バイト以上のハンドルか null で、
/// 所有はここへ移る。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(hdir: HGLOBAL, len: usize) -> bool {
    // SAFETY: 呼び手の契約をそのまま渡す。
    let received = unsafe { take_global(hdir, len) };
    let opened = own_module_path()
        .ok_or_else(|| "own module path not found".to_string())
        .and_then(|dll| Loaded::open(&dll.with_extension("testcfg"), received));
    match opened {
        Ok(loaded) => {
            *LOADED.lock().unwrap() = Some(loaded);
            true
        }
        Err(reason) => {
            eprintln!("makoto testdll: load failed: {reason}");
            false
        }
    }
}

/// MAKOTO の unload: 降ろした印を書く。印を書けなければ `false`。
///
/// # Safety
/// 引数を取らない flat-C の書き出し口。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unload() -> bool {
    let loaded = LOADED.lock().unwrap().take();
    let Some(loaded) = loaded else { return true };
    let marked = loaded.write_mark(loaded.settings.unload_mark.as_deref());
    if let Err(e) = &marked {
        eprintln!("makoto testdll: unload_mark failed: {e}");
    }
    if loaded.settings.hang_unload.is_some() {
        hang();
    }
    marked.is_ok()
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
    // SAFETY: 呼び手の契約をそのまま渡す。
    let input = unsafe { take_global(req, in_len) };
    let settings = LOADED
        .lock()
        .unwrap()
        .as_ref()
        .map(|loaded| {
            if let Err(e) = loaded.write_mark(loaded.settings.request_mark.as_deref()) {
                eprintln!("makoto testdll: request_mark failed: {e}");
            }
            loaded.settings.clone()
        })
        .unwrap_or_default();
    if settings.hang_request.is_some() {
        hang();
    }
    if settings.exit_request.is_some() {
        std::process::exit(1);
    }
    let response = respond(&settings, &input);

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
