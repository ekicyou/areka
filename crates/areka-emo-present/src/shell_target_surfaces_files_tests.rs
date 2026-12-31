//! 分けた surfaces のファイルを選ぶ・並べる・開く・1 つのシェルにまとめる檻。

use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use areka_emo_compose::{ElementKind, EmoWorld};
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use tracing::Level;

use super::super::quiet_tests::fingerprint;
use super::super::test_support::{
    CapturedEvent, decoder_with, from_shell_target, warn_lines, write_descript,
};
use super::super::{ShellTarget, load_shell_target, load_shell_target_quiet};
use super::*;

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// 入力の並びの全部（`names` は少数に限る）。
fn permutations(names: &[&str]) -> Vec<Vec<String>> {
    if names.is_empty() {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for at in 0..names.len() {
        let mut rest = names.to_vec();
        let first = rest.remove(at).to_string();
        for mut tail in permutations(&rest) {
            tail.insert(0, first.clone());
            all.push(tail);
        }
    }
    all
}

#[test]
fn files_are_ordered_the_same_for_every_listing_order() {
    let expected = [
        "surfaces.txt",
        "surfaces-ssp.txt",
        "surfaces02.txt",
        "surfaces2.txt",
        "surfaces10.txt",
        "surfaces_ssp.txt",
    ];
    for listing in permutations(&expected) {
        assert_eq!(select_surfaces_files(&listing), expected, "{listing:?}");
    }
}

/// SSP 2.9.53 のオフラインの書き出しで読んだ 22 個の名前の順。
#[test]
fn the_order_matches_the_one_measured_on_ssp() {
    let expected = [
        "surfaces.txt",
        "surfaces .5.txt",
        "surfaces!.txt",
        "surfaces-a.txt",
        "surfaces2-a.txt",
        "surfaces2.5.txt",
        "surfaces02.txt",
        "surfaces2.txt",
        "surfaces2a.txt",
        "surfaces10.txt",
        "surfaces^.txt",
        "surfaces_a.txt",
        "surfacesa.txt",
        "surfacesa2.txt",
        "surfacesA5.txt",
        "surfacesa10.txt",
        "surfacesB.txt",
        "SURFACESc.TXT",
        "surfacesz.txt",
        "surfaces~.txt",
        "surfaces一.txt",
        "surfaces亜.txt",
    ];
    let mut listing = owned(&expected);
    listing.reverse();
    for _ in 0..expected.len() {
        assert_eq!(select_surfaces_files(&listing), expected, "{listing:?}");
        listing.rotate_left(1);
    }
}

#[test]
fn digit_runs_longer_than_any_integer_are_compared_as_numbers() {
    let nines = format!("surfaces{}.txt", "9".repeat(40));
    let power = format!("surfaces1{}.txt", "0".repeat(40));
    let padded = format!("surfaces{}7.txt", "0".repeat(50));
    let listing = [&power, &nines, &padded].map(String::clone);
    assert_eq!(
        select_surfaces_files(&listing),
        [SURFACES_TXT, &padded, &nines, &power]
    );
}

/// 値の等しい数字の並びは、`0` の多い方が先。違う並びが 2 つ在れば前の並びで決まる。
#[test]
fn equal_names_are_settled_by_leading_zeros_then_by_spelling() {
    let expected = [
        "surfaces.txt",
        "surfaces02a2.txt",
        "surfaces2a002.txt",
        "surfaces2a02.txt",
        "surfaces2B.txt",
        "surfaces2b.txt",
    ];
    for listing in permutations(&expected[1..]) {
        assert_eq!(select_surfaces_files(&listing), expected, "{listing:?}");
    }
}

#[test]
fn a_differently_cased_surfaces_txt_is_opened_under_the_usual_name() {
    let listing = owned(&["surfaces-a.txt", "Surfaces.TXT"]);
    assert_eq!(
        select_surfaces_files(&listing),
        ["surfaces.txt", "surfaces-a.txt"]
    );

    let both = owned(&["surfaces2.txt", "Surfaces.txt", "surfaces.txt"]);
    assert_eq!(
        select_surfaces_files(&both),
        ["surfaces.txt", "Surfaces.txt", "surfaces2.txt"]
    );
}

#[test]
fn only_names_from_surfaces_to_txt_are_selected() {
    let listing = owned(&[
        "surfacetable.txt",
        "surface0.txt",
        "surfaces2.txt.bak",
        "surfaces2.png",
        "my surfaces2.txt",
        "alias.txt",
        "あ.txt",
        "surfaces_old.txt",
        "surfaces - コピー.txt",
        "SURFACES3.Txt",
    ]);
    assert_eq!(
        select_surfaces_files(&listing),
        [
            "surfaces.txt",
            "surfaces - コピー.txt",
            "SURFACES3.Txt",
            "surfaces_old.txt",
        ]
    );
    assert_eq!(select_surfaces_files(&[]), ["surfaces.txt"]);
}

const BASE: &str = "element0,overlay,base.png,0,0\n";

/// `files` を置いたシェル。絵は `base.png` と `200.png` だけを焼ける。
fn shell(label: &str, files: &[(&str, &str)]) -> TempPath {
    let dir = TempPath::new(label);
    for (name, text) in files {
        fs::write(dir.child(name), format!("charset,UTF-8\n{text}")).expect("ファイル作成");
    }
    write_descript(dir.path());
    dir
}

fn load(dir: &Path) -> (ShellTarget, Vec<CapturedEvent>) {
    let dec = decoder_with(dir, &["base.png", "200.png"]);
    capture(|| load_shell_target(dir, &dec).expect("シェルは読める"))
}

/// ほかの誰も開けないように掴む。
fn hold(path: &Path) -> File {
    let mut options = OpenOptions::new();
    options.read(true).share_mode(0).open(path).expect("掴める")
}

fn regions(world: &EmoWorld, id: u32) -> Vec<&str> {
    let regions = world.hit_regions(id).expect("面が在る");
    regions.iter().map(|region| region.name.as_str()).collect()
}

#[test]
fn split_files_alone_make_a_shell_and_both_loads_agree() {
    let dir = shell(
        "surfaces-files-only-split",
        &[
            (
                "surfaces2.txt",
                &format!("surface0\n{{\n{BASE}collision0,0,0,1,1,胸\n}}\n"),
            ),
            (
                "surfaces10.txt",
                &format!(
                    "surface.append0\n{{\ncollision1,0,0,1,1,頭\n}}\nsurface5\n{{\n{BASE}}}\n"
                ),
            ),
        ],
    );
    let (target, events) = load(dir.path());
    assert_eq!(warn_lines(&events), Vec::<String>::new());

    let dec = decoder_with(dir.path(), &["base.png", "200.png"]);
    let quiet = load_shell_target_quiet(dir.path(), &dec).expect("記録なしでも読める");
    assert_eq!(fingerprint(&quiet), fingerprint(&target));
    for target in [&target, &quiet] {
        let world = target.build_world();
        assert_eq!(world.surface_ids().collect::<Vec<_>>(), [0, 5]);
        assert_eq!(regions(&world, 0), ["胸", "頭"]);
    }
}

#[test]
fn each_file_is_decoded_by_its_own_charset() {
    let dir = shell(
        "surfaces-files-charset",
        &[(
            "surfaces2.txt",
            "surface.append0\n{\ncollision1,0,0,1,1,頭\n}\n",
        )],
    );
    let shift_jis = b"charset,Shift_JIS\nsurface0\n{\nelement0,overlay,base.png,0,0\ncollision0,0,0,1,1,\x8B\xB9\n}\n";
    fs::write(dir.child("surfaces.txt"), shift_jis).expect("ファイル作成");
    let undeclared = b"surface.append0\n{\ncollision2,0,0,1,1,\x93\xAA\n}\n";
    fs::write(dir.child("surfaces3.txt"), undeclared).expect("ファイル作成");

    let (target, _) = load(dir.path());

    let ansi = decode(b"\x93\xAA", DefaultEncoding::Ansi);
    assert_eq!(regions(&target.build_world(), 0), ["胸", "頭", &ansi]);
}

#[test]
fn an_unopenable_split_file_is_warned_and_the_rest_is_read() {
    let surface = |id: u32| format!("surface{id}\n{{\n{BASE}}}\n");
    let dir = shell(
        "surfaces-files-locked",
        &[
            ("surfaces.txt", &surface(0)),
            ("surfaces2.txt", &surface(2)),
            ("surfaces3.txt", &surface(3)),
        ],
    );
    let locked = dir.child("surfaces2.txt");
    let held = hold(&locked);

    let (target, events) = load(dir.path());
    drop(held);

    let ids = |target: &ShellTarget| target.build_world().surface_ids().collect::<Vec<_>>();
    assert_eq!(ids(&target), [0, 3]);
    let warns = from_shell_target(&events, Level::WARN);
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert!(warns[0].message().contains("開けないので飛ばして続ける"));
    let path = locked.display().to_string();
    assert_eq!(warns[0].field("path"), Some(path.as_str()));
    assert!(warns[0].field("error").is_some_and(|e| !e.is_empty()));

    assert_eq!(ids(&load(dir.path()).0), [0, 2, 3], "放せば読める");
}

/// 分けたファイルの名前のフォルダは候補にならず、`surfaces.txt` という名前のフォルダは失敗になる。
#[test]
fn a_folder_is_skipped_as_a_split_file_but_fails_as_surfaces_txt() {
    let split = format!("surface0\n{{\n{BASE}}}\n");
    let dir = shell("surfaces-files-folder", &[("surfaces2.txt", &split)]);
    fs::create_dir(dir.child("surfaces3.txt")).expect("フォルダ作成");
    let (target, events) = load(dir.path());
    assert_eq!(target.build_world().surface_ids().collect::<Vec<_>>(), [0]);
    assert_eq!(warn_lines(&events), Vec::<String>::new());

    fs::create_dir(dir.child("surfaces.txt")).expect("フォルダ作成");
    let dec = decoder_with(dir.path(), &["base.png"]);
    let (result, events) = capture(|| load_shell_target(dir.path(), &dec));
    match result {
        Err(ShellLoadError::Read { path, .. }) => assert_eq!(path, dir.child("surfaces.txt")),
        other => panic!("Read でなければならない: {other:?}"),
    }
    assert_eq!(from_shell_target(&events, Level::ERROR).len(), 1);
}

#[test]
fn a_split_file_wins_over_alias_txt() {
    let dir = shell(
        "surfaces-files-alias",
        &[
            ("surfaces.txt", &format!("surface0\n{{\n{BASE}}}\n")),
            (
                "surfaces2.txt",
                &format!("surface7\n{{\n{BASE}}}\nsakura.surface.alias\n{{\n9,[7]\n}}\n"),
            ),
            ("alias.txt", "sakura.surface.alias\n{\n9,[0]\n片方,[0]\n}\n"),
        ],
    );
    let keys = load(dir.path()).0.build_world().alias_snapshot();
    assert_eq!(keys.character_alias(0, "9"), Some(&[7][..]));
    assert_eq!(keys.character_alias(0, "片方"), Some(&[0][..]));
}

#[test]
fn a_digit_field_points_to_a_surface_in_a_later_file() {
    let digits = "surface0\n{\nelement0,overlay,200,0,0\n}\n";
    let child = format!("surface200\n{{\n{BASE}}}\n");
    let dir = shell("surfaces-files-digits", &[("surfaces.txt", digits)]);
    fs::write(dir.child("200.png"), []).expect("ファイル作成");
    let kind = |target: &ShellTarget| {
        let world = target.build_world();
        world.surface(0).expect("面 0").elements[0].kind
    };
    assert_eq!(kind(&load(dir.path()).0), ElementKind::Image);

    fs::write(dir.child("surfaces2.txt"), child).expect("ファイル作成");
    assert_eq!(kind(&load(dir.path()).0), ElementKind::Surface(200));
}

/// 崩れの記録は、それが在ったファイルの名前と、そのファイルの中の行の番号を載せる。前に開けないファイルが在ってもずれない。
#[test]
fn issues_name_the_file_they_are_in() {
    let clipped = |id: u32, clip: &str| {
        format!("surface{id}\n{{\nelement0,overlay,200,0,0,--clipping,{clip}\n}}\n")
    };
    let dir = shell(
        "surfaces-files-issues",
        &[
            ("surfaces.txt", &clipped(0, "0,0,1,1")),
            ("surfaces2.txt", ""),
            ("surfaces3.txt", "surface3\n{\n"),
            ("surfaces4.txt", &clipped(4, "0,0,0,1")),
        ],
    );
    fs::write(dir.child("200.png"), []).expect("ファイル作成");
    let _held = hold(&dir.child("surfaces2.txt"));

    let mut lines = warn_lines(&load(dir.path()).1);

    lines.retain(|line| !line.contains("飛ばして続ける"));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("shell: surfaces3.txt の 2 行目のブレス `surface3`"),
        "{lines:?}"
    );
    assert!(
        lines[1].starts_with("shell: surfaces4.txt のブレス `surface4`")
            && lines[1].contains("描かない"),
        "{lines:?}"
    );
}
