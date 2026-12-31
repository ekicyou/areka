//! 2 つと 3 つの Renderer を並べて進め、1 体だけで進めたときの値と比べる。

use std::sync::OnceLock;

use nicxlive::{Command, Frame, ParamValue, Renderer, RendererConfig};

use crate::common::{CountingHost, model_with_tiny_textures, runtime_lock};

/// 読むモデルと viewport。
type Setup = (&'static str, [u32; 2]);

const SETUPS: [Setup; 3] = [
    ("Aka.inx", [320, 240]),
    ("Midori.inx", [200, 480]),
    ("Arch Chan Model.inp", [64, 64]),
];

const FRAMES: usize = 6;
const DELTA: f64 = 1.0 / 60.0;

#[derive(Clone, Copy, Debug)]
enum Order {
    /// 1 つの Renderer の 1 フレームを終えてから、次の Renderer へ移る。
    OneByOne,
    /// 全部の開始・全部の Tick・全部の命令の窓の順に進める。
    Interleaved,
}

/// 値はビットのまま持つ。
#[derive(Clone, PartialEq)]
struct Part {
    id: u32,
    render_matrix: [u32; 16],
    positions: Vec<[u32; 2]>,
    deforms: Vec<[u32; 2]>,
}

/// 1 フレームの中身。DrawPart でない命令は `None`。
type Shot = Vec<Option<Part>>;

fn shot(frame: &Frame<'_>) -> Shot {
    let bits = |point: [f32; 2]| point.map(f32::to_bits);
    let commands = frame.commands().map(|command| match command {
        Command::DrawPart(part) => Some(Part {
            id: part.part_id().0,
            render_matrix: part.render_matrix().map(f32::to_bits),
            positions: part.positions().map(bits).collect(),
            deforms: part.deforms().map(bits).collect(),
        }),
        _ => None,
    });
    commands.collect()
}

fn deforms(shot: &Shot) -> Vec<&[[u32; 2]]> {
    let parts = shot.iter().flatten();
    parts.map(|part| part.deforms.as_slice()).collect()
}

/// 全部のモデルを読んでから、並べて進める。外側は Renderer、内側はフレームの順。
///
/// `before_frame` は、フレームの番号と Renderer の列を受ける。
fn run(
    setups: &[Setup],
    order: Order,
    mut before_frame: impl FnMut(usize, &mut [Renderer<CountingHost>]),
) -> Vec<Vec<Shot>> {
    let mut renderers: Vec<_> = setups
        .iter()
        .map(|&(name, [viewport_width, viewport_height])| {
            let config = RendererConfig {
                viewport_width,
                viewport_height,
            };
            let mut renderer = Renderer::new(config, CountingHost::default()).unwrap();
            renderer
                .load_bytes(&model_with_tiny_textures(name))
                .unwrap();
            renderer
        })
        .collect();
    let mut shots = vec![Vec::new(); setups.len()];

    let begin = |renderer: &mut Renderer<_>, [width, height]: [u32; 2]| {
        renderer.begin_frame(width, height).unwrap();
    };
    let window = |renderer: &mut Renderer<_>| renderer.with_commands(|f, _| shot(f)).unwrap();
    for frame in 0..FRAMES {
        before_frame(frame, &mut renderers);
        match order {
            Order::OneByOne => {
                for (at, renderer) in renderers.iter_mut().enumerate() {
                    begin(renderer, setups[at].1);
                    renderer.tick(DELTA).unwrap();
                    shots[at].push(window(renderer));
                }
            }
            Order::Interleaved => {
                for (renderer, setup) in renderers.iter_mut().zip(setups) {
                    begin(renderer, setup.1);
                }
                for renderer in &mut renderers {
                    renderer.tick(DELTA).unwrap();
                }
                for (renderer, shots) in renderers.iter_mut().zip(&mut shots) {
                    shots.push(window(renderer));
                }
            }
        }
    }
    shots
}

/// `SETUPS` のモデルを、それぞれ新しい実行時で 1 体だけで進めた値。実行時の錠を持って呼ぶ。
fn solo() -> &'static [Vec<Shot>] {
    static SOLO: OnceLock<Vec<Vec<Shot>>> = OnceLock::new();
    SOLO.get_or_init(|| {
        let alone = |&setup| run(&[setup], Order::OneByOne, |_, _| {}).remove(0);
        SETUPS.iter().map(alone).collect()
    })
}

/// 命令の数と、DrawPart ごとの値が、1 体だけのときと同じこと。
#[track_caller]
fn assert_same_as_solo(at: usize, measured: &[Shot], context: &str) {
    let name = SETUPS[at].0;
    let alone = &solo()[at];
    assert_eq!(measured.len(), alone.len());
    for (frame, (measured, alone)) in measured.iter().zip(alone).enumerate() {
        let place = format!("{context}: {name}, frame {frame}");
        assert_eq!(measured.len(), alone.len(), "{place}: number of commands");
        for (number, (measured, alone)) in measured.iter().zip(alone).enumerate() {
            let place = format!("{place}, command {number}");
            let (measured, alone) = match (measured, alone) {
                (Some(measured), Some(alone)) => (measured, alone),
                (None, None) => continue,
                _ => panic!("{place}: DrawPart on one side only"),
            };
            assert_eq!(measured.id, alone.id, "{place}: part");
            assert_eq!(
                measured.render_matrix, alone.render_matrix,
                "{place}: bits of the matrix"
            );
            for (what, measured, alone) in [
                ("position", &measured.positions, &alone.positions),
                ("deform", &measured.deforms, &alone.deforms),
            ] {
                assert_eq!(measured.len(), alone.len(), "{place}: number of {what}s");
                let wrong = measured.iter().zip(alone).position(|(m, a)| m != a);
                if let Some(vertex) = wrong {
                    let value = |points: &[[u32; 2]]| points[vertex].map(f32::from_bits);
                    let (measured, alone) = (value(measured), value(alone));
                    panic!("{place}: {what} {vertex} is {measured:?}, alone {alone:?}");
                }
            }
        }
    }
}

fn assert_together_is_solo(count: usize) {
    for order in [Order::OneByOne, Order::Interleaved] {
        let shots = run(&SETUPS[..count], order, |_, _| {});
        for (at, shots) in shots.iter().enumerate() {
            assert_same_as_solo(at, shots, &format!("{count} renderers, {order:?}"));
        }
    }
}

#[test]
fn deforms_move_by_themselves_and_differ_between_the_models() {
    let _lock = runtime_lock();
    for (shots, (name, _)) in solo().iter().zip(SETUPS) {
        assert_eq!(shots.len(), FRAMES);
        for (frame, pair) in shots.windows(2).enumerate() {
            let mut points = pair[0].iter().flatten().flat_map(|part| &part.deforms);
            let zero = [0.0_f32.to_bits(); 2];
            assert!(points.any(|&point| point != zero), "{name}, frame {frame}");
            let moved = pair[0].iter().flatten().any(|now| {
                let mut next = pair[1].iter().flatten();
                next.any(|next| next.id == now.id && next.deforms != now.deforms)
            });
            assert!(moved, "{name}, frame {frame}");
        }
    }
    let [aka, midori, arch_chan] = [0, 1, 2].map(|at| deforms(&solo()[at][FRAMES - 1]));
    assert!(aka != midori && midori != arch_chan && arch_chan != aka);
}

#[test]
fn two_renderers_match_solo() {
    let _lock = runtime_lock();
    assert_together_is_solo(2);
}

#[test]
fn three_renderers_match_solo() {
    let _lock = runtime_lock();
    assert_together_is_solo(3);
}

#[test]
fn moving_a_parameter_of_one_puppet_leaves_the_other_as_it_is_alone() {
    const START: usize = 2;
    let _lock = runtime_lock();
    for (moved, other, order) in [(0, 1, Order::OneByOne), (1, 0, Order::Interleaved)] {
        let shots = run(&SETUPS[..2], order, |frame, renderers| {
            if frame >= START {
                let mut puppet = renderers[moved].puppet_mut().unwrap();
                puppet
                    .set_by_name("Head:: Yaw-Pitch", ParamValue::Vec2([0.75, -0.5]))
                    .unwrap();
            }
        });
        let context = format!("{} is moved, {order:?}", SETUPS[moved].0);
        assert_same_as_solo(other, &shots[other], &context);
        for (frame, (shot, alone)) in shots[moved].iter().zip(&solo()[moved]).enumerate() {
            let changed = deforms(shot) != deforms(alone);
            assert_eq!(changed, frame >= START, "{context}, frame {frame}");
        }
    }
}
