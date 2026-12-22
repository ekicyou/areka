//! ID の描き先を crate の外の使い手と同じ公開の口だけで実 GPU の上で使う。

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Instant;
use wintf::ecs::{GraphicsCore, IdForm, IdMask, IdMaskPictures, IdRead, IdShape, IdTarget};

fn id(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap()
}

fn painted(size: (u32, u32), shapes: &[IdShape]) -> IdTarget {
    let core = GraphicsCore::new().expect("GraphicsCore");
    let mut target = IdTarget::new(&core, size).expect("IdTarget::new");
    target
        .paint(&core, shapes, &mut IdMaskPictures::new())
        .expect("paint");
    target
}

fn shapes() -> Vec<IdShape> {
    let mask = IdMask::new(2, 1, |x, _| x == 0).unwrap();
    vec![
        IdShape {
            id: id(7),
            form: IdForm::Rect {
                left: 100.0,
                top: 200.0,
                right: 200.0,
                bottom: 260.0,
            },
        },
        IdShape {
            id: id(0x01_02_03),
            form: IdForm::Mask {
                mask: Arc::new(mask),
                left: 10,
                top: 10,
            },
        },
    ]
}

#[test]
fn paints_and_reads_back_on_a_real_gpu() {
    let target = painted((512, 512), &shapes());
    assert_eq!(target.read(100, 200), IdRead::Id(id(7)));
    assert_eq!(target.read(199, 259), IdRead::Id(id(7)));
    assert_eq!(target.read(200, 260), IdRead::Empty);
    assert_eq!(target.read(10, 10), IdRead::Id(id(0x01_02_03)));
    assert_eq!(target.read(11, 10), IdRead::Empty);
    assert_eq!(target.read(512, 0), IdRead::Outside);
}

/// 点ごとの `read` は、ID でも透明でもない画素を `Unreadable` と答えるので、混ざった画素も落とせる。
#[test]
fn fitted_mask_is_scaled_and_flipped_on_a_real_gpu() {
    const SET: [[bool; 3]; 3] = [
        [true, false, false],
        [true, true, false],
        [false, false, true],
    ];
    let mask = Arc::new(IdMask::new(3, 3, |x, y| SET[y as usize][x as usize]).unwrap());
    let source = |at: u32, from: i32, to: i32| {
        let ratio = (f64::from(at) + 0.5 - f64::from(from)) / f64::from(to - from);
        (0.0..1.0)
            .contains(&ratio)
            .then_some((ratio * 3.0) as usize)
    };
    let n = 0x12_34_56;
    for (left, top, right, bottom) in [
        (4, 5, 25, 19),
        (4, 5, 6, 7),
        (25, 5, 4, 19),
        (4, 19, 25, 5),
        (25, 19, 4, 5),
    ] {
        let shape = IdShape {
            id: id(n),
            form: IdForm::FittedMask {
                mask: Arc::clone(&mask),
                left,
                top,
                right,
                bottom,
            },
        };
        let target = painted((32, 24), &[shape]);
        for (x, y) in (0..24).flat_map(|y| (0..32).map(move |x| (x, y))) {
            let set = source(x, left, right)
                .zip(source(y, top, bottom))
                .is_some_and(|(mx, my)| SET[my][mx]);
            let want = if set {
                IdRead::Id(id(n))
            } else {
                IdRead::Empty
            };
            assert_eq!(
                target.read(x, y),
                want,
                "at ({left},{top},{right},{bottom}) pixel ({x},{y})"
            );
        }
    }
}

/// 数字を見るだけの測り（上限は置かない）。
#[test]
fn measure_one_pixel_read_latency() {
    let target = painted((512, 512), &shapes());
    let mut micros: Vec<f64> = (0..300u32)
        .map(|i| {
            let (x, y) = (i % 512, (i * 7) % 512);
            let start = Instant::now();
            assert_ne!(target.read(x, y), IdRead::Unreadable);
            start.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    micros.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "id_target 1px read x300: median {:.0} us, p95 {:.0} us, max {:.0} us",
        micros[150], micros[285], micros[299]
    );
}
