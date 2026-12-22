//! 試験用の v4 SHIORI の DLL（`shiori4::Ghost` で作り、`shiori_get_api` を自分で書き出す）。
//!
//! 働きはイベント名で分かれ、知らないイベントは 204。DLL 自身のファイル名の幹で切り替わる:
//! `_v3` で終われば `shiori_get_api(4)` は NULL（v3 互換モードだけ）、`_loadfail` で終われば v4 の
//! load が失敗し、`_v3_loadfail` で終われば v4 の表が無いうえに v3 の load も失敗する。状態は全部 [`TestGhost`] の値に持つので、同じプロセスで幾つでも読める。

use std::path::Path;

use shiori4::protocol::{HEADER_VALUE, HeaderWriter, Headers, getproperty_request};
use shiori4::{
    Adapter, Ghost, SHIORI_204_NO_CONTENT, SHIORI_500_INTERNAL_SERVER_ERROR, SHIORI_ABI_VERSION,
    SHIORI_ABI_VERSION_3, SHIORI_LOG_ERROR, SHIORI_LOG_INFO, ShioriApi, ShioriHostHandle,
    ShioriResponse, ShioriStatus,
};

#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
mod bindings;
mod locate;
pub use locate::locate_built_dll;

/// 出力される DLL のファイル名。
pub const DLL_FILE_NAME: &str = "shiori_v4.dll";

/// `OnBoot`・`OnFirstBoot` が返す挨拶の台本。
pub const GREETING: &str = r"\0\s[0]shiori_v4 hello\e";
/// `OnClose` が返す終わりの台本。
pub const FAREWELL: &str = r"\0\s[0]shiori_v4 bye\-";

/// DLL のファイル名の幹による切り替え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameSwitch {
    Plain,
    V3Only,
    LoadFail,
    V3LoadFail,
}

impl NameSwitch {
    /// ファイル名の幹（拡張子を除いた名前）から切り替えを決める。大文字と小文字は区別しない。
    pub fn of(stem: &str) -> Self {
        let stem = stem.to_ascii_lowercase();
        if stem.ends_with("_v3") {
            Self::V3Only
        } else if stem.ends_with("_v3_loadfail") {
            Self::V3LoadFail
        } else if stem.ends_with("_loadfail") {
            Self::LoadFail
        } else {
            Self::Plain
        }
    }

    /// `shiori_get_api(4)` に表を返すか。
    pub fn offers_v4(self) -> bool {
        !matches!(self, Self::V3Only | Self::V3LoadFail)
    }
}

/// いま走っているこのモジュールのファイル名の幹による切り替え。引けなければ [`NameSwitch::Plain`]。
fn own_switch() -> NameSwitch {
    own_module_path()
        .as_deref()
        .and_then(Path::file_stem)
        .map_or(NameSwitch::Plain, |s| NameSwitch::of(&s.to_string_lossy()))
}

/// 同じ DLL を名前を変えて幾つも読むので、名前でなくこのモジュールの中の関数のアドレスから引く。
fn own_module_path() -> Option<std::path::PathBuf> {
    use crate::bindings::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        GetModuleFileNameW, GetModuleHandleExW, HMODULE,
    };
    use std::os::windows::ffi::OsStringExt;
    use windows_core::{PCWSTR, PWSTR};

    let mut module: HMODULE = std::ptr::null_mut();
    // SAFETY: アドレスはこのモジュールの中の関数。module は有効な出力先。参照数を変えない旗で得た
    // モジュールは FreeLibrary へ渡さない（この関数が走る間、このモジュールは読まれたまま）。
    unsafe {
        GetModuleHandleExW(
            (GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT)
                as u32,
            PCWSTR(shiori_get_api as *const u16),
            &mut module,
        )
    }
    .as_bool()
    .then_some(())?;
    let mut buf = vec![0u16; 32_768];
    // SAFETY: module は上で得た読まれたままのモジュール。buf は書き込み可能な置き場。
    let n =
        unsafe { GetModuleFileNameW(module, PWSTR(buf.as_mut_ptr()), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    Some(std::ffi::OsString::from_wide(&buf[..n]).into())
}

/// v4 の表と v3 の表を返す書き出しの口。幹が `_v3`・`_v3_loadfail` で終わる DLL は v4 の表を返さない。
#[unsafe(no_mangle)]
pub extern "C" fn shiori_get_api(requested: u32) -> *const ShioriApi {
    static API_V4: ShioriApi = ShioriApi::new::<Adapter<TestGhost>, { SHIORI_ABI_VERSION }>();
    static API_V3: ShioriApi = ShioriApi::new::<Adapter<TestGhost>, { SHIORI_ABI_VERSION_3 }>();
    match requested {
        SHIORI_ABI_VERSION if own_switch().offers_v4() => &API_V4,
        SHIORI_ABI_VERSION_3 => &API_V3,
        _ => std::ptr::null(),
    }
}

/// `OnTestQuery` の `Value`: 状態と本文を空白でつなぎ、本文の CR・LF は `\r`・`\n` の 2 文字にする。
pub fn query_value(status: ShioriStatus, body: &[u8]) -> String {
    let body = String::from_utf8_lossy(body)
        .replace('\r', r"\r")
        .replace('\n', r"\n");
    format!("{status} {body}")
}

/// 試験用の v4 SHIORI の本体。v3 互換モードでは host が無い。
pub struct TestGhost {
    host: Option<ShioriHostHandle>,
    dir: String,
}

fn value(v: &str) -> ShioriResponse {
    HeaderWriter::new().push(HEADER_VALUE, v).into_response()
}

impl Ghost for TestGhost {
    fn load(host: Option<ShioriHostHandle>, dir: &str) -> Result<Self, ShioriStatus> {
        if own_switch() == NameSwitch::V3LoadFail {
            return Err(SHIORI_500_INTERNAL_SERVER_ERROR);
        }
        if let Some(h) = &host {
            if own_switch() == NameSwitch::LoadFail {
                h.log(
                    SHIORI_LOG_ERROR,
                    "shiori_v4: load refused by file name (_loadfail)",
                );
                return Err(SHIORI_500_INTERNAL_SERVER_ERROR);
            }
            let asked = match h.request_str(&getproperty_request("currentghost.name")) {
                Ok(r) => r.status.to_string(),
                Err(e) => format!("abi error {e}"),
            };
            h.log(
                SHIORI_LOG_INFO,
                &format!("shiori_v4: loaded dir={dir} load-query={asked}"),
            );
        }
        Ok(Self {
            host,
            dir: dir.to_owned(),
        })
    }

    fn request(&mut self, req: &str) -> ShioriResponse {
        let h = Headers::parse(req);
        let r0 = h.reference(0).unwrap_or("");
        let raw = (0..)
            .map_while(|n| h.reference(n))
            .collect::<Vec<_>>()
            .join("\r\n");
        match (h.id().unwrap_or(""), &self.host) {
            ("OnBoot" | "OnFirstBoot", _) => value(GREETING),
            ("OnClose", _) => value(FAREWELL),
            ("OnTestDir", _) => value(&self.dir),
            ("OnTestBadUtf8", _) => ShioriResponse::ok(&b"Value: \xff\xfe\r\n"[..]),
            ("OnTestPanic", _) => panic!("shiori_v4: OnTestPanic"),
            ("OnTestQuery", Some(host)) => match host.request_str(&raw) {
                Ok(r) => value(&query_value(r.status, r.body.as_slice())),
                Err(e) => value(&format!("abi error {e}")),
            },
            ("OnTestPost", Some(host)) => {
                host.poster().post_str(&raw);
                ShioriResponse::no_content()
            }
            ("OnTestPostFromThread", Some(host)) => {
                let poster = host.poster();
                let msg = r0.to_owned();
                std::thread::spawn(move || {
                    let st = poster.post_str(&msg);
                    poster.log(
                        SHIORI_LOG_INFO,
                        &format!("shiori_v4: posted from thread status={st}"),
                    );
                });
                ShioriResponse::no_content()
            }
            ("OnTestLog", Some(host)) => {
                host.log(SHIORI_LOG_INFO, r0);
                ShioriResponse::no_content()
            }
            ("OnHostComplete", Some(host)) => {
                let copied = h
                    .iter()
                    .map(|(k, v)| format!("{k}: {v}"))
                    .collect::<Vec<_>>()
                    .join(" | ");
                host.log(
                    SHIORI_LOG_INFO,
                    &format!("shiori_v4: host complete {copied}"),
                );
                ShioriResponse::no_content()
            }
            _ => ShioriResponse::no_content(),
        }
    }

    fn notify(&mut self, req: &str) -> ShioriStatus {
        if let Some(host) = &self.host {
            let id = Headers::parse(req).id().unwrap_or("").to_owned();
            host.log(
                SHIORI_LOG_INFO,
                &format!("shiori_v4: notify {id} dir={}", self.dir),
            );
        }
        SHIORI_204_NO_CONTENT
    }
}

impl Drop for TestGhost {
    fn drop(&mut self) {
        if let Some(h) = &self.host {
            h.log(SHIORI_LOG_INFO, "shiori_v4: unload");
        }
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
