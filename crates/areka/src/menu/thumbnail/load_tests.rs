//! 裏の仕事が探す・選ぶ・読む順と、どの終わり方でも結果をちょうど 1 つ届けることのテスト（窓なしの World）。

use std::cell::Cell;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use areka_emo_atlas::LoopCount;
use bevy_ecs::prelude::*;
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::ecs::WicCore;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::{Loaded, Report, choose, read, start_with};
use crate::bindings::IWICBitmapSource;
use crate::menu::thumbnail::{ThumbnailDesk, start_if_idle};
use crate::session_tests::events_named;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// 左が赤・右が青の 2×1 の PNG の画素を `name` で置く。
fn put_png(root: &TempPath, name: &str) -> PathBuf {
    let path = root.child(name);
    image::RgbaImage::from_raw(2, 1, [RED, BLUE].concat())
        .unwrap()
        .save_with_format(&path, image::ImageFormat::Png)
        .unwrap();
    path
}

fn put(root: &TempPath, name: &str, bytes: &[u8]) -> PathBuf {
    let path = root.child(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// 動く絵の検体（8×8・4 コマ・2 回）を `name` で置く。
fn put_animated(root: &TempPath, sample: &str, name: &str) -> PathBuf {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../areka-emo-atlas/src/testdata/animated")
        .join(sample);
    put(root, name, &std::fs::read(samples).unwrap())
}

/// 乗算済みの BGRA。
fn pixels(loaded: &Loaded, frame: usize) -> Vec<u8> {
    let (width, height) = loaded.size;
    let mut pixels = vec![0; (width * height * 4) as usize];
    let source = loaded.frames[frame].source();
    let source: &IWICBitmapSource = source.as_interface();
    let bytes = pixels.len() as u32;
    // SAFETY: 書き込み先は `pixels` の全域で、その長さを大きさとして渡す。矩形の None は絵の全体を指す。
    unsafe { source.CopyPixels(None, width * 4, bytes, pixels.as_mut_ptr()) }.unwrap();
    pixels
}

/// `turns` 回目までの問いに「今の世代」と答える読み。答えた回数も返す。
fn read_while(root: &TempPath, turns: usize) -> (Report, usize) {
    let asked = Cell::new(0);
    let mut report = Report::default();
    read(
        &mut report,
        &WicCore::new().unwrap(),
        &[root.path().to_path_buf()],
        |_| 0,
        || {
            asked.set(asked.get() + 1);
            asked.get() <= turns
        },
    );
    (report, asked.get())
}

fn world() -> World {
    let mut world = World::new();
    world.insert_resource(WicCore::new().unwrap());
    // 1 本なら、仕事は渡した順に終わる。
    world.insert_resource(WintfTaskPool::with_threads(1));
    world
}

/// 渡した仕事が全部終わるのを待ち、届いた命令を World に当てて、その数を返す。
fn apply_arrivals(world: &mut World) -> usize {
    let pool = world.resource::<WintfTaskPool>();
    let (done, wait) = mpsc::channel();
    pool.spawn(move |_| async move { done.send(()).unwrap() });
    wait.recv_timeout(Duration::from_secs(60))
        .expect("the pool runs every job");
    let commands = pool.drain_commands();
    let count = commands.len();
    for command in commands {
        command(world);
    }
    count
}

/// 途中の印を立てて仕事を 1 つ走らせ、届いた数と届いた物を返す。
fn run_job(
    root: &TempPath,
    generation: u64,
    pick: impl Fn(usize) -> usize + Send + 'static,
) -> (usize, Option<(u64, Report)>) {
    let mut world = world();
    world.insert_resource(ThumbnailDesk {
        loading: true,
        ..Default::default()
    });
    let latest = Arc::new(AtomicU64::new(7));
    let dirs = vec![root.path().to_path_buf()];
    assert!(start_with(&world, dirs, generation, latest, pick));
    let count = apply_arrivals(&mut world);
    let mut desk = world.resource_mut::<ThumbnailDesk>();
    assert!(!desk.loading, "the desk can start the next job");
    (count, desk.arrived.take())
}

#[test]
fn choose_takes_the_picked_file() {
    let files = || ["a", "b", "c"].map(PathBuf::from).to_vec();
    for (index, name) in ["a", "b", "c"].into_iter().enumerate() {
        let picked = choose(files(), |count| {
            assert_eq!(count, 3);
            index
        });
        assert_eq!(picked, Some(PathBuf::from(name)));
    }
    let only = choose(vec![PathBuf::from("a")], |count| count - 1);
    assert_eq!(only, Some(PathBuf::from("a")));
    assert_eq!(choose(Vec::new(), |_| panic!("nothing to pick")), None);
}

#[test]
fn only_a_pnr_name_loses_the_top_left_color() {
    for (name, left) in [
        ("thumbnail.png", [0, 0, 255, 255]),
        ("thumbnail.pnr", [0; 4]),
        ("thumbnail.PNR", [0; 4]),
    ] {
        let root = TempPath::new("thumbnail-load-key");
        put_png(&root, name);
        let (report, _) = read_while(&root, usize::MAX);
        let loaded = report.loaded.expect(name);
        assert_eq!(loaded.size, (2, 1), "{name}");
        assert_eq!(
            pixels(&loaded, 0),
            [left, [255, 0, 0, 255]].concat(),
            "{name}"
        );
        assert!(report.warnings.is_empty(), "{name}");
    }
}

#[test]
fn an_animated_file_keeps_its_frames_delays_and_laps() {
    let root = TempPath::new("thumbnail-load-animated");
    let path = put_animated(&root, "basic.apng", "thumbnail.png");
    let (report, _) = read_while(&root, usize::MAX);
    assert_eq!(report.path, Some(path));
    assert!(report.warnings.is_empty());
    let loaded = report.loaded.unwrap();
    assert_eq!(loaded.size, (8, 8));
    assert_eq!(loaded.delays_ms, [333, 0, 70, 1]);
    let twice = NonZeroU32::new(2).unwrap();
    assert_eq!(loaded.loop_count, LoopCount::Finite(twice));
    assert_eq!(loaded.frames.len(), 4);
    assert_eq!(pixels(&loaded, 0)[..4], [0, 0, 255, 255]);
    assert_eq!(pixels(&loaded, 3), [0; 256]);
}

#[test]
fn a_file_shrunk_to_one_frame_carries_the_reason() {
    let root = TempPath::new("thumbnail-load-shrunk");
    put_animated(&root, "truncated.apng", "thumbnail.apng");
    let (report, _) = read_while(&root, usize::MAX);
    assert_eq!(report.loaded.unwrap().frames.len(), 1);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
}

#[test]
fn a_stale_generation_stops_before_each_step() {
    let broken = TempPath::new("thumbnail-load-stale-broken");
    let broken_path = put(&broken, "thumbnail.png", b"not a picture");

    let (report, _) = read_while(&broken, 0);
    assert_eq!(report.path, None, "nothing is searched");

    let (report, _) = read_while(&broken, 1);
    assert_eq!(report.path.as_ref(), Some(&broken_path));
    assert!(report.warnings.is_empty(), "the file is not opened");

    let (report, _) = read_while(&broken, 2);
    assert_eq!(report.warnings.len(), 1, "the file is opened");

    let moving = TempPath::new("thumbnail-load-stale-moving");
    put_animated(&moving, "basic.apng", "thumbnail.png");
    for turns in 2..6 {
        let (report, asked) = read_while(&moving, turns);
        assert!(report.loaded.is_none(), "{turns}");
        assert_eq!(asked, turns + 1, "no frame is made after going stale");
    }
    let (report, asked) = read_while(&moving, 6);
    assert_eq!(report.loaded.unwrap().frames.len(), 4);
    assert_eq!(asked, 6);
}

#[test]
fn a_readable_file_arrives_once() {
    let root = TempPath::new("thumbnail-load-readable");
    put_png(&root, "thumbnail.png");
    let second = put_png(&root, "thumbnail2.png");
    let (count, arrived) = run_job(&root, 7, |candidates| candidates - 1);
    let (generation, report) = arrived.unwrap();
    assert_eq!((count, generation), (1, 7));
    assert_eq!(report.path, Some(second));
    assert!(report.warnings.is_empty());
    assert_eq!(report.loaded.unwrap().frames.len(), 1);
}

#[test]
fn a_folder_without_candidates_arrives_once_with_nothing() {
    let root = TempPath::new("thumbnail-load-none");
    let (count, arrived) = run_job(&root, 7, |_| 0);
    let (_, report) = arrived.unwrap();
    assert_eq!(count, 1);
    assert_eq!(report.path, None);
    assert!(report.warnings.is_empty());
    assert!(report.loaded.is_none());
}

#[test]
fn an_unreadable_file_arrives_once_with_its_reason_and_no_other_file_is_tried() {
    let root = TempPath::new("thumbnail-load-unreadable");
    let broken = put(&root, "thumbnail.png", b"not a picture");
    put_png(&root, "thumbnail1.png");
    put_png(&root, "thumbnail.jpg");
    let (count, arrived) = run_job(&root, 7, |_| 0);
    let (_, report) = arrived.unwrap();
    assert_eq!(count, 1);
    assert_eq!(report.path, Some(broken));
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(report.loaded.is_none());
}

#[test]
fn a_stale_job_arrives_once_without_a_picture() {
    let root = TempPath::new("thumbnail-load-stale");
    put_png(&root, "thumbnail.png");
    let (count, arrived) = run_job(&root, 6, |_| 0);
    let (generation, report) = arrived.unwrap();
    assert_eq!((count, generation), (1, 6));
    assert!(report.loaded.is_none());
}

#[test]
fn a_panicking_job_arrives_once_with_the_reason() {
    let root = TempPath::new("thumbnail-load-panic");
    put_png(&root, "thumbnail.png");
    let (count, arrived) = run_job(&root, 7, |_| panic!("pick blew up"));
    let (_, report) = arrived.unwrap();
    assert_eq!(count, 1);
    assert!(report.loaded.is_none());
    assert_eq!(report.warnings.len(), 1);
    assert!(
        report.warnings[0].contains("pick blew up"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn only_one_job_runs_at_a_time() {
    let root = TempPath::new("thumbnail-load-one-job");
    put_png(&root, "thumbnail.png");
    let dirs = vec![root.path().to_path_buf()];
    let mut world = world();
    let desk = world.get_resource_or_init::<ThumbnailDesk>();
    desk.generation.store(3, Ordering::Relaxed);

    start_if_idle(&mut world, dirs.clone());
    start_if_idle(&mut world, dirs.clone());
    assert!(world.resource::<ThumbnailDesk>().loading);
    assert_eq!(apply_arrivals(&mut world), 1);
    let mut desk = world.resource_mut::<ThumbnailDesk>();
    assert!(!desk.loading);
    let (generation, report) = desk.arrived.take().unwrap();
    assert_eq!(generation, 3);
    assert!(report.loaded.is_some());

    start_if_idle(&mut world, dirs);
    assert_eq!(apply_arrivals(&mut world), 1);
}

#[test]
fn a_missing_base_is_warned_and_the_desk_stays_idle() {
    let root = TempPath::new("thumbnail-load-no-base");
    put_png(&root, "thumbnail.png");
    let dirs = vec![root.path().to_path_buf()];
    let mut world = world();
    let pool = world.remove_resource::<WintfTaskPool>().unwrap();
    let without_pool = capture(|| start_if_idle(&mut world, dirs.clone())).1;
    assert!(!world.resource::<ThumbnailDesk>().loading);

    world.insert_resource(pool);
    let wic = world.remove_resource::<WicCore>().unwrap();
    let without_wic = capture(|| start_if_idle(&mut world, dirs.clone())).1;
    assert!(!world.resource::<ThumbnailDesk>().loading);
    assert_eq!(apply_arrivals(&mut world), 0);

    for events in [without_pool, without_wic] {
        let warned = events_named(&events, "menu_thumbnail_unavailable");
        assert_eq!(warned.len(), 1, "{events:?}");
        assert_eq!(warned[0].level, tracing::Level::WARN);
    }

    world.insert_resource(wic);
    start_if_idle(&mut world, dirs);
    assert_eq!(apply_arrivals(&mut world), 1);
}
