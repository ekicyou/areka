//! 分けた surfaces のファイルを選ぶ・並べる・開く・1 つのシェルにまとめる檻。

use std::cell::Cell;
use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use areka_emo_atlas::{AnimationLimits, ElementId, MemoryDecoder};
use areka_emo_compose::{
    BindSet, ComposeMethod, Composer, ElementKind, EmoWorld, PatternFrame, PatternState, PlanItem,
};
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use tracing::Level;

use super::super::quiet_tests::fingerprint;
use super::super::source_tests::FixedLocator;
use super::super::test_support::{
    CapturedEvent, decoder_with, from_shell_target, warn_lines, write_descript,
};
use super::super::{
    ShellTarget, load_shell_target, load_shell_target_from, load_shell_target_quiet,
};
use super::*;
use crate::shell_locator::{LoadMode, ShellSource};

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

#[test]
fn each_file_with_an_unknown_animation_sort_is_warned_once_by_name() {
    let own = format!("animation-sort,sideways\nsurface0\n{{\n{BASE}}}\n");
    let dir = shell(
        "surfaces-files-unknown-sort",
        &[
            ("surfaces.txt", &own),
            ("surfaces2.txt", "animation-sort,zigzag\n"),
            ("surfaces3.txt", ""),
        ],
    );
    assert_eq!(
        warn_lines(&load(dir.path()).1),
        [
            "shell: surfaces.txt の animation-sort の値 `sideways` が ascend／descend でないので descend として組む",
            "shell: surfaces2.txt の animation-sort の値 `zigzag` が ascend／descend でないので descend として組む",
        ]
    );
}

/// 効く順（知らない値は `descend`）が最後のファイルと違うファイルだけを、1 行ずつ名指す。
#[test]
fn each_file_whose_animation_sort_is_not_used_is_warned_once_by_name() {
    let own = format!("animation-sort,ascend\nsurface0\n{{\n{BASE}}}\n");
    let dir = shell(
        "surfaces-files-unused-sort",
        &[
            ("surfaces.txt", &own),
            ("surfaces2.txt", "animation-sort,descend\n"),
            ("surfaces3.txt", "animation-sort,sideways\n"),
            ("surfaces4.txt", "animation-sort,ascend\n"),
            ("surfaces5.txt", ""),
        ],
    );
    assert_eq!(
        warn_lines(&load(dir.path()).1),
        [
            "shell: surfaces3.txt の animation-sort の値 `sideways` が ascend／descend でないので descend として組む",
            "shell: surfaces2.txt の animation-sort は、後に読んだファイルが違う順を書いているので使わない",
            "shell: surfaces3.txt の animation-sort は、後に読んだファイルが違う順を書いているので使わない",
        ]
    );
}

/// キーフレームの記録も、行が在ったファイルの名前と、そのファイルの中の行の番号を載せる。
#[test]
fn keyframe_issues_name_the_file_their_row_is_in() {
    let named = "surface0\n{\nelement0,overlay,a.png,0,0,--name,身\n}\n";
    let dir = shell(
        "surfaces-files-keyframe",
        &[
            ("surfaces.txt", named),
            ("surfaces2.txt", ""),
            ("surfaces3.txt", named),
            ("surfaces4.txt", "keyframe.\n{\n}\n"),
        ],
    );
    fs::write(dir.child("a.png"), []).expect("ファイル作成");
    let _held = hold(&dir.child("surfaces2.txt"));

    let dec = decoder_with(dir.path(), &["a.png"]);
    let (result, events) = capture(|| load_shell_target(dir.path(), &dec));
    result.expect("読める");

    let warned: Vec<String> = warn_lines(&events)
        .into_iter()
        .filter(|line| line.contains(" 行目（ブレス "))
        .collect();
    assert_eq!(warned.len(), 2, "{warned:?}");
    assert!(
        warned[0].starts_with("shell: surfaces3.txt の 4 行目（ブレス `surface0`）"),
        "{warned:?}"
    );
    assert!(
        warned[1].starts_with("shell: surfaces4.txt の 2 行目（ブレス `keyframe.`）"),
        "{warned:?}"
    );
}

/// 宛先が `shell_target` の行のうち、`needle` を含むもの。
fn lines<'a>(events: &'a [CapturedEvent], level: Level, needle: &str) -> Vec<&'a CapturedEvent> {
    let mut hits = from_shell_target(events, level);
    hits.retain(|event| event.message().contains(needle));
    hits
}

const READ_ORDER: &str = "この順に読んだ";

#[test]
fn the_read_order_is_logged_once_and_only_when_a_split_file_was_read() {
    let surface = format!("surface0\n{{\n{BASE}}}\n");
    let dir = shell(
        "surfaces-files-log-order",
        &[
            ("surfaces10.txt", ""),
            ("surfaces.txt", &surface),
            ("surfaces2.txt", ""),
        ],
    );
    let events = load(dir.path()).1;
    let hits = lines(&events, Level::INFO, READ_ORDER);
    assert_eq!(hits.len(), 1, "{events:?}");
    assert_eq!(
        hits[0].message(),
        "shell: 分けた surfaces のファイルを含めて、この順に読んだ"
    );
    let files = format!("{:?}", ["surfaces.txt", "surfaces2.txt", "surfaces10.txt"]);
    assert_eq!(hits[0].field("files"), Some(files.as_str()));
    let shell_dir = dir.path().display().to_string();
    assert_eq!(hits[0].field("shell_dir"), Some(shell_dir.as_str()));

    let alone = shell("surfaces-files-log-alone", &[("surfaces.txt", &surface)]);
    assert!(lines(&load(alone.path()).1, Level::INFO, READ_ORDER).is_empty());

    let locked = shell(
        "surfaces-files-log-locked",
        &[("surfaces.txt", &surface), ("surfaces2.txt", "")],
    );
    let _held = hold(&locked.child("surfaces2.txt"));
    assert!(lines(&load(locked.path()).1, Level::INFO, READ_ORDER).is_empty());
}

/// `(分けたファイルが在るか, 掴むか, 期待する欄 files)`。
const NO_SURFACE_CASES: [(bool, bool, &[&str]); 3] = [
    (false, false, &[]),
    (true, false, &["surfaces.txt", "surfaces2.txt"]),
    (true, true, &["surfaces.txt"]),
];

#[test]
fn an_image_only_shell_blames_every_read_file_when_split_files_exist() {
    for (split, locked, files) in NO_SURFACE_CASES {
        let dir = shell("surfaces-files-log-image-only", &[("surfaces.txt", "")]);
        fs::write(dir.child("surface0.png"), []).expect("ファイル作成");
        if split {
            fs::write(dir.child("surfaces2.txt"), "charset,UTF-8\n").expect("ファイル作成");
        }
        let _held = locked.then(|| hold(&dir.child("surfaces2.txt")));
        let dec = decoder_with(dir.path(), &["surface0.png"]);
        let (result, events) = capture(|| load_shell_target(dir.path(), &dec));
        result.expect("画像だけで組める");

        let hits = lines(&events, Level::INFO, "面の画像だけで面を組んだ");
        assert_eq!(hits.len(), 1, "{events:?}");
        assert_eq!(hits[0].field("surfaces"), Some("1"));
        if split {
            assert_eq!(
                hits[0].message(),
                "shell: 読んだ surfaces のファイルのどれも面を定義しないので、面の画像だけで面を組んだ"
            );
            let files = format!("{files:?}");
            assert_eq!(hits[0].field("files"), Some(files.as_str()));
            assert_eq!(hits[0].field("surfaces_txt"), None);
        } else {
            assert_eq!(
                hits[0].message(),
                "shell: surfaces.txt が面を定義しないので、面の画像だけで面を組んだ"
            );
            assert_eq!(hits[0].field_str("surfaces_txt"), Some("empty"));
            assert_eq!(hits[0].field("files"), None);
        }
    }
}

#[test]
fn a_shell_without_surfaces_blames_every_read_file_when_split_files_exist() {
    for (split, locked, files) in NO_SURFACE_CASES {
        let dir = shell("surfaces-files-log-empty", &[("surfaces.txt", "")]);
        if split {
            fs::write(dir.child("surfaces2.txt"), "charset,UTF-8\n").expect("ファイル作成");
        }
        let _held = locked.then(|| hold(&dir.child("surfaces2.txt")));
        let dec = decoder_with(dir.path(), &[]);
        let (result, events) = capture(|| load_shell_target(dir.path(), &dec));
        assert!(matches!(result, Err(ShellLoadError::Empty { .. })));

        let hits = lines(&events, Level::ERROR, "面が 1 つも無い");
        assert_eq!(hits.len(), 1, "{events:?}");
        if split {
            assert_eq!(
                hits[0].message(),
                "shell: シェルに面が 1 つも無い（読んだ surfaces のファイルのどれも面を定義せず、面の画像も無い）"
            );
            let files = format!("{files:?}");
            assert_eq!(hits[0].field("files"), Some(files.as_str()));
            assert_eq!(hits[0].field("surfaces_txt"), None);
        } else {
            assert_eq!(
                hits[0].message(),
                "shell: シェルに面が 1 つも無い（surfaces.txt が面を定義せず、面の画像も無い）"
            );
            assert_eq!(hits[0].field_str("surfaces_txt"), Some("empty"));
            assert_eq!(hits[0].field("files"), None);
        }
    }
}

/// 読んだ順・開けないファイル・崩れ・知らない `animation-sort`・使わない `animation-sort`・画像だけの組み立てを起こすシェルを、記録ありと記録なしで読む。
#[test]
fn the_quiet_load_says_nothing_about_the_split_files() {
    let dir = shell(
        "surfaces-files-log-quiet",
        &[
            ("surfaces.txt", ""),
            ("surfaces2.txt", ""),
            ("surfaces3.txt", "surface.append0\n{\n"),
            ("surfaces4.txt", "animation-sort,sideways\n"),
            ("surfaces5.txt", "animation-sort,ascend\n"),
        ],
    );
    fs::write(dir.child("surface0.png"), []).expect("ファイル作成");
    let _held = hold(&dir.child("surfaces2.txt"));

    let dec = decoder_with(dir.path(), &["surface0.png"]);
    let (result, events) = capture(|| load_shell_target(dir.path(), &dec));
    result.expect("読める");
    for (level, needle) in [
        (Level::INFO, READ_ORDER),
        (Level::WARN, "飛ばして続ける"),
        (Level::WARN, "surfaces3.txt の"),
        (
            Level::WARN,
            "surfaces4.txt の animation-sort の値 `sideways`",
        ),
        (Level::WARN, "surfaces4.txt の animation-sort は、"),
        (Level::INFO, "面の画像だけで面を組んだ"),
    ] {
        assert_eq!(
            lines(&events, level, needle).len(),
            1,
            "{needle}: {events:?}"
        );
    }

    let (result, events) = capture(|| load_shell_target_quiet(dir.path(), &dec));
    result.expect("読める");
    assert!(events.is_empty(), "{events:?}");
}

/// どの名前も `lender` のフォルダを指すとして、合成シェル `me` を読む。
fn load_borrowing(me: &Path, lender: &Path, mode: LoadMode) -> (ShellTarget, Vec<CapturedEvent>) {
    load_borrowing_with(me, lender, &decoder_with(lender, &["base.png"]), mode)
}

fn load_borrowing_with(
    me: &Path,
    lender: &Path,
    dec: &MemoryDecoder,
    mode: LoadMode,
) -> (ShellTarget, Vec<CapturedEvent>) {
    let locator = FixedLocator {
        dir: lender.to_path_buf(),
        asked: Cell::new(0),
    };
    let source = ShellSource {
        dir: me,
        ghost_dir: me,
        locator: &locator,
    };
    capture(|| load_shell_target_from(&source, dec, mode).expect("合成シェルは読める"))
}

fn display() -> LoadMode {
    LoadMode::Display(AnimationLimits::current())
}

/// 1 つ目の相手の `id` 番を写した番号。
fn lent(id: u32) -> u32 {
    1_000_000_000 + id
}

/// 0 番が 2 つのファイルにまたがり、5 番は 2 つ目のファイルだけに在る相手。
fn split_lender() -> TempPath {
    shell(
        "surfaces-files-lender",
        &[
            (
                "surfaces.txt",
                &format!("surface0\n{{\n{BASE}collision0,0,0,1,1,胸\n}}\n"),
            ),
            (
                "surfaces2.txt",
                &format!(
                    "surface.append0\n{{\ncollision1,0,0,1,1,頭\n}}\nsurface5\n{{\n{BASE}collision0,0,0,1,1,手\n}}\n"
                ),
            ),
        ],
    )
}

const BORROWS_BOTH: &str = "sakura.surface.alias\n{\nx,[a:0,a:5]\n}\n";

#[test]
fn a_lender_is_read_with_its_split_files_as_when_used_alone() {
    let lender = split_lender();
    let me = shell("surfaces-files-borrower", &[("surfaces.txt", BORROWS_BOTH)]);

    let (target, events) = load_borrowing(me.path(), lender.path(), display());

    assert_eq!(warn_lines(&events), Vec::<String>::new());
    let world = target.build_world();
    let alone = load(lender.path()).0.build_world();
    for (id, names) in [(0, &["胸", "頭"][..]), (5, &["手"])] {
        assert_eq!(regions(&alone, id), names);
        assert_eq!(regions(&world, lent(id)), names);
    }
}

#[test]
fn a_lender_whose_surfaces_txt_cannot_be_opened_is_unreadable_even_with_split_files() {
    let lender = split_lender();
    let me = shell("surfaces-files-borrower", &[("surfaces.txt", BORROWS_BOTH)]);
    let main = lender.child("surfaces.txt");
    let held = hold(&main);

    let unreadable = |events: &[CapturedEvent]| {
        let hits = lines(events, Level::WARN, "借りる相手が読めない");
        let file = |event: &CapturedEvent| event.field("file").map(str::to_owned);
        hits.into_iter().map(file).collect::<Vec<_>>()
    };
    let (target, events) = load_borrowing(me.path(), lender.path(), display());
    drop(held);
    assert_eq!(unreadable(&events), [Some(main.display().to_string())]);
    assert!(target.build_world().surface(lent(5)).is_none());

    let (target, events) = load_borrowing(me.path(), lender.path(), display());
    assert!(unreadable(&events).is_empty(), "放せば読める");
    assert!(target.build_world().surface(lent(5)).is_some());
}

/// 相手の読んだ順・開けないファイル・崩れ・知らない `animation-sort`・使わない `animation-sort`・キーフレームの行・見出しは、フォルダとファイルの名前を添えた `debug!` になる。
#[test]
fn what_happened_to_the_files_of_a_lender_is_kept_at_debug() {
    let lender = split_lender();
    let write = |name: &str, text: &str| {
        fs::write(lender.child(name), format!("charset,UTF-8\n{text}")).expect("ファイル作成");
    };
    write("surfaces3.txt", "");
    write("surfaces4.txt", "surface.append,other:0\n{\n}\n");
    write("surfaces5.txt", "keyframe.\n{\n}\n");
    write("surfaces6.txt", "surface6\n{\n");
    write("surfaces7.txt", "animation-sort,sideways\n");
    write("surfaces8.txt", "animation-sort,ascend\n");
    let locked = lender.child("surfaces3.txt");
    let _held = hold(&locked);
    // 相手の見出しは、まとめ書きで借りたときに読まれる。
    let borrows = "sakura.surface.alias\n{\na/*,[a:*]\n}\n";
    let me = shell("surfaces-files-borrower", &[("surfaces.txt", borrows)]);

    let (_, events) = load_borrowing(me.path(), lender.path(), display());

    let folder = lender.path().display().to_string();
    let one = |needle: &str| {
        let hits = lines(&events, Level::DEBUG, needle);
        assert_eq!(hits.len(), 1, "{needle}: {events:?}");
        assert_eq!(hits[0].field("folder"), Some(folder.as_str()), "{needle}");
        hits[0]
    };
    let files = [
        "surfaces.txt",
        "surfaces2.txt",
        "surfaces4.txt",
        "surfaces5.txt",
        "surfaces6.txt",
        "surfaces7.txt",
        "surfaces8.txt",
    ];
    let files = format!("{files:?}");
    assert_eq!(one(READ_ORDER).field("files"), Some(files.as_str()));
    let skipped = one("開けないので飛ばして続ける");
    let path = locked.display().to_string();
    assert_eq!(skipped.field("path"), Some(path.as_str()));
    assert!(skipped.field("error").is_some_and(|e| !e.is_empty()));
    one("shell: surfaces6.txt の 2 行目のブレス `surface6`");
    one("shell: surfaces5.txt の 2 行目（ブレス `keyframe.`）");
    one(
        "shell: surfaces7.txt の animation-sort の値 `sideways` が ascend／descend でないので descend として組む",
    );
    one(
        "shell: surfaces7.txt の animation-sort は、後に読んだファイルが違う順を書いているので使わない",
    );
    let heading = one("借りる相手の上書きを当てない");
    assert_eq!(heading.field_str("file"), Some("surfaces4.txt"));

    assert_eq!(warn_lines(&events), Vec::<String>::new());
    assert!(lines(&events, Level::INFO, READ_ORDER).is_empty());

    let (_, events) = load_borrowing(me.path(), lender.path(), LoadMode::Measure);
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn a_lender_without_split_files_has_no_read_order() {
    let surface = format!("surface0\n{{\n{BASE}}}\n");
    let lender = shell("surfaces-files-lender-alone", &[("surfaces.txt", &surface)]);
    let borrows = "sakura.surface.alias\n{\nx,[a:0]\n}\n";
    let me = shell("surfaces-files-borrower", &[("surfaces.txt", borrows)]);
    let events = load_borrowing(me.path(), lender.path(), display()).1;
    assert_eq!(lines(&events, Level::INFO, "借りる相手を読んだ").len(), 1);
    assert!(lines(&events, Level::DEBUG, READ_ORDER).is_empty());
}

#[test]
fn a_heading_whose_lender_is_not_found_names_its_file() {
    let own = format!("surface0\n{{\n{BASE}}}\n");
    let heading = "surface.append,gone:1\n{\n}\n";
    let dir = shell(
        "surfaces-files-heading",
        &[("surfaces.txt", &own), ("surfaces2.txt", heading)],
    );
    let events = load(dir.path()).1;
    let hits = lines(&events, Level::WARN, "見出しの相手が見つからない");
    assert_eq!(hits.len(), 1, "{events:?}");
    assert_eq!(hits[0].field_str("file"), Some("surfaces2.txt"));
}

/// 割り当てた番号を直に書いた見出しはどのファイルのものか分からないので、読んだファイルが 1 つのときだけ名前を書く。
#[test]
fn a_heading_that_spells_the_assigned_number_has_a_file_only_when_one_was_read() {
    let animation = "\n{\nanimation1.interval,always\nanimation1.pattern0,overlay,0,0,0,0\n}\n";
    let lender = format!("surface0\n{{\n{BASE}}}\nsurface.append0{animation}");
    let lender = shell("surfaces-files-lender-alone", &[("surfaces.txt", &lender)]);
    let borrows = "sakura.surface.alias\n{\nx,[a:0]\n}\n";
    let direct = format!("{borrows}surface.append{}{animation}", lent(0));
    let by_name = format!("surface.append,a:0{animation}");
    let files_of = |files: &[(&str, &str)]| {
        let me = shell("surfaces-files-borrower", files);
        let events = load_borrowing(me.path(), lender.path(), display()).1;
        let hits = lines(&events, Level::WARN, "animation番号の二重定義: 先に在る方");
        let file = |event: &CapturedEvent| event.field_str("file").map(str::to_owned);
        hits.into_iter().map(file).collect::<Vec<_>>()
    };
    let named = |name: &str| Some(name.to_owned());

    assert_eq!(
        files_of(&[("surfaces.txt", &direct)]),
        [named("surfaces.txt")]
    );
    assert_eq!(
        files_of(&[("surfaces2.txt", &direct)]),
        [named("surfaces2.txt")]
    );
    assert_eq!(
        files_of(&[("surfaces.txt", &direct), ("surfaces2.txt", "")]),
        [None]
    );
    assert_eq!(
        files_of(&[("surfaces.txt", borrows), ("surfaces2.txt", &by_name)]),
        [named("surfaces2.txt")]
    );
}

const COLOURS: [&str; 4] = ["r.png", "g.png", "b.png", "y.png"];

/// 面 20〜23 は 1 色の部品。
fn colour_parts() -> String {
    let part = |(n, name)| format!("surface{n}\n{{\nelement0,overlay,{name},0,0\n}}\n");
    (20..).zip(COLOURS).map(part).collect()
}

fn always(numbers: &[u32]) -> String {
    let line = |n: &u32| format!("animation{n}.interval,always\n");
    numbers.iter().map(line).collect()
}

/// アニメーション 1〜4 に部品 20〜23 のコマを出したときの、面 `id` の絵の名前（下から）。
fn stacking(target: &ShellTarget, id: u32) -> Vec<String> {
    let mut pattern = PatternState::default();
    for (animation, surface_id) in (1..=4).zip(20..) {
        let (method, x, y) = (ComposeMethod::Overlay, 0, 0);
        pattern.set(
            animation,
            PatternFrame {
                surface_id,
                method,
                x,
                y,
            },
        );
    }
    let world = target.build_world();
    let plan = Composer::new()
        .plan(&world, target.atlas(), id, &BindSet::default(), &pattern)
        .expect("計画を組める");
    let name = |element: ElementId| target.atlas().key(element).rel_path.clone();
    let items = plan.items.iter();
    items
        .filter_map(|item| match item {
            PlanItem::Image { element, .. } => Some(name(*element)),
            _ => None,
        })
        .collect()
}

#[test]
fn borrowed_surfaces_are_stacked_in_the_order_of_the_last_file_of_the_lender() {
    let sorted = |order: &str| format!("descript\n{{\nversion,1\nanimation-sort,{order}\n}}\n");
    let (parts, all) = (colour_parts(), always(&[1, 2, 3, 4]));
    let face = |id: u32| format!("surface{id}\n{{\n{BASE}{all}}}\n");
    let lender = shell(
        "surfaces-files-lender-sort",
        &[
            (
                "surfaces.txt",
                &format!("{}{parts}{}{}", sorted("descend"), face(0), face(5)),
            ),
            (
                "surfaces2.txt",
                &format!(
                    "{}surface.append7\n{{\n{}}}\n",
                    sorted("ascend"),
                    always(&[1, 2])
                ),
            ),
        ],
    );
    // 0 番は置き換え、7 番（画像だけの面）は足し、5 番はそのまま借りる。
    let me = shell(
        "surfaces-files-borrower",
        &[(
            "surfaces.txt",
            &format!(
                "{}{parts}sakura.surface.alias\n{{\nx,[a:0,a:5,a:7]\n}}\n\
                 surface,a:0\n{{\n{BASE}{all}}}\nsurface.append,a:7\n{{\n{}}}\n",
                sorted("descend"),
                always(&[3, 4])
            ),
        )],
    );
    let pictures = [&["base.png", "surface7.png"][..], &COLOURS].concat();
    fs::write(lender.child("surface7.png"), []).expect("ファイル作成");
    let mut dec = decoder_with(lender.path(), &pictures);
    for name in &pictures {
        dec.insert(me.child(name), 1, 1, 4, vec![10u8, 20, 30, 255], true);
    }

    let (target, events) = load_borrowing_with(me.path(), lender.path(), &dec, display());
    assert_eq!(warn_lines(&events), Vec::<String>::new());
    let unused = lines(&events, Level::DEBUG, "の animation-sort は、");
    let unused: Vec<_> = unused.iter().map(|event| event.message()).collect();
    assert_eq!(
        unused,
        [
            "shell: surfaces.txt の animation-sort は、後に読んだファイルが違う順を書いているので使わない"
        ]
    );
    let alone = load_shell_target(lender.path(), &dec).expect("相手は読める");

    let ascend = |base| [base, "y.png", "b.png", "g.png", "r.png"];
    assert_eq!(stacking(&alone, 5), ascend("base.png"));
    assert_eq!(stacking(&alone, 7), ascend("surface7.png"));
    assert_eq!(stacking(&target, lent(5)), ascend("base.png"));
    assert_eq!(stacking(&target, lent(0)), ascend("base.png"), "置き換え");
    assert_eq!(stacking(&target, lent(7)), ascend("surface7.png"), "追記");
}
