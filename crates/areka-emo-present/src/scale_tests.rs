use super::*;

/// 既定政策（作者基準 DPI 96・表示倍率 100%）。
fn policy_96() -> ScalePolicy {
    ScalePolicy::new(DEFAULT_AUTHOR_DPI, DisplayZoom::FULL)
}

/// 縮退フラグが 1 つも立っていない（＝正常経路を通った）ことを主張する。
fn assert_no_degradation(d: ScaleDecision) {
    assert!(
        !d.dpi_missing && !d.window_dpi_invalid && !d.anisotropic,
        "正常経路では縮退分岐が立たない: {d:?}"
    );
}

/// 正常経路は `窓 DPI ÷ author_dpi` の既約有理数を返す（DPI 対照表・連続 k）。
///
/// 125%（120/96＝5/4）が段階丸めで潰れないことが前提であるため、
/// 非整数倍の水準を対照表へ含める。
#[test]
fn derive_scale_follows_dpi_table() {
    for (dpi, expect) in [
        (96u16, (1u32, 1u32)),
        (120, (5, 4)),
        (144, (3, 2)),
        (168, (7, 4)),
        (192, (2, 1)),
        (72, (3, 4)),
    ] {
        let k = derive_scale(policy_96(), Some((dpi, dpi)));
        assert_eq!(
            k,
            ScaleRatio::new(expect.0, expect.1).unwrap(),
            "dpi={dpi}: 窓 DPI ÷ author_dpi の既約有理数"
        );
        assert_no_degradation(classify(policy_96(), Some((dpi, dpi))));
    }
    // 隣接水準が同一 k へ潰れない（整数段階量子化の不在＝連続性）。
    assert_ne!(
        derive_scale(policy_96(), Some((120, 120))),
        derive_scale(policy_96(), Some((144, 144)))
    );
}

/// author_dpi は k の分母として実際に効く（96 ハードコードでない証拠）。
#[test]
fn derive_scale_uses_declared_author_dpi_as_denominator() {
    let p = ScalePolicy::new(120, DisplayZoom::FULL);
    assert_eq!(
        derive_scale(p, Some((240, 240))),
        ScaleRatio::new(2, 1).unwrap(),
        "author_dpi=120・窓 240 → 2/1"
    );
    assert_eq!(
        derive_scale(p, Some((96, 96))),
        ScaleRatio::new(4, 5).unwrap(),
        "author_dpi が窓 DPI より大きければ k<1（縮小）"
    );
}

/// 窓 DPI ＝ author_dpi かつ表示倍率 100% のとき恒等（k=1.0・等倍表示と同一）。
#[test]
fn derive_scale_is_identity_when_window_dpi_equals_author_dpi() {
    assert!(derive_scale(policy_96(), Some((96, 96))).is_identity());
    // 作者が 144 を宣言していれば恒等点も 144 へ移る（恒等は 96 固定ではない）。
    let p144 = ScalePolicy::new(144, DisplayZoom::FULL);
    assert!(derive_scale(p144, Some((144, 144))).is_identity());
    assert!(!derive_scale(p144, Some((96, 96))).is_identity());
    assert!(!derive_scale(policy_96(), Some((192, 192))).is_identity());
}

/// DPI 不在（`DPI` component 取得不能）は `表示倍率 × 1/1` へ縮退する。
///
/// 表示倍率が 100% でなくても「DPI 由来 k のみ 1/1 になる」ことまで固定する
/// （表示倍率ごと捨てる実装との差を検出する）。
#[test]
fn derive_scale_without_dpi_degrades_to_zoom() {
    assert_eq!(
        derive_scale(policy_96(), None),
        ScaleRatio::ONE,
        "app=ONE なら k=1.0（表示を失わない）"
    );
    let app2 = ScaleRatio::new(2, 1).unwrap();
    let zoom200 = DisplayZoom::new(200).unwrap();
    assert_eq!(
        derive_scale(ScalePolicy::new(96, zoom200), None),
        app2,
        "DPI 由来 k のみ 1/1 へ縮退し、表示倍率は下げずに保たれる"
    );

    let d = classify(policy_96(), None);
    assert!(d.dpi_missing, "DPI 不在分岐が選択される: {d:?}");
    assert!(!d.window_dpi_invalid && !d.anisotropic);
    // 正常経路では立たない（分岐の非空虚性）。
    assert!(!classify(policy_96(), Some((96, 96))).dpi_missing);
}

/// `dpi_x != dpi_y` は dpi_x を採用する（単一スカラー規約）。
///
/// 「パニックしない」ではなく**採用軸そのもの**を固定する——dpi_y 採用や平均採用なら落ちる。
#[test]
fn derive_scale_adopts_dpi_x_when_axes_differ() {
    assert_eq!(
        derive_scale(policy_96(), Some((192, 96))),
        ScaleRatio::new(2, 1).unwrap(),
        "dpi_x=192 を採用（dpi_y=96 採用なら 1/1 になる）"
    );
    assert_eq!(
        derive_scale(policy_96(), Some((96, 192))),
        ScaleRatio::ONE,
        "dpi_x=96 を採用（dpi_y=192 採用なら 2/1 になる）"
    );
    assert_eq!(
        derive_scale(policy_96(), Some((120, 192))),
        ScaleRatio::new(5, 4).unwrap(),
        "非整数 k でも dpi_x 採用（平均採用なら 13/8 相当になる）"
    );

    let d = classify(policy_96(), Some((192, 96)));
    assert!(d.anisotropic, "異軸分岐が選択される: {d:?}");
    assert!(!d.dpi_missing && !d.window_dpi_invalid);
    assert!(
        !classify(policy_96(), Some((96, 96))).anisotropic,
        "同軸では立たない（非空虚性）"
    );
}

/// `author_dpi == 0` は正規の入口 [`ScalePolicy::new`] の 1 か所で 96 へ正規化される
/// （分母ゼロで表示を失わない）。欄は私有ゆえ、正規化を迂回した政策は作れない。
#[test]
fn derive_scale_normalizes_zero_author_dpi() {
    let zero = ScalePolicy::new(0, DisplayZoom::FULL);
    assert_eq!(zero.author_dpi(), DEFAULT_AUTHOR_DPI);
    assert_eq!(ScalePolicy::new(120, DisplayZoom::FULL).author_dpi(), 120);
    assert_eq!(ScalePolicy::default(), policy_96());
    for dpi in [96u16, 120, 192] {
        assert_eq!(
            derive_scale(zero, Some((dpi, dpi))),
            derive_scale(policy_96(), Some((dpi, dpi))),
            "author_dpi=0 は author_dpi=96 と同一の k を与える（dpi={dpi}）"
        );
    }
}

/// 窓 DPI が 0（不正値）でも比を構築せず `表示倍率 × 1/1` へ縮退する。
#[test]
fn derive_scale_degrades_on_zero_window_dpi() {
    assert_eq!(derive_scale(policy_96(), Some((0, 0))), ScaleRatio::ONE);
    let app2 = ScaleRatio::new(2, 1).unwrap();
    let zoom200 = DisplayZoom::new(200).unwrap();
    assert_eq!(
        derive_scale(ScalePolicy::new(96, zoom200), Some((0, 0))),
        app2,
        "表示倍率は下げずに保たれる"
    );

    let d = classify(policy_96(), Some((0, 96)));
    assert!(d.window_dpi_invalid, "窓 DPI 不正分岐が選択される: {d:?}");
    assert!(!d.dpi_missing, "DPI 不在とは別分岐（別ログ）");
    assert!(
        d.anisotropic,
        "0 と 96 は異軸でもある（フラグは独立に立つ）"
    );
}

/// 最終拡大率＝表示倍率 × DPI 由来 k（2 因子乗算が実在する証拠）。
///
/// 100% でない表示倍率が正しく乗るかを固定しておかないと
/// 「シームがある」という主張は空虚になる（導入した瞬間に壊れる）。
#[test]
fn derive_scale_multiplies_zoom_seam() {
    let zoom200 = DisplayZoom::new(200).unwrap();
    assert_eq!(
        derive_scale(ScalePolicy::new(96, zoom200), Some((120, 120))),
        ScaleRatio::new(5, 2).unwrap(),
        "表示倍率 2.0 × DPI 1.25 = 2.5"
    );
    assert_eq!(
        derive_scale(
            ScalePolicy::new(96, DisplayZoom::new(50).unwrap()),
            Some((192, 192))
        ),
        ScaleRatio::ONE,
        "表示倍率 0.5 × DPI 2.0 = 1.0（相殺）"
    );
    // 100% は DPI 由来 k をそのまま通す（恒等元）。
    assert_eq!(
        derive_scale(policy_96(), Some((120, 120))),
        ScaleRatio::new(5, 4).unwrap()
    );
}

/// Invariants: 同一入力→同一出力（純関数・隠れた可変状態を持たない）。
///
/// 「初回のみ警告」のような抑止状態を内部へ持てば、同一入力の反復で分岐結果が変化し得る。
/// 反復して `ScaleDecision` ごと一致することで、そのような状態が無いことを固定する。
#[test]
fn derive_scale_is_deterministic() {
    let p = ScalePolicy::new(96, DisplayZoom::new(150).unwrap());
    for dpi in [
        None,
        Some((96u16, 96u16)),
        Some((120, 96)),
        Some((0, 0)),
        Some((192, 192)),
    ] {
        let first = classify(p, dpi);
        for _ in 0..3 {
            assert_eq!(classify(p, dpi), first, "dpi={dpi:?}: 分岐結果が反復不変");
            assert_eq!(
                derive_scale(p, dpi),
                first.scale,
                "dpi={dpi:?}: k が反復不変"
            );
        }
    }
}

/// 非パニック: 極値（`u16::MAX`・0 の全組合せ）でも有効な k を返す（表示を失わない）。
#[test]
fn derive_scale_never_panics_and_always_yields_usable_scale() {
    for author in [0u16, 1, 96, u16::MAX] {
        for dpi in [
            None,
            Some((0u16, 0u16)),
            Some((1, 1)),
            Some((u16::MAX, 1)),
            Some((1, u16::MAX)),
            Some((u16::MAX, u16::MAX)),
        ] {
            let policy = ScalePolicy::new(author, DisplayZoom::FULL);
            let k = derive_scale(policy, dpi);
            assert!(
                k.as_f32() > 0.0 && k.as_f32().is_finite(),
                "author={author} dpi={dpi:?}: k は常に正の有限値（表示が消えない）"
            );
            // 有効な k は寸法へ適用でき、非ゼロ原寸は最小 1px を保つ（丸め権威側の契約）。
            assert!(k.scale_len(100) >= 1);
        }
    }
}

// ── 縮退ログ発火の檻─────────────────────────────
//
// 私有 `ScaleDecision` の分岐選択とは別に、`error!`／`warn!` が実際に発火することを
// 実行テストで固定する（縮退の唯一の観測点を空証明にしない）。
//
// 捕捉は共有 crate の [`log_capture_kit::capture`] をそのまま使う（硬化の機序は同 crate の
// crate doc にあり、ここには写さない）。

use crate::balloon::test_support::count_message;
use log_capture_kit::{capture, expect_one};

/// DPI 不在縮退は **`error!`** を発火する。
///
/// レベル（error）とメッセージ識別子・構造化フィールド（`author_dpi`/`app_scale`/`k`）を
/// 契約として固定する。`k` フィールドには**実適用値**が載る（表示倍率が 100% でないとき `1.0` 固定
/// でないことまで見るので、ログ値を定数直書きへ変異させると落ちる）。
#[test]
fn derive_scale_missing_dpi_emits_error_log() {
    let p = policy_96();
    let (k, events) = capture(|| derive_scale(p, None));
    assert_eq!(k, ScaleRatio::ONE);

    let ev = expect_one(&events, "窓 DPI を取得できない");
    assert_eq!(
        ev.level,
        tracing::Level::ERROR,
        "DPI 取得不能は error 格（warn/debug へ落とすと縮退が観測できない）: {ev:?}"
    );
    assert_eq!(ev.field("author_dpi"), Some("96"));
    assert_eq!(ev.field("app_scale"), Some("1.0"));
    assert_eq!(ev.field("k"), Some("1.0"));
    assert_eq!(
        events.len(),
        1,
        "他分岐のログを巻き添えで出さない: {events:?}"
    );

    // 表示倍率が 100% でなければ k フィールドもそれに追随する（定数 1.0 直書きでない証拠）。
    let app2 = ScalePolicy::new(96, DisplayZoom::new(200).expect("200%"));
    let (k2, events2) = capture(|| derive_scale(app2, None));
    assert_eq!(k2.as_f32(), 2.0);
    let ev2 = expect_one(&events2, "窓 DPI を取得できない");
    assert_eq!(ev2.field("k"), Some("2.0"));
    assert_eq!(ev2.field("app_scale"), Some("2.0"));
}

/// 窓 DPI 不正（0）縮退は **`error!`** を発火し、
/// DPI 不在とは**別メッセージ**（別分岐であることがログから判別できる）。
#[test]
fn derive_scale_zero_window_dpi_emits_error_log() {
    let p = policy_96();
    let (k, events) = capture(|| derive_scale(p, Some((0, 0))));
    assert_eq!(k, ScaleRatio::ONE);

    let ev = expect_one(&events, "窓 DPI が不正");
    assert_eq!(
        ev.level,
        tracing::Level::ERROR,
        "窓 DPI 不正は error 格: {ev:?}"
    );
    assert_eq!(ev.field("dpi_x"), Some("0"));
    assert_eq!(ev.field("dpi_y"), Some("0"));
    assert_eq!(ev.field("author_dpi"), Some("96"));
    assert_eq!(ev.field("k"), Some("1.0"));
    assert_eq!(
        count_message(&events, "取得できない"),
        0,
        "DPI 不在の文言と混ざらない（分岐の識別子が別）: {events:?}"
    );
    // dpi_x == dpi_y == 0 ゆえ異軸警告は立たない（0,0 は同軸）。
    assert_eq!(events.len(), 1, "1 分岐 1 ログ: {events:?}");
}

/// 異軸 DPI（`dpi_x != dpi_y`）は **`warn!`**＋採用軸の実値を残す。
///
/// 「無言で dpi_y を捨てた」痕跡が必ず残ることが観測条件であり、
/// `dpi_x`/`dpi_y` 両方がフィールドに載ることまで契約に含める。
#[test]
fn derive_scale_anisotropic_dpi_emits_warn_log() {
    let p = policy_96();
    let (k, events) = capture(|| derive_scale(p, Some((192, 96))));
    assert_eq!(k, ScaleRatio::new(2, 1).expect("2/1"));

    let ev = expect_one(&events, "異軸 DPI");
    assert_eq!(
        ev.level,
        tracing::Level::WARN,
        "異軸 DPI は warn 格（表示は成立するので error ではない）: {ev:?}"
    );
    assert_eq!(ev.field("dpi_x"), Some("192"));
    assert_eq!(ev.field("dpi_y"), Some("96"), "捨てた軸の値も残す");
    assert_eq!(events.len(), 1, "1 分岐 1 ログ: {events:?}");
}

/// 正規の入口 [`ScalePolicy::new`] の 0 正規化も **`warn!`**（無言正規化の禁止）。
///
/// 正規化はこの 1 か所だけ（[`derive_scale`] は分母を正規化し直さない）。
#[test]
fn scale_policy_new_zero_author_dpi_emits_warn_log() {
    let (p, events) = capture(|| ScalePolicy::new(0, DisplayZoom::FULL));
    assert_eq!(p.author_dpi(), DEFAULT_AUTHOR_DPI);

    let ev = expect_one(&events, "ScalePolicy: author_dpi=0");
    assert_eq!(ev.level, tracing::Level::WARN, "{ev:?}");
    assert_eq!(ev.field("author_dpi"), Some("0"));
    assert_eq!(ev.field("normalized"), Some("96"));
    assert_eq!(events.len(), 1, "1 分岐 1 ログ: {events:?}");

    // 非ゼロ構築は無言（「常に warn」変異の非空虚性）。
    let (p2, events2) = capture(|| ScalePolicy::new(120, DisplayZoom::FULL));
    assert_eq!(p2.author_dpi(), 120);
    assert!(events2.is_empty(), "正常構築は無言: {events2:?}");
}

/// 正常経路は**完全に無言**（`debug!` すら出さない）。
///
/// 上の 4 本が主張する「レベル・フィールド」の非空虚性はここで担保される——
/// 「常にログを出す」実装なら、DPI 対照表の全水準でこのテストが落ちる。
#[test]
fn derive_scale_normal_path_is_silent() {
    let p = policy_96();
    for dpi in [96u16, 120, 144, 168, 192, 72] {
        let (_, events) = capture(|| derive_scale(p, Some((dpi, dpi))));
        assert!(events.is_empty(), "正常経路は無言（dpi={dpi}）: {events:?}");
    }
    // 100% でない表示倍率でも同様（2 因子合成は縮退ではない）。
    let app = ScalePolicy::new(144, DisplayZoom::new(150).expect("150%"));
    let (_, events) = capture(|| derive_scale(app, Some((168, 168))));
    assert!(events.is_empty(), "2 因子合成も無言: {events:?}");
}

/// 縮退フラグは独立に立ち、**各々が自分のログを出す**（1 本にまとめて握り潰さない）。
#[test]
fn derive_scale_emits_each_degradation_log_independently() {
    // dpi_x=0 かつ dpi_y=96 → error（窓 DPI 不正）＋ warn（異軸）の 2 本。
    let (k, events) = capture(|| derive_scale(policy_96(), Some((0, 96))));
    assert_eq!(k, ScaleRatio::ONE);
    assert_eq!(count_message(&events, "窓 DPI が不正"), 1);
    assert_eq!(count_message(&events, "異軸 DPI"), 1);
    assert_eq!(events.len(), 2, "{events:?}");
}

/// Invariants: 縮退ログは**毎回**出る。
///
/// 「初回のみ警告」の抑止状態を持てば純関数性が壊れる、というのが 1.4 レビューの裁定であり、
/// その裁定は「同じ入力を反復したときログ件数が呼出回数に比例する」ことでしか観測できない
/// （[`derive_scale_is_deterministic`] は戻り値の反復不変までしか見ていない）。
#[test]
fn derive_scale_repeats_degradation_log_on_every_call() {
    let p = policy_96();
    let (_, events) = capture(|| {
        for _ in 0..3 {
            derive_scale(p, Some((192, 96)));
        }
    });
    assert_eq!(
        count_message(&events, "異軸 DPI"),
        3,
        "抑止状態（once / 初回のみ）を持たない: {events:?}"
    );

    let (_, events) = capture(|| {
        for _ in 0..3 {
            derive_scale(p, None);
        }
    });
    assert_eq!(
        count_message(&events, "窓 DPI を取得できない"),
        3,
        "{events:?}"
    );
}

// ── 表示倍率と合計の上限 ─────────────────────────────

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("25〜400")
}

fn ratio(num: u32, den: u32) -> ScaleRatio {
    ScaleRatio::new(num, den).expect("非ゼロ")
}

#[test]
fn display_zoom_accepts_only_25_to_400_percent() {
    assert_eq!(DisplayZoom::new(24), None);
    assert_eq!(DisplayZoom::new(401), None);
    assert_eq!(DisplayZoom::new(0), None);
    assert_eq!(zoom(25).percent(), DisplayZoom::MIN_PERCENT);
    assert_eq!(zoom(400).percent(), DisplayZoom::MAX_PERCENT);
    assert_eq!(DisplayZoom::FULL.percent(), 100);
    assert_eq!(ScalePolicy::default().zoom(), DisplayZoom::FULL);
    assert_eq!(ScalePolicy::new(96, zoom(33)).zoom(), zoom(33));
}

#[test]
fn derive_scale_multiplies_zoom_without_intermediate_rounding() {
    let at = |p: u16, dpi: u16| derive_scale(ScalePolicy::new(96, zoom(p)), Some((dpi, dpi)));
    assert_eq!(at(100, 120), ratio(5, 4), "100% は今と同じ");
    assert_eq!(at(25, 96), ratio(1, 4));
    assert_eq!(at(25, 144), ratio(3, 8));
    assert_eq!(at(33, 96), ratio(33, 100), "割り切れない％も有理数のまま");
    assert_eq!(at(33, 120), ratio(33 * 5, 100 * 4));
    assert_eq!(at(400, 96), ratio(4, 1), "ちょうど 400% は上限に掛からない");
    assert!(!zoom(400).is_capped(96));
}

#[test]
fn display_zoom_applied_follows_total_cap_table() {
    // v ≤ 100 は DPI に関わらず下げない（DPI が 384 を超えても）。
    for (p, dpi) in [(25u16, 96u32), (100, 384), (100, 480), (50, 768)] {
        assert_eq!(
            zoom(p).applied(dpi),
            ratio(u32::from(p), 100),
            "{p}% dpi={dpi}"
        );
        assert!(!zoom(p).is_capped(dpi));
    }
    // v > 100 で v × d ≤ 400 × 96 なら下げない（境目ちょうどを含む）。
    assert_eq!(zoom(200).applied(192), ratio(2, 1));
    assert!(!zoom(200).is_capped(192));
    // v > 100 で合計が上限を超え d ≤ 384 なら 384/d。
    assert_eq!(zoom(200).applied(193), ratio(384, 193));
    assert!(zoom(200).is_capped(193));
    assert_eq!(zoom(400).applied(120), ratio(16, 5));
    assert_eq!(zoom(150).applied(384), ratio(1, 1));
    assert!(zoom(150).is_capped(384));
    // v > 100 で d > 384 なら 1（DPI の倍率は下げない）。
    assert_eq!(zoom(150).applied(480), ScaleRatio::ONE);
    assert!(zoom(150).is_capped(480));
}

#[test]
fn derive_scale_caps_total_at_400_percent() {
    let at = |p: u16, dpi: u16| derive_scale(ScalePolicy::new(96, zoom(p)), Some((dpi, dpi)));
    assert_eq!(at(400, 120), ratio(4, 1), "超える値は合計 400% へ下がる");
    assert_eq!(at(300, 192), ratio(4, 1));
    assert_eq!(
        at(150, 480),
        ratio(5, 1),
        "DPI が 384 を超えると DPI の倍率だけ"
    );
    assert_eq!(at(400, 384), ratio(4, 1));
}

#[test]
fn capped_zoom_is_same_for_any_author_dpi() {
    for dpi in [120u16, 192, 288, 480] {
        let shell = ScalePolicy::new(96, zoom(400));
        let balloon = ScalePolicy::new(144, zoom(400));
        let k_shell = derive_scale(shell, Some((dpi, dpi)));
        let k_balloon = derive_scale(balloon, Some((dpi, dpi)));
        let applied = zoom(400).applied(u32::from(dpi));
        assert_eq!(k_shell, applied.mul(ratio(u32::from(dpi), 96)), "dpi={dpi}");
        assert_eq!(
            k_balloon,
            applied.mul(ratio(u32::from(dpi), 144)),
            "dpi={dpi}"
        );
    }
}

#[test]
fn derive_scale_without_dpi_applies_zoom_uncapped() {
    for (p, expect) in [
        (400u16, ratio(4, 1)),
        (33, ratio(33, 100)),
        (100, ScaleRatio::ONE),
    ] {
        let policy = ScalePolicy::new(96, zoom(p));
        let (k, events) = capture(|| derive_scale(policy, None));
        assert_eq!(
            k, expect,
            "{p}%: DPI なしは DPI の倍率を 1 とみなし表示倍率は下げない"
        );
        assert_eq!(count_message(&events, "窓 DPI を取得できない"), 1);
        assert_eq!(
            derive_scale(policy, Some((0, 0))),
            expect,
            "{p}%: 窓 DPI 0 も同じ"
        );
    }
}
