//! テスト用の 5 つのモデルを 1 フレーム進めて、出てくる数を表と照合する。

use nicxlive::Command;

use crate::common::{loaded, runtime_lock};

/// 列: パラメータ・命令・DrawPart・頂点・インデックス・マスクの区間・DynamicComposite。固定した上流で測った値。
#[rustfmt::skip]
const TABLE: [(&str, [usize; 7]); 5] = [
    ("empty08.inx",         [ 0,   0,  0,    0,      0,  0, 0]),
    ("ada-static.inx",      [ 0,   1,  1,    4,      6,  0, 0]),
    ("Arch Chan Model.inp", [19,  49, 39, 1974,  9_741,  1, 3]),
    ("Aka.inx",             [34, 210, 92, 3439, 18_471, 28, 3]),
    ("Midori.inx",          [35, 220, 97, 6050, 30_831, 29, 3]),
];

fn counts(name: &str) -> [usize; 7] {
    let mut renderer = loaded(name);
    let parameters = renderer.puppet().unwrap().params().len();
    renderer.begin_frame(320, 240).unwrap();
    renderer.tick(1.0 / 60.0).unwrap();
    renderer
        .with_commands(|frame, _| {
            let (mut parts, mut indices, mut masks, mut composites) = (0, 0, 0, 0);
            for command in frame.commands() {
                match command {
                    Command::DrawPart(part) => {
                        parts += 1;
                        indices += part.indices().len();
                    }
                    Command::BeginMask { .. } => masks += 1,
                    Command::BeginDynamicComposite(_) => composites += 1,
                    _ => {}
                }
            }
            [
                parameters,
                frame.len(),
                parts,
                frame.vertices().vertex_count(),
                indices,
                masks,
                composites,
            ]
        })
        .unwrap()
}

#[test]
fn every_model_yields_the_numbers_in_the_table() {
    let _lock = runtime_lock();
    let wrong: Vec<String> = TABLE
        .iter()
        .filter_map(|&(name, expected)| {
            let measured = counts(name);
            (measured != expected)
                .then(|| format!("{name}: measured {measured:?}, table {expected:?}"))
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "[parameters, commands, DrawPart, vertices, indices, mask sections, DynamicComposite]\n{}",
        wrong.join("\n")
    );
}
