//! 背景で降ろし中の席の、MAKOTO の期限を縮めてから待つテスト（偽の SHIORI と偽の DLL・窓は作らない）。

use std::sync::{Weak, mpsc};
use std::time::Duration;

use areka_ghost::sink::{DiscardSink, LogSink};
use areka_ghost::{
    BootHooks, BootShell, GhostBootOptions, MakotoLimits, MakotoWiring, ShioriWiring,
    SystemVarWiring, TickerMode, boot_with_hooks,
};
use areka_kanade::{BootOrigin, ShioriBackend};
use areka_parsers::charset::DefaultEncoding;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_runtime::spine::{Progress, wait_until};
use bevy_ecs::world::World;
use temp_path_kit::TempPath;

use super::*;
use crate::ghost_switch_test_support::standard_script;
use crate::makoto_test_support::{FakeDll, HangAt};

const REASON: CloseReason = CloseReason::User { scope: 0 };
/// 実行系が自分で MAKOTO を切るまでの長さ。縮めなければ、偽の DLL が止まるのを先にやめる。
const FAR: Duration = Duration::from_secs(600);
/// 待ちの上限。3 分の 2 は 120 秒。
const LIMIT: Duration = Duration::from_secs(180);

/// `elapsed` だけ前に始まった予算。
fn begun(elapsed: Duration) -> WaitBudget {
    WaitBudget {
        started: Instant::now() - elapsed,
        limit: LIMIT,
    }
}

/// 起動の台詞が鎖を通る前で止めてある実行系。
struct Held {
    runtime: GhostRuntime,
    /// 落とすと、SHIORI の読み込みが終わり、起動の台詞が流れる。
    shiori_held: Sender<()>,
    /// 実行系が降りるまで残すだけの欄。
    temp: TempPath,
}

impl Held {
    /// 起動の台詞 `on_boot` を返す SHIORI で起こす。空なら DLL を呼ばない。
    fn boot(on_boot: &'static str) -> Self {
        let temp = TempPath::new("areka-seat-reaper-makoto");
        for (dir, descript) in [
            (
                "ghost/master",
                "charset,UTF-8\nname,Reaped\nshiori,dummy.dll\nseriko.defaultsurfacedirectoryname,master\n",
            ),
            ("shell/master", "charset,UTF-8\nname,ReapedShell\n"),
        ] {
            let dir = temp.path().join(dir);
            std::fs::create_dir_all(&dir).expect("検体のフォルダを作る");
            std::fs::write(dir.join("descript.txt"), descript).expect("descript.txt を書く");
        }
        let (shiori_held, held) = mpsc::channel::<()>();
        let options = GhostBootOptions {
            strict_judges: None,
            ghost_root: temp.path().to_path_buf(),
            default_encoding: DefaultEncoding::Utf8,
            shiori: ShioriWiring::Custom(Box::new(move || {
                let _ = held.recv();
                let (backend, _handle) = standard_script(on_boot).build();
                Ok(Box::new(backend) as Box<dyn ShioriBackend>)
            })),
            parallel_sinks: Vec::new(),
            sinks: vec![Box::new(LogSink::new()), Box::new(DiscardSink::new())],
            system_vars: SystemVarWiring::FromSylphya,
            app_profile_dir: None,
            ticker: TickerMode::Disabled,
        };
        let makoto = MakotoWiring::Custom {
            plans: Vec::new(),
            limits: MakotoLimits {
                request_timeout: FAR,
                teardown_grace: FAR,
                unload_limit: FAR,
            },
        };
        let runtime = boot_with_hooks(
            options,
            None,
            BootOrigin::Plain,
            BootShell::default(),
            None,
            None,
            BootHooks { gate: None, makoto },
        )
        .expect("実行系が起きる");
        Self {
            runtime,
            shiori_held,
            temp,
        }
    }

    /// 起動の台詞を流し、実行系だけの残りにする。
    fn into_remains(self) -> (SessionRemains, TempPath) {
        drop(self.shiori_held);
        let remains = SessionRemains {
            ghost: Some(self.runtime),
            seriko: None,
            _kanade: None,
            _notices: mpsc::channel().1,
        };
        (remains, self.temp)
    }
}

fn seats(n: usize) -> Vec<GhostSeatId> {
    let mut world = World::new();
    (0..n)
        .map(|_| {
            let names = GhostSeatNames {
                name: String::new(),
                sakura_name: String::new(),
            };
            GhostSeatIndex::allocate(&mut world, names).0
        })
        .collect()
}

/// 降ろし終えた席（`ok` つき・席の順）と、打ち切った席の数。
fn outcome(mut waited: ReapWait) -> (Vec<(GhostSeatId, bool)>, usize) {
    waited.finished.sort_by_key(|s| s.seat);
    let finished = waited.finished.iter().map(|s| (s.seat, s.ok)).collect();
    (finished, waited.cut.len())
}

#[test]
fn a_reply_that_never_comes_is_cut_long_before_the_unload_deadline() {
    let seat = seats(1)[0];
    let held = Held::boot(r"\0A\e");
    let dll = FakeDll::load_into(held.runtime.makoto(), "A", HangAt::Exchange);
    let (remains, _temp) = held.into_remains();
    dll.wait_hanging();
    let mut reaper = SeatReaper::default();
    reaper.reap(seat, "A".to_owned(), remains, REASON);

    // 応答の期限だけが過ぎていて、降ろしの期限は 2 分近く先。
    let waited = reaper.wait(begun(MAKOTO_TEARDOWN_GRACE));

    assert_eq!(outcome(waited), (vec![(seat, true)], 0));
    assert_eq!(dll.kills(), 1);
}

#[test]
fn every_hung_unload_is_cut_at_the_unload_deadline_and_not_before() {
    let ids = seats(2);
    let mut reaper = SeatReaper::default();
    let (dlls, _temps): (Vec<_>, Vec<_>) = ids
        .iter()
        .map(|&seat| {
            let held = Held::boot("");
            let dll = FakeDll::load_into(held.runtime.makoto(), "A", HangAt::Unload);
            let (remains, temp) = held.into_remains();
            reaper.reap(seat, "A".to_owned(), remains, REASON);
            (dll, temp)
        })
        .unzip();
    for dll in &dlls {
        dll.wait_hanging();
    }

    // 応答の期限はとうに過ぎ、降ろしの期限は 1 秒先、待ちの終わりは 1 分先。
    let unload_after = LIMIT * 2 / 3;
    let budget = begun(unload_after - Duration::from_secs(1));
    let waited = reaper.wait(budget);

    assert_eq!(outcome(waited), (vec![(ids[0], true), (ids[1], true)], 0));
    assert_eq!([dlls[0].kills(), dlls[1].kills()], [1, 1]);
    assert!(
        budget.started.elapsed() >= unload_after,
        "降ろしの期限より前に切った"
    );
}

#[test]
fn a_finished_seat_leaves_no_chain_behind() {
    let seat = seats(1)[0];
    let held = Held::boot("");
    let chain: Weak<MakotoHost> = Arc::downgrade(held.runtime.makoto());
    let (remains, _temp) = held.into_remains();
    let mut reaper = SeatReaper::default();
    reaper.reap(seat, "A".to_owned(), remains, REASON);

    let mut finished = Vec::new();
    wait_until("席の降ろし", Progress::Unknown, || {
        finished.extend(reaper.take_finished());
        !finished.is_empty()
    })
    .expect("席が降りる");

    assert!(reaper.reaping().is_empty());
    assert_eq!(chain.strong_count(), 0);
}
