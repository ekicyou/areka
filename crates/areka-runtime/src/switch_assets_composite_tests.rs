//! 合成シェルへ差し替える資産づくり: 相手を組み立てのたびに探し直すこと、相手の欠けと絵の失敗では
//! 失敗にしないこと、起動と同じ面で測ること。

use areka_placement::DefaultSurfaces;
use log_capture_kit::{CapturedEvent, ExpectField, capture};
use tracing::Level;

use super::*;
use crate::assets::composite_tests::{
    Fixture, alias, fixture, missing, no_surface, surface, write_shell,
};
use crate::sample_test_support::emo2_balloon_root;

type Built = Result<(ShellAssets, SwapNatives), SwitchBuildError>;

/// `folder` のシェルへ差し替える資産を、起動とは別に組む。
fn switch(fixture: &Fixture, folder: &str) -> (Built, Vec<CapturedEvent>) {
    let request = SwitchBuildRequest::Shell {
        ghost_root: fixture.ghost(),
        folder: folder.to_owned(),
        balloon_dir: emo2_balloon_root(),
        compose_mode: ComposeMode::U8,
        scopes: vec![0, 1],
        roots: fixture.roots(),
    };
    let (built, events) = capture(|| build_swap(&request));
    let built = built.map(|built| match built {
        SwapBuilt::Shell {
            assets, natives, ..
        } => (assets, natives),
        SwapBuilt::Balloon { .. } => panic!("シェルの依頼にはシェルの結果が返る"),
    });
    (built, events)
}

fn widths(natives: &SwapNatives) -> Vec<(usize, u32)> {
    natives.iter().map(|(&scope, n)| (scope, n.w)).collect()
}

fn named<'a>(events: &'a [CapturedEvent], event: &str) -> Vec<&'a CapturedEvent> {
    let named = |e: &&CapturedEvent| e.field_str("event") == Some(event);
    events.iter().filter(named).collect()
}

/// 借りた面の大きさは起動の測りと等しく、受け手へ渡す着せ替えの表も同じ借り口の表を持つ。
#[test]
fn a_switch_borrows_and_measures_like_the_boot() {
    let fixture = fixture(&(alias("sakura", "0,[a:0]") + &alias("kero", "10,[b:5]")));
    assert_eq!(fixture.defaults, DefaultSurfaces::builtin());
    let (built, events) = switch(&fixture, "own");
    let (assets, natives) = built.expect("差し替えられる");
    assert_eq!(widths(&natives), [(0, 20), (1, 50)]);
    let (booted, _) = fixture.measure(&[0, 1]);
    let booted = booted.iter().map(|s| (s.scope, s.char_size.w as u32));
    assert!(booted.eq(widths(&natives)));
    assert_eq!(no_surface(&events), []);

    for shell in &assets.shells {
        let lenders = shell.emo_world.lenders();
        assert!(Arc::ptr_eq(lenders, assets.static_binds.lenders()));
    }
    let shown = assets.shells.iter().map(|s| s.initial_surface_id);
    for (candidates, shown) in assets.boxes.fallback_candidates.values().zip(shown) {
        assert_eq!(candidates, &[shown]);
        assert!(assets.boxes.surface_ids.contains(&shown));
    }
}

/// 相手が無くても差し替えられる。出せる面の無いスコープは、記録を 1 行ずつ残し、測らずに窓の大きさへ任せる。
#[test]
fn a_switch_passes_without_the_lender() {
    let fixture = fixture(&(surface(0, "p30") + &alias("kero", "10,[gone:0]")));
    let (built, events) = switch(&fixture, "own");
    let (_, natives) = built.expect("差し替えられる");
    assert_eq!(widths(&natives), [(0, 30)]);
    assert_eq!(no_surface(&events), [missing("1", "[10]")]);
    let skipped = named(&events, "swap_measure_failed");
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].expect_field("scope"), "1");
    let errors = events.iter().filter(|e| e.level == Level::ERROR);
    assert_eq!(errors.count(), 1, "{events:?}");
}

/// 相手の絵が読めなくても差し替えられる。読めないことは相手の記録に 1 行残る。
#[test]
fn a_switch_passes_with_an_unreadable_picture_of_the_lender() {
    let fixture = fixture(&(surface(0, "p30") + &alias("kero", "13,[torn:0]\n10,[a:0]")));
    let (built, events) = switch(&fixture, "own");
    let (_, natives) = built.expect("差し替えられる");
    assert_eq!(widths(&natives), [(0, 30), (1, 20)]);
    let unreadable = named(&events, "shell_lender_picture_unreadable");
    assert_eq!(unreadable.len(), 1, "{events:?}");
    assert_eq!(unreadable[0].level, Level::WARN);
    assert!(named(&events, "switch_assets_failed").is_empty());
}

/// 自前の絵が読めなければ、借りないシェルと同じ失敗になる。相手が借り返した同じ絵は重ねて数えない。
#[test]
fn a_switch_fails_with_an_unreadable_picture_of_its_own() {
    let broken = surface(0, "broken");
    let fixture = fixture(&(broken.clone() + &alias("kero", "11,[torn:0]\n*,[back:*]")));
    let ghost = fixture.ghost();
    let back = surface(3, "p20") + &alias("sakura", "10,[own:0]");
    write_shell(&ghost, "back", &back, "");
    let failure = |folder: &str| match switch(&fixture, folder).0 {
        Err(err @ SwitchBuildError::ShellUndecodable { .. }) => err.to_string(),
        other => panic!("{folder}: {:?}", other.map(|_| ())),
    };
    let composite = failure("own");
    write_shell(&ghost, "own", &broken, "");
    assert_eq!(composite, failure("own"));

    let borrowed = surface(0, "p30") + &alias("kero", "*,[back:*]");
    write_shell(&ghost, "own", &borrowed, "");
    let (built, _) = switch(&fixture, "own");
    assert_eq!(
        widths(&built.expect("前提: 借り返せる").1),
        [(0, 30), (1, 30)]
    );
}

/// 相手の追加・書き換え・削除は、次に組み立てたときに効く。
#[test]
fn each_build_searches_the_lender_again() {
    let own = surface(0, "p30") + &alias("kero", "10,[late:0]");
    let fixture = fixture(&own);
    let ghost = fixture.ghost();
    let kero = || {
        let (built, _) = switch(&fixture, "own");
        built.expect("差し替えられる").1.get(&1).map(|n| n.w)
    };
    assert_eq!(kero(), None);
    for picture in ["p20", "p50"] {
        write_shell(&ghost, "late", &surface(0, picture), "");
        assert_eq!(kero(), Some(picture[1..].parse().unwrap()));
    }
    std::fs::remove_dir_all(ghost.join("shell").join("late")).unwrap();
    assert_eq!(kero(), None);
}

/// 大きすぎて飛ばした候補の記録は、差し替えの測りでくり返さない。
#[test]
fn a_switch_records_an_oversized_candidate_once() {
    let own = surface(0, "p30")
        + "surface12\n{\nelement0,overlay,p20.png,40000,0\n}\n"
        + &alias("kero", "10,[a:0]");
    let fixture = fixture(&own);
    let descript = fixture.ghost().join("ghost/master/descript.txt");
    std::fs::write(
        descript,
        "charset,UTF-8\nkero.name,kero\nkero.seriko.defaultsurface,12\n",
    )
    .unwrap();
    let (built, events) = switch(&fixture, "own");
    assert_eq!(
        widths(&built.expect("差し替えられる").1),
        [(0, 30), (1, 20)]
    );
    let errors: Vec<_> = events.iter().filter(|e| e.level == Level::ERROR).collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
}
