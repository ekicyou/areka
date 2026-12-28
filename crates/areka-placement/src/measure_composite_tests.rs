//! 合成シェルの測り: 借りたサーフェスの大きさ・測れないスコープの大きさの順・残す記録が既定の面が無いことだけなこと。
//! 合成シェルでないシェルは、同じ書き方の別名が在っても測りと失敗が変わらないこと。

use std::path::{Path, PathBuf};

use areka_emo_present::shell_locator::{
    LentTier, LocateMiss, LocatedShell, ShellHome, ShellLocator,
};
use areka_emo_present::shell_target::load_shell_target_from;
use areka_parsers::shell::LenderName;
use log_capture_kit::{CapturedEvent, ExpectField, capture, expect_one};

use super::*;
use crate::descript_window_keys::read_default_surfaces;
use crate::sample_test_support::{
    BALLOON0_H, BALLOON0_W, BALLOON1_H, BALLOON1_W, SCOPE0_H, SCOPE0_W, balloon_root, emo2_root,
};
use crate::shared_test_support::{TempDir, write_self_alpha_one_descript};
use crate::test_support::{kv, synth_declared_dpi_ghost, with_com_initialized};

const BIG: (i32, i32) = (SCOPE0_W, SCOPE0_H);
const WIDE: (i32, i32) = (BALLOON0_W, BALLOON0_H);
const SMALL: (i32, i32) = (BALLOON1_W, BALLOON1_H);
const NOWHERE: (i32, i32) = (200, 200);

/// 借りる側のゴーストの `shell/<名前>` だけを探す口。
struct InHome;

impl ShellLocator for InHome {
    fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome) {
        let key = shell_dir.to_string_lossy().into_owned();
        (key, ShellHome::Ghost(ghost_dir.to_path_buf()))
    }

    fn locate(&self, home: &ShellHome, name: &LenderName) -> Result<LocatedShell, LocateMiss> {
        let ShellHome::Ghost(ghost_dir) = home else {
            panic!("このゴーストの中だけ: {home:?}");
        };
        let dir = ghost_dir.join("shell").join(name.shell());
        if !dir.is_dir() {
            return Err(LocateMiss {
                searched: vec![dir],
                reason: "no_shell",
            });
        }
        Ok(LocatedShell {
            key: dir.to_string_lossy().into_owned(),
            dir,
            tier: LentTier::Home,
            home: home.clone(),
        })
    }
}

/// `shell/own`（`surfaces.txt` は `own`）・0・5・10 番を持つ `shell/lender`・0 番の絵が壊れた `shell/torn`。
fn ghost(own: &str) -> TempDir {
    let ghost = TempDir::new();
    let shell = |name: &str, surfaces: &str| {
        let dir = ghost.path().join("shell").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("surfaces.txt"), surfaces).unwrap();
        write_self_alpha_one_descript(&dir, "seriko.use_self_alpha");
        for (from, to) in [
            (emo2_root().join("shell/master/surface0.png"), "big.png"),
            (balloon_root().join("balloons0.png"), "wide.png"),
            (balloon_root().join("balloonk0.png"), "small.png"),
        ] {
            std::fs::copy(from, dir.join(to)).unwrap();
        }
        dir
    };
    shell(
        "lender",
        &(surface(0, "big") + &surface(5, "wide") + &surface(10, "small")),
    );
    let torn = shell("torn", &surface(0, "broken"));
    std::fs::write(torn.join("broken.png"), b"not a png").unwrap();
    shell("own", own);
    ghost
}

fn surface(id: u32, picture: &str) -> String {
    format!("surface{id}\n{{\nelement0,overlay,{picture}.png,0,0\n}}\n")
}

fn alias(side: &str, row: &str) -> String {
    format!("{side}.surface.alias\n{{\n{row}\n}}\n")
}

fn own_dir(ghost: &TempDir) -> PathBuf {
    ghost.path().join("shell").join("own")
}

type Sizes = Result<Vec<(i32, i32)>, PlacementError>;

/// `own` をスコープ `scopes` で測り、キャラクターの大きさの並びと記録を返す。
fn measure(
    ghost: &TempDir,
    scopes: &[usize],
    defaults: &DefaultSurfaces,
) -> (Sizes, Vec<CapturedEvent>) {
    let dir = own_dir(ghost);
    let source = ShellSource {
        dir: &dir,
        ghost_dir: ghost.path(),
        locator: &InHome,
    };
    let mut result = None;
    with_com_initialized(|| {
        result = Some(capture(|| {
            measure_scope_sizes(&source, &balloon_root(), scopes, defaults, &|_| {
                MeasureScaling::IDENTITY
            })
        }));
    });
    let (sizes, events) = result.expect("測りを行った");
    let sizes = sizes.map(|sizes| {
        let kept: Vec<usize> = sizes.scopes.iter().map(|s| s.scope).collect();
        assert_eq!(kept, scopes, "どのスコープの窓も作る");
        let size = |s: &ScopeInput| (s.char_size.w, s.char_size.h);
        sizes.scopes.iter().map(size).collect()
    });
    (sizes, events)
}

type Tables<'a> = (&'a EmoWorld, &'a AtlasTable);

/// `own` の面の表とスコープ `scope` のバルーンの面の表を組んで `body` へ渡す。
fn with_tables(ghost: &TempDir, scope: u32, body: impl FnOnce(Tables<'_>, Tables<'_>)) {
    with_com_initialized(|| {
        let decoder = WicDecoderArm::new().unwrap();
        let dir = own_dir(ghost);
        let source = ShellSource {
            dir: &dir,
            ghost_dir: ghost.path(),
            locator: &InHome,
        };
        let mut target = load_shell_target_from(&source, &decoder, LoadMode::Measure).unwrap();
        let atlas = target.atlas().clone();
        let world = target.take_world();
        let balloon = build_balloon_target_from_faces_quiet(
            &balloon_root(),
            &decoder,
            &resolve_balloon_faces_quiet(&balloon_root(), scope).unwrap(),
            load_balloon_declarations_quiet(&balloon_root()),
            areka_emo_compose::ComposeMode::U8,
        )
        .unwrap();
        body((&world, &atlas), (&balloon.0, &balloon.1));
    });
}

/// 合成シェル `own` を測り、記録が 0 行なのを確かめて大きさを返す。
#[track_caller]
fn composite_sizes(own: &str, scopes: &[usize]) -> Vec<(i32, i32)> {
    let (sizes, events) = measure(&ghost(own), scopes, &DefaultSurfaces::builtin());
    assert!(events.is_empty(), "測りは記録を出さない: {events:?}");
    sizes.expect("合成シェルの測りは通る")
}

#[test]
fn a_number_borrowed_by_the_scope_alias_is_measured_as_the_first_surface() {
    let own = surface(0, "small") + &alias("kero", "10,[lender:0]");
    assert_eq!(composite_sizes(&own, &[0, 1]), [SMALL, BIG]);
    // 別名は書いたスコープだけに効く。
    assert_eq!(composite_sizes(&own, &[0, 2]), [SMALL, SMALL]);
}

#[test]
fn a_number_borrowed_in_bulk_is_measured_as_the_first_surface() {
    let own = alias("sakura", "*,[lender:*]") + &alias("kero", "*,[lender:*]");
    assert_eq!(composite_sizes(&own, &[0, 1]), [BIG, SMALL]);
}

#[test]
fn an_own_surface_wins_over_the_alias_of_the_same_number() {
    let own = surface(0, "small") + &surface(10, "wide") + &alias("kero", "10,[lender:0]");
    assert_eq!(composite_sizes(&own, &[0, 1]), [SMALL, WIDE]);
}

#[test]
fn a_scope_without_its_own_surface_takes_scope_0_then_the_lowest_measured_then_200() {
    let missing = "10,[gone:0]";
    let own = surface(0, "small") + &surface(10, "wide");
    assert_eq!(
        composite_sizes(&(own + &alias("kero", missing)), &[0, 1]),
        [SMALL, WIDE]
    );

    let own = surface(0, "small") + &alias("kero", missing);
    assert_eq!(composite_sizes(&own, &[0, 1]), [SMALL, SMALL]);

    // スコープ 0・1 が無く、2 と 3 が別の大きさ。
    let own = alias("kero", missing)
        + &alias("char2", "10,[lender:5]")
        + &alias("char3", "10,[lender:0]");
    assert_eq!(
        composite_sizes(&own, &[0, 1, 2, 3]),
        [WIDE, WIDE, WIDE, BIG]
    );

    assert_eq!(
        composite_sizes(&alias("kero", missing), &[0, 1, 2]),
        [NOWHERE; 3]
    );
}

#[test]
fn a_borrowed_surface_without_a_readable_picture_is_passed_over() {
    let own = surface(0, "small") + &alias("kero", "12,[torn:0]\n10,[lender:5]");
    let defaults = read_default_surfaces(&kv(&[("kero.seriko.defaultsurface", "12")]));
    let (sizes, events) = measure(&ghost(&own), &[0, 1], &defaults);
    assert_eq!(sizes.unwrap(), [SMALL, WIDE]);
    // 絵の無い element の `debug!` は、面の表に絵を結ぶたびに出る。
    let loud: Vec<_> = events
        .iter()
        .filter(|e| e.level < tracing::Level::DEBUG)
        .collect();
    assert!(loud.is_empty(), "測りは記録を出さない: {loud:?}");
}

#[test]
fn a_shell_that_borrows_nothing_keeps_its_measure_and_its_failures() {
    // 数字の別名が在っても、合成シェルでなければ最初の面には使わない。
    let own = surface(0, "small") + &surface(5, "wide") + &alias("kero", "10,[5]");
    let (sizes, events) = measure(&ghost(&own), &[0, 1], &DefaultSurfaces::builtin());
    assert_eq!(sizes.unwrap(), [SMALL, SMALL]);
    expect_one(&events, "スコープの採寸合成に失敗");

    for (own, reason) in [
        (surface(5, "wide"), "surface 0 の合成失敗"),
        (String::new(), "シェルに面が 1 つも無い"),
    ] {
        match measure(&ghost(&own), &[0, 1], &DefaultSurfaces::builtin()).0 {
            Err(PlacementError::Measure {
                scope: 0,
                reason: got,
            }) => {
                assert!(got.contains(reason), "{got}");
            }
            other => panic!("今と同じに失敗する: {other:?}"),
        }
    }
}

#[test]
fn an_unreadable_surfaces_txt_still_fails() {
    let ghost = ghost("");
    let path = own_dir(&ghost).join("surfaces.txt");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    match measure(&ghost, &[0, 1], &DefaultSurfaces::builtin()).0 {
        Err(PlacementError::Measure { scope: 0, reason }) => {
            assert!(reason.contains("surfaces.txt の読み取りに失敗"), "{reason}");
        }
        other => panic!("今と同じに失敗する: {other:?}"),
    }
}

/// 組んだ面の表から 1 スコープを測る口も、起動の測りと同じ大きさになる。
#[test]
fn a_scope_measured_from_built_tables_matches_the_boot_measure() {
    let missing = alias("kero", "10,[gone:0]");
    for (own, has_own_surface) in [
        (surface(0, "small") + &alias("char2", "10,[lender:5]"), true),
        (surface(0, "small") + &missing, false),
        (alias("kero", "10,[lender:5]"), false),
        (missing, false),
    ] {
        let ghost = ghost(&own);
        let boot = measure(&ghost, &[0, 1, 2], &DefaultSurfaces::builtin())
            .0
            .unwrap();
        with_tables(&ghost, 2, |shell, balloon| {
            let one =
                measure_scope_in_tables(2, shell, balloon, &DefaultSurfaces::builtin(), &[0, 1])
                    .expect("欠けていても測れる");
            assert_eq!((one.char_size.w, one.char_size.h), boot[2], "{own}");

            // 差し替えの測りは、代わりの大きさを使わずに失敗を返す。
            let (swap, events) =
                capture(|| measure_char_native(2, shell, &DefaultSurfaces::builtin()));
            assert_eq!(swap.is_ok(), has_own_surface, "{own}");
            if let Ok(size) = swap {
                assert_eq!(size, native_extent(one.char_size));
                assert!(events.is_empty(), "{events:?}");
            }
        });
    }
}

/// 起動の測り（`scopes` を一度に）と組んだ面の表からの測り（1 スコープずつ）の記録。
fn records(own: &str, scopes: &[usize], key: &str) -> [Vec<CapturedEvent>; 2] {
    let defaults = read_default_surfaces(&kv(&[(key, "12")]));
    let ghost = ghost(own);
    let (sizes, boot) = measure(&ghost, scopes, &defaults);
    sizes.unwrap();
    let mut single = Vec::new();
    for &scope in scopes {
        with_tables(&ghost, scope as u32, |shell, balloon| {
            let (one, events) =
                capture(|| measure_scope_in_tables(scope, shell, balloon, &defaults, &[0, 1]));
            one.unwrap();
            single.extend(events);
        });
    }
    [boot, single].map(|events| {
        // 絵の無い element の `debug!` は、面の表に絵を結ぶたびに出る。
        let loud = |e: &CapturedEvent| e.level < tracing::Level::DEBUG;
        events.into_iter().filter(loud).collect()
    })
}

#[test]
fn a_missing_descript_default_surface_is_recorded_once_with_the_borrowed_one_used() {
    let own = surface(0, "small") + &alias("kero", "10,[lender:5]");
    let mut borrowed = None;
    with_tables(&ghost(&own), 1, |(world, _), _| {
        borrowed = Some(world.surface_keys().initial_surface(1, 10));
    });
    let borrowed = borrowed.unwrap();
    assert_ne!(borrowed, 10);
    for events in records(&own, &[0, 1], "kero.seriko.defaultsurface") {
        assert_eq!(events.len(), 1, "{events:?}");
        let event = expect_one(&events, "default_surface_missing");
        assert_eq!(event.level, tracing::Level::WARN);
        assert_eq!(event.expect_field("scope"), "1");
        assert_eq!(event.expect_field("missing"), "12");
        assert_eq!(event.expect_field("to"), borrowed.to_string());
    }
}

/// スコープ 0 の大きさで代えたスコープは、スコープ 0 の既定の面が無いことを重ねて残さない。
#[test]
fn a_substituted_scope_does_not_repeat_the_record_of_scope_0() {
    let own = surface(0, "small") + &alias("kero", "10,[gone:0]");
    for events in records(&own, &[0, 1, 2], "sakura.seriko.defaultsurface") {
        assert_eq!(events.len(), 1, "{events:?}");
        let event = expect_one(&events, "default_surface_missing");
        assert_eq!(event.expect_field("scope"), "0");
    }
    for events in records(&own, &[1], "sakura.seriko.defaultsurface") {
        assert!(events.is_empty(), "測っていないスコープ: {events:?}");
    }
}

#[test]
fn a_borrowed_default_surface_or_no_usable_candidate_leaves_no_record() {
    for rows in ["12,[lender:5]\n10,[lender:0]", "10,[gone:0]", "10,[torn:0]"] {
        let own = surface(0, "small") + &alias("kero", rows);
        for events in records(&own, &[0, 1], "kero.seriko.defaultsurface") {
            assert!(events.is_empty(), "{rows}: {events:?}");
        }
    }
}

/// 窓の準備は、受けた口とゴーストのフォルダをそのまま測りへ渡す。
#[test]
fn the_window_preparation_measures_with_the_locator_it_was_given() {
    let ghost = ghost("");
    let (root, balloon) = synth_declared_dpi_ghost(
        ghost.path(),
        &emo2_root(),
        &balloon_root(),
        "96",
        "96",
        None,
    );
    let own = surface(0, "surface0") + &alias("kero", "10,[lender:5]");
    std::fs::write(root.join("shell/master/surfaces.txt"), own).unwrap();
    std::fs::remove_file(root.join("shell/master/surface10.png")).unwrap();
    let kero = |locator: &dyn ShellLocator| {
        let mut size = None;
        with_com_initialized(|| {
            let stages = crate::prepare_stages_for_shell(&root, &balloon, Some(96), None, locator)
                .expect("準備は通る");
            let scope = stages.sizes.scopes.iter().find(|s| s.scope == 1).unwrap();
            size = Some((scope.char_size.w, scope.char_size.h));
        });
        size.unwrap()
    };
    assert_eq!(kero(&InHome), WIDE);
    assert_eq!(kero(&crate::NoLocator), BIG);
}
