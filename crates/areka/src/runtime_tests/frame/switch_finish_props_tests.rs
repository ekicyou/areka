//! バルーンの切り替えの後始末で、表示の面・表示の定義・プロパティの表が同じ面に揃う決定論テスト。
//!
//! 土台は親（`switch_finish_tests.rs`）の頼んだ段の組み立てをそのまま使う。

use super::*;
use areka_emo_present::balloon_definitions::ScopeBalloonDefinitions;
use areka_runtime::balloon_face_cue::BalloonFaceCueSink;
use areka_runtime::balloon_face_facts::{BalloonPropsSource, FaceFact};
use areka_runtime::balloon_props::{BalloonPropsTable, BalloonQuantity, FaceProps};
use dola::cue::CueSink as _;

const OLD_BACKGROUND: (u8, u8, u8) = (1, 2, 3);
const NEW_BACKGROUND: (u8, u8, u8) = (200, 100, 50);

/// scope 0 の束を、面ごとに違う `font.height` の設定ファイルから本番と同じ読み込みで作る
/// （一時フォルダはワークツリーの `target\` の下）。
fn scope0_definitions(faces: &[u32]) -> ScopeBalloonDefinitions {
    use areka_emo_atlas::{AlphaParams, MemoryDecoder, UseSelfAlpha};
    let dir = temp_path_kit::TempPath::under_target("switch-finish-props");
    let write = |name: &str, text: &str| std::fs::write(dir.child(name), text).expect("ファイル");
    write("descript.txt", "font.height,10\r\n");
    for &face in faces {
        write(&format!("balloons{face}.png"), "");
        if face != 0 {
            write(
                &format!("balloons{face}s.txt"),
                &format!("font.height,{}\r\n", 10 + face),
            );
        }
    }
    let resolved =
        areka_emo_present::balloon::resolve_balloon_faces(dir.path(), 0).expect("面 0 は在る");
    areka_emo_present::balloon_definitions::load_scope_balloon_definitions(
        dir.path(),
        0,
        &resolved,
        &MemoryDecoder::new(),
        AlphaParams {
            use_self_alpha: UseSelfAlpha::On,
        },
    )
}

fn source(faces: &[u32]) -> BalloonPropsSource {
    let mut source = BalloonPropsSource::default();
    for &face in faces {
        source.facts.faces.insert(
            face,
            FaceFact {
                extent: (200, 100),
                dominant_color: Some(NEW_BACKGROUND),
            },
        );
    }
    source.facts.image_count = faces.len() as u32;
    source
}

fn old_props() -> FaceProps {
    FaceProps {
        validwidth: 1,
        validwidth_initial: 1,
        validheight: 1,
        validheight_initial: 1,
        lines: 1,
        lines_initial: 1,
        basepos: (0, 0),
        char_width: Some(1),
        background: Some(OLD_BACKGROUND),
        vertical: true,
    }
}

fn feed_face(table: &BalloonPropsTable, face: u32) {
    let cue = TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        dola::cue::ActorKey::from("0".to_owned()),
        CueCommand::BalloonSurface {
            key: face.to_string(),
        },
        dola::TimeSpan::ZERO,
    );
    BalloonFaceCueSink::new(table.clone()).emit(cue);
}

/// 前のバルーンの面 `old_faces` で `cues` の順に `\b[ID]` を配り、面 `new_faces` のバルーンへ
/// 切り替える。後始末の後の (表示の今の面, 表示の定義, 新しい束, 表)。
fn switch(
    old_faces: &[u32],
    cues: &[u32],
    new_faces: &[u32],
) -> (
    u32,
    areka_parsers::balloon::BalloonModel,
    ScopeBalloonDefinitions,
    BalloonPropsTable,
) {
    let defs = scope0_definitions(new_faces);
    let finish = SwapFinish::Balloon {
        natives: Default::default(),
        scopes: vec![
            (0, defs.clone(), (10, 20, 30), source(new_faces)),
            (1, new_balloon_definitions(1), (10, 20, 30), source(&[0])),
        ],
        author_dpi: 96,
    };
    let mut rig = rig_on(World::new(), SkinKind::Balloon, false, finish);
    let table = rig.wiring.property_tables().balloon_props;
    let old: BTreeMap<u32, FaceProps> = old_faces.iter().map(|&f| (f, old_props())).collect();
    table.install(0, old, 9);
    for &face in cues {
        feed_face(&table, face);
    }
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    frame(&mut rig);
    (
        rig.wiring.balloon_faces[&0],
        rig.wiring.balloon_models[&0].clone(),
        defs,
        table,
    )
}

fn num(table: &BalloonPropsTable) -> Option<String> {
    table.scope_text(0, BalloonQuantity::Num)
}

#[test]
fn a_face_requested_in_the_old_balloon_is_shown_by_the_new_one() {
    let (face, model, defs, table) = switch(&[0], &[4], &[0, 4]);
    assert_ne!(
        defs.for_face(4).model,
        defs.face0().model,
        "前提: 面 4 は面 0 と違う定義"
    );
    assert_eq!(face, 4);
    assert_eq!(model, defs.for_face(4).model);
    assert_eq!(num(&table).as_deref(), Some("4"));
}

#[test]
fn a_face_missing_from_the_new_balloon_falls_back_to_the_previous_face() {
    let (face, model, defs, table) = switch(&[0, 2], &[2, 4], &[0, 2]);
    assert_eq!(face, 2);
    assert_eq!(model, defs.for_face(2).model);
    assert_eq!(num(&table).as_deref(), Some("2"));
}

#[test]
fn without_the_requested_or_previous_face_the_new_balloon_shows_face_0() {
    let (face, model, defs, table) = switch(&[0, 3], &[3, 4], &[0, 2]);
    assert_eq!(face, 0);
    assert_eq!(model, defs.face0().model);
    assert_eq!(num(&table).as_deref(), Some("0"));
}

#[test]
fn no_value_of_the_previous_balloon_remains_after_the_switch() {
    let (_, _, _, table) = switch(&[0], &[], &[0, 4]);
    let text = |q| table.scope_text(0, q);
    assert_eq!(text(BalloonQuantity::Count).as_deref(), Some("2"));
    assert_eq!(
        text(BalloonQuantity::BackgroundColor).as_deref(),
        Some("200,100,50")
    );
    assert_eq!(text(BalloonQuantity::Vertical).as_deref(), Some("0"));
    assert_eq!(text(BalloonQuantity::ValidWidth).as_deref(), Some("200"));
}
