//! 読んだ口ごとの SHIORI を 1 つの型で持つエンジン。

use std::ffi::c_void;
use std::path::Path;

use areka_shiori_host_ipc::HELPER_DEBUG_PREFIX;
use areka_shiori_host_ipc::frames::{LoadAck, V4Method, decode_v4_call, encode_v4_reply};
use shiori4_host::libloading::{self, os::windows::Library as WinLibrary};
use shiori4_host::{EntryKind, FromLibraryError, GhostRuntime, LoadError, V3Runtime};

use crate::bindings::HMODULE;
use crate::discover::{self, FailReason, Step, Tried};
use crate::log::helper_log;
use crate::relay_host::RelayHost;
use crate::shiori_proxy::{ProxyError, ShioriByteProxy};
use crate::window::REQUEST_ERROR_RESPONSE;

/// 読み込みの失敗。
// 中身は失敗の 1 行の `{e:?}` でだけ読む。rustc は derive した `Debug` を読み手に数えない。
#[allow(dead_code)]
#[derive(Debug)]
pub enum EngineLoadError {
    Open(ProxyError),
    Discover(FailReason),
    Legacy(ProxyError),
}

/// 読んだ口ごとの SHIORI（`!Send`・helper の窓のスレッドだけが触る）。
pub enum ShioriEngine {
    V4(GhostRuntime<RelayHost>),
    V3(V3Runtime),
    Legacy(ShioriByteProxy),
}

fn wrap(module: HMODULE) -> libloading::Library {
    // SAFETY: `module` は `ShioriByteProxy::open` が返した有効な取っ手で、所有ごと包む（以後は Library が放す）。
    unsafe { WinLibrary::from_raw(module as isize) }.into()
}

fn into_module(lib: libloading::Library) -> HMODULE {
    crate::handle_from_raw(WinLibrary::from(lib).into_raw() as *mut c_void)
}

fn tried(e: &LoadError) -> Tried {
    match e {
        LoadError::NotShiori4 => Tried::NotShiori4,
        LoadError::Unsupported(_) => Tried::Unsupported,
        LoadError::InvalidPath => Tried::InvalidPath,
        LoadError::Library(_) | LoadError::LoadFailed => Tried::LoadFailed,
    }
}

/// 上流の失敗を印つきの行に書いて `reasons` にも控え、次の一手とライブラリ（返ったときだけ）を返す。
fn next(
    what: &str,
    e: FromLibraryError,
    decide: fn(Tried, &[EntryKind]) -> Step,
    allowed: &[EntryKind],
    reasons: &mut Vec<String>,
) -> (Step, Option<libloading::Library>) {
    let (error, lib) = e.into_parts();
    let reason = match &error {
        // 上流の文は「許された口が無い」で、この後に従来の口を試すここでは事実と合わない。
        LoadError::NotShiori4 => "shiori_get_api の書き出しが無い".to_string(),
        other => other.to_string(),
    };
    let line = format!("[helper] {what} で読めない: {reason}");
    // この先の口の読み込みで落ちても理由が残るよう、結果を待たずに書く。
    helper_log(&format!("{HELPER_DEBUG_PREFIX}{line}"));
    reasons.push(line);
    (decide(tried(&error), allowed), lib)
}

/// どの口でも読めなかったときに、控えた理由を印なしで書き直す。最後の失敗は `Discover` だけここで書く
/// （ほかは呼び手が書く）。
fn report_unreadable(reasons: &[String], error: &EngineLoadError) {
    for line in reasons {
        helper_log(line);
    }
    if let EngineLoadError::Discover(reason) = error {
        helper_log(&format!("[helper] SHIORI を読めない: {reason:?}"));
    }
}

impl ShioriEngine {
    /// DLL を 1 回だけ開き、発見の順（v4 → v3 → 従来の口）で読む。成功なら読んだ口の ack も返す。
    pub fn load(
        dll_path: &Path,
        load_dir: &Path,
        relay: RelayHost,
    ) -> Result<(Self, LoadAck), EngineLoadError> {
        let mut reasons = Vec::new();
        Self::probe(dll_path, load_dir, relay, &mut reasons)
            .inspect_err(|e| report_unreadable(&reasons, e))
    }

    fn probe(
        dll_path: &Path,
        load_dir: &Path,
        relay: RelayHost,
        reasons: &mut Vec<String>,
    ) -> Result<(Self, LoadAck), EngineLoadError> {
        let allowed = discover::allowed_entries(cfg!(target_arch = "x86"));
        let lib = wrap(ShioriByteProxy::open(dll_path).map_err(EngineLoadError::Open)?);

        let (step, lib) = match GhostRuntime::from_library(lib, load_dir, relay) {
            Ok(rt) => return Ok((Self::V4(rt), LoadAck::V4)),
            Err(e) => next("v4", e, discover::after_v4, allowed, reasons),
        };
        let (step, lib) = match (step, lib) {
            (Step::TryV3, Some(lib)) => match V3Runtime::from_library(lib, load_dir) {
                Ok(rt) => return Ok((Self::V3(rt), LoadAck::V3Compat)),
                Err(e) => next("v3", e, discover::after_v3, allowed, reasons),
            },
            other => other,
        };
        let lib = match (step, lib) {
            (Step::TryLegacy, Some(lib)) => lib,
            (Step::Fail(reason), _) => return Err(EngineLoadError::Discover(reason)),
            _ => return Err(EngineLoadError::Discover(FailReason::LoadFailed)),
        };
        // SAFETY: 書き出しの有無を見るだけで、呼ばない。
        let has = |sym: &[u8]| unsafe { lib.get::<unsafe extern "C" fn()>(sym) }.is_ok();
        discover::legacy_entry(has(b"loadu\0"), has(b"load\0"), allowed)
            .map_err(EngineLoadError::Discover)?;
        ShioriByteProxy::from_module(into_module(lib), load_dir)
            .map(|proxy| (Self::Legacy(proxy), LoadAck::Legacy))
            .map_err(EngineLoadError::Legacy)
    }

    /// REQUEST の中身 1 つを回し、RESPONSE の中身を返す（失敗も応答の形にして返す）。
    pub fn request(&mut self, payload: &[u8]) -> Vec<u8> {
        match self {
            Self::V4(rt) => {
                let (method, headers) = match decode_v4_call(payload) {
                    Ok(call) => call,
                    Err(e) => {
                        helper_log(&format!(
                            "[helper] v4 の呼び出しの枠が壊れている（500）: {e:?}"
                        ));
                        return encode_v4_reply(500, &[]);
                    }
                };
                let result = match method {
                    V4Method::Request => rt
                        .request(headers)
                        .map(|res| encode_v4_reply(res.status, res.body.as_slice())),
                    V4Method::Notify => rt.notify(headers).map(|st| encode_v4_reply(st, &[])),
                };
                result.unwrap_or_else(|st| {
                    helper_log(&format!(
                        "[helper] v4 の SHIORI が ABI のエラーを返した: {st}"
                    ));
                    encode_v4_reply(st, &[])
                })
            }
            Self::V3(rt) => {
                let Ok(text) = std::str::from_utf8(payload) else {
                    helper_log("[helper] v3 互換モードへの要求が UTF-8 でない（500）");
                    return REQUEST_ERROR_RESPONSE.to_vec();
                };
                rt.request(text)
                    .map(String::into_bytes)
                    .unwrap_or_else(|st| {
                        helper_log(&format!(
                            "[helper] v3 互換モードの SHIORI がエラーを返した（500）: {st}"
                        ));
                        REQUEST_ERROR_RESPONSE.to_vec()
                    })
            }
            Self::Legacy(proxy) => proxy.request(payload).unwrap_or_else(|e| {
                helper_log(&format!(
                    "[helper] REQUEST 駆動失敗（観測・500 返送）: {e:?}"
                ));
                REQUEST_ERROR_RESPONSE.to_vec()
            }),
        }
    }

    /// 受け付け済みの post を `RelayHost::on_post` へ流す（V4 だけ）。
    pub fn pump(&mut self) {
        if let Self::V4(rt) = self {
            rt.pump();
        }
    }

    /// SHIORI がパニックした後か。
    pub fn is_poisoned(&self) -> bool {
        match self {
            Self::V4(rt) => rt.is_poisoned(),
            Self::V3(rt) => rt.is_poisoned(),
            Self::Legacy(_) => false,
        }
    }

    /// unload してライブラリを外す。
    pub fn close(self) {
        if let Self::Legacy(proxy) = self
            && let Err(e) = proxy.close()
        {
            helper_log(&format!("[helper] SHIORI の後始末に失敗: {e:?}"));
        }
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
