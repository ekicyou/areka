//! 相手のシェル 1 つの読みの決定論テスト。

use std::path::Path;

use areka_emo_atlas::UseSelfAlpha;
use areka_parsers::shell::{AliasOwner, ElementPath, ShellIssue};
use temp_path_kit::TempPath;

use super::*;

fn write(dir: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("検体を書く");
    }
}

fn read(files: &[(&str, &str)]) -> ReadShell {
    let tmp = TempPath::under_target("shell-weave-read");
    write(tmp.path(), files);
    read_shell(tmp.path(), LoadRecords::Emit).expect("読める")
}

const DESCRIPT: (&str, &str) = ("descript.txt", "charset,UTF-8\n");

fn uses(shell: &ReadShell, id: u32) -> Vec<u32> {
    shell.uses[&id].iter().copied().collect()
}

#[test]
fn elements_and_every_pattern_that_names_a_surface_are_followed() {
    let shell = read(&[
        DESCRIPT,
        (
            "surfaces.txt",
            concat!(
                "surface0\n{\nelement0,overlay,a.png,0,0\nelement1,overlay,5,0,0\n",
                "animation0.interval,always\n",
                "animation0.option,exclusive\n",
                "animation0.pattern0,overlay,6,0,0,0\n",
                "animation0.pattern1,overlay,-1,0,0,0\n",
                "animation1.interval,never\n",
                "animation1.pattern0,start,31,0,0,0\n",
                "animation1.pattern1,insert,32,0,0,0\n",
                "animation1.pattern2,alternativestart,(33,34),0,0,0\n",
                "animation1.pattern3,move,35,0,0,0\n",
                "animation2.interval,bind\n",
                "animation2.pattern0,add,7,0,0,0\n}\n",
                "surface.append0\n{\nanimation3.interval,bind\nanimation3.pattern0,base,8,0,0,0\n}\n",
            ),
        ),
        ("surface9.png", ""),
    ]);
    assert_eq!(uses(&shell, 0), [5, 6, 7, 8]);
    assert_eq!(uses(&shell, 9), [0u32; 0], "絵だけのサーフェスも在る");
    assert_eq!(shell.uses.len(), 2);
}

#[test]
fn digit_only_elements_are_decided_by_the_numbers_and_pictures_of_the_folder() {
    let shell = read(&[
        DESCRIPT,
        (
            "surfaces.txt",
            "surface0\n{\nelement0,overlay,200,0,0\nelement1,overlay,1,0,0\n}\nsurface1\n{\n}\n",
        ),
        ("200.png", ""),
        ("1.png", ""),
    ]);
    let paths: Vec<_> = shell.shell.surfaces[0]
        .elements
        .iter()
        .map(|e| e.path.as_str())
        .collect();
    assert_eq!(paths, ["200.png", "1"]);
    assert_eq!(uses(&shell, 0), [1]);
}

#[test]
fn aliases_of_alias_txt_come_first_and_lent_rows_keep_pointing_at_their_alias() {
    let shell = read(&[
        DESCRIPT,
        (
            "alias.txt",
            "sakura.surface.alias\n{\nx,[1]\ny,[2]\nz,[q]\n}\n",
        ),
        (
            "surfaces.txt",
            "charset,UTF-8\nsakura.surface.alias\n{\na,[1]\nb,[other:3]\nc/*,[other:*]\n}\n",
        ),
    ]);
    let [lent] = &shell.lent.aliases[..] else {
        panic!("相手つきの別名は 1 行");
    };
    assert_eq!(shell.shell.aliases[0].key.as_str(), "x");
    assert_eq!(shell.shell.aliases[lent.alias].key.as_str(), "b");
    assert_eq!(
        shell.shell.aliases[lent.alias].owner,
        AliasOwner::Character(0)
    );
    assert_eq!(shell.lent.bulks[0].alias, lent.alias + 1);
    assert!(matches!(
        shell.alias_issues[..],
        [ShellIssue::UnreadableNumber { .. }]
    ));
    assert!(shell.issues.is_empty());
}

#[test]
fn pictures_outside_the_folder_are_dropped() {
    let shell = read(&[
        DESCRIPT,
        (
            "surfaces.txt",
            concat!(
                "surface0\n{\nelement0,overlay,parts\\a.png,0,0\n",
                "element1,overlay,..\\b.png,0,0\nelement2,overlay,C:\\c.png,0,0\n",
                "collisionex0,A,region,../mask.png,255,0,0\ncollisionex1,B,region,mask.png,255,0,0\n",
                "animation0.interval,always\n",
                "animation0.pattern0,import,/d.png,0,0,0\n",
                "animation0.pattern1,import,e.png,0,0,0\n}\n",
                "surface.append0\n{\nelement3,overlay,x/../../f.png,0,0\n}\n",
            ),
        ),
    ]);
    let surface = &shell.shell.surfaces[0];
    let kept: Vec<_> = surface.elements.iter().map(|e| e.path.clone()).collect();
    assert_eq!(kept, [ElementPath::new("parts\\a.png".into())]);
    assert_eq!(surface.collisions.len(), 1);
    assert_eq!(surface.collisions[0].name.as_str(), "B");
    let targets: Vec<_> = surface.animations[0]
        .patterns
        .iter()
        .map(|p| p.target.as_str())
        .collect();
    assert_eq!(targets, ["e.png"]);
    assert!(shell.shell.appends[0].elements.is_empty());
    assert_eq!(
        shell.outside.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "../mask.png",
            "..\\b.png",
            "/d.png",
            "C:\\c.png",
            "x/../../f.png"
        ]
    );
}

#[test]
fn descript_gives_transparency_colour_space_dpi_and_dress_up() {
    let shell = read(&[(
        "descript.txt",
        concat!(
            "charset,UTF-8\nseriko.use_self_alpha,full\nareka.colorspace,linear\nseriko.dpi,144\n",
            "kero.bindgroup3.name,帽子,麦わら\nkero.bindgroup3.default,1\n",
        ),
    )]);
    assert_eq!(shell.use_self_alpha, UseSelfAlpha::Full);
    assert_eq!(shell.asset_space, AssetColorSpace::Linear);
    assert_eq!(shell.dpi, 144);
    assert_eq!(shell.binds[&1].names[0].part, "麦わら");
    assert_eq!(shell.binds[&1].default_on, [3]);

    for text in ["charset,UTF-8\n", "seriko.dpi,0\n", "seriko.dpi,abc\n"] {
        assert_eq!(read(&[("descript.txt", text)]).dpi, 96, "{text}");
    }
}

#[test]
fn a_file_that_cannot_be_read_is_named() {
    let tmp = TempPath::under_target("shell-weave-unreadable");
    let dir = tmp.path();
    let failed = |dir: &Path| {
        let miss = read_shell(dir, LoadRecords::Emit).err().expect("読めない");
        assert!(!miss.error.is_empty());
        miss.path
    };
    assert_eq!(failed(&dir.join("none")), dir.join("none"));
    assert_eq!(failed(dir), dir.join("descript.txt"));
    write(dir, &[DESCRIPT]);
    // フォルダはファイルとして読めない。
    std::fs::create_dir(dir.join("alias.txt")).unwrap();
    assert_eq!(failed(dir), dir.join("alias.txt"));
    std::fs::create_dir(dir.join("surfaces.txt")).unwrap();
    assert_eq!(failed(dir), dir.join("surfaces.txt"));
}
