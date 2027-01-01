//! 差し替えの命令と後始末の組への分け方（`split`）の決定論テスト。席は据えない。

use std::collections::BTreeMap;
use std::sync::Arc;

use super::test_support::{FRAME_AT, shell_built};
use crate::skin_switch::SwapFinish;
use crate::switch_assets::SwapBuilt;

/// 差し替えの命令を組む所は、seriko の戻り先を後始末へ動かす箱の束と同じ値（面の番号の集合と
/// 候補の並び）で組む。文字の層は同じ束を `hand_to` で
/// 受け取るので、seriko と文字の層は同じ材料で戻り先を決める。
///
/// # 非空虚性
/// 戻り先を空で組むと seriko の側が空の集合・空の表になって赤。
#[test]
fn shell_split_builds_the_seriko_fallback_from_the_same_values_as_the_box_bundle() {
    let SwapBuilt::Shell {
        mut assets,
        source,
        balloon,
        restored,
        declared,
        natives,
    } = shell_built()
    else {
        unreachable!("shell_built はシェルの資産")
    };
    assets.boxes.surface_ids = [0, 10].into();
    assets.boxes.fallback_candidates = BTreeMap::from([
        (dola::cue::ActorKey::from("0"), vec![5, 0]),
        (dola::cue::ActorKey::from("1"), vec![10]),
    ]);
    let built = SwapBuilt::Shell {
        natives,
        assets,
        source,
        balloon,
        restored,
        declared,
    };
    let (_, replace, finish) = super::split(built, 1, FRAME_AT);
    let areka_seriko::SerikoReplace::Shell { fallback, .. } = replace else {
        unreachable!("シェルの差し替えの命令")
    };
    let crate::skin_switch::SwapFinish::Shell { boxes, .. } = finish else {
        unreachable!("シェルの後始末")
    };
    assert_eq!(
        (fallback.surface_ids, fallback.candidates),
        (boxes.surface_ids, boxes.fallback_candidates),
        "(seriko の戻り先, 文字の層へ渡す箱の束)"
    );
}

/// 切り替えの分け方は、スコープごとの面の事実と名前の値を後始末の組へ運ぶ。
#[test]
fn balloon_split_carries_each_scope_props_into_the_finish() {
    let crate::switch_assets::SwapBuilt::Balloon {
        mut assets,
        natives,
    } = super::test_support::balloon_built()
    else {
        unreachable!("balloon_built はバルーンの資産")
    };
    let names = Arc::new(crate::balloon_props::BalloonNames {
        name: "海辺".to_owned(),
        ..Default::default()
    });
    for b in &mut assets.balloons {
        b.props.facts.image_count = b.scope + 7;
        b.props.names = Arc::clone(&names);
    }
    let built = crate::switch_assets::SwapBuilt::Balloon { assets, natives };
    let (_, _, finish) = super::split(built, 1, dola::time::testing::at_ms(1_000));
    let SwapFinish::Balloon { scopes, .. } = finish else {
        unreachable!("バルーンの後始末")
    };
    let got: Vec<_> = scopes
        .iter()
        .map(|(scope, _, _, props)| (*scope, props.facts.image_count, props.names.name.as_str()))
        .collect();
    assert_eq!(got, vec![(0, 7, "海辺"), (1, 8, "海辺")]);
}
