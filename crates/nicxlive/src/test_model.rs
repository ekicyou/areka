//! テストのための小さなパペットの組み立て。

/// `textures` 枚のテクスチャと `nodes` を持つモデル。`nodes` は、ノードごとの JSON である。
pub fn small_model(textures: u32, nodes: &[String]) -> Vec<u8> {
    // An uncompressed TGA of 2x1 with 32 bits per pixel.
    const TGA: [u8; 26] = [
        0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 32, 8, 3, 2, 1, 4, 7, 6, 5, 8,
    ];
    let empty = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendors/puppet_models/empty08.inx"
    );
    let model = std::fs::read(empty).unwrap();
    let length = u32::from_be_bytes(model[8..12].try_into().unwrap()) as usize;
    let (json, rest) = model[12..].split_at(length);
    assert_eq!(rest, b"TEX_SECT\0\0\0\0");

    let nodes: String = nodes.iter().map(|node| format!("{node},")).collect();
    let json = std::str::from_utf8(json).unwrap().replacen(
        r#""children":["#,
        &format!(r#""children":[{nodes}"#),
        1,
    );
    let mut built = model[..8].to_vec();
    built.extend(u32::try_from(json.len()).unwrap().to_be_bytes());
    built.extend(json.as_bytes());
    built.extend(b"TEX_SECT");
    built.extend(textures.to_be_bytes());
    for _ in 0..textures {
        built.extend(26_u32.to_be_bytes());
        built.push(1);
        built.extend(TGA);
    }
    built
}

/// 番号と、テクスチャの番号と、`mesh` の欄の JSON からパーツを作る。
pub fn part(uuid: u32, texture: u32, mesh: &str) -> String {
    format!(
        r#"{{"uuid":{uuid},"name":"Part","type":"Part","enabled":true,"zsort":0,"transform":{{"trans":[0,0,0],"rot":[0,0,0],"scale":[1,1]}},"lockToRoot":false,{mesh}"textures":[{texture}],"blend_mode":"Normal","tint":[1,1,1],"screenTint":[0,0,0],"mask_threshold":0.5,"opacity":1}}"#
    )
}
