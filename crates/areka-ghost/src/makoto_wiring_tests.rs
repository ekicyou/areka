//! 片側のフォルダから使う DLL と最初の文字コードを決める所のテスト。プロセスは MAKOTO のためには起こさない。

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::channel;

use areka_parsers::package::resolve_with_shell;
use areka_shiori_client::CharsetPolicy;
use log_capture_kit::CapturedEvent;
use sample_ghost_kit::{SAMPLES, SampleKind, SampleRoot, SampleSource};
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;
use crate::makoto_link::{LinkBoard, spawn_link};
use crate::makoto_peer::LoadStage;
use crate::test_log_capture::{capture_events, label_of};
use crate::test_support::shiori_mount;

const LIMITS: MakotoLimits = MakotoLimits {
    request_timeout: Duration::from_secs(1),
    teardown_grace: Duration::from_secs(1),
    unload_limit: Duration::from_secs(1),
};

/// 1 体のゴースト。シェルの `descript.txt` は、書くまで無い。
struct Ghost {
    temp: TempPath,
    shiori: ShioriMount,
}

impl Ghost {
    fn new(descript: &str) -> Self {
        let (temp, shiori) = shiori_mount("makoto-wiring", descript);
        Self { temp, shiori }
    }

    fn shell(&self) -> PathBuf {
        self.temp.path().join("shell").join("master")
    }

    fn name(&self) -> String {
        let name = self.temp.path().file_name().expect("the folder has a name");
        name.to_string_lossy().into_owned()
    }

    fn source<'a>(
        &'a self,
        side: MakotoSide,
        dir: &'a Path,
        helpers: &'a HelperSet,
    ) -> SideSource<'a> {
        SideSource {
            side,
            dir,
            shiori: &self.shiori,
            default_encoding: DefaultEncoding::Ansi,
            helpers,
            limits: LIMITS,
            first_order: 1,
        }
    }

    fn plan(&self, side: MakotoSide, dir: &Path) -> (Vec<LinkPlan>, Vec<CapturedEvent>) {
        plan(self.source(side, dir, &HelperSet::default()))
    }
}

/// 材料と、`INFO` 以上の記録を返す。`descript.txt` の復号が読めない `charset` について書く記録は除く。
fn plan(source: SideSource<'_>) -> (Vec<LinkPlan>, Vec<CapturedEvent>) {
    let mut plans = None;
    let mut events = capture_events(|| plans = Some(plan_side(source)));
    events.retain(|e| e.level <= Level::INFO && !e.target.starts_with("areka_parsers::charset"));
    (plans.expect("the planner ran"), events)
}

fn put(dir: &Path, name: &str, bytes: impl AsRef<[u8]>) {
    std::fs::write(dir.join(name), bytes).expect("write the fixture");
}

fn dlls(plans: &[LinkPlan]) -> Vec<&str> {
    plans.iter().map(|p| p.dll.as_str()).collect()
}

fn events_named(events: &[CapturedEvent]) -> Vec<(Level, String)> {
    events
        .iter()
        .map(|e| (e.level, label_of(e, "event").unwrap_or_default()))
        .collect()
}

#[test]
fn a_side_without_a_declaration_uses_the_default_dll_only_when_it_is_there() {
    for (descript, warns) in [
        (Some("name,x\n"), 0),
        (Some("makoto,\n"), 0),
        (Some("makoto,[]\n"), 0),
        (None, 0),
        (Some("<unreadable>"), 1),
    ] {
        for present in [true, false] {
            let ghost = Ghost::new("");
            let shell = ghost.shell();
            match descript {
                Some("<unreadable>") => {
                    std::fs::create_dir(shell.join("descript.txt")).expect("create the folder");
                }
                Some(text) => put(&shell, "descript.txt", text),
                None => {}
            }
            if present {
                put(&shell, "makoto.dll", "");
            }
            let (plans, events) = ghost.plan(MakotoSide::Shell, &shell);
            let expected: &[&str] = if present { &["makoto.dll"] } else { &[] };
            assert_eq!(dlls(&plans), expected, "{descript:?} {present}");
            assert_eq!(
                events_named(&events),
                vec![(Level::WARN, "makoto_descript_unreadable".to_owned()); warns],
                "{descript:?} {present}"
            );
        }
    }
}

#[test]
fn a_default_dll_that_cannot_be_looked_up_is_left_to_the_loading() {
    let ghost = Ghost::new("");
    let dir = ghost.temp.path().join("not<a>name");
    assert!(dir.join("makoto.dll").try_exists().is_err());
    let (plans, _) = ghost.plan(MakotoSide::Shell, &dir);
    assert_eq!(dlls(&plans), ["makoto.dll"]);
}

#[test]
fn declared_dlls_are_used_as_written_whether_they_exist_or_not() {
    for (value, expected, outside) in [
        ("a.dll", &["a.dll"][..], 0),
        ("[b.dll,a.dll]", &["b.dll", "a.dll"], 0),
        ("[a.dll,a.dll]", &["a.dll", "a.dll"], 0),
        ("sub\\a.dll", &["sub\\a.dll"], 0),
        ("..\\a.dll", &["..\\a.dll"], 1),
    ] {
        for present in [true, false] {
            let ghost = Ghost::new(&format!("makoto,{value}\n"));
            let dir = ghost.shiori.dir.clone();
            put(&dir, "makoto.dll", "");
            if present {
                put(&dir, "a.dll", "");
                put(&dir, "b.dll", "");
            }
            let (plans, events) = ghost.plan(MakotoSide::Ghost, &dir);
            assert_eq!(dlls(&plans), expected, "{value} {present}");
            for plan in &plans {
                assert_eq!(plan.dll_path, dir.join(&plan.dll));
            }
            assert_eq!(
                events_named(&events),
                vec![(Level::WARN, "makoto_path_outside".to_owned()); outside],
                "{value} {present}"
            );
        }
    }
}

#[test]
fn an_alias_file_and_a_64bit_name_beside_change_nothing() {
    for (descript, expected) in [("", &[][..]), ("makoto,a.dll\n", &["a.dll"][..])] {
        let ghost = Ghost::new(descript);
        let dir = ghost.shiori.dir.clone();
        put(&dir, "alias.txt", "makoto,other.dll\na.dll,other.dll\n");
        put(&dir, "other.dll", "");
        put(&dir, "makoto.x64.dll", "");
        let (plans, events) = ghost.plan(MakotoSide::Ghost, &dir);
        assert_eq!(dlls(&plans), expected);
        assert!(events.is_empty(), "{events:?}");
    }
}

#[test]
fn plans_carry_the_ghost_the_side_and_the_order_from_the_first() {
    let ghost = Ghost::new("");
    // シェルの 2 つ上は、ゴーストのフォルダとは限らない。
    let shell = ghost.temp.path().join("else").join("where").join("shell");
    std::fs::create_dir_all(&shell).expect("create the shell");
    put(&shell, "descript.txt", "makoto,[a.dll,b.dll]\n");
    let helpers = HelperSet::default();
    let (plans, _) = plan(SideSource {
        first_order: 3,
        ..ghost.source(MakotoSide::Shell, &shell, &helpers)
    });
    assert_eq!(plans.len(), 2);
    for (plan, order) in plans.iter().zip([3, 4]) {
        assert_eq!(plan.ghost, ghost.name());
        assert_eq!(plan.side, MakotoSide::Shell);
        assert_eq!(plan.order, order);
    }
}

#[test]
fn the_first_charset_follows_the_ghost_then_the_side_then_the_default() {
    // shiori.forceencoding, shiori.encoding, 側の charset → 名前, 強制, 鍵, 側の charset の警告
    for (force, encoding, own, name, forced, source, warns) in [
        (
            Some("EUC-JP"),
            Some("UTF-8"),
            Some("UTF-8"),
            "EUC-JP",
            true,
            "shiori.forceencoding",
            0,
        ),
        (
            Some("bad"),
            Some("EUC-JP"),
            Some("UTF-8"),
            "EUC-JP",
            false,
            "shiori.encoding",
            0,
        ),
        (
            None,
            Some("EUC-JP"),
            Some("bad"),
            "EUC-JP",
            false,
            "shiori.encoding",
            0,
        ),
        (
            None,
            Some("bad"),
            Some("EUC-JP"),
            "EUC-JP",
            false,
            "charset",
            0,
        ),
        (None, None, Some("EUC-JP"), "EUC-JP", false, "charset", 0),
        (None, None, Some("bad"), "Shift_JIS", false, "default", 1),
        (
            Some("bad"),
            Some("bad"),
            Some("bad"),
            "Shift_JIS",
            false,
            "default",
            1,
        ),
        (None, None, None, "Shift_JIS", false, "default", 0),
    ] {
        let mut ghost = Ghost::new("");
        ghost.shiori.force_encoding = force.map(str::to_owned);
        ghost.shiori.encoding = encoding.map(str::to_owned);
        let shell = ghost.shell();
        let own_line = own.map_or(String::new(), |own| format!("charset,{own}\n"));
        put(
            &shell,
            "descript.txt",
            format!("{own_line}makoto,[a.dll,b.dll]\n"),
        );

        let (plans, events) = ghost.plan(MakotoSide::Shell, &shell);
        let case = format!("{force:?} {encoding:?} {own:?}");
        assert_eq!(plans.len(), 2, "{case}");
        for plan in &plans {
            let charset = plan.negotiator.current();
            assert_eq!(charset.name(), name, "{case}");
            let policy = if forced {
                CharsetPolicy::Force(charset)
            } else {
                CharsetPolicy::Negotiate(charset)
            };
            assert_eq!(plan.negotiator.policy(), policy, "{case}");
            assert_eq!(plan.charset_source, source, "{case}");
        }
        assert_eq!(events.len(), warns, "{case}: {events:?}");
        for event in &events {
            assert_eq!(event.target, "ghost-makoto");
            assert_eq!(event.level, Level::WARN);
            for (field, value) in [
                ("event", "makoto_charset_unresolved"),
                ("ghost", &ghost.name()),
                ("side", "shell"),
                ("dll", "a.dll,b.dll"),
                ("key", "charset"),
                ("label", "bad"),
                ("reason", "unknown"),
                ("fallback", "Shift_JIS"),
            ] {
                assert_eq!(label_of(event, field).as_deref(), Some(value), "{field}");
            }
        }
    }
}

#[test]
fn each_side_reads_its_own_charset() {
    for (shell_descript, shell_charset) in [
        ("charset,EUC-JP\nmakoto,a.dll\n", "EUC-JP"),
        ("makoto,a.dll\n", "Shift_JIS"),
    ] {
        let ghost = Ghost::new("charset,UTF-8\nmakoto,a.dll\n");
        let shell = ghost.shell();
        put(&shell, "descript.txt", shell_descript);
        let (ghost_plans, _) = ghost.plan(MakotoSide::Ghost, &ghost.shiori.dir);
        let (shell_plans, _) = ghost.plan(MakotoSide::Shell, &shell);
        assert_eq!(ghost_plans[0].negotiator.current().name(), "UTF-8");
        assert_eq!(shell_plans[0].negotiator.current().name(), shell_charset);
    }
}

#[test]
fn the_default_charset_follows_the_default_encoding() {
    let ghost = Ghost::new("makoto,a.dll\n");
    let helpers = HelperSet::default();
    let (plans, _) = plan(SideSource {
        default_encoding: DefaultEncoding::Utf8,
        ..ghost.source(MakotoSide::Ghost, &ghost.shiori.dir, &helpers)
    });
    assert_eq!(plans[0].negotiator.current().name(), "UTF-8");
    assert_eq!(plans[0].charset_source, "default");
}

#[test]
fn a_side_without_a_dll_says_nothing_about_its_charset() {
    let ghost = Ghost::new("charset,bad\n");
    let (plans, events) = ghost.plan(MakotoSide::Ghost, &ghost.shiori.dir);
    assert!(plans.is_empty());
    assert!(events.is_empty(), "{events:?}");
}

/// 読み込みが補助の exe の段まで進むのは、決めたフォルダの DLL を読んだときだけ。
#[test]
fn the_connector_reads_the_planned_dll_with_the_given_helpers() {
    let ghost = Ghost::new("makoto,[none.dll,x86.dll]\n");
    let dir = ghost.shiori.dir.clone();
    let mut header = vec![0u8; 0x46];
    header[..2].copy_from_slice(b"MZ");
    header[0x3C] = 0x40;
    header[0x40..].copy_from_slice(b"PE\0\0\x4c\x01");
    put(&dir, "x86.dll", header);
    let helpers = HelperSet::explicit(Some(dir.join("no-helper.exe")), None, None);
    let (plans, _) = plan(ghost.source(MakotoSide::Ghost, &dir, &helpers));

    let board = Arc::new(LinkBoard::default());
    let wait = Duration::from_secs(40);
    let failures: Vec<_> = plans
        .into_iter()
        .map(|mut plan| {
            let connect = plan.connect;
            let (done, failed) = channel();
            plan.connect = Box::new(move |slot| {
                let failure = connect(slot).err().expect("nothing here can be loaded");
                done.send(failure.clone()).expect("the test waits");
                Err(failure)
            });
            let _link = spawn_link(&board, plan, wait);
            failed.recv_timeout(wait).expect("the connector returns")
        })
        .collect();
    assert_eq!(failures[0].stage, LoadStage::FileMissing);
    assert_eq!(failures[1].stage, LoadStage::HelperMissing);
    assert!(failures[1].detail.contains("no-helper.exe"), "{failures:?}");
}

#[test]
fn the_sample_ghosts_of_the_repository_have_no_dll() {
    let mut checked = 0;
    for sample in SAMPLES
        .iter()
        .filter(|s| s.kind == SampleKind::Ghost && s.source == SampleSource::Vendored)
    {
        let root = SampleRoot::acquire(sample.name).expect("the archive is in the repository");
        let mount = resolve_with_shell(root.folder(), DefaultEncoding::Ansi, None)
            .expect("the sample resolves");
        let helpers = HelperSet::default();
        let mut sides = vec![(MakotoSide::Ghost, mount.shiori.dir.clone())];
        for shell in std::fs::read_dir(root.folder().join("shell")).expect("list the shells") {
            let shell = shell.expect("read the entry").path();
            if shell.is_dir() {
                sides.push((MakotoSide::Shell, shell));
            }
        }
        assert!(sides.len() > 1, "{}", sample.name);
        for (side, dir) in sides {
            let plans = plan_side(SideSource {
                side,
                dir: &dir,
                shiori: &mount.shiori,
                default_encoding: DefaultEncoding::Ansi,
                helpers: &helpers,
                limits: LIMITS,
                first_order: 1,
            });
            assert!(plans.is_empty(), "{}", dir.display());
        }
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn a_boot_plans_both_sides_only_when_shiori_or_the_caller_uses_helpers() {
    let ghost = Ghost::new("shiori,dummy.dll\r\nmakoto,[a.dll,b.dll]\r\n");
    put(&ghost.shell(), "makoto.dll", "");
    let mount = resolve_with_shell(ghost.temp.path(), DefaultEncoding::Ansi, None).expect("mounts");
    let planned = |wiring: MakotoWiring, shiori: &ShioriWiring| {
        let (plans, limits) = wiring.plan(shiori, &mount, DefaultEncoding::Ansi);
        let dlls = plans
            .into_iter()
            .map(|plan| (plan.side, plan.order, plan.dll_path))
            .collect::<Vec<_>>();
        (dlls, limits)
    };
    let both = vec![
        (MakotoSide::Ghost, 1, mount.shiori.dir.join("a.dll")),
        (MakotoSide::Ghost, 2, mount.shiori.dir.join("b.dll")),
        (MakotoSide::Shell, 3, mount.shell.dir.join("makoto.dll")),
    ];
    let helper = ShioriWiring::Helper {
        helper_dir: ghost.temp.path().to_path_buf(),
    };
    let modules_skipped = ShioriWiring::Custom(Box::new(crate::shiori_wiring::empty_connect()));
    let fake_shiori = ShioriWiring::Custom(Box::new(|| Err("never connected".to_owned())));

    assert_eq!(
        planned(MakotoWiring::default(), &helper),
        (both.clone(), MakotoLimits::production())
    );
    for shiori in [&modules_skipped, &fake_shiori] {
        assert_eq!(
            planned(MakotoWiring::default(), shiori),
            (Vec::new(), MakotoLimits::production())
        );
    }
    let helpers = MakotoWiring::Helpers {
        helpers: HelperSet::default(),
        limits: LIMITS,
    };
    assert_eq!(planned(helpers, &fake_shiori), (both, LIMITS));
}

const EXPECTED_MS: &str = "AREKA_TEST_MAKOTO_EXPECTED_MS";

/// 環境変数はプロセス全体のものなので、値ごとに自分を子として起こして確かめる。
#[test]
fn production_limits_follow_the_request_timeout_of_shiori() {
    use areka_shiori_client::process_host::REQUEST_TIMEOUT_ENV;

    if let Ok(expected) = std::env::var(EXPECTED_MS) {
        let request_timeout = expected
            .parse()
            .map_or(Duration::MAX, Duration::from_millis);
        assert_eq!(
            MakotoLimits::production(),
            MakotoLimits {
                request_timeout,
                teardown_grace: Duration::from_secs(1),
                unload_limit: Duration::from_secs(1),
            }
        );
        return;
    }
    let (_, module) = module_path!().split_once("::").expect("inside the crate");
    for (value, expected) in [(None, "60000"), (Some("1500"), "1500"), (Some("0"), "max")] {
        let mut child = Command::new(std::env::current_exe().expect("the test binary"));
        child
            .arg(format!(
                "{module}::production_limits_follow_the_request_timeout_of_shiori"
            ))
            .arg("--exact")
            .env(EXPECTED_MS, expected)
            .env_remove(REQUEST_TIMEOUT_ENV);
        if let Some(value) = value {
            child.env(REQUEST_TIMEOUT_ENV, value);
        }
        let output = child.output().expect("run the child");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && text.contains("1 passed"),
            "{value:?}: {text}"
        );
    }
}
