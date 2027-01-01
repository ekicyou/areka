//! 記憶の置き場から作る、見張り（ミューテックス）と受け口（パイプ）の名前。

use std::path::{Path, PathBuf};

use areka_user_data::{fold_case, resolved};

/// 綴りの違いを揃えたパス（在らない所も扱う）。
pub fn settle(path: &Path) -> PathBuf {
    // `resolved` は在る所にだけ末尾の区切りを付ける。部品から組み直すと外れ、ドライブの根は保たれる。
    resolved(path).components().collect()
}

/// 見張りと受け口の名前。
pub(crate) struct GuardNames {
    pub mutex: String,
    pub pipe: String,
}

/// [`settle`] の答えから名前を作る。版の違う areka が互いを見つけるので、作り方は変えない。
pub(crate) fn guard_names(sid: &str, session_id: u32, settled: &Path) -> GuardNames {
    let place = fold_case(settled.as_os_str());
    let hash = fnv1a_64(format!("{sid}\n{place}").as_bytes());
    GuardNames {
        mutex: format!(r"Local\areka-boot-guard-{hash:016x}"),
        pipe: format!(r"\\.\pipe\areka-boot-request-{session_id}-{hash:016x}"),
    }
}

/// FNV-1a 64 bit。標準のハッシュは版をまたいで同じ値を約束しないので使わない。
fn fnv1a_64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
#[path = "name_tests.rs"]
mod tests;
