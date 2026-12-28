//! ghost の読み直しでシェルの面と着せ替えを持ち越す控えの組み方・面の決め方・渡し方の決定論テスト。
//!
//! ⑴ 面の決め方: 控えた面が在れば出す／無ければ既定の面へ戻す／どちらも無ければ出さない
//! ⑵ 控えの組み方: 表示中のスコープだけ面を載せ、表示したことのあるスコープは着せ替えも載せ、
//!    読み直しの前の既定も控える
//! ⑶ 結線が無い・ゴーストが無いときの渡しは警告して控えを捨てる
//! ⑷ 着せ替えの決め方（読み直しの前の既定との差だけを持ち越す）: 着ていたものは着る／名前の無くなった
//!    ものは落とす／違いが無ければ何も送らない／脱いでいた既定は脱ぐ（同じカテゴリを着る排他の置き換え
//!    があれば送らない）／scope 2 以降は自分（`char{N}`）の名前表で引く／descript の既定の書き換え
//!    （1→0・0→1）は持ち越さない
//!
//! 読み直しの印の有無と seriko への送り方は、`areka` の `runtime_tests/` の同じ名前のファイルにある。

use super::test_support::set;
use super::*;
use areka_placement::seat::SeatMapForTest as _;
use areka_seriko::BindResolver;

/// 在る面の集合（読み直したシェルの代わり）。
fn shell_with(ids: &'static [u32]) -> impl Fn(u32) -> bool {
    move |id| ids.contains(&id)
}

/// ⑴ 控えた面が読み直したシェルに在ればその面、無ければ候補の並び（descript の既定の面 → 組み込みの
/// 既定の面）の最初に在る面、どれも無ければ出さない。
#[test]
fn decide_keeps_the_carried_surface_or_falls_back_to_the_default() {
    // 持ち越し: 控えた面が在れば、descript の既定の面が在っても替えない。
    assert_eq!(
        decide(
            &Default::default(),
            1000,
            &[5, 0],
            shell_with(&[0, 5, 1000])
        ),
        CarriedShow::Carried(1000)
    );
    // descript の面へ戻る。
    assert_eq!(
        decide(&Default::default(), 1000, &[5, 0], shell_with(&[0, 5])),
        CarriedShow::FellBack {
            missing: 1000,
            to: 5,
            passed_over: None,
        }
    );
    // descript の既定の面が組み込みと同じなら候補は 1 つ（飛ばした面は無い）。
    assert_eq!(
        decide(&Default::default(), 1000, &[0], shell_with(&[0])),
        CarriedShow::FellBack {
            missing: 1000,
            to: 0,
            passed_over: None,
        }
    );
    // 組み込みの面へ落ちる: 飛ばした descript の面が載る。
    assert_eq!(
        decide(&Default::default(), 2011, &[11, 10], shell_with(&[0, 10])),
        CarriedShow::FellBack {
            missing: 2011,
            to: 10,
            passed_over: Some(11),
        }
    );
    // どれも無い: 出さず、候補の先頭（descript の既定の面）を載せる。
    assert_eq!(
        decide(&Default::default(), 1000, &[11, 10], shell_with(&[0])),
        CarriedShow::Skipped {
            missing: 1000,
            descript: 11,
        }
    );
    assert_eq!(CarriedShow::Carried(7).surface(), Some(7));
    assert_eq!(
        CarriedShow::FellBack {
            missing: 7,
            to: 10,
            passed_over: Some(11),
        }
        .surface(),
        Some(10)
    );
    assert_eq!(
        CarriedShow::Skipped {
            missing: 7,
            descript: 10,
        }
        .surface(),
        None
    );
}

/// ⑵ 面は表示中のスコープだけ（scope 1 は非表示＝`None`）、着せ替えは表示したことのあるスコープだけ載る。
#[test]
fn snapshot_keeps_only_the_shown_scopes() {
    let carry = snapshot(
        [0, 1, 2],
        |scope| match scope {
            0 => Some(1000),
            2 => Some(2010),
            _ => None,
        },
        |scope| (scope != 2).then(|| set(&[scope + 100])),
        areka_seriko::DefaultBinds::uniform(set(&[100])),
    );
    assert_eq!(carry.surface(0), Some(1000));
    assert_eq!(carry.surface(1), None);
    assert_eq!(carry.surface(2), Some(2010));
    assert_eq!(carry.surface(3), None);
    assert_eq!(carry.binds(0), Some(&set(&[100])));
    assert_eq!(carry.binds(1), Some(&set(&[101])));
    assert_eq!(carry.binds(2), None);
    assert_eq!(
        carry.old_static(),
        &areka_seriko::DefaultBinds::uniform(set(&[100]))
    );
}

/// ⑶ 控えを渡す先の結線が無ければ `warn!` を 1 件残して捨てる（panic しない）。
#[test]
fn hand_over_without_wiring_warns_and_drops_the_carry() {
    let mut world = World::new();
    let ((), events) = log_capture_kit::capture(|| {
        hand_over(&mut world, None, Some(ShellCarry::default()));
    });
    let warned = events
        .iter()
        .filter(|e| e.field_str("event") == Some("reload_shell_carry_unavailable"))
        .count();
    assert_eq!(warned, 1, "{events:?}");
    assert!(!world.first_seat_map::<RuntimeWiring>().is_some());
}

/// 置き場にゴーストが居なければ「出し直す」の記録を出さず、`reload_shell_replay_unavailable` の
/// `warn!` を 1 件だけ残して何も送らない。出すものが無ければ記録も 0 件。
#[test]
fn replay_without_a_ghost_warns_once_and_restores_nothing() {
    let world = World::new();
    let count = |events: &[log_capture_kit::CapturedEvent], level, name: &str| {
        events
            .iter()
            .filter(|e| e.level == level && e.field_str("event") == Some(name))
            .count()
    };
    let ((), events) = log_capture_kit::capture(|| {
        replay(
            &world,
            GhostSeatId::FIRST,
            &[(0, CarriedShow::Carried(0))],
            &[],
        );
    });
    assert_eq!(
        count(
            &events,
            tracing::Level::WARN,
            "reload_shell_replay_unavailable"
        ),
        1,
        "{events:?}"
    );
    assert_eq!(
        count(&events, tracing::Level::INFO, "reload_shell_restored"),
        0,
        "{events:?}"
    );
    let ((), events) = log_capture_kit::capture(|| replay(&world, GhostSeatId::FIRST, &[], &[]));
    assert!(events.is_empty(), "{events:?}");
}

/// 本体側の名前表: 服（A=100・B=101）・帽子（C=200）。`multiple` の宣言は `multiple` に挙げたカテゴリ。
fn names(multiple: &[&str]) -> BindResolver {
    let mut shell = String::from(
        "charset,UTF-8\r\n\
         sakura.bindgroup100.name,服,A\r\n\
         sakura.bindgroup101.name,服,B\r\n\
         sakura.bindgroup200.name,帽子,C\r\n",
    );
    for (i, category) in multiple.iter().enumerate() {
        shell.push_str(&format!(
            "sakura.bindoption{i}.group,{category},multiple\r\n"
        ));
    }
    names_of(&shell)
}

fn wear(category: &str, part: &str, on: bool) -> BindReplay {
    BindReplay {
        category: category.to_owned(),
        part: part.to_owned(),
        on,
    }
}

/// ⑷ 着ていた着せ替え（既定に無い 101）は名前で着る。名前の無くなった着せ替え（999）は落とす。
#[test]
fn decide_binds_keeps_a_worn_bind_and_drops_an_undefined_one() {
    let decided = decide_binds(0, &set(&[101, 999]), &set(&[]), &set(&[]), &names(&[]));
    assert_eq!(decided.replays, vec![wear("服", "B", true)]);
    assert_eq!(decided.dropped, vec![999]);
}

/// ⑷ 控えと読み直したシェルの既定が同じ（着せ替えを変えていない）なら何も送らない。
#[test]
fn decide_binds_sends_nothing_without_a_difference() {
    let decided = decide_binds(0, &set(&[100]), &set(&[100]), &set(&[100]), &names(&[]));
    assert_eq!(decided, CarriedBinds::default());
}

/// ⑷ 脱いでいた既定（200）は脱ぐ。同じカテゴリを着る合図（服 B）があり複数可でなければ、既定の服 A は
/// 脱ぐ合図を送らない（排他の置き換えが外す）。複数可のカテゴリなら脱ぐ合図も送る。
#[test]
fn decide_binds_sheds_a_removed_default_unless_an_exclusive_wear_covers_it() {
    let decided = decide_binds(
        0,
        &set(&[101]),
        &set(&[100, 200]),
        &set(&[100, 200]),
        &names(&[]),
    );
    assert_eq!(
        decided.replays,
        vec![wear("服", "B", true), wear("帽子", "C", false)]
    );
    assert!(decided.dropped.is_empty());

    let decided = decide_binds(0, &set(&[101]), &set(&[100]), &set(&[100]), &names(&["服"]));
    assert_eq!(
        decided.replays,
        vec![wear("服", "B", true), wear("服", "A", false)]
    );
}

/// `char2.*` だけに服 B（101）の名前を持つシェルの着せ替えの名前表。服 A（100）の名前は持たない。
fn char2_names() -> BindResolver {
    names_of("charset,UTF-8\r\nchar2.bindgroup101.name,服,B\r\n")
}

/// シェルの descript.txt `shell` を持つゴーストを作業フォルダ（`target\` の下）に組み、本番と同じ
/// シェルの読み（`resolve_with_shell` → `BindResolver::from_groups`）で着せ替えの名前表を作る。
fn names_of(shell: &str) -> BindResolver {
    BindResolver::from_groups(&groups_of(shell))
}

/// シェルの descript.txt `shell` を、本番と同じシェルの読みで着せ替えの読みにする。
pub(super) fn groups_of(shell: &str) -> areka_parsers::package::BindGroupDefaults {
    let work = sample_ghost_kit::WorkDir::new().expect("作業フォルダを取れる");
    let master = work.path().join("ghost").join("master");
    std::fs::create_dir_all(&master).expect("ghost/master を作る");
    std::fs::write(master.join("descript.txt"), "charset,UTF-8\r\nname,t\r\n")
        .expect("ゴーストの descript.txt を書く");
    let shell_dir = work.path().join("shell").join("master");
    std::fs::create_dir_all(&shell_dir).expect("shell/master を作る");
    std::fs::write(shell_dir.join("descript.txt"), shell).expect("シェルの descript.txt を書く");
    areka_parsers::package::resolve_with_shell(
        work.path(),
        areka_parsers::charset::DefaultEncoding::Utf8,
        None,
    )
    .expect("検体のシェルは解決できる")
    .bindgroups
}

/// ⑷ スコープ 2 は自分（`char2`）の名前表で引く: 名前の在る着た服 B は着る、`char2` に名前の無い
/// 脱いだ服 A は落とす（本体側の名前表は引かない）。
#[test]
fn decide_binds_looks_up_a_char_scope_in_its_own_names() {
    let decided = decide_binds(2, &set(&[101]), &set(&[100]), &set(&[100]), &char2_names());
    assert_eq!(decided.replays, vec![wear("服", "B", true)]);
    assert_eq!(decided.dropped, vec![100]);
    // 本体側の名前表だけでは、スコープ 2 の名前は引けない（名前空間が分かれている）。
    let sakura_only = decide_binds(2, &set(&[101]), &set(&[100]), &set(&[100]), &names(&[]));
    assert!(sakura_only.replays.is_empty());
    assert_eq!(sakura_only.dropped, vec![101, 100]);
}

/// ⑷ 台本で触っていない既定を descript で書き換えた（帽子 C の既定 1→0・服 B の既定 0→1）なら、
/// 読み直したシェルの既定がそのまま効き、合図は 1 つも送らない（読み直しで書き換えが見える）。
///
/// # 非空虚性
/// 新しい既定との差を取ると、1→0 で帽子 C を着る・0→1 で服 B を脱ぐ合図が出て赤。
#[test]
fn decide_binds_lets_an_edited_default_take_effect() {
    // 1→0: 前の既定 {100, 200}・控えも {100, 200}（触っていない）・新しい既定 {100}。
    let off = decide_binds(
        0,
        &set(&[100, 200]),
        &set(&[100, 200]),
        &set(&[100]),
        &names(&[]),
    );
    assert_eq!(off, CarriedBinds::default());
    // 0→1: 前の既定 {100}・控えも {100}・新しい既定 {100, 101}（複数可の服）。
    let on = decide_binds(
        0,
        &set(&[100]),
        &set(&[100]),
        &set(&[100, 101]),
        &names(&["服"]),
    );
    assert_eq!(on, CarriedBinds::default());
}

/// ⑷ 台本で着た・脱いだ分は、既定が書き換わっても持ち越す: 前の既定 {100, 200} から帽子 C を脱ぎ服 B を
/// 着た控え {101}（服は排他なので A も外れた）を、既定 {100, 200} のままのシェルにも既定 {200} に
/// 書き換えたシェルにも出し直す。
#[test]
fn decide_binds_carries_a_dynamic_wear_and_shed_over_edited_defaults() {
    let old = set(&[100, 200]);
    let same = decide_binds(0, &set(&[101]), &old, &set(&[100, 200]), &names(&[]));
    assert_eq!(
        same.replays,
        vec![wear("服", "B", true), wear("帽子", "C", false)]
    );
    // 新しい既定 {200}: 服 A はもう既定でないので脱ぐ合図は要らない・服 B を着て帽子 C を脱ぐ。
    let edited = decide_binds(0, &set(&[101]), &old, &set(&[200]), &names(&[]));
    assert_eq!(
        edited.replays,
        vec![wear("服", "B", true), wear("帽子", "C", false)]
    );
    assert!(edited.dropped.is_empty());
}

struct Recorded(Vec<TalkCue>);

impl CueSink for Recorded {
    fn emit(&mut self, cue: TalkCue) {
        self.0.push(cue);
    }
}

/// 出し直しの合図は、渡されたフレームの時刻を発火時刻にし、at と長さは 0 のまま。
#[test]
fn emitted_cues_fire_at_the_frame_time() {
    let frame_now = TimePoint::from_ticks(123_456_789);
    let mut sink = Recorded(Vec::new());
    emit_shows(&mut sink, frame_now, &[(0, CarriedShow::Carried(3))]);
    emit_binds(
        &mut sink,
        frame_now,
        &[(
            1,
            CarriedBinds {
                replays: vec![wear("服", "B", true)],
                dropped: vec![],
            },
        )],
    );
    assert_eq!(sink.0.len(), 2);
    assert_eq!(sink.0[0].command, CueCommand::ShowSurface { id: 3 });
    for cue in &sink.0 {
        assert_eq!(cue.fire_time, frame_now);
        assert_eq!(cue.at, TimeSpan::ZERO);
        assert_eq!(cue.duration, TimeSpan::ZERO);
    }
}

/// 置き場のゴーストの seriko は在るがフレームの時刻が無ければ、`reload_shell_replay_no_frame_time`
/// の `error!` を 1 件残し、決め方の記録も合図も出さない。
#[test]
fn replay_without_frame_time_logs_an_error_and_sends_no_cue() {
    let seriko = crate::session_hooks::test_support::SerikoWorld::new();
    let ((), events) = log_capture_kit::capture(|| {
        replay(
            &seriko.world,
            GhostSeatId::FIRST,
            &[(0, CarriedShow::Carried(3))],
            &[(
                0,
                CarriedBinds {
                    replays: vec![wear("服", "B", true)],
                    dropped: vec![],
                },
            )],
        );
    });
    let count = |level, name: &str| {
        events
            .iter()
            .filter(|e| e.level == level && e.field_str("event") == Some(name))
            .count()
    };
    assert_eq!(
        count(tracing::Level::ERROR, "reload_shell_replay_no_frame_time"),
        1,
        "{events:?}"
    );
    assert_eq!(
        count(tracing::Level::INFO, "reload_shell_restored"),
        0,
        "{events:?}"
    );
    assert_eq!(
        count(tracing::Level::INFO, "reload_shell_bind_restored"),
        0,
        "{events:?}"
    );
    assert!(seriko.finish().is_empty());
}

/// スコープ 0 に服 A（100）を着せた seriko を本体の口に据え、`show` ならスコープ 0 の面を hover の鍵の
/// 組（200）つきで表示層に出してから、読み直しの前の控えを取る。`pending` は、前の読み直しから
/// 渡されてまだ使われていない控え。
fn capture_with_worn_dress(show: bool, pending: Option<ShellCarry>) -> ShellCarry {
    use crate::frame::shared_test_support::wiring_with;
    use crate::frame::test_support::{gpu_attach_world, placement_basis};
    use crate::session_hooks::test_support::{seat_sink, seated_sink};
    use crate::session_hooks::{NO_BODY, SessionHooks};
    use areka_emo_compose::PatternState;
    use areka_emo_present::{EmoPresenter, PresentCommand};
    use areka_emo_text::actor::TextLayerRuntime;
    use areka_emo_text::state::TextLayerConfig;
    use areka_placement::seat_windows::SeatStateForTest as _;
    use areka_seriko::{
        DefaultBinds, MockSurfaceOutput, SerikoLoopConfig, SurfaceResolver, spawn_seriko,
    };
    use dola::cue::CueSink as _;
    use std::cell::RefCell;
    use std::rc::Rc;
    use wintf::ecs::{Monitor, RectI};

    let (_gpu, mut world, _gw) = gpu_attach_world();
    let work = RectI {
        left: 31,
        top: 17,
        right: 2574,
        bottom: 1444,
    };
    world.spawn(Monitor {
        handle: 1,
        bounds: work,
        work_area: work,
        dpi: 96,
        is_primary: true,
    });
    world.put_first_seat_state(placement_basis(std::collections::BTreeMap::new(), 1));
    world.insert_resource(SessionHooks {
        seriko_sink: seated_sink,
        ..NO_BODY
    });
    let (mut sink, actor) = spawn_seriko(
        SurfaceResolver::new(std::collections::BTreeMap::new()),
        DefaultBinds::uniform(set(&[])),
        names_of("charset,UTF-8\r\nsakura.bindgroup100.name,服,A\r\n"),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    );
    sink.emit(crate::consumer_ledger::test_support::carrier_cue(
        "bind",
        &["服", "A", "1"],
    ));
    sink.close().expect("seriko の受け口が在る");
    actor.join().expect("seriko が止まる");
    assert_eq!(
        sink.worn_binds(0),
        Some(set(&[100])),
        "前提: 服 A を着ている"
    );
    seat_sink(&mut world, sink);

    let assets = crate::assets::build_boot_assets(
        &crate::sample_test_support::emo2_root(),
        &crate::sample_test_support::emo2_balloon_root(),
        &[0],
        96,
        96,
    )
    .expect("emo2 fixture の BootAssets 組立は成功する");
    let face = assets.shells[0].emo_world.surface_ids().next().expect("面");
    let mut wiring = wiring_with(
        assets,
        Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        ))),
        EmoPresenter::new(),
    );
    crate::frame::run_attach_phase(&mut wiring, GhostSeatId::FIRST, &mut world);
    assert!(wiring.attached(), "前提: 装着が済んでいる");
    if show {
        wiring.presenter.apply(
            &mut world,
            PresentCommand::ShowSurface {
                target: shell_target(0),
                surface_id: face,
                binds: set(&[100, 200]),
                pattern: PatternState::default(),
                reply: None,
            },
        );
    }
    wiring.shell_carry = pending;
    world.put_first_seat_map(wiring);
    capture_for_reload(&world, Some(GhostSeatId::FIRST), true).expect("控える")
}

/// 読み直しで控える着せ替えは seriko が持つ着ている組（100）だけ。表示層が最後に出した集合に乗っている
/// hover の鍵の組（200）は持ち越さない。
#[test]
fn capture_carries_the_worn_binds_not_the_shown_hover_group() {
    let carry = capture_with_worn_dress(true, None);
    assert!(carry.surface(0).is_some(), "前提: 面は表示層から控える");
    assert_eq!(carry.binds(0), Some(&set(&[100])), "{carry:?}");
}

/// 面をまだ出していないスコープは、着ている組が在っても着せ替えを控えない。
#[test]
fn capture_skips_the_worn_binds_of_a_scope_not_shown_yet() {
    let carry = capture_with_worn_dress(false, None);
    assert_eq!(carry.binds(0), None, "{carry:?}");
}

/// 装着の前に次の読み直しが来たら、まだ使われていない控えをそのまま持ち越す。
#[test]
fn capture_keeps_the_carry_that_no_window_has_used_yet() {
    let pending = snapshot(
        [1],
        |_| Some(7),
        |_| Some(set(&[300])),
        DefaultBinds::uniform(set(&[])),
    );
    let carry = capture_with_worn_dress(true, Some(pending.clone()));
    assert_eq!(carry, pending);
}
