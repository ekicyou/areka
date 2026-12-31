//! ホストの失敗・panic・呼び直しと、テクスチャの枠。

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::rc::Rc;

use nicxlive::{
    Command, Error, HostError, PartId, Renderer, RendererConfig, Result, TextureDesc,
    TextureHandle, TextureHost, TextureStats,
};

use crate::common::{CountingHost, runtime_lock};
use crate::test_model::{part, small_model};

const CONFIG: RendererConfig = RendererConfig {
    viewport_width: 64,
    viewport_height: 32,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Callback {
    Create,
    Update,
    Release,
}

#[derive(Default)]
struct Record {
    /// 呼び返しごとの回数。
    calls: [usize; 3],
    living: HashSet<TextureHandle>,
    /// 描き先でないテクスチャの、作った順のハンドル。
    images: Vec<TextureHandle>,
}

impl Record {
    fn count(&self, callback: Callback) -> usize {
        self.calls[callback as usize]
    }
}

type Act = Box<dyn FnMut(Callback, usize) -> core::result::Result<(), HostError>>;

/// 呼び返しを記録し、その種類と、種類ごとの 1 から始まる回数を `act` に渡すホスト。
struct Host {
    record: Rc<RefCell<Record>>,
    act: Act,
}

impl Host {
    fn call(&mut self, callback: Callback) -> core::result::Result<(), HostError> {
        let count = {
            let mut record = self.record.borrow_mut();
            record.calls[callback as usize] += 1;
            record.count(callback)
        };
        (self.act)(callback, count)
    }
}

impl TextureHost for Host {
    fn create(&mut self, desc: &TextureDesc) -> core::result::Result<TextureHandle, HostError> {
        self.call(Callback::Create)?;
        let mut record = self.record.borrow_mut();
        let number = 1000 + 7 * record.count(Callback::Create);
        let handle = TextureHandle::new(NonZeroUsize::new(number).unwrap());
        record.living.insert(handle);
        if !desc.render_target {
            record.images.push(handle);
        }
        Ok(handle)
    }

    fn update(
        &mut self,
        handle: TextureHandle,
        _: &[u8],
        _: u32,
        _: u32,
        _: u32,
    ) -> core::result::Result<(), HostError> {
        assert!(self.record.borrow().living.contains(&handle));
        self.call(Callback::Update)
    }

    fn release(&mut self, handle: TextureHandle) {
        assert!(self.record.borrow_mut().living.remove(&handle));
        self.call(Callback::Release).unwrap();
    }
}

fn renderer(
    act: impl FnMut(Callback, usize) -> core::result::Result<(), HostError> + 'static,
) -> (Renderer<Host>, Rc<RefCell<Record>>) {
    let record = Rc::<RefCell<Record>>::default();
    let host = Host {
        record: record.clone(),
        act: Box::new(act),
    };
    (Renderer::new(CONFIG, host).unwrap(), record)
}

/// テクスチャ 3 枚・パーツ 2 つ・合成 1 つのモデル。合成は、描き先のテクスチャを窓で作らせる。
fn puppet() -> Vec<u8> {
    const MESH: &str = r#""mesh":{"verts":[-8,-8,8,-8,0,8],"uvs":[0,0,1,0,0,1],"indices":[0,1,2],"origin":[0,0]},"#;
    let composite = format!(
        r#"{{"uuid":2,"name":"Composite","type":"Composite","enabled":true,"zsort":0,"transform":{{"trans":[0,0,0],"rot":[0,0,0],"scale":[1,1]}},"lockToRoot":false,"blend_mode":"Normal","tint":[1,1,1],"screenTint":[0,0,0],"mask_threshold":0.5,"opacity":1,"children":[{}]}}"#,
        part(3, 0, MESH)
    );
    small_model(3, &[part(1, 2, MESH), composite])
}

type Step = fn(&mut Renderer<Host>) -> Result<()>;

/// 呼び返しの起きる操作を全部通る手順。
const STEPS: [(&str, Step); 8] = [
    ("load", |renderer| renderer.load_bytes(&puppet()).map(drop)),
    ("begin", |renderer| renderer.begin_frame(64, 32)),
    ("tick", |renderer| renderer.tick(0.0)),
    ("window", |renderer| {
        renderer.with_commands(|frame, _| assert!(!frame.is_empty()))
    }),
    ("begin again", |renderer| renderer.begin_frame(32, 64)),
    ("second tick", |renderer| renderer.tick(0.0)),
    ("second window", |renderer| {
        renderer.with_commands(|frame, _| assert!(!frame.is_empty()))
    }),
    ("unload", Renderer::unload),
];

/// 何も失敗しないときに、`callback` を呼んだ手順の名前を、呼んだ順に並べた物。
fn steps_that_call(callback: Callback) -> Vec<&'static str> {
    let (mut renderer, record) = renderer(|_, _| Ok(()));
    let mut names = Vec::new();
    for (name, step) in STEPS {
        step(&mut renderer).unwrap();
        names.resize(record.borrow().count(callback), name);
    }
    names
}

#[track_caller]
fn assert_only_the_clean_up_is_left(renderer: &mut Renderer<Host>, record: &RefCell<Record>) {
    #[track_caller]
    fn assert_poisoned<T>(result: Result<T>) {
        assert!(matches!(result.map(drop), Err(Error::Poisoned)));
    }

    let calls = record.borrow().calls;
    assert_poisoned(renderer.load_bytes(&puppet()));
    assert_poisoned(renderer.load_file("no such puppet.inx"));
    assert_poisoned(renderer.begin_frame(64, 32));
    assert_poisoned(renderer.tick(0.0));
    assert_poisoned(renderer.with_commands(|_, _| panic!("the window must stay closed")));
    assert_poisoned(renderer.unload());
    assert_poisoned(renderer.render_targets());
    if let Some(mut puppet) = renderer.puppet_mut() {
        assert_eq!(puppet.as_ref().parts().len(), 3);
        assert_poisoned(puppet.set_scale(2.0, 2.0));
        assert_poisoned(puppet.set_translation(2.0, 2.0));
    }
    assert_eq!(record.borrow().calls, calls);

    let living = record.borrow().living.len() as u64;
    assert_eq!(renderer.texture_stats().current, living);
    assert!(std::ptr::eq(&*renderer.host().record, record));
    renderer.host_mut().act = Box::new(|_, _| Ok(()));
}

#[track_caller]
fn assert_all_released(stats: TextureStats, record: &RefCell<Record>) {
    assert_eq!(stats.created, stats.released);
    assert_eq!(stats.current, 0);
    assert_eq!(
        stats.released,
        record.borrow().count(Callback::Release) as u64
    );
    assert!(record.borrow().living.is_empty());
}

#[test]
fn texture_slots_have_the_handles_of_the_host() {
    let _lock = runtime_lock();
    let (mut renderer, record) = renderer(|_, _| Ok(()));
    for (_, step) in &STEPS[..3] {
        step(&mut renderer).unwrap();
    }
    let slots = renderer.with_commands(|frame, _| {
        let parts = frame.commands().filter_map(|command| match command {
            Command::DrawPart(part) => Some((part.part_id(), part.textures())),
            _ => None,
        });
        parts.collect::<Vec<_>>()
    });
    let slots = slots.unwrap();
    let images = record.borrow().images.clone();
    assert_eq!(images.len(), 3);
    for (part, image) in [(1, images[2]), (3, images[0])] {
        assert!(
            slots.contains(&(PartId(part), [Some(image), None, None])),
            "{slots:?} {images:?}"
        );
    }
    let (_, stats) = renderer.close().unwrap();
    assert_all_released(stats, &record);
}

#[test]
fn failure_of_each_creation_and_update_comes_back_from_its_step() {
    let _lock = runtime_lock();
    for callback in [Callback::Create, Callback::Update] {
        let expected = steps_that_call(callback);
        assert!(expected.contains(&"load") && expected.contains(&"window"));
        for (index, expected) in expected.into_iter().enumerate() {
            let (mut renderer, record) = renderer(move |called, count| {
                if (called, count) == (callback, index + 1) {
                    return Err("no memory".into());
                }
                Ok(())
            });
            let (name, error) = STEPS
                .iter()
                .find_map(|(name, step)| Some((*name, step(&mut renderer).err()?)))
                .unwrap();
            assert_eq!(name, expected, "{callback:?} {index}");
            assert!(
                matches!(&error, Error::Host(source) if source.to_string() == "no memory"),
                "{callback:?} {index}: {error:?}"
            );
            if name == "load" {
                assert!(renderer.puppet().is_none());
                assert!(record.borrow().living.is_empty());
            }
            assert_only_the_clean_up_is_left(&mut renderer, &record);
            let (_, stats) = renderer.close().unwrap();
            assert_all_released(stats, &record);
        }
    }
}

#[test]
fn panic_of_each_callback_comes_back_from_its_step() {
    let _lock = runtime_lock();
    for callback in [Callback::Create, Callback::Update, Callback::Release] {
        let expected = steps_that_call(callback);
        assert!(expected.contains(&"load") || expected.contains(&"unload"));
        for (index, expected) in expected.into_iter().enumerate() {
            let (mut renderer, record) = renderer(move |called, count| {
                if (called, count) == (callback, index + 1) {
                    panic_any("boom");
                }
                Ok(())
            });
            let reached = Cell::new("");
            let panicked = catch_unwind(AssertUnwindSafe(|| {
                for (name, step) in STEPS {
                    reached.set(name);
                    step(&mut renderer).unwrap();
                }
            }));
            assert_eq!(panicked.unwrap_err().downcast_ref(), Some(&"boom"));
            assert_eq!(reached.get(), expected, "{callback:?} {index}");
            if ["load", "unload"].contains(&expected) {
                assert!(renderer.puppet().is_none());
            }
            if expected == "load" {
                assert!(record.borrow().living.is_empty());
            }
            assert_only_the_clean_up_is_left(&mut renderer, &record);
            let (_, stats) = renderer.close().unwrap();
            assert_all_released(stats, &record);
        }
    }
}

#[test]
fn panic_in_the_clean_up_of_a_failed_load_comes_before_the_error_but_not_before_a_panic() {
    let _lock = runtime_lock();
    for (creation_panics, expected) in [(false, "release"), (true, "create")] {
        let (mut renderer, record) = renderer(move |callback, count| match callback {
            Callback::Create if count == 3 && creation_panics => panic_any("create"),
            Callback::Create if count == 3 => Err("no memory".into()),
            Callback::Release => panic_any("release"),
            _ => Ok(()),
        });
        let loaded = catch_unwind(AssertUnwindSafe(|| {
            renderer.load_bytes(&puppet()).map(drop)
        }));
        assert_eq!(loaded.unwrap_err().downcast_ref(), Some(&expected));
        assert_eq!(record.borrow().count(Callback::Release), 2);
        assert!(record.borrow().living.is_empty());
        assert_only_the_clean_up_is_left(&mut renderer, &record);
        let (_, stats) = renderer.close().unwrap();
        assert_all_released(stats, &record);
    }
}

#[test]
fn unusable_renderer_still_hands_on_a_panic_of_the_last_clean_up() {
    let _lock = runtime_lock();
    let (mut renderer, record) = renderer(|callback, count| match callback {
        Callback::Create if count == 5 => Err("no memory".into()),
        _ => Ok(()),
    });
    STEPS[0].1(&mut renderer).unwrap();
    assert!(matches!(STEPS[1].1(&mut renderer), Err(Error::Host(_))));
    renderer.host_mut().act = Box::new(|_, _| panic_any("release"));
    let closed = catch_unwind(AssertUnwindSafe(|| renderer.close().map(drop)));
    assert_eq!(closed.unwrap_err().downcast_ref(), Some(&"release"));
    let record = record.borrow();
    assert_eq!(record.count(Callback::Release), 4);
    assert!(record.living.is_empty());
}

#[test]
fn calls_from_a_callback_are_refused_without_a_deadlock() {
    #[track_caller]
    fn assert_reentrant<T>(result: Result<T>) {
        assert!(matches!(result.map(drop), Err(Error::Reentrant { .. })));
    }

    let _lock = runtime_lock();
    let model = puppet();
    let (mut other, other_record) = renderer(|_, _| Ok(()));
    for (_, step) in &STEPS[..3] {
        step(&mut other).unwrap();
    }
    let before = other_record.borrow().calls;
    let other = Rc::new(RefCell::new(other));
    let called = other.clone();
    let (mut outer, record) = renderer(move |_, _| {
        assert_reentrant(Renderer::new(CONFIG, CountingHost::default()));
        let mut other = called.borrow_mut();
        assert_reentrant(other.load_bytes(&model));
        assert_reentrant(other.load_file("no such puppet.inx"));
        assert_reentrant(other.unload());
        assert_reentrant(other.begin_frame(64, 32));
        assert_reentrant(other.tick(0.0));
        assert_reentrant(other.with_commands(|_, _| panic!("a second window")));
        assert_reentrant(other.render_targets());
        let mut puppet = other.puppet_mut().unwrap();
        assert_reentrant(puppet.set_scale(2.0, 2.0));
        assert_reentrant(puppet.set_translation(2.0, 2.0));
        Ok(())
    });
    for (_, step) in STEPS {
        step(&mut outer).unwrap();
    }
    assert!(record.borrow().calls.iter().all(|count| *count > 0));
    let (_, stats) = outer.close().unwrap();
    assert_all_released(stats, &record);

    assert_eq!(other_record.borrow().calls, before);
    // The frame of the other renderer is where it was.
    STEPS[3].1(&mut other.borrow_mut()).unwrap();
}
