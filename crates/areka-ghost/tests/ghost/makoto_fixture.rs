//! makoto_fixture.rs — 試験用の MAKOTO の DLL を置いたゴーストと、本物の補助のプロセスでの起動（テスト支援）。
//!
//! SHIORI は偽物で、上限は引数で渡す。i686 の成果物が無ければ、建て方を書いて panic する。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use areka_ghost::{
    Admission, BootHooks, BootShell, GhostBootOptions, GhostRuntime, MakotoLimits, MakotoSide,
    MakotoWiring, ShioriWiring, SystemVarWiring, TalkGate, TickerMode, boot_with_hooks,
};
use areka_kanade::{BootOrigin, ShioriBackend};
use areka_parsers::charset::DefaultEncoding;
use areka_shiori_client::ExitKind;
use areka_shiori_client::helper_select::HelperSet;
use areka_talk::{StartTalk, TalkId};
use temp_path_kit::TempPath;

use crate::common::test_system_vars;
use crate::shiori4_fixture::{I686_TRIPLE, explicit_target_output};
use crate::spine_e2e_test::{BOUND, boot_script_with, write_ghost_fixture_with};

/// 正常な DLL では尽きない上限。
pub const AMPLE: MakotoLimits = MakotoLimits {
    request_timeout: BOUND,
    teardown_grace: BOUND,
    unload_limit: BOUND,
};

/// i686 で建てた試験用の MAKOTO の DLL。
pub fn i686_makoto_dll() -> PathBuf {
    explicit_target_output(I686_TRIPLE, "areka-shiori-makoto-testdll", "makoto.dll")
}

/// 両側に DLL を置けるゴースト。descript の `charset` は両側とも UTF-8。
pub struct MakotoGhost {
    temp: TempPath,
    helper_exe: PathBuf,
}

impl MakotoGhost {
    /// `extra_descript`（各行 `\n` 終わり）は ghost の descript.txt に足す行。
    pub fn new(name: &str, extra_descript: &str) -> Self {
        let temp = write_ghost_fixture_with(name, "MakotoShell", extra_descript);
        // このテストのプロセスだけを見分けるため、ほかと分け合わない写しから起こす。
        let helper_exe = temp.child("areka-shiori-host.exe");
        copy(
            &explicit_target_output(I686_TRIPLE, "areka-shiori-host", "areka-shiori-host.exe"),
            &helper_exe,
        );
        Self { temp, helper_exe }
    }

    /// その側の DLL を置くフォルダ。
    pub fn dir(&self, side: MakotoSide) -> PathBuf {
        self.temp.path().join(side.as_str()).join("master")
    }

    /// 建てた DLL を `name` で置き、隣に試験用の DLL の設定ファイルを書く。
    pub fn place(&self, side: MakotoSide, built: &Path, name: &str, settings: &str) -> &Self {
        let dll = self.dir(side).join(name);
        copy(built, &dll);
        std::fs::write(dll.with_extension("testcfg"), settings).expect("write the settings");
        self
    }

    /// 起動の挨拶に `greeting` を返す偽の SHIORI で、呼んだスレッドから起こす。
    ///
    /// DLL のスレッドの記録は、このスレッドで開いた `log_capture_kit::capture` の窓に入る。
    pub fn boot(&self, greeting: &str, limits: MakotoLimits) -> BootedGhost {
        let (shiori, _) = boot_script_with(greeting)
            .notify("OnClose", Ok(()))
            .unload(Ok(ExitKind::Clean))
            .build();
        let (scripts_tx, scripts) = channel();
        let options = GhostBootOptions {
            strict_judges: None,
            ghost_root: self.temp.path().to_path_buf(),
            default_encoding: DefaultEncoding::Utf8,
            shiori: ShioriWiring::Custom(Box::new(move || {
                Ok(Box::new(shiori) as Box<dyn ShioriBackend>)
            })),
            parallel_sinks: Vec::new(),
            sinks: Vec::new(),
            system_vars: SystemVarWiring::Custom(test_system_vars()),
            app_profile_dir: None,
            ticker: TickerMode::Disabled,
        };
        let runtime = boot_with_hooks(
            options,
            None,
            BootOrigin::Plain,
            BootShell::default(),
            None,
            None,
            BootHooks {
                gate: Some(Box::new(ScriptGate(scripts_tx))),
                makoto: MakotoWiring::Helpers {
                    helpers: HelperSet::explicit(Some(self.helper_exe.clone()), None, None),
                    limits,
                },
            },
        )
        .expect("the ghost boots");
        BootedGhost { runtime, scripts }
    }

    /// このゴーストの補助のプロセスが 1 つでも動いているか。動いている exe は、書き込み用に開けない。
    pub fn helper_is_running(&self) -> bool {
        const ERROR_SHARING_VIOLATION: i32 = 32;
        match std::fs::OpenOptions::new()
            .write(true)
            .open(&self.helper_exe)
        {
            Ok(_) => false,
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => true,
            Err(e) => panic!("{}: {e}", self.helper_exe.display()),
        }
    }
}

/// 起こしたゴースト。
pub struct BootedGhost {
    pub runtime: GhostRuntime,
    scripts: Receiver<String>,
}

impl BootedGhost {
    /// 鎖を通って再生へ届いた、次の台本を待つ。
    pub fn next_script(&self) -> String {
        self.scripts
            .recv_timeout(BOUND)
            .expect("a script reaches the playback")
    }
}

/// 再生へ届いた台本を知らせる門。
struct ScriptGate(Sender<String>);

impl TalkGate for ScriptGate {
    fn admit(&self, start: &StartTalk) -> Admission {
        let _ = self.0.send(start.script.clone());
        Admission::Pass
    }

    fn ended(&self, _talk_id: TalkId) {}
}

fn copy(from: &Path, to: &Path) {
    std::fs::copy(from, to)
        .unwrap_or_else(|e| panic!("{} -> {}: {e}", from.display(), to.display()));
}
