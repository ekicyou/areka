//! ゴーストの起動で MAKOTO の鎖を組み、翻訳の差し込み口へつなぐ所のテスト（偽の SHIORI と偽の MAKOTO）。

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use areka_shiori_client::{ExitKind, HelperStatus, RequestError, ShutdownError};
use areka_talk::{StartTalk, TalkId};
use dola::time::testing::at_ms;
use temp_path_kit::TempPath;

use super::*;
use crate::makoto_test_support::{FakeCall, FakeDll, appending, plan};
use crate::makoto_wiring::{MakotoLimits, MakotoSide, MakotoWiring};
use crate::talk_gate::{Admission, TalkGate};
use crate::test_log_capture::{capture_events, label_of};
use crate::test_support::{fake_options, run_bounded, shutdown_bounded, write_ghost};

const WAIT: Duration = Duration::from_secs(20);
const GREETING: &str = r"\0hello\e";

const LIMITS: MakotoLimits = MakotoLimits {
    request_timeout: WAIT,
    teardown_grace: WAIT,
    unload_limit: WAIT,
};

/// 起動の挨拶にだけ台本を返し、受けたイベントの ID を知らせる偽の SHIORI。
struct GreetingShiori(Sender<String>);

impl ShioriBackend for GreetingShiori {
    fn get(
        &mut self,
        id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        let _ = self.0.send(id.to_owned());
        Ok(matches!(id, "OnBoot" | "OnFirstBoot").then(|| GREETING.to_owned()))
    }

    fn notify(
        &mut self,
        id: &str,
        _references: &[String],
        _status: Option<&str>,
    ) -> Result<(), RequestError> {
        let _ = self.0.send(id.to_owned());
        Ok(())
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }

    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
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

/// 両側に `makoto.dll` という名前の、DLL でないファイルを置いたゴースト。
fn ghost_with_bogus_dlls(tag: &str) -> TempPath {
    let temp = TempPath::new(tag);
    write_ghost(temp.path());
    for side in ["ghost", "shell"] {
        let dll = temp.path().join(side).join("master").join("makoto.dll");
        std::fs::write(dll, "not a DLL").expect("write makoto.dll");
    }
    temp
}

struct Booted {
    runtime: GhostRuntime,
    /// SHIORI は、これが落ちるまで読み込みを終えない。
    shiori_held: Sender<()>,
    events: Receiver<String>,
    scripts: Receiver<String>,
    temp: TempPath,
}

impl Booted {
    /// [`Self::on_this_thread`] が戻らなければ、テストを失敗させる。
    fn new(tag: &'static str, makoto: MakotoWiring) -> Self {
        run_bounded("boot", WAIT, move || Self::on_this_thread(tag, makoto))
    }

    /// [`ghost_with_bogus_dlls`] を、呼んだスレッドで起こす。
    fn on_this_thread(tag: &str, makoto: MakotoWiring) -> Self {
        let temp = ghost_with_bogus_dlls(tag);
        let (shiori_held, held) = channel::<()>();
        let (events_tx, events) = channel();
        let (scripts_tx, scripts) = channel();
        let options = GhostBootOptions {
            shiori: ShioriWiring::Custom(Box::new(move || {
                let _ = held.recv();
                Ok(Box::new(GreetingShiori(events_tx)) as Box<dyn ShioriBackend>)
            })),
            ..fake_options(temp.path().to_path_buf())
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
                makoto,
            },
        )
        .expect("boots");
        Self {
            runtime,
            shiori_held,
            events,
            scripts,
            temp,
        }
    }

    /// SHIORI の読み込みを終わらせ、再生へ届いた挨拶を返す。
    fn greeting(&mut self) -> String {
        self.release_shiori();
        self.scripts.recv_timeout(WAIT).expect("the ghost greets")
    }

    fn release_shiori(&mut self) {
        self.shiori_held = channel().0;
    }

    /// 終わらせ、SHIORI が受けた残りのイベントの ID を返す。
    fn shut_down(self) -> Vec<String> {
        shutdown_bounded(self.runtime);
        drop(self.temp);
        self.events.try_iter().collect()
    }
}

/// 渡した DLL 1 本をゴースト側へ入れる結線。
fn with(dll: &FakeDll) -> MakotoWiring {
    MakotoWiring::Custom {
        plans: vec![plan(MakotoSide::Ghost, 1, dll.connector())],
        limits: LIMITS,
    }
}

/// `run` の間に DLL の読み込みの失敗を記録した側を、名前の順に返す。
///
/// 記録を捕る窓は、`run` を走らせるスレッドで開く。引き継ぐのは、そこから起こした DLL のスレッドだけ。
fn sides_failing_to_load(run: impl FnOnce() + Send + 'static) -> Vec<String> {
    let events = run_bounded("boot and unload", WAIT, move || capture_events(run));
    let mut sides: Vec<_> = events
        .iter()
        .filter(|e| label_of(e, "event").as_deref() == Some("makoto_load_failed"))
        .map(|e| label_of(e, "side").expect("has the side"))
        .collect();
    sides.sort();
    sides
}

/// 全部の DLL のスレッドが記録し終えるのを待つ。終わらなければ [`sides_failing_to_load`] の上限が先に来る。
fn unload_all(runtime: &GhostRuntime) {
    runtime.makoto().start_unload();
    runtime.makoto().wait_unloaded(Instant::now() + WAIT * 10);
}

#[test]
fn boot_returns_while_a_dll_is_loading_and_the_greeting_is_still_translated() {
    let dll = appending("A");
    dll.hang_at(FakeCall::Load);

    let mut ghost = Booted::new("runtime-makoto-slow-load", with(&dll));
    dll.wait_hanging();
    ghost.release_shiori();
    dll.release();

    assert_eq!(ghost.greeting(), format!("{GREETING}A"));
    ghost.shut_down();
    dll.wait_called(FakeCall::Unload);
}

#[test]
fn both_sides_are_chained_ghost_first() {
    let (ghost_dll, shell_dll) = (appending("G"), appending("S"));
    let mut ghost = Booted::new(
        "runtime-makoto-both-sides",
        MakotoWiring::Custom {
            plans: vec![
                plan(MakotoSide::Shell, 2, shell_dll.connector()),
                plan(MakotoSide::Ghost, 1, ghost_dll.connector()),
            ],
            limits: LIMITS,
        },
    );

    assert_eq!(ghost.greeting(), format!("{GREETING}GS"));
    assert_eq!(ghost.runtime.makoto().limits(), LIMITS);
    ghost.shut_down();
}

#[test]
fn two_ghosts_keep_separate_chains() {
    let (dll_a, dll_b) = (appending("A"), appending("B"));
    let mut a = Booted::new("runtime-makoto-two-a", with(&dll_a));
    let mut b = Booted::new("runtime-makoto-two-b", with(&dll_b));

    assert_eq!(a.greeting(), format!("{GREETING}A"));
    assert_eq!(b.greeting(), format!("{GREETING}B"));

    a.shut_down();
    dll_a.wait_called(FakeCall::Unload);
    assert_eq!(b.runtime.makoto().translate("x", "OnTest"), "xB");
    assert_eq!(dll_b.count(FakeCall::Unload), 0);
    b.shut_down();
}

#[test]
fn a_dll_that_fails_to_load_leaves_the_greeting_and_shiori_alone() {
    let dll = appending("A");
    dll.fail_at(FakeCall::Load);
    let mut ghost = Booted::new("runtime-makoto-load-fails", with(&dll));

    assert_eq!(ghost.greeting(), GREETING);
    assert_eq!(dll.count(FakeCall::Load), 1);
    assert!(ghost.shut_down().contains(&"OnClose".to_owned()));
}

#[test]
fn a_fake_shiori_boots_with_no_dll() {
    let failed = sides_failing_to_load(|| {
        let mut ghost = Booted::on_this_thread("runtime-makoto-none", MakotoWiring::default());
        assert_eq!(ghost.greeting(), GREETING);
        assert!(!ghost.runtime.makoto().discard_backlog());
        unload_all(&ghost.runtime);
        ghost.shut_down();
    });
    assert!(failed.is_empty(), "{failed:?}");
}

/// DLL でないファイルは補助の exe より先に断られるので、プロセスは起きない。
#[test]
fn the_entry_without_hooks_loads_the_dlls_of_both_sides_when_shiori_uses_helpers() {
    let failed = sides_failing_to_load(|| {
        let temp = ghost_with_bogus_dlls("runtime-makoto-production");
        let helper_dir = temp.path().join("no-helpers");
        std::fs::create_dir(&helper_dir).expect("create the helper folder");
        let options = GhostBootOptions {
            shiori: ShioriWiring::Helper { helper_dir },
            ..fake_options(temp.path().to_path_buf())
        };
        let runtime = boot_with_gate(
            options,
            None,
            BootOrigin::Plain,
            BootShell::default(),
            None,
            None,
            None,
        )
        .expect("boots");
        unload_all(&runtime);
        shutdown_bounded(runtime);
    });
    assert_eq!(failed, ["ghost", "shell"]);
}

#[test]
fn a_chain_booted_with_no_dll_still_serves_the_same_seams() {
    let dll = appending("A");
    dll.hang_at(FakeCall::Exchange);
    let mut ghost = Booted::new("runtime-makoto-filled-later", MakotoWiring::default());
    let plans = vec![plan(MakotoSide::Ghost, 1, dll.connector())];
    let _ = ghost.runtime.makoto().swap(MakotoSide::Ghost, plans);
    ghost.release_shiori();

    // 挨拶の翻訳が止まっている間に刻みを溜め、片付けに入る。
    dll.wait_hanging();
    for hour in 1..=3 {
        let now = at_ms(hour * 60 * 60 * 1000);
        let tick = KanadeMsg::Tick { now };
        ghost.runtime.kanade().send(tick).expect("kanade alive");
    }
    ghost.runtime.makoto().begin_teardown(Instant::now() + WAIT);
    dll.release();

    assert_eq!(ghost.greeting(), format!("{GREETING}A"));
    let events = ghost.shut_down();
    assert!(events.contains(&"OnClose".to_owned()), "{events:?}");
    assert!(!events.contains(&"OnSecondChange".to_owned()), "{events:?}");
}
