//! 枠画像の焼き込みと、半透明の保持を固定する。
//!
//! StayseeBalloon は半透明を前提にした枠で、縁の柔らかさは α が 0 でも 255 でもない画素で表現されている。焼き込みの途中で
//! α が 2 値へ潰れると枠の縁が硬いギザギザになるが、「面 0 が引ける」「原寸が合う」だけを見ていると素通りする。
//! そこで焼き上がりの画素を実際に走査し、完全な不透明でも完全な透明でもない画素が残っていることを直接固定する。
//!
//! 「半透明の画素が 1 つ以上ある」は、走査範囲が空だったり行送りを間違えて同じ画素を何度も数えていても真になりうる。そこで
//!
//! 1. 割り当ての矩形（左上・幅・高さ）を、元の画像（保管した PNG の原寸）から完全な透明の縁（左と上の 2 画素）を除いた矩形と突き合わせてから、
//! 2. 完全な不透明・完全な透明・半透明の 3 種すべてが 1 つ以上実在する
//!
//! ことまで固定する。1 は割り当ての矩形が切り詰められすぎていれば（縁が残っていても）赤くなる。
//! 2 は、走査が矩形の一部分（縁だけ・中身だけ）に偏っていればどれかが 0 になって赤くなる。
//!
//! 「焼き込みの失敗の記録が 0 件」は、記録の捕捉窓を張らず（窓は面の系列解決の 2 関数に限る）、焼き込みが失敗時に必ず
//! `error!` を出してから `Err` を返す実装であることから、`Ok` が返ったことをもって判定する。

use areka_emo_atlas::WicDecoderArm;
use areka_emo_present::balloon::{
    build_balloon_target_from_faces, load_balloon_declarations, resolve_balloon_faces,
};

use crate::support::fixture::{
    SCOPE_FACE0_FILES, assert_three_alpha_kinds, census_face0, init_com_for_this_thread,
};

use super::test_support::{expected_frame_size, staysee_root};

/// 両 scope の面を起動時と同じ透過設定で焼き込み、面 0 の原寸・割り当て・半透明を固定する。
/// 焼き込みは `resolve_balloon_faces` が返した系列をそのまま渡す経路（起動時の資産構築と同じ公開 API）で行い、
/// 透過の宣言も起動時と同じ入口 `load_balloon_declarations` でスコープのループの前に 1 回読んで渡す。
#[test]
fn baked_face0_keeps_partial_alpha_for_both_scopes() {
    init_com_for_this_thread();
    let root = staysee_root();
    let decoder = WicDecoderArm::new().expect("WIC ファクトリを作れない（COM の初期化を確認）");

    let declarations = load_balloon_declarations(&root);
    for (scope, face0_file) in SCOPE_FACE0_FILES {
        let faces = resolve_balloon_faces(&root, scope)
            .unwrap_or_else(|e| panic!("scope {scope} の面の系列解決が失敗した: {e}"));

        let (_world, table) = build_balloon_target_from_faces(
            &root,
            &decoder,
            &faces,
            declarations,
            areka_emo_compose::ComposeMode::U8,
        )
        .unwrap_or_else(|e| {
            panic!(
                "scope {scope}: {} 面の焼き込みが失敗した（失敗の記録が出る経路を踏んだ）: {e}",
                faces.len()
            )
        });
        assert_eq!(
            table.len(),
            faces.len(),
            "scope {scope}: 焼き上がりの索引の項目数が渡した面の本数 {} と違う（実測 {}）",
            faces.len(),
            table.len()
        );

        // 原寸は保管した PNG の IHDR と突合済みの期待値から引く。StayseeBalloon の面 0 は
        // 左と上の 2 画素が完全な透明なので、残る矩形は元の画像からその縁を除いたもの
        // （実測: 保管した PNG の α>0 の外接矩形。balloons0 は (2,2)-(335,205)・balloonk0 は (2,2)-(335,135)）。
        let (w, h) = expected_frame_size(face0_file);
        let census = census_face0(&table, scope, face0_file, (w, h), (2, 2, w - 2, h - 2));
        assert_three_alpha_kinds(scope, face0_file, &census);
    }
}
