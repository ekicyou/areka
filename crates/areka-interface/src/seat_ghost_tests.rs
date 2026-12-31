//! 席のゴーストの Reference の名前のテスト。

use areka_ghost::shiori_wiring::empty_connect;
use areka_ghost::{GhostBootOptions, ShioriWiring, SystemVarWiring, TickerMode};
use areka_kanade::CloseReason;
use areka_parsers::charset::DefaultEncoding;
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames, put_in_seat_map};
use temp_path_kit::TempPath;

use super::*;

/// フォルダ `folder-name` から起こしたゴーストの `name` を `name` にして、読んだ名前を返す。
///
/// descript の読みは空の値の鍵を落とすので、空の `name` は descript の行では作れない。
fn ref_name_of(tag: &str, name: Option<&str>) -> String {
    let temp = TempPath::under_target(tag);
    let root = temp.path().join("folder-name");
    for dir in ["ghost", "shell"] {
        let master = root.join(dir).join("master");
        std::fs::create_dir_all(&master).expect("master のフォルダを作る");
        std::fs::write(master.join("descript.txt"), "charset,UTF-8\n")
            .expect("descript.txt を書く");
    }
    let runtime = areka_ghost::boot(GhostBootOptions {
        ghost_root: root.clone(),
        default_encoding: DefaultEncoding::Utf8,
        shiori: ShioriWiring::Custom(Box::new(empty_connect())),
        sinks: Vec::new(),
        parallel_sinks: Vec::new(),
        system_vars: SystemVarWiring::FromSylphya,
        app_profile_dir: None,
        ticker: TickerMode::Disabled,
        strict_judges: None,
    })
    .expect("空の SHIORI で実行系が起きる");
    let mut ghost = SeatGhost::new(Some((runtime, BootKey(1))), None, root);
    let mut names = GhostNames::default();
    names.name = name.map(str::to_owned);
    assert!(ghost.set_names(names), "実行系が在るので替えられる");

    let ref_name = ghost.ref_name();
    ghost
        .split_runtime()
        .expect("実行系が在る")
        .shutdown(CloseReason::System)
        .expect("実行系を降ろせる");
    ref_name
}

#[test]
fn ref_name_is_the_descript_name() {
    assert_eq!(ref_name_of("seat-ghost-named", Some("Alpha")), "Alpha");
}

#[test]
fn ref_name_without_a_name_is_the_folder_name() {
    assert_eq!(ref_name_of("seat-ghost-unnamed", None), "folder-name");
}

/// 空の `name` はフォルダ名へ倒さない。
#[test]
fn ref_name_of_an_empty_name_stays_empty() {
    assert_eq!(ref_name_of("seat-ghost-empty-name", Some("")), "");
}

#[test]
fn the_seat_readers_read_the_given_seat_not_the_first_one() {
    let mut world = World::new();
    let [(a, rx_a), (b, rx_b)] = ["Alpha", "Beta"].map(|folder| {
        let names = GhostSeatNames {
            name: folder.to_owned(),
            sakura_name: String::new(),
        };
        let (seat, _) = GhostSeatIndex::allocate(&mut world, names);
        let (tx, rx) = std::sync::mpsc::channel();
        let ghost = SeatGhost::for_test(Some(tx), PathBuf::from("ghost").join(folder));
        put_in_seat_map(&mut world, seat, ghost);
        (seat, rx)
    });

    seat_kanade(&world, b)
        .expect("席 B の kanade がある")
        .send(KanadeMsg::Boot)
        .unwrap();

    assert!(matches!(rx_b.try_recv(), Ok(KanadeMsg::Boot)));
    assert!(rx_a.try_recv().is_err());
    assert_eq!(seat_ref_name(&world, a), "Alpha");
    assert_eq!(seat_ref_name(&world, b), "Beta");
}
