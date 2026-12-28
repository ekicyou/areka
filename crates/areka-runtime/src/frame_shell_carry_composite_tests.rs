//! 合成シェルの番号の引き継ぎを、本物の読み・差し替えの相・装着の相で通す: 相手に絵が増えて番号が変わっても
//! 同じ絵へ戻ること、無くなった絵と別のシェルでは引き継がないこと、seriko と文字の層が同じ番号になること。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};

use areka_actor::{ActorHandle, reply_channel};
use areka_emo_present::EmoPresenter;
use areka_emo_text::actor::TextLayerRuntime;
use areka_emo_text::state::TextLayerConfig;
use areka_kanade::TalkGap;
use areka_parsers::shell::LenderId;
use areka_placement::seat::SeatMapForTest as _;
use areka_seriko::{
    DisplayCommand, MockSurfaceOutput, SerikoLoopConfig, SerikoSink, SurfaceResolver, spawn_seriko,
};
use dola::cue::test_support::carrier_cue;
use dola::cue::{CueCommand, CueSink, TalkCue};
use dola::time::testing::at_ms;

use super::*;
use crate::assets::ShellAssets;
use crate::assets::composite_tests::{Fixture, alias, fixture, surface, write_shell};
use crate::frame::shared_test_support::wiring_with;
use crate::frame::switch::run_switch_phase;
use crate::frame::test_support::{gpu_attach_world, headless_wiring_with, zero_clock};
use crate::sample_test_support::emo2_balloon_root;
use crate::session_hooks::NO_BODY;
use crate::session_hooks::SessionHooks;
use crate::session_hooks::test_support::{seat_sink, seated_sink};
use crate::shell_balloon_resolve::SkinCandidate;
use crate::shell_carry::{ShellCarry, capture_for_reload};
use crate::skin_switch::{SkinKind, SkinSwitchInFlight, SkinSwitchStage, SwapFinish};
use crate::switch_assets::{SwapBuilt, SwapSlot, SwitchBuildRequest, build_swap};

pub(super) type Records = Arc<Mutex<Vec<DisplayCommand>>>;

/// 相手 `a` の 5 番に割り当たる番号。
const FACE: u32 = 1_000_000_005;

/// sakura は `a` の 0 番と 5 番、kero は `a` のどの番号も引ける合成シェル。
fn borrowing() -> String {
    alias("sakura", "0,[a:0]\n笑,[a:5]") + &alias("kero", "*,[a:*]")
}

/// `a` に、合成シェルで [`FACE`] と呼べる絵を足す（借りた 5 番はその番号を使えなくなる）。
fn grow(fixture: &Fixture) {
    let grown = [0, 5, FACE].map(|id| surface(id, "p50")).concat();
    write_shell(&fixture.ghost(), "a", &grown, "");
}

/// 両方のスコープに `a` の 5 番を出す。
const BOTH: [(u32, &str); 2] = [(0, "笑"), (1, "5")];

pub(super) fn emote(scope: u32, key: &str) -> TalkCue {
    let command = CueCommand::Emote { key: key.into() };
    TalkCue {
        command,
        ..carrier_cue(&scope.to_string(), "", &[])
    }
}

fn built(fixture: &Fixture, folder: &str) -> SwapBuilt {
    let request = SwitchBuildRequest::Shell {
        ghost_root: fixture.ghost(),
        folder: folder.to_owned(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: areka_emo_compose::ComposeMode::U8,
        scopes: vec![0, 1],
        roots: fixture.roots(),
    };
    build_swap(&request).expect("差し替えの資産を組める")
}

fn shell_of(built: SwapBuilt) -> ShellAssets {
    match built {
        SwapBuilt::Shell { assets, .. } => assets,
        SwapBuilt::Balloon { .. } => panic!("シェルの依頼にはシェルの結果が返る"),
    }
}

/// 差し替えの後の、スコープ 0・1 の（seriko が出す面, 文字の層の面）と、新しいシェルの借り口の表。
struct Swapped {
    faces: [(Option<u32>, Option<u32>); 2],
    last_of_kero: Option<u32>,
    lenders: Arc<areka_emo_compose::Lenders>,
}

impl Swapped {
    fn lent(&self, scope: usize) -> Option<u32> {
        let (lender, number) = self.lenders.lent(self.faces[scope].0?)?;
        assert_eq!(lender, LenderId(1));
        Some(number)
    }
}

/// `from` のシェルで `keys` の面をスコープ 0・1 に出し、`edit` の後に組んだ `to` のシェルへ、差し替えの相で替える。
fn switch(
    fixture: &Fixture,
    from: &str,
    keys: &[(u32, &str)],
    edit: impl FnOnce(),
    to: &str,
) -> Swapped {
    let old = shell_of(built(fixture, from));
    let mut text = TextLayerRuntime::new(TextLayerConfig::default());
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let config = SerikoLoopConfig {
        shell_table: old.loop_table,
        text_routing: old.boxes.text_routing(),
        ..SerikoLoopConfig::disabled()
    };
    let running = old.static_binds.clone();
    let (mut sink, actor) = spawn_seriko(
        old.resolver,
        old.static_binds,
        old.bind_resolver,
        config,
        out,
    );
    let mut world = World::new();
    areka_placement::test_support::ensure_first_seat(&mut world);
    old.boxes.hand_to(&mut text, &mut world);
    for &(scope, key) in keys {
        let cue = emote(scope, key);
        text.apply_cue(&cue);
        sink.emit(cue);
    }

    edit();
    let new = built(fixture, to);
    let SwapBuilt::Shell { assets, .. } = &new else {
        panic!("シェルの依頼にはシェルの結果が返る")
    };
    let names = assets.bind_resolver.clone();
    world.insert_resource(wintf::ecs::FrameTime(at_ms(1_000)));
    world.insert_resource(SessionHooks {
        seriko_sink: seated_sink,
        ..NO_BODY
    });
    seat_sink(&mut world, sink.clone());
    let (gap_tx, gap) = reply_channel();
    gap_tx
        .send(TalkGap::Reached {
            marked: None,
            script: None,
        })
        .unwrap();
    world.put_first_seat_map(SkinSwitchInFlight {
        kind: SkinKind::Shell,
        target: SkinCandidate {
            dir: fixture.ghost().join("shell").join(to),
            folder: to.to_owned(),
            name: None,
            hidden: false,
            shared: false,
        },
        stage: SkinSwitchStage::Waiting {
            gap: Some(gap),
            gap_result: None,
            build: mpsc::channel().1,
            built: Some(new),
        },
    });
    let slot = SwapSlot::default();
    let mut wiring = headless_wiring_with(areka_actor::retained_channel().1, zero_clock());
    wiring.swap_slot = Arc::downgrade(&slot);
    wiring.static_binds = running;
    run_switch_phase(&mut wiring, GhostSeatId::FIRST, &mut world);
    assert_eq!(wiring.bind_resolver, names, "名前表も新しいシェルのもの");

    let flight = areka_placement::seat::take_from_seat_map::<SkinSwitchInFlight>(
        &mut world,
        GhostSeatId::FIRST,
    )
    .expect("頼んだ段の印");
    let SkinSwitchStage::Committed {
        finish: SwapFinish::Shell { boxes, .. },
        ..
    } = flight.stage
    else {
        panic!("差し替えを頼んだ")
    };
    boxes.hand_to(&mut text, &mut world);
    drop(world);
    sink.close().expect("seriko の受け口が在る");
    actor.join().expect("seriko が止まる");

    let records = records.lock().unwrap();
    let shows = records.iter().find_map(|command| match command {
        DisplayCommand::Rebased { shows, .. } => Some(shows),
        _ => None,
    });
    let shows = shows.expect("差し替えの合図");
    let faces = [0, 1].map(|scope: u32| {
        let key = ActorKey::from(scope.to_string());
        let shown = shows.iter().find(|show| show.scope == key);
        (
            shown.expect("スコープの合図").surface_id,
            text.state().current_surface(&key),
        )
    });
    Swapped {
        faces,
        last_of_kero: sink.last_surface(1),
        lenders: Arc::clone(wiring.static_binds.lenders()),
    }
}

/// 相手に絵が増えて借りた 5 番の番号が変わっても、読み直しで同じ絵に戻る。元の番号は、増えた絵の物になっている。
#[test]
fn a_shell_reload_returns_to_the_same_picture_after_the_lender_grew() {
    let fixture = fixture(&borrowing());
    let swapped = switch(&fixture, "own", &BOTH, || grow(&fixture), "own");
    let moved = swapped.faces[0].0.expect("面を出す");
    assert_ne!(moved, FACE, "前提: 番号が変わる");
    assert_eq!(swapped.faces, [(Some(moved), Some(moved)); 2]);
    assert_eq!([swapped.lent(0), swapped.lent(1)], [Some(5); 2]);
}

/// 隠れているスコープの最後の面も、読み直しで同じ絵の番号になる。
#[test]
fn a_shell_reload_renumbers_the_last_surface_of_a_hidden_scope_once() {
    let fixture = fixture(&borrowing());
    let hidden = [(0, "笑"), (1, "5"), (1, "-1")];
    let swapped = switch(&fixture, "own", &hidden, || grow(&fixture), "own");
    assert_eq!(swapped.faces[1], (None, None), "隠れたまま");
    let last = swapped.last_of_kero.expect("合成シェルの最後の面");
    assert_eq!(swapped.lenders.lent(last), Some((LenderId(1), 5)));
}

/// 別のシェルへは番号を引き継がず、前のシェルの番号が切り替え先に在っても、既定の面から始める。
#[test]
fn another_shell_never_inherits_an_assigned_number() {
    let fixture = fixture(&borrowing());
    let ghost = fixture.ghost();
    write_shell(&ghost, "other", &borrowing(), "");
    let plain = surface(0, "p20") + &surface(10, "p30") + &surface(FACE, "p50");
    write_shell(&ghost, "plain", &plain, "");

    let other = switch(&fixture, "own", &BOTH, || {}, "other");
    assert!(other.lenders.lent(FACE).is_some(), "前提: 同じ番号が在る");
    assert_eq!(
        other.faces,
        [(Some(1_000_000_000), Some(1_000_000_000)), (None, None)]
    );

    let plain = switch(&fixture, "own", &BOTH, || {}, "plain");
    assert_eq!(plain.faces, [(Some(0), Some(0)), (Some(10), Some(10))]);

    let number = FACE.to_string();
    let borrowed = switch(
        &fixture,
        "plain",
        &[(0, number.as_str()), (1, "0")],
        || {},
        "own",
    );
    assert_eq!(
        borrowed.faces[0], other.faces[0],
        "自前の番号も借りた絵にしない"
    );
}

/// 相手が消えてサーフェスが 1 つも無くなった合成シェルでは、前の番号を残さずに隠す。
#[test]
fn an_empty_composite_shell_hides_every_scope() {
    let fixture = fixture(&borrowing());
    let lender = fixture.ghost().join("shell").join("a");
    let gone = || std::fs::remove_dir_all(&lender).unwrap();
    let swapped = switch(&fixture, "own", &BOTH, gone, "own");
    assert_eq!(swapped.faces, [(None, None); 2]);
    assert_eq!(swapped.last_of_kero, None);
}

/// 普通のシェルどうしでは、在る番号を保ち、無い番号だけが既定の面へ戻る。最後の面は控えない。
#[test]
fn ordinary_shells_keep_existing_numbers_only() {
    let fixture = fixture(&(surface(0, "p20") + &surface(5, "p30") + &surface(7, "p50")));
    let next = surface(0, "p20") + &surface(5, "p50") + &surface(10, "p30");
    write_shell(&fixture.ghost(), "next", &next, "");
    let swapped = switch(&fixture, "own", &[(0, "5"), (1, "7")], || {}, "next");
    assert_eq!(swapped.faces, [(Some(5), Some(5)), (Some(10), Some(10))]);
    assert_eq!(swapped.last_of_kero, None);
}

/// 差し替えた後に足すスコープは、差し替えた先の合成シェルから借りる。
#[test]
fn a_scope_added_after_a_switch_borrows_from_the_new_shell() {
    let fixture = fixture(&surface(0, "p20"));
    let own = surface(0, "p30") + &alias("char2", "10,[b:5]");
    write_shell(&fixture.ghost(), "next", &own, "");
    let source = shell_of(built(&fixture, "next")).shell_source;
    let (shell, width, _) = fixture.add(source.expect("面の表の元"), 2, &[0, 1]);
    let lent = shell.emo_world.lenders().lent(shell.initial_surface_id);
    assert_eq!((lent, width), (Some((LenderId(1), 5)), 50));
}

/// 席に据えた seriko 1 つぶん。
pub(super) struct Seated {
    pub(super) sink: SerikoSink,
    pub(super) actor: ActorHandle,
    pub(super) records: Records,
}

/// 合成シェル `own` を `carry` つきで装着し、本物の表を持つ seriko を据えた世界。
pub(super) fn attach(
    fixture: &Fixture,
    carry: Option<ShellCarry>,
) -> (crate::spine::GpuPermit, World, RuntimeWiring, Seated) {
    let (gpu, mut world, _) = gpu_attach_world();
    world.insert_resource(wintf::ecs::FrameTime(at_ms(1_000)));
    world.insert_resource(SessionHooks {
        seriko_sink: seated_sink,
        ..NO_BODY
    });
    let (assets, _) = fixture.boot(&[0, 1]);
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (sink, actor) = spawn_seriko(
        SurfaceResolver::from_keys(assets.boxes.aliases.clone()),
        assets.static_binds.clone(),
        assets.bind_resolver.clone(),
        SerikoLoopConfig::disabled(),
        out,
    );
    seat_sink(&mut world, sink.clone());
    let text = TextLayerRuntime::new(TextLayerConfig::default());
    let mut wiring = wiring_with(assets, Rc::new(RefCell::new(text)), EmoPresenter::new());
    wiring.shell_carry = carry;
    run_attach_phase(&mut wiring, GhostSeatId::FIRST, &mut world);
    assert!(wiring.attached(), "前提: 装着が済んでいる");
    let seated = Seated {
        sink,
        actor,
        records,
    };
    (gpu, world, wiring, seated)
}

/// seriko が出した指令を表示層へ当てる。
pub(super) fn present(world: &mut World, wiring: &mut RuntimeWiring, records: &Records) {
    for command in records.lock().unwrap().iter() {
        let command = crate::adapter::map_display_command(command.clone()).expect("数のスコープ");
        wiring.presenter.apply(world, command);
    }
}

/// スコープ 0 に `a` の 5 番を出し、スコープ 1 は `a` の 5 番を出してから隠し、`edit` の後にゴーストを読み直す。
/// 読み直した後に出た（スコープ, 面）・スコープ 1 の最後の面・新しい借り口の表を返す。
fn reload_ghost(
    fixture: &Fixture,
    edit: impl FnOnce(),
) -> (
    Vec<(String, u32)>,
    Option<u32>,
    Arc<areka_emo_compose::Lenders>,
) {
    let carry = {
        let (_gpu, mut world, mut wiring, mut seated) = attach(fixture, None);
        for cue in [emote(0, "笑"), emote(1, "5"), emote(1, "-1")] {
            seated.sink.emit(cue);
        }
        seated.sink.close().expect("seriko の受け口が在る");
        seated.actor.join().expect("seriko が止まる");
        present(&mut world, &mut wiring, &seated.records);
        world.put_first_seat_map(wiring);
        capture_for_reload(&world, Some(GhostSeatId::FIRST), true).expect("控える")
    };
    assert_eq!((carry.surface(0), carry.surface(1)), (Some(FACE), None));
    assert_eq!((carry.hidden(0), carry.hidden(1)), (None, Some(FACE)));

    edit();
    let (_gpu, _world, wiring, seated) = attach(fixture, Some(carry));
    seated.sink.close().expect("seriko の受け口が在る");
    seated.actor.join().expect("seriko が止まる");
    let shows = (seated.records.lock().unwrap().iter())
        .filter_map(|command| match command {
            DisplayCommand::Show {
                scope, surface_id, ..
            } => Some((scope.to_string(), *surface_id)),
            _ => None,
        })
        .collect();
    let lenders = Arc::clone(wiring.static_binds.lenders());
    (shows, seated.sink.last_surface(1), lenders)
}

/// 相手に絵が増えた後のゴーストの読み直しで、出ている面も隠れているスコープの最後の面も同じ絵に戻る。
#[test]
fn a_ghost_reload_returns_to_the_same_pictures_after_the_lender_grew() {
    let fixture = fixture(&borrowing());
    let (shows, hidden, lenders) = reload_ghost(&fixture, || grow(&fixture));
    let faces: Vec<_> = shows
        .iter()
        .map(|(s, id)| (s.as_str(), lenders.lent(*id)))
        .collect();
    let same = Some((LenderId(1), 5));
    assert_eq!(
        faces,
        [("0", same)],
        "隠れているスコープは出さない: {shows:?}"
    );
    assert_ne!(shows[0].1, FACE, "前提: 番号が変わる");
    assert_eq!(hidden.map(|id| lenders.lent(id)), Some(same));
}

/// 無くなった面は、別名で引いた既定の面へ戻る。隠れているスコープの最後の面は忘れる。
#[test]
fn a_ghost_reload_falls_back_to_the_borrowed_default() {
    let fixture = fixture(&borrowing());
    let shrink = || write_shell(&fixture.ghost(), "a", &surface(0, "p20"), "");
    let (shows, hidden, lenders) = reload_ghost(&fixture, shrink);
    let faces: Vec<_> = shows
        .iter()
        .map(|(s, id)| (s.as_str(), lenders.lent(*id)))
        .collect();
    assert_eq!(faces, [("0", Some((LenderId(1), 0)))]);
    assert_eq!(hidden, None);
}

/// 相手が消えて面が 1 つも無くなれば、何も出さず、前の番号も残さない。
#[test]
fn a_ghost_reload_into_an_empty_composite_shell_shows_nothing() {
    let fixture = fixture(&borrowing());
    let lender = fixture.ghost().join("shell").join("a");
    let gone = || std::fs::remove_dir_all(&lender).unwrap();
    let ((shows, hidden, _), events) = log_capture_kit::capture(|| reload_ghost(&fixture, gone));
    assert_eq!((shows, hidden), (Vec::new(), None));
    let skipped = events
        .iter()
        .filter(|e| e.field_str("event") == Some("reload_shell_skipped"));
    let candidates: Vec<_> = skipped.map(|e| e.field("candidates")).collect();
    assert_eq!(candidates, [Some("[]")]);
}
