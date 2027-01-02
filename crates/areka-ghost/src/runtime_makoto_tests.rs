//! ゴーストの起動で MAKOTO の鎖を組み、翻訳の差し込み口へつなぐ所のテスト（偽の SHIORI と偽の MAKOTO）。

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use areka_kanade::{CloseReason, MouseEventKind, MouseInput, ShioriUnblock, WaitBudget};
use areka_shiori_client::{ExitKind, HelperStatus, RequestError, ShutdownError};
use areka_talk::{StartTalk, TalkId};
use dola::time::testing::at_ms;
use temp_path_kit::TempPath;

use super::*;
use crate::makoto_peer::ExchangeFailure;
use crate::makoto_test_support::{FakeCall, FakeDll, appending, plan};
use crate::makoto_wiring::{MakotoLimits, MakotoSide, MakotoWiring};
use crate::talk_gate::{Admission, TalkGate};
use crate::test_log_capture::{capture_events, label_of};
use crate::test_support::{fake_options, run_bounded, shutdown_bounded, write_ghost};

const WAIT: Duration = Duration::from_secs(20);
/// 終了が戻るまでの上限。[`LIMITS`] のどれかを待ち切ると越える。
const END: Duration = Duration::from_secs(10);
const GREETING: &str = r"\0hello\e";

const LIMITS: MakotoLimits = MakotoLimits {
    request_timeout: WAIT,
    teardown_grace: WAIT,
    unload_limit: WAIT,
};

/// 起動の挨拶にだけ台本を返す偽の SHIORI。受けたイベントの ID と、`unload`・`cut`（外から解かれた）を知らせる。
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
        let _ = self.0.send("unload".to_owned());
        Ok(ExitKind::Clean)
    }

    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }

    fn unblock_handle(&self) -> Option<ShioriUnblock> {
        let events = self.0.clone();
        Some(Arc::new(move || {
            let _ = events.send("cut".to_owned());
            Ok(())
        }))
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
        Self::in_folder(ghost_with_bogus_dlls(tag), makoto)
    }

    fn in_folder(temp: TempPath, makoto: MakotoWiring) -> Self {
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
        self.end(Ending::Waiting)
    }

    /// `ending` の終わり方で [`Self::shut_down`] と同じことをする。
    fn end(self, ending: Ending) -> Vec<String> {
        end(self.runtime, ending);
        drop(self.temp);
        self.events.try_iter().collect()
    }
}

/// ゴーストの終わり方。
#[derive(Debug, Clone, Copy)]
enum Ending {
    /// MAKOTO の降ろしを待つ、ふつうの終了。
    Waiting,
    /// MAKOTO の降ろしを待たない終了。
    LeavingMakoto,
    /// 期限つきの終了。
    Within,
}

const ENDINGS: [Ending; 3] = [Ending::Waiting, Ending::LeavingMakoto, Ending::Within];

/// [`END`] の中で、SHIORI の待ちを切らずに終わることを確かめる。
fn end(runtime: GhostRuntime, ending: Ending) {
    run_bounded("end", END, move || {
        let reason = CloseReason::System;
        let (result, cut) = match ending {
            Ending::Waiting => (runtime.shutdown(reason), None),
            Ending::LeavingMakoto => (runtime.shutdown_leaving_makoto(reason), None),
            Ending::Within => {
                let budget = WaitBudget {
                    started: Instant::now(),
                    limit: WAIT * 10,
                };
                runtime.shutdown_within(reason, budget)
            }
        };
        assert!(result.is_ok(), "{ending:?}: {result:?}");
        assert_eq!(cut, None, "{ending:?}");
    });
}

/// 渡した DLL 1 本をゴースト側へ入れる結線。
fn with(dll: &FakeDll) -> MakotoWiring {
    with_limits(dll, LIMITS)
}

fn with_limits(dll: &FakeDll, limits: MakotoLimits) -> MakotoWiring {
    MakotoWiring::Custom {
        plans: vec![plan(MakotoSide::Ghost, 1, dll.connector())],
        limits,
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
fn a_failed_dll_of_one_ghost_leaves_the_other_ghost_translating() {
    let failing = FakeDll::new(|_| Err(ExchangeFailure::Exited));
    let healthy = appending("B");
    let mut a = Booted::new("runtime-makoto-fail-a", with(&failing));
    let mut b = Booted::new("runtime-makoto-fail-b", with(&healthy));

    assert_eq!(a.greeting(), GREETING);
    assert_eq!(failing.count(FakeCall::Exchange), 1);
    assert_eq!(b.greeting(), format!("{GREETING}B"));

    a.shut_down();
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

#[test]
fn a_dll_that_never_answers_costs_shiori_neither_its_close_nor_its_unload() {
    for ending in ENDINGS {
        let dll = appending("A");
        dll.hang_at(FakeCall::Exchange);
        let limits = MakotoLimits {
            teardown_grace: Duration::ZERO,
            ..LIMITS
        };
        let mut ghost = Booted::new("runtime-makoto-hung-reply", with_limits(&dll, limits));
        ghost.release_shiori();
        dll.wait_hanging();
        for n in 1..=60 {
            let now = at_ms(n * 60 * 60 * 1000);
            let mouse = MouseInput {
                scope: 0,
                x: n as i64,
                y: 0,
                region: None,
                kind: MouseEventKind::Move,
            };
            for msg in [KanadeMsg::Tick { now }, KanadeMsg::Mouse(mouse)] {
                ghost.runtime.kanade().send(msg).expect("kanade alive");
            }
        }

        let events = ghost.end(ending);

        assert!(
            events.ends_with(&["OnClose".to_owned(), "unload".to_owned()]),
            "{ending:?}: {events:?}"
        );
        for unwanted in ["cut", "OnSecondChange", "OnMouseMove"] {
            assert!(
                !events.iter().any(|event| event == unwanted),
                "{ending:?}: {events:?}"
            );
        }
        assert_eq!(dll.count(FakeCall::Kill), 1, "{ending:?}");
    }
}

#[test]
fn a_reply_within_the_grace_keeps_the_dll_until_it_is_unloaded() {
    for ending in ENDINGS {
        let dll = appending("A");
        dll.hang_at(FakeCall::Exchange);
        let mut ghost = Booted::new("runtime-makoto-late-reply", with(&dll));
        ghost.release_shiori();
        dll.wait_hanging();
        let makoto = Arc::clone(ghost.runtime.makoto());

        let ended = std::thread::spawn(move || ghost.end(ending));
        let give_up = Instant::now() + WAIT;
        while makoto.swap(MakotoSide::Shell, Vec::new()).is_ok() {
            assert!(Instant::now() < give_up, "{ending:?}: no teardown");
            std::thread::yield_now();
        }
        dll.release();

        ended.join().expect("the ghost ends");
        dll.wait_called(FakeCall::Drop);
        assert_eq!(dll.count(FakeCall::Unload), 1, "{ending:?}");
        assert_eq!(dll.count(FakeCall::Kill), 0, "{ending:?}");
    }
}

#[test]
fn a_ghost_with_no_dll_waits_for_nothing_whichever_way_it_ends() {
    for ending in ENDINGS {
        let wiring = MakotoWiring::Custom {
            plans: Vec::new(),
            limits: LIMITS,
        };
        let mut ghost = Booted::new("runtime-makoto-none-ends", wiring);
        assert_eq!(ghost.greeting(), GREETING);

        let events = ghost.end(ending);

        assert!(
            events.ends_with(&["OnClose".to_owned(), "unload".to_owned()]),
            "{ending:?}: {events:?}"
        );
        assert!(!events.contains(&"cut".to_owned()), "{ending:?}");
    }
}

/// MAKOTO を待つ期限は、予算の始まりから数え、予算の終わりを越えない。
#[test]
fn an_ending_with_a_budget_never_waits_for_a_reply_past_the_budget() {
    let now = Instant::now();
    let started_long_ago = now.checked_sub(WAIT).expect("the PC has been up longer");
    for (started, limit) in [(started_long_ago, WAIT * 10), (now, Duration::ZERO)] {
        let dll = appending("A");
        dll.hang_at(FakeCall::Exchange);
        let mut ghost = Booted::new("runtime-makoto-budget", with(&dll));
        ghost.release_shiori();
        dll.wait_hanging();

        let runtime = ghost.runtime;
        let (result, _) = run_bounded("shutdown_within", END, move || {
            runtime.shutdown_within(CloseReason::System, WaitBudget { started, limit })
        });

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(dll.count(FakeCall::Kill), 1);
    }
}

#[test]
fn an_ordinary_ending_returns_after_a_healthy_dll_has_been_unloaded() {
    let dll = appending("A");
    let mut ghost = Booted::new("runtime-makoto-healthy-unload", with(&dll));
    assert_eq!(ghost.greeting(), format!("{GREETING}A"));

    ghost.shut_down();

    assert_eq!(dll.count(FakeCall::Unload), 1);
    assert_eq!(dll.count(FakeCall::Drop), 1);
    assert_eq!(dll.count(FakeCall::Kill), 0);
}

#[test]
fn an_ordinary_ending_cuts_a_dll_that_does_not_unload_in_time() {
    let dll = appending("A");
    dll.hang_at(FakeCall::Unload);
    let limits = MakotoLimits {
        unload_limit: Duration::ZERO,
        ..LIMITS
    };
    let mut ghost = Booted::new("runtime-makoto-hung-unload", with_limits(&dll, limits));
    assert_eq!(ghost.greeting(), format!("{GREETING}A"));

    ghost.shut_down();

    assert_eq!(dll.count(FakeCall::Kill), 1);
}

/// 呼び手が鎖の写しを持っていても、降ろしは始まっている。
#[test]
fn the_endings_that_do_not_wait_return_while_a_dll_is_still_unloading() {
    for ending in [Ending::LeavingMakoto, Ending::Within] {
        let dll = appending("A");
        dll.hang_at(FakeCall::Unload);
        let mut ghost = Booted::new("runtime-makoto-left-unloading", with(&dll));
        assert_eq!(ghost.greeting(), format!("{GREETING}A"));
        let makoto = Arc::clone(ghost.runtime.makoto());

        ghost.end(ending);

        dll.wait_hanging();
        dll.release();
        makoto.wait_unloaded(Instant::now() + WAIT);
        assert_eq!(dll.count(FakeCall::Drop), 1, "{ending:?}");
        assert_eq!(dll.count(FakeCall::Kill), 0, "{ending:?}");
    }
}

#[test]
fn a_ghost_booted_again_from_the_same_folder_gets_a_chain_of_its_own() {
    let (before, after) = (appending("A"), appending("B"));
    let mut first = Booted::new("runtime-makoto-boot-again", with(&before));
    assert_eq!(first.greeting(), format!("{GREETING}A"));
    let Booted { runtime, temp, .. } = first;
    end(runtime, Ending::Waiting);

    let wiring = with(&after);
    let mut second = run_bounded("boot", WAIT, move || Booted::in_folder(temp, wiring));

    assert_eq!(second.greeting(), format!("{GREETING}B"));
    assert_eq!(before.count(FakeCall::Drop), 1);
    assert_eq!(before.count(FakeCall::Exchange), 1);
    second.shut_down();
    assert_eq!(after.count(FakeCall::Unload), 1);
}

/// 順を入れ替えても、結果が変わるのは間に割り込まれたときだけなので、本文で確かめる。
#[test]
fn every_ending_begins_the_makoto_teardown_before_anything_else() {
    const SOURCE: &str = include_str!("runtime_shutdown.rs");
    let orders: [(&str, &[&str]); 4] = [
        (
            "pub fn shutdown_within(",
            &[".begin_teardown(", ".arm(", ".close_down(", ".finish()"],
        ),
        (
            "pub fn shutdown_leaving_makoto(",
            &[".begin_teardown(", ".close_down("],
        ),
        (
            "pub fn shutdown(",
            &[".shutdown_leaving_makoto(", ".wait_unloaded("],
        ),
        (
            "fn close_down(",
            &[
                "KanadeMsg::ForceQuit {",
                "kanade_handle.join()",
                ".start_unload()",
                "DispatcherMsg::Close",
            ],
        ),
    ];
    for (name, steps) in orders {
        let (_, body) = SOURCE.split_once(name).expect("the function exists");
        let (body, _) = body.split_once("\n    }\n").expect("the function ends");
        let at: Vec<_> = steps
            .iter()
            .map(|step| body.find(step).unwrap_or_else(|| panic!("{name}: {step}")))
            .collect();
        assert!(at.is_sorted(), "{name}: {steps:?} at {at:?}");
    }
}
