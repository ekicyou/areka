//! shiori4_fixture.rs — 試験用の v4 DLL を置いたゴーストと、明示のターゲットで建てた helper の置き場（テスト支援）。
//!
//! helper は `target/<triple>/{debug,release}/areka-shiori-host.exe`（cargo の出力）を
//! `HelperSet::explicit` で直に指す。`areka.exe` の隣の写しは使わない。無ければ建て方を書いて panic する。

use std::path::{Path, PathBuf};

use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::{self, ShioriMount};
use areka_shiori_client::helper_select::{HelperArch, HelperSet};
use temp_path_kit::TempPath;

pub const I686_TRIPLE: &str = "i686-pc-windows-msvc";

#[cfg(target_arch = "x86_64")]
pub const HOST_TRIPLE: &str = "x86_64-pc-windows-msvc";
#[cfg(target_arch = "aarch64")]
pub const HOST_TRIPLE: &str = "aarch64-pc-windows-msvc";

/// 今の機械の arch の DLL の接尾辞（`shiori_v4.<suffix>.dll`）。
#[cfg(target_arch = "x86_64")]
pub const HOST_SUFFIX: &str = "x64";
#[cfg(target_arch = "aarch64")]
pub const HOST_SUFFIX: &str = "arm64";

/// 接尾辞なしの DLL の名前（descript.txt の `shiori` の値）。
pub const PLAIN_DLL: &str = shiori_v4::DLL_FILE_NAME;

/// 今の機械の arch の接尾辞つきの DLL の名前。
pub fn suffixed_dll() -> String {
    PLAIN_DLL.replace(".dll", &format!(".{HOST_SUFFIX}.dll"))
}

fn workspace_target() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("crates/areka-ghost の 2 つ上がワークスペースの根")
        .join("target")
}

/// 明示のターゲットで建てた `package` の成果物 `file` の場所。無ければ建て方を書いて panic する。
pub fn explicit_target_output(triple: &str, package: &str, file: &str) -> PathBuf {
    let base = workspace_target().join(triple);
    ["debug", "release"]
        .iter()
        .map(|profile| base.join(profile).join(file))
        .find(|p| p.is_file())
        .unwrap_or_else(|| {
            panic!(
                "{file} が {}\\{{debug,release}} に無い。先に建てること: cargo build -p {package} --target {triple}",
                base.display()
            )
        })
}

/// x86 と今の機械の arch の helper を指す置き場。
pub fn helpers() -> HelperSet {
    let x86 = explicit_target_output(I686_TRIPLE, "areka-shiori-host", "areka-shiori-host.exe");
    let host = explicit_target_output(HOST_TRIPLE, "areka-shiori-host", "areka-shiori-host.exe");
    if cfg!(target_arch = "aarch64") {
        HelperSet::explicit(Some(x86), None, Some(host))
    } else {
        HelperSet::explicit(Some(x86), Some(host), None)
    }
}

/// i686 で建てた試験用の v4 DLL。
pub fn i686_v4_dll() -> PathBuf {
    explicit_target_output(I686_TRIPLE, "areka-shiori-testdll-v4", PLAIN_DLL)
}

/// 今の機械の arch で建てた試験用の v4 DLL。
pub fn host_v4_dll() -> PathBuf {
    shiori_v4::locate_built_dll()
}

/// `ghost/master` に試験用の v4 DLL を置く最小のゴースト（`shiori,shiori_v4.dll`）。
pub struct V4Ghost {
    temp: TempPath,
}

impl V4Ghost {
    /// `extra_descript`（各行 `\n` 終わり）は ghost の descript.txt に足す行。
    pub fn new(label: &str, extra_descript: &str) -> Self {
        let temp = TempPath::new(label);
        let master = temp.path().join("ghost").join("master");
        std::fs::create_dir_all(&master).expect("create ghost/master");
        std::fs::write(
            master.join("descript.txt"),
            format!(
                "charset,UTF-8\nname,Shiori4E2E\n{extra_descript}shiori,{PLAIN_DLL}\nseriko.defaultsurfacedirectoryname,master\n"
            ),
        )
        .expect("write ghost descript.txt");
        let shell = temp.path().join("shell").join("master");
        std::fs::create_dir_all(&shell).expect("create shell/master");
        std::fs::write(
            shell.join("descript.txt"),
            "charset,UTF-8\nname,Shiori4E2EShell\n",
        )
        .expect("write shell descript.txt");
        Self { temp }
    }

    pub fn root(&self) -> &Path {
        self.temp.path()
    }

    pub fn master(&self) -> PathBuf {
        self.root().join("ghost").join("master")
    }

    /// 建てた DLL を `ghost/master/<name>` に置く（ハードリンク優先・できなければ写す）。
    pub fn place_dll(&self, built: &Path, name: &str) -> &Self {
        let to = self.master().join(name);
        if std::fs::hard_link(built, &to).is_err() {
            std::fs::copy(built, &to)
                .unwrap_or_else(|e| panic!("{} -> {} に失敗: {e}", built.display(), to.display()));
        }
        self
    }

    /// `ghost/master/<name>` に `bytes` を書く（壊れた候補）。
    pub fn place_bytes(&self, name: &str, bytes: &[u8]) -> &Self {
        std::fs::write(self.master().join(name), bytes).expect("write candidate bytes");
        self
    }

    /// [`helpers`] の helper を本番の名前で 1 つのフォルダへ並べ、そのフォルダを返す（`HelperSet::in_dir` 用）。
    pub fn helper_dir(&self) -> PathBuf {
        let dir = self.root().join("helpers");
        std::fs::create_dir_all(&dir).expect("create helpers");
        let set = helpers();
        for arch in [HelperArch::X86, HelperArch::X64, HelperArch::Arm64] {
            if let Some(built) = set.path_for(arch) {
                let to = dir.join(HelperSet::file_name(arch));
                std::fs::copy(built, &to).unwrap_or_else(|e| {
                    panic!("{} -> {} に失敗: {e}", built.display(), to.display())
                });
            }
        }
        dir
    }

    /// 本番と同じマウント解決を通した `shiori` の部分。
    pub fn shiori_mount(&self) -> ShioriMount {
        package::resolve_with_shell(self.root(), DefaultEncoding::Utf8, None)
            .expect("組んだゴーストはマウント解決を通る")
            .shiori
    }
}
