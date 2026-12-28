//! スコープ 2 以降の採寸の失敗をそのスコープに閉じることと、組んだ面の表から 1 スコープを測る口の檻。

use std::path::Path;

use areka_emo_atlas::WicDecoderArm;
use areka_emo_present::balloon::{
    build_balloon_target_from_faces_quiet, load_balloon_declarations_quiet,
    resolve_balloon_faces_quiet,
};
use areka_emo_present::shell_target::load_shell_target_quiet;

use super::*;
use crate::config::build_placement_config;
use crate::resolver::{RectPx, resolve_placement};
use crate::sample_test_support::{balloon_root, emo2_root};
use crate::shared_test_support::{MEASURE_DPI, TempDir, k, write_self_alpha_one_descript};
use crate::test_support::with_com_initialized;
use log_capture_kit::{ExpectField, capture, expect_one};

/// 本体側（`balloons0.png`）と相方側（`balloonk0.png`）は検体の絵、スコープ 2 の自分の系列
/// （`balloonp2def0.png`）だけ壊れた絵のバルーン。
fn balloon_with_broken_scope2() -> TempDir {
    let balloon = TempDir::new();
    for name in ["balloons0.png", "balloonk0.png"] {
        std::fs::copy(balloon_root().join(name), balloon.path().join(name)).expect("絵の複写");
    }
    std::fs::write(balloon.path().join("balloonp2def0.png"), b"not a png").expect("壊れた絵");
    write_self_alpha_one_descript(balloon.path(), "use_self_alpha");
    balloon
}

fn measure(balloon: &Path, ids: &[usize]) -> Result<MeasuredSizes, PlacementError> {
    measure_scope_sizes(
        &ShellSource::without_lenders(&emo2_root().join("shell/master")),
        balloon,
        ids,
        &DefaultSurfaces::builtin(),
        &|_| MeasureScaling::IDENTITY,
    )
}

#[test]
fn scope2_measure_failure_drops_only_that_scope_with_one_error() {
    with_com_initialized(|| {
        let balloon = balloon_with_broken_scope2();
        let (res, events) = capture(|| measure(balloon.path(), &[0, 1, 2, 3]));
        let sizes = res.expect("スコープ 2 の失敗で採寸全体は倒れない");
        let kept: Vec<usize> = sizes.scopes.iter().map(|s| s.scope).collect();
        assert_eq!(kept, [0, 1, 3]);

        let ev = expect_one(&events, "このスコープの窓を作らずに続ける");
        assert_eq!(ev.level, tracing::Level::ERROR, "{ev:?}");
        assert_eq!(ev.expect_field("scope"), "2");
        assert!(ev.expect_field("reason").starts_with("balloon: "), "{ev:?}");
        // 絵を読めなかった真因は読み込みの権威（emo-present）が別に記録する。
        let errors: Vec<_> = events
            .iter()
            .filter(|e| e.level == tracing::Level::ERROR && e.target == "areka_placement::measure")
            .collect();
        assert_eq!(errors.len(), 1, "外したスコープの記録は 1 件: {errors:?}");

        let placements = resolve_placement(
            &build_placement_config(&Default::default(), &Default::default()),
            RectPx {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            &sizes.scopes,
            MEASURE_DPI,
        );
        let placed: Vec<usize> = placements.iter().map(|p| p.scope).collect();
        assert_eq!(placed, [0, 1, 3], "ほかのスコープの窓は置かれる");
    });
}

#[test]
fn scope1_balloon_failure_still_fails_the_whole_measure() {
    with_com_initialized(|| {
        let balloon = TempDir::new();
        std::fs::copy(
            balloon_root().join("balloons0.png"),
            balloon.path().join("balloons0.png"),
        )
        .expect("絵の複写");
        std::fs::write(balloon.path().join("balloonk0.png"), b"not a png").expect("壊れた絵");
        write_self_alpha_one_descript(balloon.path(), "use_self_alpha");

        match measure(balloon.path(), &[0, 1, 2]) {
            Err(PlacementError::Measure { scope: 1, .. }) => {}
            other => panic!("スコープ 1 の失敗は採寸全体の失敗: {other:?}"),
        }
    });
}

/// 権威の scope 通貨 u32 に収まらない番号も、切り詰めずにそのスコープだけを外す。
#[cfg(target_pointer_width = "64")]
#[test]
fn scope_beyond_u32_is_dropped_with_one_error() {
    with_com_initialized(|| {
        let (res, events) = capture(|| measure(&balloon_root(), &[0, usize::MAX]));
        let kept: Vec<usize> = res
            .expect("外せるスコープの失敗")
            .scopes
            .iter()
            .map(|s| s.scope)
            .collect();
        assert_eq!(kept, [0]);
        let ev = expect_one(&events, "このスコープの窓を作らずに続ける");
        assert!(
            ev.expect_field("reason").contains("u32 に収まらない"),
            "{ev:?}"
        );
    });
}

/// 採寸の流れと同じ読み込みで面の表を組む（シェル・`scope` のバルーンの面 0）。
fn tables(
    decoder: &WicDecoderArm,
    shell_dir: &Path,
    balloon_dir: &Path,
    scope: u32,
) -> ((EmoWorld, AtlasTable), (EmoWorld, AtlasTable)) {
    let mut shell = load_shell_target_quiet(shell_dir, decoder).expect("シェルを読む");
    let shell_atlas = shell.atlas().clone();
    let faces = resolve_balloon_faces_quiet(balloon_dir, scope).expect("系列を解く");
    let balloon = build_balloon_target_from_faces_quiet(
        balloon_dir,
        decoder,
        &faces,
        load_balloon_declarations_quiet(balloon_dir),
        areka_emo_compose::ComposeMode::U8,
    )
    .expect("バルーンを組む");
    ((shell.take_world(), shell_atlas), balloon)
}

#[test]
fn measure_in_tables_matches_the_boot_measure_for_scope2() {
    with_com_initialized(|| {
        let decoder = WicDecoderArm::new().expect("WIC");
        let shell_dir = emo2_root().join("shell/master");
        let ((sw, sa), (bw, ba)) = tables(&decoder, &shell_dir, &balloon_root(), 2);
        let scaling = MeasureScaling {
            shell: k(5, 4),
            balloon: k(3, 2),
        };
        let one = measure_scope_in_tables(
            2,
            (&sw, &sa),
            (&bw, &ba),
            &DefaultSurfaces::builtin(),
            &[0, 1],
        )
        .expect("スコープ 2 を測る");
        let boot = measure_scope_sizes(
            &ShellSource::without_lenders(&shell_dir),
            &balloon_root(),
            &[0, 1, 2],
            &DefaultSurfaces::builtin(),
            &|_| scaling,
        )
        .expect("起動の採寸");
        assert_eq!(standard_sizes(one), boot.natives[&2]);
        assert_eq!(
            scale_scope_input(one, &scaling).expect("倍率を掛けられる"),
            boot.scopes[2]
        );
    });
}

/// バルーンの表に面 0 が無ければ、記録を残さずに `balloon:` の理由で `Err` を返す。
#[test]
fn measure_in_tables_balloon_failure_is_silent_err() {
    with_com_initialized(|| {
        let decoder = WicDecoderArm::new().expect("WIC");
        let shell_dir = emo2_root().join("shell/master");
        let ((sw, sa), _) = tables(&decoder, &shell_dir, &balloon_root(), 2);
        let no_face0 = TempDir::new();
        std::fs::copy(
            shell_dir.join("surface0.png"),
            no_face0.path().join("body.png"),
        )
        .expect("絵の複写");
        std::fs::write(
            no_face0.path().join("surfaces.txt"),
            b"surface10\n{\nelement0,overlay,body.png,0,0\n}\n",
        )
        .expect("surfaces.txt");
        write_self_alpha_one_descript(no_face0.path(), "seriko.use_self_alpha");
        let mut target = load_shell_target_quiet(no_face0.path(), &decoder).expect("面の表");
        let ba = target.atlas().clone();
        let bw = target.take_world();

        let (res, events) = capture(|| {
            measure_scope_in_tables(
                2,
                (&sw, &sa),
                (&bw, &ba),
                &DefaultSurfaces::builtin(),
                &[0, 1],
            )
        });
        match res {
            Err(PlacementError::Measure { scope: 2, reason }) => {
                assert!(reason.starts_with("balloon: "), "{reason}");
            }
            other => panic!("面 0 の無いバルーンは Err: {other:?}"),
        }
        // 合成の権威（emo-compose）が残す真因の記録は別。
        assert!(
            events
                .iter()
                .all(|e| e.level != tracing::Level::ERROR || e.target != "areka_placement::measure"),
            "記録は呼び手が残す: {events:?}"
        );
    });
}

#[test]
fn prepared_placement_carries_the_measured_scope_set() {
    with_com_initialized(|| {
        let wa = RectPx {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let p = crate::prepare_ghost_windows_with_work_area(
            &emo2_root(),
            &balloon_root(),
            wa,
            Some(96),
        )
        .expect("emo2 の準備");
        let placed: std::collections::BTreeSet<usize> =
            p.placements.iter().map(|pl| pl.scope).collect();
        assert_eq!(p.scopes, placed);
        assert_eq!(p.scopes, [0, 1].into());
    });
}
