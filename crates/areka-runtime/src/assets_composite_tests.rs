//! 合成シェルの起動の資産: 借りたサーフェスと着せ替えが実行系の道まで届くこと、相手が欠けても組めること、
//! 測りと同じ最初の面を選ぶこと。

// bake の WIC デコードに要る COM は、テストのプロセスの寿命の MTA（`crash_report_test_support`）が持つ。
use areka_emo_compose::BindSet;
use areka_emo_text::actor::SurfaceRef;
use areka_emo_text::state::SurfaceKeyOutcome;
use areka_ghost::BasewareRoots;
use areka_parsers::shell::LenderId;
use areka_placement::descript_window_keys::read_default_surfaces;
use areka_placement::measure::{MeasureScaling, measure_scope_sizes};
use areka_placement::resolver::ScopeInput;
use areka_seriko::{DisplayCommand, MockSurfaceOutput, SerikoLoopConfig, spawn_seriko};
use dola::cue::test_support::carrier_cue;
use dola::cue::{CueCommand, CueSink, TalkCue};
use dola::time::testing::at_ms;
use log_capture_kit::{CapturedEvent, ExpectField, capture};
use temp_path_kit::TempPath;

use super::*;
use crate::sample_test_support::emo2_balloon_root;
use crate::scope_build::{ScopeBuildRequest, build_scope};
use crate::shell_box_assets::resolve_for_text;
use crate::shell_locator::RootsShellLocator;

const NO_SURFACE: &str = "composite_scope_without_surface";

/// 0 番が 20×20・5 番が 50×50。着せ替えの 10 番は初めから着ていて、11 番は着けている間だけ動く。
const DRESSED: &str = "surface0\n{\nelement0,overlay,p20.png,0,0\n}\n\
    surface5\n{\nelement0,overlay,p50.png,0,0\n\
    animation10.interval,bind\nanimation10.pattern0,overlay,0,0,0,0\n\
    animation11.interval,bind+always\nanimation11.pattern0,overlay,0,0,0,0\n\
    animation11.pattern1,overlay,0,100,5,0\nanimation11.pattern2,overlay,0,100,0,0\n}\n";

/// 根の `ghost/g/shell/` に、合成シェル `own`・相手 `a`（sakura の着せ替え）・`b`（kero の着せ替え）・
/// 0 番の絵が壊れた `torn` を置く。
pub(crate) struct Fixture {
    root: TempPath,
    pub(crate) defaults: DefaultSurfaces,
}

pub(crate) fn alias(side: &str, row: &str) -> String {
    format!("{side}.surface.alias\n{{\n{row}\n}}\n")
}

pub(crate) fn surface(id: u32, picture: &str) -> String {
    format!("surface{id}\n{{\nelement0,overlay,{picture}.png,0,0\n}}\n")
}

/// `shell/<folder>/` を書く。絵は 20・30・50 の四角と、読めない `broken.png`。
pub(crate) fn write_shell(ghost: &Path, folder: &str, surfaces: &str, descript: &str) {
    let dir = ghost.join("shell").join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    let surfaces = format!("charset,UTF-8\n{surfaces}");
    std::fs::write(dir.join("surfaces.txt"), surfaces).unwrap();
    let descript = format!("charset,UTF-8\nseriko.use_self_alpha,1\n{descript}");
    std::fs::write(dir.join("descript.txt"), descript).unwrap();
    for side in [20, 30, 50] {
        image::RgbaImage::from_pixel(side, side, image::Rgba([200, 30, 30, 255]))
            .save(dir.join(format!("p{side}.png")))
            .unwrap();
    }
    std::fs::write(dir.join("broken.png"), b"not a png").unwrap();
}

pub(crate) fn fixture(own: &str) -> Fixture {
    let root = TempPath::under_target("assets-composite");
    let ghost = root.path().join("ghost").join("g");
    let master = ghost.join("ghost").join("master");
    std::fs::create_dir_all(&master).unwrap();
    std::fs::write(
        master.join("descript.txt"),
        "charset,UTF-8\nkero.name,kero\n",
    )
    .unwrap();
    let binds = |side: &str, category: &str| {
        format!(
            "{side}.bindgroup10.name,{category},赤\n{side}.bindgroup10.default,1\n{side}.bindgroup11.name,{category},青\n"
        )
    };
    for (folder, surfaces, descript) in [
        ("own", own.to_owned(), String::new()),
        ("a", DRESSED.to_owned(), binds("sakura", "服")),
        ("b", DRESSED.to_owned(), binds("kero", "帽子")),
        ("torn", surface(0, "broken"), String::new()),
    ] {
        write_shell(&ghost, folder, &surfaces, &descript);
    }
    Fixture {
        root,
        defaults: DefaultSurfaces::builtin(),
    }
}

impl Fixture {
    pub(crate) fn ghost(&self) -> std::path::PathBuf {
        self.root.path().join("ghost").join("g")
    }

    pub(crate) fn roots(&self) -> BasewareRoots {
        BasewareRoots::single(self.root.path().to_path_buf())
    }

    fn locator(&self) -> RootsShellLocator {
        let roots = self.roots();
        RootsShellLocator::new(move || roots)
    }

    pub(crate) fn boot(&self, scopes: &[u32]) -> (BootAssets, Vec<CapturedEvent>) {
        let (assets, events) = capture(|| {
            build_boot_assets_with_shell(
                &self.ghost(),
                &emo2_balloon_root(),
                scopes,
                96,
                96,
                Some("own"),
                &self.locator(),
                &self.defaults,
                ComposeMode::U8,
            )
        });
        (assets.expect("起動の資産を組める"), events)
    }

    pub(crate) fn measure(&self, scopes: &[usize]) -> (Vec<ScopeInput>, Vec<CapturedEvent>) {
        let (ghost_dir, locator) = (self.ghost(), self.locator());
        let source = ShellSource {
            dir: &ghost_dir.join("shell").join("own"),
            ghost_dir: &ghost_dir,
            locator: &locator,
        };
        let (sizes, events) = capture(|| {
            let balloon = emo2_balloon_root();
            measure_scope_sizes(&source, &balloon, scopes, &self.defaults, &|_| {
                MeasureScaling::IDENTITY
            })
        });
        (sizes.expect("測れる").scopes, events)
    }

    /// 起動の後で `scope` を 1 つ足す。
    pub(crate) fn add(
        &self,
        source: ShellWorldSource,
        scope: u32,
        open: &[usize],
    ) -> (ScopeAssets, i32, Vec<CapturedEvent>) {
        let request = ScopeBuildRequest {
            scope,
            shell: source,
            default_surfaces: self.defaults.clone(),
            open_scopes: open.to_vec(),
            ghost_root: self.ghost(),
            balloon_root: emo2_balloon_root(),
            author_dpi: areka_placement::AuthorDpi::DEFAULT,
            compose_mode: ComposeMode::U8,
        };
        let (built, events) = capture(|| build_scope(&request));
        let built = built.expect("スコープを足せる");
        (built.shell, built.sizes.char_size.w, events)
    }
}

/// 最初に出すサーフェスの無い記録の（水準, スコープ, 候補）。
pub(crate) fn no_surface(events: &[CapturedEvent]) -> Vec<(tracing::Level, String, String)> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some(NO_SURFACE))
        .map(|e| {
            let field = |name| e.expect_field(name).to_owned();
            (e.level, field("scope"), field("candidates"))
        })
        .collect()
}

pub(crate) fn missing(scope: &str, candidates: &str) -> (tracing::Level, String, String) {
    (tracing::Level::ERROR, scope.into(), candidates.into())
}

/// 最初に出す面の（借り口, 相手での番号）。
fn first_lent(shell: &ScopeAssets) -> Option<(LenderId, u32)> {
    shell.emo_world.lenders().lent(shell.initial_surface_id)
}

fn first_width(shell: &ScopeAssets) -> u32 {
    shell.emo_world.extent(shell.initial_surface_id).w
}

fn emote(actor: &str, key: &str) -> TalkCue {
    let command = CueCommand::Emote { key: key.into() };
    TalkCue {
        command,
        ..carrier_cue(actor, "", &[])
    }
}

/// sakura と kero が別の相手から借りる合成シェルで、`\s` と `\![bind]` が借りた番号と着せ替えの鍵で出る。
#[test]
fn surfaces_and_dresses_of_two_lenders_reach_the_display_commands() {
    let own = alias("sakura", "0,[a:sakura.0]\n笑,[a:sakura.5]")
        + &alias("kero", "10,[b:kero.0]\n笑,[b:kero.5]");
    let fixture = fixture(&own);
    let (assets, events) = fixture.boot(&[0, 1]);
    assert_eq!(no_surface(&events), [], "{events:?}");
    assert_eq!(first_lent(&assets.shells[0]), Some((LenderId(1), 0)));
    assert_eq!(first_lent(&assets.shells[1]), Some((LenderId(2), 0)));

    let lenders = assets.shells[0].emo_world.lenders().clone();
    let gate = |lender, bindgroup| lenders.gate_of(LenderId(lender), bindgroup).unwrap();
    let text = SurfaceResolver::from_keys(assets.boxes.aliases.clone());
    let laughing = |actor: &str| {
        let key = SurfaceRef::Key("笑");
        match resolve_for_text(&text, &assets.boxes.surface_ids, &actor.into(), key) {
            SurfaceKeyOutcome::Show(id) => id,
            other => panic!("文字の置き場所も借りた面に解ける: {other:?}"),
        }
    };
    let faces = ["0", "1"].map(laughing);
    assert_eq!(
        faces.map(|id| lenders.lent(id)),
        [Some((LenderId(1), 5)), Some((LenderId(2), 5))]
    );

    let config = SerikoLoopConfig {
        shell_table: assets.loop_tables.shell,
        text_routing: assets.boxes.text_routing(),
        ..SerikoLoopConfig::disabled()
    };
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        assets.resolver,
        assets.static_binds,
        assets.bind_resolver,
        config,
        out,
    );
    sink.emit(emote("0", "笑"));
    sink.emit(emote("1", "笑"));
    sink.emit(carrier_cue("0", "bind", &["服", "赤", "0"]));
    sink.emit(carrier_cue("1", "bind", &["帽子", "青", "1"]));
    sink.send_tick(at_ms(0));
    sink.send_tick(at_ms(150));
    sink.close().expect("Close を送れる");
    handle.join().expect("Close で正常終了する");

    let shows: Vec<(String, u32, BindSet, bool)> = records
        .lock()
        .unwrap()
        .iter()
        .filter_map(|command| match command {
            DisplayCommand::Show {
                scope,
                surface_id,
                binds,
                pattern,
            } => Some((
                scope.to_string(),
                *surface_id,
                binds.clone(),
                pattern.is_empty(),
            )),
            _ => None,
        })
        .collect();
    let set = |gates: &[u32]| BindSet::from_ids(gates.iter().copied());
    let (a10, b10, b11) = (gate(1, 10), gate(2, 10), gate(2, 11));
    let at = |scope: &str, binds: &[u32], still| {
        let face = faces[usize::from(scope == "1")];
        (scope.to_owned(), face, set(binds), still)
    };
    assert_eq!(
        shows,
        [
            at("0", &[a10, b10], true),
            at("1", &[a10, b10], true),
            at("0", &[b10], true),
            at("1", &[a10, b11], true),
            // 着けた着せ替えの鍵で、借りた面のアニメーションが動く。
            at("1", &[a10, b11], false),
        ]
    );
}

/// 相手が見つからなくても起動の資産を組め、出せる面の無いスコープごとに記録が 1 行だけ残る。測りは残さない。
#[test]
fn a_missing_lender_boots_with_one_error_per_scope_without_a_surface() {
    let fixture = fixture(&(surface(0, "p30") + &alias("kero", "10,[gone:0]")));
    let (assets, events) = fixture.boot(&[0, 1]);
    assert_eq!(first_width(&assets.shells[0]), 30);
    assert_eq!(first_width(&assets.shells[1]), 0);
    assert_eq!(no_surface(&events), [missing("1", "[10]")]);

    let (sizes, events) = fixture.measure(&[0, 1]);
    assert_eq!(sizes[1].char_size, sizes[0].char_size, "窓は作る");
    assert_eq!(no_surface(&events), []);
}

/// 後から足すスコープは自分の分だけを記録し、起動で記録したほかのスコープの分をくり返さない。
#[test]
fn an_added_scope_records_only_its_own_missing_surface() {
    let own = surface(0, "p30") + &alias("kero", "10,[gone:0]") + &alias("char2", "10,[a:5]");
    let fixture = fixture(&own);
    let (assets, _) = fixture.boot(&[0, 1]);
    let source = assets.shell_source.expect("面の表の元が残る");

    let (shell, width, events) = fixture.add(source.clone(), 2, &[0, 1]);
    assert_eq!(no_surface(&events), []);
    assert_eq!(first_lent(&shell), Some((LenderId(2), 5)));
    assert_eq!((width, first_width(&shell)), (50, 50));

    let (_, width, events) = fixture.add(source, 3, &[0, 1, 2]);
    assert_eq!(no_surface(&events), [missing("3", "[10]")]);
    assert_eq!(width, 30, "スコープ 0 の大きさ");
}

/// 0 と 1 に出せる面が無ければ、足すスコープの代わりの大きさは開いているスコープのうち測れる最も小さい番号から取る。
#[test]
fn an_added_scope_without_a_surface_takes_the_size_of_the_lowest_open_scope() {
    let own =
        alias("kero", "10,[gone:0]") + &alias("char2", "10,[a:5]") + &alias("char4", "10,[a:0]");
    let fixture = fixture(&own);
    let (assets, _) = fixture.boot(&[0, 1, 2, 4]);
    let source = assets.shell_source.expect("面の表の元が残る");
    for (open, width) in [
        (vec![0, 1, 4, 2], 50),
        (vec![0, 1, 4], 20),
        (vec![0, 1], 200),
    ] {
        let (_, got, _) = fixture.add(source.clone(), 3, &open);
        assert_eq!(got, width, "{open:?}");
    }
}

/// 借りた絵が読めない候補と、大きすぎて組めない候補を、測りも表示も戻り先も同じに飛ばす。
#[test]
fn the_first_surface_has_the_measured_size_even_past_an_unreadable_picture() {
    let own = surface(0, "p30")
        + "surface12\n{\nelement0,overlay,p20.png,40000,0\n}\n"
        + &alias("kero", "13,[torn:0]\n10,[a:5]")
        + &alias("char2", "10,[a:0]");
    let mut fixture = fixture(&own);
    let kv = areka_parsers::kv::parse_kv(
        "kero.seriko.defaultsurface,13\nchar2.seriko.defaultsurface,12\n",
    );
    fixture.defaults = read_default_surfaces(&kv);
    let (assets, events) = fixture.boot(&[0, 1, 2]);
    assert_eq!(no_surface(&events), []);
    let widths: Vec<u32> = assets.shells.iter().map(first_width).collect();
    assert_eq!(widths, [30, 50, 20]);
    let (sizes, _) = fixture.measure(&[0, 1, 2]);
    assert_eq!(
        sizes.iter().map(|s| s.char_size.w).collect::<Vec<_>>(),
        [30, 50, 20]
    );
    for shell in &assets.shells {
        assert_eq!(
            assets.boxes.fallback_candidates[&ActorKey::from(shell.scope.to_string())],
            [shell.initial_surface_id]
        );
    }
    let source = assets.shell_source.expect("面の表の元が残る");
    for (scope, width) in [(1, 50), (2, 20)] {
        let (added, got, _) = fixture.add(source.clone(), scope, &[0]);
        assert_eq!((first_width(&added), got), (width as u32, width));
    }
}

/// 合成シェルでなければ、最初の面と戻り先は descript と組み込みの番号のままで、無くても記録しない。
#[test]
fn a_shell_that_borrows_nothing_keeps_its_candidates_and_records_nothing() {
    let mut fixture = fixture(&(surface(0, "p30") + &alias("kero", "12,[0]")));
    let kv = areka_parsers::kv::parse_kv("kero.seriko.defaultsurface,12\n");
    fixture.defaults = read_default_surfaces(&kv);
    let (assets, events) = fixture.boot(&[0, 1]);
    assert_eq!(assets.shells[1].initial_surface_id, 12);
    assert_eq!(
        assets.boxes.fallback_candidates[&ActorKey::from("1")],
        [12, 10]
    );
    let source = assets.shell_source.expect("面の表の元が残る");
    let (added, _, added_events) = fixture.add(source, 1, &[0]);
    assert_eq!(added.initial_surface_id, 12);
    assert_eq!(no_surface(&events), []);
    assert_eq!(no_surface(&added_events), []);
}

/// 大きすぎて飛ばした候補の記録は、同じ候補を持つスコープが何人いても表示の読みに 1 行だけ残り、測りには残らない。
#[test]
fn an_oversized_candidate_is_recorded_once_by_the_display_and_never_by_the_measure() {
    let own = surface(0, "p30")
        + "surface12\n{\nelement0,overlay,p20.png,40000,0\n}\n"
        + &alias("kero", "10,[a:5]")
        + &alias("char2", "10,[a:0]");
    let mut fixture = fixture(&own);
    let kv = areka_parsers::kv::parse_kv(
        "kero.seriko.defaultsurface,12\nchar2.seriko.defaultsurface,12\n",
    );
    fixture.defaults = read_default_surfaces(&kv);
    let errors = |events: &[CapturedEvent]| {
        let errors = events.iter().filter(|e| e.level == tracing::Level::ERROR);
        errors
            .map(|e| e.field("surface_id").unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    let (assets, events) = fixture.boot(&[0, 1, 2]);
    assert_eq!(errors(&events), ["12"], "{events:?}");
    let widths: Vec<u32> = assets.shells.iter().map(first_width).collect();
    assert_eq!(widths, [30, 50, 20]);
    let (_, events) = fixture.measure(&[0, 1, 2]);
    assert_eq!(errors(&events), [""; 0], "{events:?}");
}

/// 名指しの候補の（スコープ, 出す面の（借り口, 相手での番号）か、出せないときの候補）。
fn naming_of(assets: &BootAssets, scope: &str) -> Result<(LenderId, u32), Vec<u32>> {
    let naming = &assets.naming_defaults;
    let candidates = naming.written.get(&ActorKey::from(scope));
    let candidates = candidates.unwrap_or(&naming.others);
    let lenders = assets.shells[0].emo_world.lenders();
    let first = candidates.first().and_then(|&id| lenders.lent(id));
    first.ok_or_else(|| candidates.clone())
}

/// 名指しの候補は、窓の無いスコープでも最初に出す面と同じ決まりで選ぶ。別名だけ・まとめ書きだけ・descript と
/// 別名の両方のどれでも借りた面になる。出せる面が無ければ元の番号が残る。
#[test]
fn naming_candidates_follow_the_first_surface_of_every_scope_without_a_window() {
    let own = surface(0, "p30")
        + "surface12\n{\nelement0,overlay,p20.png,40000,0\n}\n"
        + &alias("char2", "10,[a:0]")
        + &alias("char3", "*,[lent:*]")
        + &alias("char4", "15,[a:5]\n10,[a:0]")
        + &alias("char5", "10,[gone:0]")
        + &alias("char6", "10,[a:5]");
    let mut fixture = fixture(&own);
    let lent = surface(10, "p50");
    write_shell(&fixture.ghost(), "lent", &lent, "");
    let kv = areka_parsers::kv::parse_kv(
        "char4.seriko.defaultsurface,15\nchar6.seriko.defaultsurface,12\nchar7.seriko.defaultsurface,12\n",
    );
    fixture.defaults = read_default_surfaces(&kv);
    let (assets, events) = fixture.boot(&[0]);
    assert_eq!(no_surface(&events), [], "窓の無いスコープは記録しない");

    let (a, number) = naming_of(&assets, "4").unwrap();
    assert_eq!(number, 5);
    assert_eq!(naming_of(&assets, "2"), Ok((a, 0)));
    let (bulk, number) = naming_of(&assets, "3").unwrap();
    assert_eq!((bulk != a, number), (true, 10));
    assert_eq!(naming_of(&assets, "5"), Err(vec![10]));
    assert_eq!(
        naming_of(&assets, "6"),
        Ok((a, 5)),
        "大きすぎる 12 は飛ばす"
    );
    assert_eq!(
        naming_of(&assets, "7"),
        Err(vec![10]),
        "大きすぎる 12 は残さない"
    );
    assert_eq!(naming_of(&assets, "8"), Err(vec![10]));

    let source = assets.shell_source.clone().expect("面の表の元が残る");
    for scope in [2, 3, 4, 6] {
        let (added, ..) = fixture.add(source.clone(), scope, &[0]);
        let naming = naming_of(&assets, &scope.to_string());
        assert_eq!(naming.ok(), first_lent(&added), "足した窓の最初の面");
    }
}

/// 合成シェルでなければ、名指しの候補は descript と組み込みの番号だけから決まり、別名は見ない。
#[test]
fn a_shell_that_borrows_nothing_names_from_the_descript_only() {
    let own = surface(0, "p30") + &alias("char2", "10,[0]") + &alias("char3", "10,[0]");
    let mut fixture = fixture(&own);
    let kv = areka_parsers::kv::parse_kv("char2.seriko.defaultsurface,30\n");
    fixture.defaults = read_default_surfaces(&kv);
    let (assets, _) = fixture.boot(&[0, 1]);
    let expected = NamingDefaults {
        written: [(ActorKey::from("2"), vec![30, 10])].into(),
        others: vec![10],
    };
    assert_eq!(assets.naming_defaults, expected);
}

#[path = "assets_composite_dress_tests.rs"]
mod dress_tests;
