//! フレームの進行と命令の窓。

use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};

use nicxlive::{
    Command, Error, Frame, ParamValue, RenderTargets, Renderer, RendererConfig, Result,
};

use crate::common::{CountingHost, loaded, model, runtime_lock};

const ARCH_CHAN: &str = "Arch Chan Model.inp";
/// 命令が DrawPart 1 つだけのモデル。
const ONE_PART: &str = "ada-static.inx";

const CONFIG: RendererConfig = RendererConfig {
    viewport_width: 64,
    viewport_height: 64,
};

fn empty() -> Renderer<CountingHost> {
    Renderer::new(CONFIG, CountingHost::default()).unwrap()
}

/// `with_commands` の手前まで進める。
fn advance(renderer: &mut Renderer<CountingHost>) {
    renderer.begin_frame(64, 64).unwrap();
    renderer.tick(0.0).unwrap();
}

/// 命令の数。窓が開くことを見る。
fn frame_length(renderer: &mut Renderer<CountingHost>) -> usize {
    advance(renderer);
    renderer.with_commands(|frame, _| frame.len()).unwrap()
}

#[track_caller]
fn assert_out_of_order<T>(result: Result<T>) {
    assert!(matches!(result.map(drop), Err(Error::CallOrder { .. })));
}

#[track_caller]
fn assert_window_is_refused(renderer: &mut Renderer<CountingHost>) {
    assert_out_of_order(renderer.with_commands(|_, _| panic!("the window must stay closed")));
}

#[test]
fn steps_are_taken_only_in_their_order() {
    let _lock = runtime_lock();
    for (mut renderer, length) in [(empty(), 0), (loaded(ONE_PART), 1)] {
        assert_out_of_order(renderer.tick(0.0));
        assert_window_is_refused(&mut renderer);

        renderer.begin_frame(64, 64).unwrap();
        assert_window_is_refused(&mut renderer);
        renderer.begin_frame(64, 64).unwrap();
        renderer.tick(0.0).unwrap();
        assert_out_of_order(renderer.tick(0.0));

        renderer.begin_frame(64, 64).unwrap();
        assert_window_is_refused(&mut renderer);
        renderer.tick(0.0).unwrap();
        let seen = renderer.with_commands(|frame, host| (frame.len(), host.stats().created > 0));
        assert_eq!(seen.unwrap(), (length, true));
        assert_window_is_refused(&mut renderer);
        assert_out_of_order(renderer.tick(0.0));
        assert_eq!(frame_length(&mut renderer), length);
    }
}

#[test]
fn load_and_unload_end_the_frame() {
    let _lock = runtime_lock();
    let mut renderer = empty();
    let puppet = model(ONE_PART);
    renderer.begin_frame(64, 64).unwrap();
    renderer.load_bytes(&puppet).unwrap();
    assert_out_of_order(renderer.tick(0.0));

    advance(&mut renderer);
    // Nothing is loaded, so the frame goes on.
    assert_out_of_order(renderer.load_bytes(&puppet));
    assert_eq!(renderer.with_commands(|frame, _| frame.len()).unwrap(), 1);

    advance(&mut renderer);
    renderer.unload().unwrap();
    assert_window_is_refused(&mut renderer);

    advance(&mut renderer);
    // There is nothing to unload.
    renderer.unload().unwrap();
    assert_eq!(renderer.with_commands(|frame, _| frame.len()).unwrap(), 0);
    advance(&mut renderer);
    renderer.load_bytes(&puppet).unwrap();
    assert_window_is_refused(&mut renderer);
}

#[test]
fn invalid_viewport_and_time_change_nothing() {
    #[track_caller]
    fn assert_refused(result: Result<()>) {
        assert!(
            matches!(&result, Err(Error::InvalidArgument { what }) if !what.starts_with("nicx_")),
            "{result:?}"
        );
    }

    let _lock = runtime_lock();
    let mut renderer = loaded(ONE_PART);
    renderer.begin_frame(32, 16).unwrap();
    let before = (renderer.render_targets().unwrap(), renderer.host().stats());
    assert!(matches!(
        before.0,
        RenderTargets {
            render: Some(_),
            composite: Some(_),
            blend: None,
            viewport_width: 32,
            viewport_height: 16,
        }
    ));
    let too_large = i32::MAX as u32 + 1;
    for (width, height) in [(0, 16), (32, 0), (too_large, 16), (32, too_large)] {
        assert_refused(renderer.begin_frame(width, height));
    }
    for time in [-1.0, -f64::MIN_POSITIVE, f64::NAN, f64::INFINITY] {
        assert_refused(renderer.tick(time));
    }
    let after = (renderer.render_targets().unwrap(), renderer.host().stats());
    assert_eq!(after, before);

    renderer.tick(0.0).unwrap();
    assert_refused(renderer.begin_frame(0, 0));
    assert_eq!(renderer.with_commands(|frame, _| frame.len()).unwrap(), 1);
}

#[test]
fn panic_in_the_window_reaches_the_caller_and_the_next_frame_runs() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ONE_PART);
    advance(&mut renderer);
    let result = catch_unwind(AssertUnwindSafe(|| {
        renderer.with_commands(|frame, _| {
            assert_eq!(frame.len(), 1);
            panic_any("in the window");
        })
    }));
    assert_eq!(result.unwrap_err().downcast_ref(), Some(&"in the window"));

    assert_window_is_refused(&mut renderer);
    assert_eq!(frame_length(&mut renderer), 1);
}

#[test]
fn every_renderer_is_refused_inside_the_window() {
    #[track_caller]
    fn assert_reentrant<T>(result: Result<T>) {
        assert!(matches!(result.map(drop), Err(Error::Reentrant { .. })));
    }

    let _lock = runtime_lock();
    let mut renderer = empty();
    let mut other = loaded(ONE_PART);
    let closed = empty();
    let puppet = model(ONE_PART);
    advance(&mut other);
    let stats = other.host().stats();
    advance(&mut renderer);
    renderer
        .with_commands(|_, _| {
            assert_reentrant(Renderer::new(CONFIG, CountingHost::default()));
            assert_reentrant(closed.close());
            assert_reentrant(other.begin_frame(64, 64));
            assert_reentrant(other.tick(0.0));
            assert_reentrant(other.with_commands(|_, _| panic!("a second window")));
            assert_reentrant(other.load_bytes(&puppet));
            assert_reentrant(other.unload());
            assert_reentrant(other.render_targets());
            let mut puppet = other.puppet_mut().unwrap();
            assert_reentrant(puppet.set_scale(2.0, 2.0));
            assert_reentrant(puppet.set_translation(2.0, 2.0));
        })
        .unwrap();
    assert_eq!(other.host().stats(), stats);
    // The frame of the other renderer is where it was.
    assert_eq!(other.with_commands(|frame, _| frame.len()).unwrap(), 1);
}

#[test]
fn renderer_dropped_in_the_window_is_cleaned_up_right_after_it() {
    let _lock = runtime_lock();
    for panics in [false, true] {
        let mut renderer = loaded(ONE_PART);
        let mut dropped = loaded(ONE_PART);
        frame_length(&mut dropped);
        let host = dropped.host().clone();
        advance(&mut renderer);

        let result = catch_unwind(AssertUnwindSafe(|| {
            renderer.with_commands(|frame, _| {
                drop(dropped);
                assert_eq!(host.stats().released, 0);
                // The clean-up would end the borrowed memory.
                assert_eq!(frame.commands().len(), 1);
                assert!(!panics, "in the window");
            })
        }));
        assert_eq!(result.is_err(), panics);
        assert!(!host.is_shared());
        assert!(host.stats().created > 0);
        assert_eq!(host.stats().current, 0);
        assert_eq!(frame_length(&mut renderer), 1);
    }
}

/// フレームの中身。小数もビットのまま比べる。
fn contents(frame: &Frame<'_>) -> (Vec<String>, Vec<u16>, [Vec<u32>; 3]) {
    let commands = frame.commands().map(|command| match command {
        Command::DrawPart(part) => format!(
            "part {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
            part.part_id(),
            part.model_matrix(),
            part.render_matrix(),
            part.textures(),
            part.positions().collect::<Vec<_>>(),
            part.deforms().collect::<Vec<_>>(),
            part.indices(),
        ),
        Command::BeginDynamicComposite(pass) => format!("begin {:?}", pass.textures()),
        Command::EndDynamicComposite(pass) => format!("end {:?}", pass.textures()),
        Command::BeginMask { uses_stencil } => format!("mask {uses_stencil}"),
        Command::ApplyMask(_) => "apply".into(),
        Command::BeginMaskContent => "content".into(),
        Command::EndMask => "end mask".into(),
        _ => unreachable!(),
    });
    let bits = |data: &[f32]| data.iter().map(|value| value.to_bits()).collect();
    (
        commands.collect(),
        frame.indices().to_vec(),
        [frame.vertices(), frame.uvs(), frame.deform()].map(|buffer| bits(buffer.as_slice())),
    )
}

#[test]
fn owned_frame_has_the_contents_of_the_borrowed_one_on_another_thread() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    renderer.begin_frame(64, 64).unwrap();
    renderer.tick(0.1).unwrap();
    let (owned, borrowed) = renderer
        .with_commands(|frame, _| (frame.to_owned(), contents(frame)))
        .unwrap();
    assert_eq!(borrowed.0.len(), 49);
    // The shared memory changes, and the renderer ends.
    frame_length(&mut renderer);
    drop(renderer);
    let copied = std::thread::spawn(move || contents(&owned.frame()));
    assert!(copied.join().unwrap() == borrowed);
}

#[test]
fn scale_and_translation_work_from_the_next_tick() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let matrices = |renderer: &mut Renderer<CountingHost>| {
        renderer.with_commands(|frame, _| {
            let parts = frame.commands().filter_map(|command| match command {
                Command::DrawPart(part) => {
                    Some((part.part_id(), *part.model_matrix(), *part.render_matrix()))
                }
                _ => None,
            });
            parts.collect::<Vec<_>>()
        })
    };
    let move_puppet = |renderer: &mut Renderer<CountingHost>| {
        let mut puppet = renderer.puppet_mut().unwrap();
        puppet.set_scale(2.0, 4.0).unwrap();
        puppet.set_translation(32.0, -16.0).unwrap();
    };
    advance(&mut renderer);
    let plain = matrices(&mut renderer).unwrap();
    assert_eq!(plain.len(), 39);

    // The same first frame of another load, with the change between the tick and the window.
    renderer.unload().unwrap();
    renderer.load_bytes(&model(ARCH_CHAN)).unwrap();
    advance(&mut renderer);
    move_puppet(&mut renderer);
    assert_eq!(matrices(&mut renderer).unwrap(), plain);

    // The first command draws straight to the viewport of 64x64. Each row has its translation at the end.
    let mut expected = plain[0].2;
    assert_ne!((expected[0], expected[5]), (0.0, 0.0));
    expected[0] *= 2.0;
    expected[3] = expected[3] * 2.0 + 32.0 / 32.0;
    expected[5] *= 4.0;
    expected[7] = expected[7] * 4.0 + 16.0 / 32.0;
    let [first, second] = [(); 2].map(|()| {
        advance(&mut renderer);
        matrices(&mut renderer).unwrap()
    });
    assert_eq!(first[0].2, expected);
    // The first tick with the new values has moved every part, not only some of them.
    assert!(second.iter().all(|part| first.contains(part)));

    // And between the begin and the tick.
    renderer.begin_frame(64, 64).unwrap();
    let mut puppet = renderer.puppet_mut().unwrap();
    puppet.set_scale(1.0, 1.0).unwrap();
    puppet.set_translation(0.0, 0.0).unwrap();
    renderer.tick(0.0).unwrap();
    assert_eq!(matrices(&mut renderer).unwrap()[0].2, plain[0].2);
}

#[test]
fn parameter_moved_between_the_tick_and_the_window_waits_for_the_next_tick() {
    let _lock = runtime_lock();
    let mut renderer = loaded(ARCH_CHAN);
    let deform = |renderer: &mut Renderer<CountingHost>| {
        renderer.with_commands(|frame, _| frame.deform().as_slice().to_vec())
    };
    advance(&mut renderer);
    let plain = deform(&mut renderer).unwrap();
    advance(&mut renderer);
    let mut puppet = renderer.puppet_mut().unwrap();
    puppet
        .set_by_name("Mouth:: Open / Emotion", ParamValue::Vec2([-0.5, 0.75]))
        .unwrap();
    assert!(deform(&mut renderer).unwrap() == plain);
    advance(&mut renderer);
    assert!(deform(&mut renderer).unwrap() != plain);
}
