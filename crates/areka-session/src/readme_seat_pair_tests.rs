use std::path::PathBuf;
use std::sync::mpsc;

use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_placement::seat::{GhostSeatId, forget_seat};
use bevy_ecs::world::World;
use temp_path_kit::TempPath;

use super::destination::Target;
use super::opener::{OpenJob, Opener};
use super::*;
use crate::ghost_seats_pair_readme_test_support::put_fake_readme_for_test;
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};

struct Seat {
    id: GhostSeatId,
    readme: PathBuf,
    script: mpsc::Sender<ReadmeRequest>,
    _kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn seat(world: &mut World, dir: &TempPath, name: &str) -> Seat {
    let ghost_dir = dir.path().join(name);
    std::fs::create_dir_all(&ghost_dir).expect("一時ディレクトリへ作れる");
    let readme = ghost_dir.join("readme.txt");
    std::fs::write(&readme, name).expect("一時ディレクトリへ書ける");
    let (kanade, kanade_rx) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir,
            kanade,
            notices,
            scopes: vec![0],
        },
    );
    let script = put_fake_readme_for_test(world, id, readme.clone());
    Seat {
        id,
        readme,
        script,
        _kanade: kanade_rx,
        _notices: notice_tx,
    }
}

fn opened(jobs: &mpsc::Receiver<OpenJob>) -> Vec<(Target, Option<PathBuf>)> {
    jobs.try_iter()
        .map(|j| {
            let root = j.context.runner.place.map(|p| p.root);
            (j.destination.target, root)
        })
        .collect()
}

fn path_target(path: &std::path::Path) -> Target {
    Target::Path(
        std::path::absolute(path)
            .expect("絶対パスにできる")
            .to_string_lossy()
            .into_owned(),
    )
}

#[test]
fn each_seat_opens_its_own_readme_with_its_own_ghost() {
    let dir = TempPath::new("readme-seat-pair");
    let mut world = World::new();
    let a = seat(&mut world, &dir, "a");
    let b = seat(&mut world, &dir, "b");
    let (tx, jobs) = mpsc::channel();
    world.insert_resource(Opener::from_sender(tx));
    let root_of = |name: &str| std::path::absolute(dir.path().join(name)).ok();

    b.script
        .send(ReadmeRequest::Readme)
        .expect("受け端は生きている");
    drain_readme_requests(&mut world);
    assert_eq!(
        opened(&jobs),
        vec![(path_target(&b.readme), root_of("b"))],
        "B の台本の説明書は B のものを B の文脈で開く"
    );

    open_from_world(&world, a.id, MENU_TAG);
    assert_eq!(
        opened(&jobs),
        vec![(path_target(&a.readme), root_of("a"))],
        "A の席の説明書は A のものを A の文脈で開く"
    );
    drop(a.script);
}

#[test]
fn a_forgotten_seat_drops_its_readme_wiring() {
    let dir = TempPath::new("readme-seat-pair-forget");
    let mut world = World::new();
    crate::ghost_session::ghost_seats::install(&mut world);
    let a = seat(&mut world, &dir, "a");
    let b = seat(&mut world, &dir, "b");

    forget_seat(&mut world, a.id);

    assert!(!is_available(&world, a.id), "降りた席の説明書は無い");
    assert!(is_available(&world, b.id), "残った席の説明書はそのまま");
}
