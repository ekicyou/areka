//! com ドメインテスト共通ヘルパー

use std::path::PathBuf;
use std::ptr::null_mut;

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, RPC_E_CHANGED_MODE};

/// テストアセットディレクトリのパスを取得
pub fn test_asset_path(filename: &str) -> PathBuf {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    PathBuf::from(manifest_dir)
        .join("tests")
        .join("assets")
        .join(filename)
}

/// COM をスレッド単位で初期化して `f` を実行するヘルパー
/// （`tests/com.rs` と `tests/widget.rs` が同じファイルを読む）
/// 初期化に失敗したら落とす。別の型の apartment に入っているスレッド（`RPC_E_CHANGED_MODE`）は
/// そのまま使い、入っていない apartment を `CoUninitialize` で壊さない。
pub fn with_com_initialized<T, F: FnOnce() -> T>(f: F) -> T {
    // SAFETY: 予約の引数は null、旗は定数。
    let hr = unsafe { CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32) };
    let entered = hr.is_ok();
    assert!(
        entered || hr == RPC_E_CHANGED_MODE,
        "CoInitializeEx が失敗した: {hr:?}"
    );
    let result = f();
    if entered {
        // SAFETY: 上の CoInitializeEx が入れた apartment を 1 回だけ抜ける。
        unsafe { CoUninitialize() };
    }
    result
}
