//! helper のテストの共通の道具。
//!
//! - 成果物の探し方: [`resolve_testdll`]・[`i686_target_base`]。env の指定を先に見て、無ければ
//!   ワークスペースの `target\i686-pc-windows-msvc\{debug,release}` を探す。見つからなければ明確な
//!   panic で落とす（黙って戻って緑を装わない）。
//! - テストの根: [`TestRoot`]。`<ワークスペース>\target\test-roots\areka-shiori-host-<名>-<pid>-<連番>` に作り、
//!   Drop で消す。DLL を読む値（`ShioriByteProxy` など）より**先に**作る（後に消える＝DLL を放した後に消す）。
//!   host のテストの同じ道具は `crates/areka-shiori-client/tests/common/mod.rs`
//!   （クレートをまたいで共有するには新しいクレートが要るので、2 か所に置いて互いを注釈で指す）。
//! - 写し: [`copy_testdll_into_unique_target_dir`]。新しい根へ偽の DLL を `shiori.dll` として写す。

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// ワークスペースのルート（`CARGO_MANIFEST_DIR` = `crates/areka-shiori-host` の 2 つ上）。
fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .map(Path::to_path_buf)
        .unwrap_or(manifest_dir)
}

/// ワークスペースの `target\i686-pc-windows-msvc` ベース。
pub(crate) fn i686_target_base() -> PathBuf {
    workspace_root().join("target").join("i686-pc-windows-msvc")
}

/// testdll の `shiori.dll` を解決する。
/// 優先順: env `AREKA_SHIORI_TESTDLL_DLL` → ワークスペースの i686 の debug／release 成果物。
/// 見つからなければ明確に panic する（黙って飛ばして緑を装わない）。
pub(crate) fn resolve_testdll() -> PathBuf {
    if let Ok(p) = std::env::var("AREKA_SHIORI_TESTDLL_DLL") {
        let path = PathBuf::from(p);
        assert!(
            path.is_file(),
            "AREKA_SHIORI_TESTDLL_DLL={} が実ファイルでない",
            path.display()
        );
        return path;
    }
    let target_root = i686_target_base();
    for profile in ["debug", "release"] {
        let candidate = target_root.join(profile).join("shiori.dll");
        if candidate.is_file() {
            return candidate;
        }
    }
    panic!(
        "testdll shiori.dll not found. まず PowerShell で \
         `cargo build -p areka-shiori-testdll --target i686-pc-windows-msvc` を実行するか、\
         env AREKA_SHIORI_TESTDLL_DLL に絶対パスを設定すること（silent skip 禁止・設計判断 (d)）。\
         探索した base: {}",
        target_root.display()
    );
}

/// テストの根。`<ワークスペース>\target\test-roots\areka-shiori-host-<名>-<pid>-<連番>` に作り、Drop で消す。
///
/// DLL を読む値より先に作ること。後に作った値が先に落ちるので、DLL を放してから根が消える。
pub(crate) struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    pub(crate) fn new(name: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = workspace_root()
            .join("target")
            .join("test-roots")
            .join(format!(
                "areka-shiori-host-{name}-{}-{seq}",
                std::process::id()
            ));
        // 前の走行の残り（同じ pid の再利用）を消してから作る。
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)
            .unwrap_or_else(|e| panic!("テストの根 {} を作れない: {e}", path.display()));
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.path) {
            eprintln!("テストの根 {} を消せない: {e}", self.path.display());
        }
    }
}

/// 新しいテストの根を作り、偽の DLL を `shiori.dll` として写す。
/// 返り値は（根、写した `shiori.dll` の絶対パス）。根は DLL を読む値より先に作られている。
pub(crate) fn copy_testdll_into_unique_target_dir(name: &str) -> (TestRoot, PathBuf) {
    let root = TestRoot::new(name);
    let dll = root.path().join("shiori.dll");
    std::fs::copy(resolve_testdll(), &dll).expect("copy shiori.dll into load_dir");
    (root, dll)
}

/// `shiori_loadu.dll` を読むテスト同士の直列化（記録の env がプロセス全体で 1 つのため。汚染ロックは無視して継続）。
pub(crate) static LOADU_SERIAL: Mutex<()> = Mutex::new(());

/// 2 本目の偽 DLL `shiori_loadu.dll` の所在。env `AREKA_SHIORI_TESTDLL_LOADU_DLL` → i686 の debug／release
/// 成果物 → 無ければ先ビルドの命令を書いて panic（黙って飛ばさない）。
pub(crate) fn resolve_loadu_testdll() -> PathBuf {
    if let Ok(p) = std::env::var("AREKA_SHIORI_TESTDLL_LOADU_DLL") {
        let path = PathBuf::from(p);
        assert!(
            path.is_file(),
            "AREKA_SHIORI_TESTDLL_LOADU_DLL={} が実ファイルでない",
            path.display()
        );
        return path;
    }
    let target_root = i686_target_base();
    for profile in ["debug", "release"] {
        let candidate = target_root.join(profile).join("shiori_loadu.dll");
        if candidate.is_file() {
            return candidate;
        }
    }
    panic!(
        "shiori_loadu.dll が見つからない。まず PowerShell で \
         `cargo build -p areka-shiori-testdll-loadu --target i686-pc-windows-msvc` を実行するか、\
         env AREKA_SHIORI_TESTDLL_LOADU_DLL に絶対パスを設定すること。探索した base: {}",
        target_root.display()
    );
}

/// 新しい根へ試験用の v4 DLL を `file_name` で写す。返り値は（根、写した DLL、末尾に区切りを足した根の文字列）。
pub(crate) fn v4_copy(tag: &str, file_name: &str) -> (TestRoot, PathBuf, String) {
    let root = TestRoot::new(tag);
    let dll = root.path().join(file_name);
    std::fs::copy(shiori_v4::locate_built_dll(), &dll).expect("copy shiori_v4.dll into load_dir");
    let dir = format!("{}\\", root.path().display());
    (root, dll, dir)
}

/// 今の機械の arch で建てた従来の口だけの偽の DLL（`shiori.dll`）。無ければ建て方を書いて panic する。
#[cfg(not(target_arch = "x86"))]
pub(crate) fn native_legacy_testdll() -> PathBuf {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..\\..\\target");
    ["debug", "release"]
        .iter()
        .map(|profile| target.join(profile).join("shiori.dll"))
        .find(|p| p.is_file())
        .unwrap_or_else(|| {
            panic!(
                "shiori.dll for this machine's arch not found under {}. Build it first: \
                 `cargo build -p areka-shiori-testdll`",
                target.display()
            )
        })
}
