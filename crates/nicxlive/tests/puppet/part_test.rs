//! パーツの番号と名前を、モデルのファイルに書かれたノードと比べる。

use std::collections::{HashMap, HashSet};

use nicxlive::{ApplyMask, Command, ParamAxes, ParamValue, PartId, PartInfo, Renderer};

use crate::common::{CountingHost, loaded, model, runtime_lock};

const ARCH_CHAN: &str = "Arch Chan Model.inp";

/// ファイルに書かれた、パーツの表に載る種類のノードの番号と名前。
fn parts_in_the_file(bytes: &[u8]) -> HashMap<u32, String> {
    let length = u32::from_be_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let text = std::str::from_utf8(&bytes[12..12 + length]).unwrap();
    let nodes = text.split(r#"{"uuid":"#).skip(1).filter_map(|node| {
        let (uuid, rest) = node.split_once(r#","name":""#)?;
        let (name, rest) = rest.split_once(r#"","type":""#)?;
        let kind = rest.split_once('"')?.0;
        // nicxlive cuts a name at its first NUL.
        let name = name.split(r"\u0000").next().unwrap();
        ["Part", "Composite"]
            .contains(&kind)
            .then(|| (uuid.parse().unwrap(), name.to_owned()))
    });
    nodes.collect()
}

/// 1 フレームの、番号ごとの UV とインデックス。どちらもファイルの網目そのままで、動かない。
type Meshes = HashMap<u32, (Vec<[f32; 2]>, Vec<u16>)>;

/// 1 フレーム進め、DrawPart と ApplyMask の番号が全部 `parts` の名前を引けることを確かめる。
fn check_frame(renderer: &mut Renderer<CountingHost>, parts: &HashMap<u32, String>) -> Meshes {
    renderer.begin_frame(64, 64).unwrap();
    renderer.tick(1.0 / 60.0).unwrap();
    let (drawn, applied) = renderer
        .with_commands(|frame, _| {
            let (mut drawn, mut applied) = (Meshes::new(), Meshes::new());
            for command in frame.commands() {
                let (meshes, part) = match command {
                    Command::DrawPart(part) => (&mut drawn, part),
                    Command::ApplyMask(ApplyMask::Part { part, .. }) => (&mut applied, part),
                    _ => continue,
                };
                let mesh = (part.uvs().collect(), part.indices().to_vec());
                meshes.insert(part.part_id().0, mesh);
            }
            (drawn, applied)
        })
        .unwrap();
    assert!(!drawn.is_empty() && !applied.is_empty());
    let puppet = renderer.puppet().unwrap();
    let mut meshes = drawn;
    meshes.extend(applied);
    for &id in meshes.keys() {
        let name = puppet.part_name(PartId(id));
        assert_eq!(name, Some(parts[&id].as_str()), "{id}");
    }
    meshes
}

/// 表がファイルのノードと同じこと。
fn check_table(table: &[PartInfo], parts: &HashMap<u32, String>) {
    assert_eq!(table.len(), parts.len());
    let table: HashMap<_, _> = table.iter().map(|p| (p.id.0, p.name.clone())).collect();
    assert_eq!(&table, parts);
}

#[test]
fn every_part_of_a_command_has_its_name_in_the_table() {
    let _lock = runtime_lock();
    for (name, count) in [("Aka.inx", 79), ("Midori.inx", 84)] {
        let parts = parts_in_the_file(&model(name));
        assert_eq!(parts.len(), count, "{name}");
        let mut renderer = loaded(name);
        check_table(renderer.puppet().unwrap().parts(), &parts);
        check_frame(&mut renderer, &parts);
    }
}

#[test]
fn numbers_stay_for_every_frame_and_for_the_next_load_of_the_file() {
    let _lock = runtime_lock();
    let bytes = model(ARCH_CHAN);
    let parts = parts_in_the_file(&bytes);
    let mut renderer = loaded(ARCH_CHAN);
    let table = renderer.puppet().unwrap().parts().to_vec();
    check_table(&table, &parts);

    let mut same_names = HashMap::<_, HashSet<_>>::new();
    for part in &table {
        same_names.entry(&part.name).or_default().insert(part.id);
    }
    same_names.retain(|_, ids| ids.len() > 1);
    assert_eq!(same_names.len(), 6);

    let first = check_frame(&mut renderer, &parts);
    let mut puppet = renderer.puppet_mut().unwrap();
    for param in puppet.as_ref().params().to_vec() {
        let value = match param.axes {
            ParamAxes::One => ParamValue::Scalar(param.max[0]),
            ParamAxes::Two => ParamValue::Vec2(param.max),
        };
        puppet.set(param.key, value).unwrap();
    }
    for _ in 0..3 {
        let later = check_frame(&mut renderer, &parts);
        // A frame does not have to draw every part of the first one.
        assert!(later.len() > 20);
        for (id, mesh) in &later {
            assert!(first.get(id) == Some(mesh), "{id}");
        }
        assert_eq!(renderer.puppet().unwrap().parts(), table);
    }

    renderer.unload().unwrap();
    assert!(renderer.puppet().is_none());
    renderer.load_bytes(&bytes).unwrap();
    assert_eq!(renderer.puppet().unwrap().parts(), table);
    assert!(check_frame(&mut renderer, &parts) == first);
}
